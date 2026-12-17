use super::*;
use crate::{
    document::{Plan as SavePlan, Target},
    lrent::{Creator, EntityPropertySet, EntityProxy, Lrent, new_guid},
    project::restore_documents,
    property_sets::{
        self as ps,
        clock::save_tests as fixture,
        collider,
        navigation::tests::{stock_fixture, stock_fixture_version},
    },
    props::{ClassData, PropertyObject},
    tple::Tple,
    vfs::GameVfs,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const PROJECTS: &str = "data/common/projects";
const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";
const ENDPOINT: &str = "data/common/projects/World/Endpoint.lrent";
const SECTOR: &str = "data/common/projects/World/SysDyn_Test.sec";
const CACHE: &str = "data/compiled/navigation/compiled_navigation_World.xnav";

fn wrap(object: PropertyObject) -> EntityPropertySet {
    EntityPropertySet {
        unknown: object.body.as_ref().unwrap().class_version,
        object,
        magic: 0xDEADC0DE,
    }
}

fn path_flag(layer: &mut Lrent, at: usize, value: bool) {
    let mut strings = layer.strings().to_vec();
    layer.context_mut().unwrap().entities[at].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[FLAG]
        .set_typed(&mut strings, &Value::Bool(value), None)
        .unwrap();
    assert_eq!(layer.strings(), strings);
}

fn plan(
    layer: &Lrent,
    edited: &Lrent,
    entity: usize,
    vfs: &mut GameVfs,
    index: &Index,
    source: &str,
) -> Result<ps::Plan> {
    let donor = Donor::from_layer(edited, entity, CLASS)?;
    ps::plan_layer_in_project(layer, entity, &[Edit::Replace(donor)], vfs, index, source)
}

struct Fixture {
    game: fixture::ReferenceGame,
    original: Lrent,
    edited: Lrent,
    zone_layer: Lrent,
    creator: Tple,
    cache: Vec<u8>,
}

impl Fixture {
    fn new() -> Self {
        let mut zone_layer = fixture::owner(&[]);
        let zone_set = stock_fixture(&mut zone_layer.archive.strings, ZONE);
        zone_layer.context_mut().unwrap().entities[3].property_sets = vec![wrap(zone_set)];
        let zone = zone_layer.entities()[3].id;

        let mut original = fixture::owner(&[]);
        let name = fixture::intern(&mut original.archive.strings, "Nav_Path_Attack_Low");
        let mut path = stock_fixture_version(&mut original.archive.strings, CLASS, 43);
        for property in &mut path.body.as_mut().unwrap().props.list[4..6] {
            property
                .set_typed(
                    &mut original.archive.strings,
                    &Value::EntityProxy(Some(zone)),
                    None,
                )
                .unwrap();
        }
        let entity = &mut original.context_mut().unwrap().entities[1];
        entity.name = name;
        entity.property_sets = vec![wrap(path)];
        let mut creator = collider::fixtures::template(&original);
        for entity in &mut creator.entities {
            entity.id.guid = new_guid();
        }
        original.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
            version: 1,
            id: Some(creator.entities[1].id),
        });

        let game = fixture::setup(&original);
        fixture::write(&game, ENDPOINT, &zone_layer.write());
        fixture::write(
            &game,
            SECTOR,
            &fixture::sector(&["SysDyn_Test", "Endpoint"]),
        );
        fixture::write(&game, LOW, &creator.write());
        fixture::write(&game, "bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/navigation\n");
        let cache = crate::xnav::path_cost_fixture_cache(original.entities()[1].id, zone, 10.);
        fixture::write(&game, CACHE, &cache);
        let mut edited = original.clone();
        path_flag(&mut edited, 1, false);
        Self {
            game,
            original,
            edited,
            zone_layer,
            creator,
            cache,
        }
    }

    fn staged(&self, source: &str) -> PathBuf {
        self.game
            .0
            .join("risen-mods/build/flag")
            .join(source.rsplit('/').next().unwrap())
    }

    fn side(&self, path: &str, bytes: Vec<u8>, staged: bool) -> SavePlan {
        let dest = if staged {
            self.staged(path)
        } else {
            self.game.0.join(path)
        };
        let mut plan =
            SavePlan::write(&self.game.0, &dest, fs::read(&dest).ok(), bytes, false).unwrap();
        if staged {
            plan.stage_reference_document(path).unwrap();
        }
        plan
    }
}

#[test]
fn nav_target_only_changes_flag_and_restores_staged_and_installed() {
    let f = Fixture::new();
    let before = f.original.write();
    let changed = f.edited.write();
    assert_eq!(before.len(), changed.len());
    assert_eq!(
        before.iter().zip(&changed).filter(|(a, b)| a != b).count(),
        1
    );
    let stage = f.staged(SOURCE);
    for out in [Some(stage.as_path()), None] {
        let mut vfs = GameVfs::open(&f.game.0).unwrap();
        let index = fixture::refs(&f.game);
        let target = Target::mounted(&vfs, vfs.find(PROJECTS, SOURCE).unwrap(), &before).unwrap();
        let no_op = plan(&f.original, &f.original, 1, &mut vfs, &index, SOURCE).unwrap();
        assert_eq!(no_op.after_bytes(), before);
        let op = plan(&f.original, &f.edited, 1, &mut vfs, &index, SOURCE).unwrap();
        assert_eq!(op.after_bytes(), changed);
        let saved = op.save_plan(&target, out).unwrap().apply().unwrap();
        assert_eq!(saved.files.len(), 1);
        assert_eq!(
            Lrent::read(&fs::read(&saved.files[0].path).unwrap())
                .unwrap()
                .write(),
            changed
        );
        if out.is_none() {
            let mut vfs = GameVfs::open(&f.game.0).unwrap();
            let restored = plan(
                &f.edited,
                &f.original,
                1,
                &mut vfs,
                &fixture::refs(&f.game),
                SOURCE,
            )
            .unwrap();
            assert_eq!(restored.after_bytes(), before);
        }
        assert_eq!(fs::read(f.game.0.join(CACHE)).unwrap(), f.cache);
        restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(fs::read(f.game.0.join(SOURCE)).unwrap(), before);
        assert!(!stage.exists());
    }
}

#[test]
fn nav_target_refuses_other_values_and_late_dependency_changes() {
    let f = Fixture::new();
    let mut vfs = GameVfs::open(&f.game.0).unwrap();
    let index = fixture::refs(&f.game);
    let donor = Donor::from_layer(&f.edited, 1, CLASS).unwrap();
    assert!(ps::plan_layer(&f.original, 1, &[Edit::Replace(donor.clone())], &mut vfs).is_err());
    let template_donor = Donor::from_template(&f.creator, 1, CLASS).unwrap();
    assert!(ps::plan_template(&f.creator, &[Edit::Replace(template_donor)], &mut vfs).is_err());
    for edits in [
        vec![Edit::Add(donor.clone())],
        vec![Edit::Remove(CLASS.into())],
        vec![Edit::Replace(donor.clone()), Edit::Remove(CLASS.into())],
    ] {
        assert!(
            ps::plan_layer_in_project(&f.original, 1, &edits, &mut vfs, &index, SOURCE).is_err()
        );
    }
    let mut timestamp = f.edited.clone();
    if let ClassData::Raw(raw) = &mut timestamp.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .data
    {
        raw[2] ^= 1;
    }
    let mut cost = f.edited.clone();
    cost.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[13]
        .value
        .copy_from_slice(&1f32.to_le_bytes());
    for candidate in [&cost, &timestamp] {
        assert!(
            plan(&f.original, candidate, 1, &mut vfs, &index, SOURCE)
                .unwrap_err()
                .contains("may change only")
        );
    }
    let mut legacy = f.edited.clone();
    let old = stock_fixture_version(&mut legacy.archive.strings, CLASS, 42);
    legacy.context_mut().unwrap().entities[1].property_sets[0] = wrap(old);
    assert!(
        plan(&f.original, &legacy, 1, &mut vfs, &index, SOURCE)
            .unwrap_err()
            .contains("existing v43")
    );

    let op = plan(&f.original, &f.edited, 1, &mut vfs, &index, SOURCE).unwrap();
    let target = Target::mounted(
        &vfs,
        vfs.find(PROJECTS, SOURCE).unwrap(),
        &f.original.write(),
    )
    .unwrap();
    let mut changed_creator = f.creator.clone();
    changed_creator.entities[1].data_changed += 1;
    let mut changed_zone = f.zone_layer.clone();
    changed_zone.context_mut().unwrap().entities[3].world_matrix[12] += 1.;
    let stage = f.staged(SOURCE);
    for staged in [false, true] {
        let save = || {
            op.save_plan(&target, staged.then_some(stage.as_path()))
                .unwrap()
        };
        for (source, bytes, expected) in [
            (LOW, changed_creator.write(), "resolved creator chain"),
            (ENDPOINT, changed_zone.write(), "endpoint zone binding"),
            (
                SECTOR,
                fixture::sector(&["SysDyn_Test"]),
                "absent from the selected worlds",
            ),
        ] {
            for reverse in [false, true] {
                let [mut first, second] = if reverse {
                    [f.side(source, bytes.clone(), staged), save()]
                } else {
                    [save(), f.side(source, bytes.clone(), staged)]
                };
                first.merge(second).unwrap();
                let before = fixture::state(&f.game.0);
                let error = first.apply().unwrap_err().to_string();
                assert!(error.contains(expected), "{error}");
                assert_eq!(fixture::state(&f.game.0), before);
            }
        }
    }
    let late = op.save_plan(&target, Some(&stage)).unwrap();
    fixture::write(&f.game, CACHE, b"superseding XNAV bytes");
    let before = fixture::state(&f.game.0);
    assert!(
        late.apply()
            .unwrap_err()
            .to_string()
            .contains("navigation cache changed")
    );
    assert_eq!(fixture::state(&f.game.0), before);
}

#[test]
#[ignore = "uses the locally mounted Risen archives"]
fn nav_target_stock_attack_paths_stage_and_restore() {
    let game = std::env::var_os("RISEN_NAV_TARGET_GAME").expect("set RISEN_NAV_TARGET_GAME");
    let mut vfs = GameVfs::open(game).unwrap();
    let index = Index::from_vfs(&vfs, PROJECTS).unwrap();
    let temp = fixture::ReferenceGame::new();
    let cache_before = vfs
        .read(vfs.find("data/compiled/navigation", CACHE).unwrap())
        .unwrap();
    for (source, name, count) in [
        (
            "data/common/projects/World/Outdoor/Game_Start/Game_Start_Nav.lrent",
            "Nav_Path_Attack_Low",
            4,
        ),
        (
            "data/common/projects/World/Outdoor/Wild_Outdoor/Wild_Outdoor_Nav.lrent",
            "Nav_Path_Attack_High",
            12,
        ),
    ] {
        let entry = vfs.find(PROJECTS, source).unwrap();
        let before = vfs.read(entry).unwrap();
        let original = Lrent::read(&before).unwrap();
        assert_eq!(original.write(), before);
        let target = Target::mounted(&vfs, entry, &before).unwrap();
        let mut verified = 0;
        for (at, owner) in original.entities().iter().enumerate() {
            if original.strings()[owner.name.0 as usize] != name {
                continue;
            }
            let mut changed = original.clone();
            path_flag(&mut changed, at, false);
            let op = plan(&original, &changed, at, &mut vfs, &index, source)
                .unwrap_or_else(|err| panic!("{source}#{at}: {err}"));
            assert_eq!(op.after_bytes(), changed.write());
            assert_eq!(
                before
                    .iter()
                    .zip(op.after_bytes())
                    .filter(|(a, b)| a != b)
                    .count(),
                1
            );
            if verified == 0 {
                let output = temp.0.join(format!("{name}.lrent"));
                let saved = op
                    .save_plan(&target, Some(Path::new(&output)))
                    .unwrap()
                    .apply()
                    .unwrap();
                assert_eq!(fs::read(&output).unwrap(), op.after_bytes());
                restore_documents(&saved.backup.unwrap(), false).unwrap();
                assert!(!output.exists());
            }
            verified += 1;
        }
        assert_eq!(verified, count);
        let fresh = GameVfs::open(&vfs.root).unwrap();
        assert_eq!(
            fresh.read(fresh.find(PROJECTS, source).unwrap()).unwrap(),
            before
        );
        assert_eq!(
            fresh
                .read(fresh.find("data/compiled/navigation", CACHE).unwrap())
                .unwrap(),
            cache_before
        );
        eprintln!("{name}: {verified} exact one-byte edits and one staged restore");
    }
}
