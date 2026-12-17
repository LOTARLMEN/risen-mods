//! End-to-end gravity authoring and atomic final-save refusals in isolated game trees.
use super::*;
use crate::{
    archive::StrRef,
    document::{Plan as SavePlan, Target},
    lrent::{self, Creator, EntityProxy, Lrent, PropertyId, IDENTITY},
    property_sets::{self as ps, clock, clock::save_tests as support, Donor, Edit},
    vfs::GameVfs,
};
const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";
const LIST: &str = "data/common/projects/World/World.wrldatasc";
const SECTOR: &str = "data/common/projects/World/SysDyn_Test.sec";

fn owner(signature: usize) -> Lrent {
    let mut l = support::owner(clock::PEER_SIGNATURES[signature]);
    let at = l.entities()[1]
        .property_sets
        .iter()
        .position(|s| s.object.class(l.strings()) == CLASS)
        .unwrap();
    let strings = &mut l.archive.strings;
    let props = FIELDS
        .iter()
        .enumerate()
        .map(|(i, &(name, ty))| {
            let bytes = match i {
                0 => vec![1],
                1 => [0f32, -981., 0.]
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
                    .collect(),
                _ => DEFAULT_FLOAT_BITS[i - 2].to_le_bytes().to_vec(),
            };
            support::prop(strings, name, ty, bytes)
        })
        .collect();
    let scene = support::object(strings, CLASS, 211, ClassData::Raw(vec![211, 0]), props);
    let context = l.context_mut().unwrap();
    context.entities.truncate(2);
    context.hierarchy = vec![(0, 1), (-1, -1)];
    let e = &mut context.entities[1];
    e.id.extra = 0;
    e.local_matrix = IDENTITY;
    e.world_matrix = IDENTITY;
    e.world_box = e.local_box;
    e.geo_box = e.local_box;
    e.world_sphere = lrent::box_sphere(e.local_box);
    e.geo_sphere = e.world_sphere;
    e.property_sets[at].unknown = 211;
    e.property_sets[at].object = scene;
    e.property_sets.swap(0, at);
    context.update_root_bounds();
    l
}
fn gravity(l: &Lrent, y: f32) -> Lrent {
    let mut l = l.clone();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[1]
        .value[4..8]
        .copy_from_slice(&y.to_le_bytes());
    l
}
fn replace(l: &Lrent, d: &Lrent, game: &support::ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        l,
        1,
        &[Edit::Replace(Donor::from_layer(d, 1, CLASS)?)],
        &mut GameVfs::open(&game.0).unwrap(),
        &support::refs(game),
        SOURCE,
    )
}
struct Fixture {
    game: support::ReferenceGame,
    original: Lrent,
    changed: Lrent,
    operation: ps::Plan,
}
impl Fixture {
    fn new(signature: usize) -> Self {
        let original = owner(signature);
        let game = support::setup(&original);
        let changed = gravity(&original, -490.5);
        let operation = replace(&original, &changed, &game).unwrap();
        assert_eq!(operation.after_bytes(), changed.write());
        Self {
            game,
            original,
            changed,
            operation,
        }
    }
    fn save(&self, late: &Lrent, staged: bool) -> SavePlan {
        let dest = self.game.0.join(if staged {
            "risen-mods/build/staged/scene.lrent"
        } else {
            SOURCE
        });
        let mut p = SavePlan::write(
            &self.game.0,
            &dest,
            if staged {
                None
            } else {
                Some(self.original.write())
            },
            late.write(),
            false,
        )
        .unwrap();
        if staged {
            p.stage_reference_document(SOURCE).unwrap();
        }
        p.guard_references(self.operation.reference_guard.clone().unwrap())
            .unwrap();
        p
    }
    fn compose(&self, staged: bool, changes: &[(String, Vec<u8>)]) -> SavePlan {
        let mut p = self.save(&self.changed, staged);
        for (i, (source, bytes)) in changes.iter().enumerate() {
            let dest = self.game.0.join(if staged {
                format!(
                    "risen-mods/build/staged/dep-{i}.{}",
                    source.rsplit('.').next().unwrap()
                )
            } else {
                source.clone()
            });
            let mut side = SavePlan::write(
                &self.game.0,
                &dest,
                std::fs::read(&dest).ok(),
                bytes.clone(),
                false,
            )
            .unwrap();
            if staged {
                side.stage_reference_document(source).unwrap();
            }
            p.merge(side).unwrap();
        }
        p
    }
    fn refuse(&self, plan: SavePlan, label: &str) {
        let before = support::state(&self.game.0);
        let error = plan.apply().expect_err(label).to_string();
        assert!(!error.is_empty());
        assert_eq!(
            support::state(&self.game.0),
            before,
            "{label}: backup or output before refusal: {error}"
        );
        assert!(
            !self.game.0.join("risen-mods/backup").exists(),
            "{label}: backup directory before refusal"
        );
    }
    fn cycle(&self, p: SavePlan, staged: bool) {
        let output = self.game.0.join(if staged {
            "risen-mods/build/staged/scene.lrent"
        } else {
            SOURCE
        });
        let saved = p.apply().unwrap();
        let bytes = std::fs::read(&output).unwrap();
        let mut parsed = Lrent::read(&bytes).unwrap();
        assert_eq!(parsed.write(), bytes);
        assert!(matches!(
            check_physics_scene_schema(
                &parsed.entities()[1].property_sets[0].object,
                parsed.strings()
            )
            .unwrap()
            .values[1],
            crate::value::Value::Vector3([0., -490.5, 0.])
        ));
        parsed
            .archive
            .strings
            .truncate(self.changed.strings().len());
        assert_eq!(parsed.write(), self.changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(
            std::fs::read(self.game.0.join(SOURCE)).unwrap(),
            self.original.write()
        );
        if staged {
            assert!(!output.exists());
        }
    }
}

#[test]
fn physics_scene_replacements_save_and_restore_each_reviewed_signature() {
    for signature in 0..2 {
        let f = Fixture::new(signature);
        assert_eq!(
            replace(&f.original, &f.original, &f.game)
                .unwrap()
                .after_bytes(),
            f.original.write()
        );
        for y in [-981., -490.5, 0.] {
            let d = gravity(&f.original, y);
            let p = replace(&f.original, &d, &f.game).unwrap();
            assert_eq!(p.after_bytes(), d.write());
            assert!(p.report().bounds.is_none());
        }
        for staged in [false, true] {
            let vfs = GameVfs::open(&f.game.0).unwrap();
            let opened = Target::file(&vfs, &f.game.0.join(SOURCE), &f.original.write());
            let output = staged.then(|| f.game.0.join("risen-mods/build/staged/scene.lrent"));
            let p = f.operation.save_plan(&opened, output.as_deref()).unwrap();
            f.cycle(p, staged);
        }
    }
    println!("PhysicsScene initial save/restore cycles: 4");
}

#[test]
fn physics_scene_refuses_presence_mixed_unbound_owner_and_wrapper_edits() {
    let f = Fixture::new(1);
    let donor = Donor::from_layer(&f.changed, 1, CLASS).unwrap();
    for edits in [
        vec![Edit::Add(donor.clone())],
        vec![Edit::Remove(CLASS.into())],
        vec![
            Edit::Replace(donor.clone()),
            Edit::Remove("gCClock_PS".into()),
        ],
    ] {
        let before = f.original.write();
        assert!(ps::plan_layer_in_project(
            &f.original,
            1,
            &edits,
            &mut GameVfs::open(&f.game.0).unwrap(),
            &support::refs(&f.game),
            SOURCE
        )
        .is_err());
        assert_eq!(f.original.write(), before);
    }
    assert!(ps::plan_layer(
        &f.original,
        1,
        &[Edit::Replace(donor)],
        &mut GameVfs::open(&f.game.0).unwrap()
    )
    .is_err());
    let mut d = f.changed.clone();
    d.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(replace(&f.original, &d, &f.game)
        .unwrap_err()
        .contains("wrapper"));
    for mode in 0..5 {
        let mut bad = f.original.clone();
        let e = &mut bad.context_mut().unwrap().entities[1];
        match mode {
            0 => e.enabled = 0,
            1 => e.id.extra = 1,
            2 => e.local_matrix[13] = 1.,
            3 => e.save_game_relevant = Some(0),
            _ => e.property_sets.pop().map(|_| ()).unwrap(),
        }
        let game = support::setup(&bad);
        assert!(
            replace(&bad, &gravity(&bad, -490.5), &game).is_err(),
            "owner {mode}"
        );
    }
}

#[test]
fn physics_scene_late_values_frames_strings_owner_and_ancestor_refuse_atomically() {
    let f = Fixture::new(1);
    for mode in 0..34 {
        let mut l = f.changed.clone();
        match mode {
            0 => l = f.original.clone(),
            1 => l = gravity(&l, -300.),
            2 => l = gravity(&l, 1.),
            3..=11 => {
                let i = if mode == 3 { 0 } else { mode - 2 };
                l.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[i]
                    .value[0] ^= 1;
            }
            12 => l.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1,
            13 => l.context_mut().unwrap().entities[1].property_sets[1].magic ^= 1,
            14 => l.context_mut().unwrap().entities[1].property_sets[0].unknown = 210,
            15 => {
                l.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .data = ClassData::Raw(vec![210, 0])
            }
            16 => {
                l.context_mut().unwrap().entities[1].property_sets.remove(0);
            }
            17 => {
                l.context_mut().unwrap().entities[1].property_sets.remove(1);
            }
            18 => {
                let p = l.context_mut().unwrap().entities[1].property_sets[0].clone();
                l.context_mut().unwrap().entities[1].property_sets.push(p);
            }
            19 => l.context_mut().unwrap().entities[1].enabled = 0,
            20 => l.context_mut().unwrap().entities[1].save_game_relevant = Some(0),
            21 => l.context_mut().unwrap().entities[1].data_changed += 1,
            22 => l.context_mut().unwrap().entities[1].local_matrix[13] += 1.,
            23 => l.context_mut().unwrap().entities[1].world_box[0] -= 1.,
            24 => l.context_mut().unwrap().entities[0].data_changed += 1,
            25 => l.context_mut().unwrap().entities[0].local_matrix[13] += 1.,
            26 => l.context_mut().unwrap().hierarchy = vec![(-1, -1)],
            27 => {
                l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(PropertyId {
                        guid: [42; 16],
                        extra: 0,
                    }),
                })
            }
            28 => {
                let at = l.entities()[1].name.0 as usize;
                l.archive.strings[at] = "LateOwner".into();
            }
            29 => {
                let p = l.entities()[1].property_sets[0]
                    .object
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list[1]
                    .name
                    .0 as usize;
                l.archive.strings[p] = "OtherGravity".into();
            }
            30 => {
                let at = StrRef(l.strings().len() as u16);
                l.archive.strings.push("GravityVector".into());
                l.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[1]
                    .name = at;
            }
            31 => l.context_mut().unwrap().entities[1].id.extra = 1,
            32 => l.context_mut().unwrap().entities[1].property_sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .swap(1, 2),
            _ => l.context_mut().unwrap().context_box = Some([-100.; 6]),
        }
        for staged in [false, true] {
            f.refuse(
                f.save(&l, staged),
                &format!("late owner {mode}, staged={staged}"),
            );
        }
    }
    println!("PhysicsScene atomic late owner refusals: 68");
}

#[test]
fn physics_scene_composed_registry_rebindings_and_fresh_vfs_changes_refuse() {
    let f = Fixture::new(1);
    for mode in 0..7 {
        let changes = match mode {
            0 => vec![(LIST.into(), b"[Sector.List]\n".to_vec())],
            1 => vec![(LIST.into(), b"[Sector.List]\nSysDyn_Test=false\n".to_vec())],
            2 => vec![(SECTOR.into(), support::sector(&[]))],
            3 => vec![(
                SECTOR.into(),
                support::sector(&["SysDyn_Test", "SysDyn_Test"]),
            )],
            4 => vec![(
                "data/common/projects/World/World_local.wrldatasc".into(),
                b"[Sector.List]\nSysDyn_Test=false\n".to_vec(),
            )],
            5 => vec![
                (
                    SECTOR.into(),
                    support::sector(&["SysDyn_Test", "OtherOwner"]),
                ),
                (
                    "data/common/projects/World/OtherOwner.lrent".into(),
                    owner(1).write(),
                ),
            ],
            _ => vec![
                (
                    LIST.into(),
                    b"[Sector.List]\nSysDyn_Test=true\nExtra=true\n".to_vec(),
                ),
                (
                    "data/common/projects/World/Extra.sec".into(),
                    support::sector(&["SysDyn_Test"]),
                ),
            ],
        };
        for staged in [false, true] {
            f.refuse(
                f.compose(staged, &changes),
                &format!("registry {mode}, staged={staged}"),
            );
        }
    }
    let duplicates = vec![
        (
            LIST.into(),
            b";a\n[Sector.List]\nSysDyn_Test=true\n".to_vec(),
        ),
        (
            LIST.into(),
            b";b\n[Sector.List]\nSysDyn_Test=true\n".to_vec(),
        ),
    ];
    f.refuse(f.compose(true, &duplicates), "duplicate registry outputs");
    for mode in 0..6 {
        let path = match mode {
            0 | 1 => LIST,
            2 | 3 => SECTOR,
            4 => "data/common/projects/World/New.sec",
            _ => "bin/mountlist_packed.ini",
        };
        let full = f.game.0.join(path);
        let old = std::fs::read(&full).ok();
        match mode {
            1 | 3 => std::fs::remove_file(&full).unwrap(),
            0 => {
                support::write(&f.game, path, b";late\n[Sector.List]\nSysDyn_Test=true\n");
            }
            2 | 4 => {
                support::write(&f.game, path, &support::sector(&[]));
            }
            _ => {
                let mut bytes = old.clone().unwrap();
                bytes.extend(b";late mount\n");
                support::write(&f.game, path, &bytes);
            }
        }
        for staged in [false, true] {
            f.refuse(
                f.save(&f.changed, staged),
                &format!("disk {mode}, staged={staged}"),
            );
        }
        if let Some(bytes) = old {
            support::write(&f.game, path, &bytes);
        } else {
            std::fs::remove_file(&full).unwrap();
        }
    }
    println!("PhysicsScene atomic registry/VFS refusals: 27");
}

#[test]
fn physics_scene_unchanged_registry_unused_strings_and_unrelated_docs_compose() {
    let f = Fixture::new(0);
    for staged in [false, true] {
        let mut late = f.changed.clone();
        late.archive.strings.push("Unused appended string".into());
        f.cycle(f.save(&late, staged), staged);
        f.cycle(
            f.compose(
                staged,
                &[(SECTOR.into(), std::fs::read(f.game.0.join(SECTOR)).unwrap())],
            ),
            staged,
        );
        let mut other = owner(1);
        let n = support::intern(&mut other.archive.strings, "UnrelatedOwner");
        other.context_mut().unwrap().entities[1].name = n;
        f.cycle(
            f.compose(
                staged,
                &[(
                    "data/common/projects/World/Unrelated.lrent".into(),
                    other.write(),
                )],
            ),
            staged,
        );
    }
    println!("PhysicsScene positive composed save/restore cycles: 6");
}
