use super::*;
use crate::{
    document::{Plan as SavePlan, Target},
    lrent::{Creator, EntityPropertySet, EntityProxy, Lrent, new_guid},
    project::restore_documents,
    property_sets::{
        self, clock::save_tests as fixtures, collider, navigation::tests::stock_fixture,
    },
    props::{ClassData, Property},
    references::Index,
    tple::Tple,
    vfs::GameVfs,
};
use std::{fs, path::PathBuf};

const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";
const LIST: &str = "data/common/projects/World/World.wrldatasc";
const SECTOR: &str = "data/common/projects/World/SysDyn_Test.sec";
const CREATOR: &str = "data/common/templates/Zone.tple";
const CACHE: &str = "data/compiled/navigation/compiled_navigation_World.xnav";

fn guild(layer: &mut Lrent, entity: usize, value: u32) {
    let strings = layer.strings().to_vec();
    let set = layer.context_mut().unwrap().entities[entity]
        .property_sets
        .iter_mut()
        .find(|set| set.object.class(&strings) == CLASS)
        .unwrap();
    set.object.body.as_mut().unwrap().props.list[0].value[2..]
        .copy_from_slice(&value.to_le_bytes());
}

fn fields(layer: &mut Lrent) -> &mut [Property] {
    &mut layer.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
}

fn assert_one_byte_changed(before: &[u8], after: &[u8]) {
    assert_eq!(before.len(), after.len());
    assert_eq!(before.iter().zip(after).filter(|(a, b)| a != b).count(), 1);
}

fn replace(
    layer: &Lrent,
    at: usize,
    donor: &Lrent,
    vfs: &mut GameVfs,
    refs: &Index,
    source: &str,
) -> Result<property_sets::Plan> {
    let donor = Donor::from_layer(donor, at, CLASS)?;
    property_sets::plan_layer_in_project(layer, at, &[Edit::Replace(donor)], vfs, refs, source)
}

struct Fixture {
    game: fixtures::ReferenceGame,
    original: Lrent,
    changed: Lrent,
    creator: Tple,
}
impl Fixture {
    fn new() -> Self {
        let mut original = fixtures::owner(&[]);
        let sets = [CLASS, ZONE].map(|class| {
            let object = stock_fixture(&mut original.archive.strings, class);
            EntityPropertySet {
                unknown: object.body.as_ref().unwrap().class_version,
                object,
                magic: 0xDEADC0DE,
            }
        });
        original.context_mut().unwrap().entities[1].property_sets = sets.into();
        guild(&mut original, 1, 0);
        let mut creator = collider::fixtures::template(&original);
        for entity in &mut creator.entities {
            entity.id.guid = new_guid();
        }
        original.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
            version: 1,
            id: Some(creator.entities[1].id),
        });
        let game = fixtures::setup(&original);
        fixtures::write(&game, CREATOR, &creator.write());
        fixtures::write(&game, "bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/navigation\n");
        fixtures::write(&game, CACHE, b"frozen XNAV baseline");
        let mut changed = original.clone();
        guild(&mut changed, 1, 6);
        Self {
            game,
            original,
            changed,
            creator,
        }
    }
    fn assert_refusal(&self, plan: SavePlan, expected: &str) {
        let before = fixtures::state(&self.game.0);
        let error = plan.apply().unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert_eq!(fixtures::state(&self.game.0), before);
    }
    fn destination(&self, source: &str, staged: bool) -> PathBuf {
        if staged {
            self.game
                .0
                .join("risen-mods/build/staged")
                .join(source.rsplit('/').next().unwrap())
        } else {
            self.game.0.join(source)
        }
    }
    fn side(&self, source: &str, bytes: Vec<u8>, staged: bool) -> SavePlan {
        let dest = self.destination(source, staged);
        let mut plan =
            SavePlan::write(&self.game.0, &dest, fs::read(&dest).ok(), bytes, false).unwrap();
        if staged {
            plan.stage_reference_document(source).unwrap();
        }
        plan
    }
}

#[test]
fn aizone_guild_staged_and_installed_round_trip_and_restore() {
    for staged in [false, true] {
        let f = Fixture::new();
        let mut vfs = GameVfs::open(&f.game.0).unwrap();
        let refs = fixtures::refs(&f.game);
        let plan = replace(&f.original, 1, &f.changed, &mut vfs, &refs, SOURCE).unwrap();
        let original = f.original.write();
        assert_eq!(plan.after_bytes(), f.changed.write());
        assert_one_byte_changed(&original, plan.after_bytes());
        let dest = f.destination(SOURCE, staged);
        let target = Target::mounted(
            &vfs,
            vfs.find("data/common/projects", SOURCE).unwrap(),
            &original,
        )
        .unwrap();
        let before = fixtures::state(&f.game.0);
        let result = plan
            .save_plan(&target, staged.then_some(dest.as_path()))
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(result.files.len(), 1);
        assert_eq!(
            Lrent::read(&fs::read(&dest).unwrap()).unwrap().write(),
            plan.after_bytes()
        );
        assert_eq!(
            fs::read(f.game.0.join(CACHE)).unwrap(),
            b"frozen XNAV baseline"
        );
        let backup = result.backup.unwrap();
        restore_documents(&backup, false).unwrap();
        let mut restored = fixtures::state(&f.game.0);
        let backup = backup
            .strip_prefix(fs::canonicalize(&f.game.0).unwrap())
            .unwrap();
        restored.retain(|path, _| !path.starts_with(backup));
        assert_eq!(
            restored.keys().collect::<Vec<_>>(),
            before.keys().collect::<Vec<_>>()
        );
        for (path, original) in before {
            assert!(restored[&path] == original, "restore changed {path:?}");
        }
    }
}

#[test]
fn aizone_guild_refuses_unreviewed_values_and_presence_edits() {
    let f = Fixture::new();
    let mut vfs = GameVfs::open(&f.game.0).unwrap();
    let refs = fixtures::refs(&f.game);
    for permitted in [0, 1, 4, 5, 6] {
        let mut donor = f.original.clone();
        guild(&mut donor, 1, permitted);
        assert!(replace(&f.original, 1, &donor, &mut vfs, &refs, SOURCE).is_ok());
    }
    let mut rejected = f.changed.clone();
    guild(&mut rejected, 1, 2);
    assert!(
        replace(&f.original, 1, &rejected, &mut vfs, &refs, SOURCE)
            .err()
            .unwrap()
            .contains("reviewed stock values")
    );
    let mut rejected = f.changed.clone();
    fields(&mut rejected)[1].value = 0u16.to_le_bytes().to_vec();
    assert!(
        replace(&f.original, 1, &rejected, &mut vfs, &refs, SOURCE)
            .err()
            .unwrap()
            .contains("Group and SecurityLevelFunc")
    );
    let mut rejected = f.changed.clone();
    let mut strings = rejected.strings().to_vec();
    fields(&mut rejected)[2]
        .set_typed(
            &mut strings,
            &Value::StringProxy(Some("OtherSecurity".into())),
            None,
        )
        .unwrap();
    rejected.archive.strings = strings;
    assert!(
        replace(&f.original, 1, &rejected, &mut vfs, &refs, SOURCE)
            .err()
            .unwrap()
            .contains("Group and SecurityLevelFunc")
    );
    let donor = Donor::from_layer(&f.changed, 1, CLASS).unwrap();
    for edits in [
        vec![Edit::Add(donor.clone())],
        vec![Edit::Remove(CLASS.into())],
        vec![Edit::Replace(donor.clone()), Edit::Remove(ZONE.into())],
    ] {
        assert!(
            property_sets::plan_layer_in_project(&f.original, 1, &edits, &mut vfs, &refs, SOURCE)
                .is_err()
        );
    }
    assert!(property_sets::plan_layer(&f.original, 1, &[Edit::Replace(donor)], &mut vfs).is_err());
    let donor = Donor::from_template(&f.creator, 1, CLASS).unwrap();
    assert!(
        property_sets::plan_template(&f.creator, &[Edit::Replace(donor)], &mut vfs)
            .err()
            .unwrap()
            .contains("existing mounted layer owner")
    );
}

#[test]
fn aizone_guild_refuses_merged_dependencies_in_either_order() {
    let f = Fixture::new();
    let mut vfs = GameVfs::open(&f.game.0).unwrap();
    let refs = fixtures::refs(&f.game);
    let op = replace(&f.original, 1, &f.changed, &mut vfs, &refs, SOURCE).unwrap();
    let entry = vfs.find("data/common/projects", SOURCE).unwrap();
    let target = Target::mounted(&vfs, entry, &f.original.write()).unwrap();
    let mut other_creator = f.creator.clone();
    other_creator.entities[1].data_changed += 1;
    let mut changed_peers = f.changed.clone();
    let ClassData::Raw(raw) = &mut changed_peers.context_mut().unwrap().entities[1].property_sets
        [1]
    .object
    .body
    .as_mut()
    .unwrap()
    .data
    else {
        unreachable!()
    };
    raw[2] ^= 1;
    for staged in [false, true] {
        let dest = f.destination(SOURCE, staged);
        let save = || {
            op.save_plan(&target, staged.then_some(dest.as_path()))
                .unwrap()
        };
        for (path, bytes, error) in [
            (CREATOR, other_creator.write(), "resolved creator chain"),
            (
                LIST,
                b"[Sector.List]\nSysDyn_Test=false\n".to_vec(),
                "selected world registration",
            ),
            (
                SECTOR,
                fixtures::sector(&[]),
                "absent from the selected worlds",
            ),
        ] {
            let mut merged = save();
            merged.merge(f.side(path, bytes.clone(), staged)).unwrap();
            f.assert_refusal(merged, error);
            let mut merged = f.side(path, bytes, staged);
            merged.merge(save()).unwrap();
            f.assert_refusal(merged, error);
        }
        let mut late = f.side(SOURCE, changed_peers.write(), staged);
        late.guard_references(op.reference_guard.clone().unwrap())
            .unwrap();
        f.assert_refusal(late, "peers, string bindings or owner envelope");
    }
    let staged = f.destination(SOURCE, true);
    let save = op.save_plan(&target, Some(&staged)).unwrap();
    fixtures::write(&f.game, CACHE, b"superseding XNAV bytes");
    f.assert_refusal(save, "navigation cache changed");
}

#[test]
#[ignore = "uses the locally installed Risen archive corpus"]
fn aizone_guild_mounted_stock_layer_stages_and_restores() {
    let game = std::env::var_os("RISEN_AIZONE_GAME").expect("set RISEN_AIZONE_GAME");
    let mut vfs = GameVfs::open(game).unwrap();
    let source = "data/common/projects/Testlevel/_Dyn/Testlevel_Nav.lrent";
    let entry = vfs.find("data/common/projects", source).unwrap();
    let before = vfs.read(entry).unwrap();
    let target = Target::mounted(&vfs, entry, &before).unwrap();
    let cache = vfs
        .find(
            "data/compiled/navigation",
            "compiled_navigation_Testlevel.xnav",
        )
        .unwrap();
    let baseline_cache = vfs.read(cache).unwrap();
    let layer = Lrent::read(&before).unwrap();
    let mut donor = layer.clone();
    guild(&mut donor, 1, 6);
    if donor.write() == before {
        guild(&mut donor, 1, 1);
    }
    let refs = Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let op = replace(&layer, 1, &donor, &mut vfs, &refs, source).unwrap();
    assert_eq!(op.after_bytes(), donor.write());
    assert_one_byte_changed(&before, op.after_bytes());
    let temp = fixtures::ReferenceGame::new();
    let output = temp.0.join("testlevel.lrent");
    let result = op
        .save_plan(&target, Some(&output))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(
        Lrent::read(&fs::read(&output).unwrap()).unwrap().write(),
        op.after_bytes()
    );
    restore_documents(&result.backup.unwrap(), false).unwrap();
    assert!(!output.exists());
    let fresh = GameVfs::open(&vfs.root).unwrap();
    assert_eq!(
        fresh
            .read(fresh.find("data/common/projects", source).unwrap())
            .unwrap(),
        before
    );
    assert_eq!(
        fresh
            .read(
                fresh
                    .find(
                        "data/compiled/navigation",
                        "compiled_navigation_Testlevel.xnav"
                    )
                    .unwrap()
            )
            .unwrap(),
        baseline_cache
    );
}
