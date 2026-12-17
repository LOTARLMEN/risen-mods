//! Complete planner/save paths in isolated game trees; no installed-game access.
use super::*;
use crate::{
    archive::StrRef,
    document::{Plan as SavePlan, Target},
    lrent::{EntityPropertySet, Lrent},
    property_sets::{self as ps, Donor, Edit, collider::fixtures},
    props::{ClassData, ObjectBody, Property},
    references,
    tple::Tple,
    vfs::GameVfs,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
const SOURCE: &str = "data/common/projects/World/Collider.lrent";
const CREATOR: &str = "data/common/templates/Creator.tple";
const RESOURCE: &str = "data/common/physics/fixture._xcom";
fn intern(s: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = s.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    s.push(text.into());
    StrRef((s.len() - 1) as u16)
}
fn write(root: &Path, path: &str, bytes: &[u8]) {
    let p = root.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}
fn add_set(l: &mut Lrent, class: &str, version: u16, raw: Vec<u8>, props: Vec<Property>) {
    let object = fixtures::object(
        &mut l.archive.strings,
        class,
        version,
        ClassData::Raw(raw),
        props,
    );
    l.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: version,
            object,
            magic: 0xDEADC0DE,
        });
}
fn item_owner(mesh: bool) -> Lrent {
    let mut l = if mesh {
        fixtures::mesh_owner(0)
    } else {
        fixtures::owner(8)
    };
    for class in [
        "eCMesh_PS",
        "eCIlluminated_PS",
        "gCItem_PS",
        "gCInteraction_PS",
    ] {
        add_set(&mut l, class, 1, vec![1, 0], vec![]);
    }
    let list = FIELDS
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "bool" => vec![1],
                "bCVector" => vec![0; 12],
                "float" => (if name == "TotalMass" { 10f32 } else { 0.1 })
                    .to_le_bytes()
                    .to_vec(),
                _ => [vec![1, 0], 126u32.to_le_bytes().to_vec()].concat(),
            };
            Property {
                name: intern(&mut l.archive.strings, name),
                ty: intern(&mut l.archive.strings, ty),
                version: 30,
                value,
            }
        })
        .collect();
    let mut raw = vec![0; 86];
    raw[..2].copy_from_slice(&65u16.to_le_bytes());
    raw[29..57].copy_from_slice(&[0xa5; 28]);
    add_set(&mut l, CLASS, 65, raw, list);
    l
}
fn body(l: &mut Lrent) -> &mut ObjectBody {
    let strings = l.strings().to_vec();
    l.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
}
fn template_body(t: &mut Tple) -> &mut ObjectBody {
    let strings = t.strings().to_vec();
    t.entities[1]
        .sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
}
fn mass(l: &Lrent, value: f32) -> Lrent {
    let mut l = l.clone();
    body(&mut l).props.list[0].value = value.to_le_bytes().to_vec();
    l
}
fn template_mass(t: &Tple, value: f32) -> Tple {
    let mut t = t.clone();
    template_body(&mut t).props.list[0].value = value.to_le_bytes().to_vec();
    t
}
fn state(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(root, &p, out)
            } else {
                out.insert(
                    p.strip_prefix(root).unwrap().into(),
                    std::fs::read(p).unwrap(),
                );
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
struct Fixture {
    game: fixtures::ReferenceGame,
    layer: Lrent,
    creator: Tple,
    index: references::Index,
}
impl Fixture {
    fn new(mesh: bool) -> Self {
        let (game, layer, creator) = fixtures::setup(item_owner(mesh));
        if mesh {
            fixtures::with_resource(&game);
        }
        let index =
            references::Index::from_vfs(&GameVfs::open(&game.0).unwrap(), "data/common/projects")
                .unwrap();
        Self {
            game,
            layer,
            creator,
            index,
        }
    }
    fn operation(&self, template: bool) -> ps::Plan {
        if template {
            ps::plan_template_with_name_dependencies(
                &self.creator,
                &[Edit::Replace(
                    Donor::from_template(&template_mass(&self.creator, 150.), 1, CLASS).unwrap(),
                )],
                &mut GameVfs::open(&self.game.0).unwrap(),
                &self.index,
                CREATOR,
            )
            .unwrap()
        } else {
            ps::plan_layer_in_project(
                &self.layer,
                1,
                &[Edit::Replace(
                    Donor::from_layer(&mass(&self.layer, 150.), 1, CLASS).unwrap(),
                )],
                &mut GameVfs::open(&self.game.0).unwrap(),
                &self.index,
                SOURCE,
            )
            .unwrap()
        }
    }
    fn save_late(
        &self,
        operation: &ps::Plan,
        template: bool,
        staged: bool,
        bytes: Vec<u8>,
    ) -> SavePlan {
        let source = if template { CREATOR } else { SOURCE };
        let dest = self.game.0.join(if staged {
            if template {
                "risen-mods/build/stage/body.tple"
            } else {
                "risen-mods/build/stage/body.lrent"
            }
        } else {
            source
        });
        let mut p = SavePlan::write(
            &self.game.0,
            &dest,
            if staged {
                None
            } else {
                Some(if template {
                    self.creator.write()
                } else {
                    self.layer.write()
                })
            },
            bytes,
            false,
        )
        .unwrap();
        if staged {
            p.stage_reference_document(source).unwrap();
        }
        p.guard_references(operation.reference_guard.clone().unwrap())
            .unwrap();
        p
    }
    fn compose_creator(&self, operation: &ps::Plan, staged: bool, t: &Tple) -> SavePlan {
        let mut p = self.save_late(operation, false, staged, operation.after_bytes().to_vec());
        let dest = self.game.0.join(if staged {
            "risen-mods/build/stage/creator.tple"
        } else {
            CREATOR
        });
        let mut side = SavePlan::write(
            &self.game.0,
            &dest,
            if staged {
                None
            } else {
                Some(self.creator.write())
            },
            t.write(),
            false,
        )
        .unwrap();
        if staged {
            side.stage_reference_document(CREATOR).unwrap();
        }
        p.merge(side).unwrap();
        p
    }
    fn refuse(&self, p: SavePlan, label: &str) -> String {
        let before = state(&self.game.0);
        let error = p.apply().unwrap_err().to_string();
        assert!(!error.is_empty(), "{label}");
        assert_eq!(
            state(&self.game.0),
            before,
            "{label}: write/backup before refusal: {error}"
        );
        error
    }
}

#[test]
fn rigid_body_late_layer_frames_values_and_envelopes_refuse_atomically() {
    let f = Fixture::new(true);
    let op = f.operation(false);
    for case in 0..24 {
        let mut l = mass(&f.layer, 150.);
        match case {
            0 => body(&mut l).props.list[0].value = 170f32.to_le_bytes().to_vec(),
            1 => {
                let ClassData::Raw(raw) = &mut body(&mut l).data else {
                    unreachable!()
                };
                raw[29] ^= 1;
            }
            2 => body(&mut l).props.list[7].value = 0.3f32.to_le_bytes().to_vec(),
            3 => {
                let ClassData::Raw(raw) = &mut body(&mut l).data else {
                    unreachable!()
                };
                raw[2] = 1;
            }
            4 => body(&mut l).unknown3 = 2,
            5 => l.context_mut().unwrap().entities[1].property_sets[5].magic ^= 1,
            6 => l.context_mut().unwrap().entities[1].property_sets[5].unknown = 64,
            7 => l.archive.strings[0].push_str("_changed"),
            8 => {
                let at = l.archive.strings.len();
                l.archive.strings.push("TotalMass".into());
                body(&mut l).props.list[0].name = StrRef(at as u16);
            }
            9 => l.context_mut().unwrap().entities[1]
                .property_sets
                .swap(0, 1),
            10 => {
                l.context_mut().unwrap().entities[1].property_sets.remove(3);
            }
            11 => add_set(&mut l, "gCNPC_PS", 1, vec![1, 0], vec![]),
            12 => l.context_mut().unwrap().entities[1].enabled = 0,
            13 => l.context_mut().unwrap().entities[1].world_matrix[12] += 1.,
            14 => l.context_mut().unwrap().entities[1].local_matrix[12] += 1.,
            15 => l.context_mut().unwrap().entities[1].save_game_relevant = Some(0),
            16 => {
                let name = intern(&mut l.archive.strings, "LateName");
                l.context_mut().unwrap().entities[1].name = name;
            }
            17 => {
                l.context_mut().unwrap().entities[1].creator =
                    crate::lrent::Creator::Proxy(crate::lrent::EntityProxy {
                        version: 1,
                        id: None,
                    })
            }
            18 => l.context_mut().unwrap().entities[1].id.extra += 1,
            19 => l.context_mut().unwrap().version += 1,
            20 => l.context_mut().unwrap().entities[0].enabled = 0,
            21 => body(&mut l).class_version = 64,
            22 => l.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1,
            23 => {
                l.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[2]
                    .value[0] ^= 1
            }
            _ => unreachable!(),
        }
        for staged in [false, true] {
            f.refuse(
                f.save_late(&op, false, staged, l.write()),
                &format!("late layer {case}/{staged}"),
            );
        }
    }
    eprintln!("RigidBody atomic layer refusals: 48");
}
#[test]
fn rigid_body_late_template_frames_values_and_envelopes_refuse_atomically() {
    let f = Fixture::new(false);
    let op = f.operation(true);
    for case in 0..20 {
        let mut t = template_mass(&f.creator, 150.);
        match case {
            0 => template_body(&mut t).props.list[0].value = 170f32.to_le_bytes().to_vec(),
            1 => {
                let ClassData::Raw(raw) = &mut template_body(&mut t).data else {
                    unreachable!()
                };
                raw[29] ^= 1;
            }
            2 => template_body(&mut t).props.list[7].value = 0.3f32.to_le_bytes().to_vec(),
            3 => {
                let ClassData::Raw(raw) = &mut template_body(&mut t).data else {
                    unreachable!()
                };
                raw[2] = 1;
            }
            4 => template_body(&mut t).unknown3 = 2,
            5 => t.entities[1].sets[5].magic ^= 1,
            6 => t.entities[1].sets[5].id = 64,
            7 => t.archive.strings[0].push_str("_changed"),
            8 => {
                let at = t.archive.strings.len();
                t.archive.strings.push("TotalMass".into());
                template_body(&mut t).props.list[0].name = StrRef(at as u16);
            }
            9 => t.entities[1].sets.swap(0, 1),
            10 => {
                t.entities[1].sets.remove(3);
            }
            11 => {
                let object = fixtures::object(
                    &mut t.archive.strings,
                    "gCNPC_PS",
                    1,
                    ClassData::Raw(vec![1, 0]),
                    vec![],
                );
                let class = object.body.as_ref().unwrap().class;
                t.entities[1].sets.push(crate::tple::TemplateSet {
                    id: 1,
                    class,
                    object,
                    magic: 0xDEADC0DE,
                });
            }
            12 => t.entities[1].flags[0] ^= 1,
            13 => t.entities[1].position[0] += 1.,
            14 => t.entities[1].rotation = [0., 1., 0., 0.],
            15 => t.entities[1].data_changed += 1,
            16 => t.entities[1].tail[0] ^= 1,
            17 => t.entities[0].flags[0] ^= 1,
            18 => t.entities[0].id.extra += 1,
            19 => t.entities[1].id.extra += 1,
            _ => unreachable!(),
        }
        for staged in [false, true] {
            f.refuse(
                f.save_late(&op, true, staged, t.write()),
                &format!("late template {case}/{staged}"),
            );
        }
    }
    eprintln!("RigidBody atomic template refusals: 40");
}
#[test]
fn rigid_body_composed_creator_changes_refuse_atomically() {
    let f = Fixture::new(false);
    let op = f.operation(false);
    for case in 0..14 {
        let mut t = f.creator.clone();
        match case {
            0 => template_body(&mut t).props.list[0].value = 70f32.to_le_bytes().to_vec(),
            1 => {
                let ClassData::Raw(raw) = &mut template_body(&mut t).data else {
                    unreachable!()
                };
                raw[29] ^= 1;
            }
            2 => template_body(&mut t).props.list[7].value = 0.3f32.to_le_bytes().to_vec(),
            3 => t.entities[1].sets[5].magic ^= 1,
            4 => {
                let at = t.archive.strings.len();
                t.archive.strings.push(CLASS.into());
                t.entities[1].sets[5].class = StrRef(at as u16);
            }
            5 => t.entities[0].data_changed += 1,
            6 => t.entities[1].data_changed += 1,
            7 => {
                t.entities[1].sets.remove(3);
            }
            8 => {
                t.entities[1].sets.remove(0);
            }
            9 => {
                let object = fixtures::object(
                    &mut t.archive.strings,
                    "gCNPC_PS",
                    1,
                    ClassData::Raw(vec![1, 0]),
                    vec![],
                );
                let class = object.body.as_ref().unwrap().class;
                t.entities[1].sets.push(crate::tple::TemplateSet {
                    id: 1,
                    class,
                    object,
                    magic: 0xDEADC0DE,
                });
            }
            10 => t.entities[1].id.guid = crate::lrent::new_guid(),
            11 => t.entities[1].position[0] += 1.,
            12 => t.archive.strings[0].push_str("_changed"),
            13 => {
                t.entities[1].ref_template = Some(t.entities[0].id);
                t.entities[1].sets.clear();
            }
            _ => unreachable!(),
        }
        for staged in [false, true] {
            f.refuse(
                f.compose_creator(&op, staged, &t),
                &format!("creator {case}/{staged}"),
            );
        }
    }
    eprintln!("RigidBody atomic creator refusals: 28");
}
#[test]
fn rigid_body_mass_replacement_saves_reads_and_restores_layers_and_templates() {
    for mesh in [false, true] {
        let f = Fixture::new(mesh);
        for template in [false, true] {
            let p = f.operation(template);
            let before = if template {
                f.creator.write()
            } else {
                f.layer.write()
            };
            let expected = if template {
                template_mass(&f.creator, 150.).write()
            } else {
                mass(&f.layer, 150.).write()
            };
            assert_eq!(p.after_bytes(), expected);
            assert!(p.report().bounds.is_none());
            let source = f.game.0.join(if template { CREATOR } else { SOURCE });
            let vfs = GameVfs::open(&f.game.0).unwrap();
            for staged in [false, true] {
                let out = f.game.0.join(if template {
                    "risen-mods/build/stage/body.tple"
                } else {
                    "risen-mods/build/stage/body.lrent"
                });
                let target = Target::file(&vfs, &source, &before);
                let saved = p
                    .save_plan(&target, staged.then_some(out.as_path()))
                    .unwrap()
                    .apply()
                    .unwrap();
                assert_eq!(
                    std::fs::read(if staged { &out } else { &source }).unwrap(),
                    expected
                );
                crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
                assert_eq!(std::fs::read(&source).unwrap(), before);
                if staged {
                    assert!(!out.exists())
                }
            }
        }
    }
}
#[test]
fn rigid_body_requests_and_owner_states_refuse_without_mutating_inputs() {
    let f = Fixture::new(false);
    let original = f.layer.write();
    let donor = Donor::from_layer(&f.layer, 1, CLASS).unwrap();
    let try_plan = |edits: &[Edit]| {
        ps::plan_layer_in_project(
            &f.layer,
            1,
            edits,
            &mut GameVfs::open(&f.game.0).unwrap(),
            &f.index,
            SOURCE,
        )
    };
    for edits in [
        vec![Edit::Remove(CLASS.into())],
        vec![Edit::Add(donor.clone())],
        vec![
            Edit::Replace(donor.clone()),
            Edit::Remove("gCItem_PS".into()),
        ],
    ] {
        assert!(try_plan(&edits).is_err());
        assert_eq!(f.layer.write(), original);
    }
    assert!(
        ps::plan_layer(
            &f.layer,
            1,
            &[Edit::Replace(donor)],
            &mut GameVfs::open(&f.game.0).unwrap()
        )
        .is_err()
    );
    for case in 0..9 {
        let mut l = f.layer.clone();
        match case {
            0 => {
                l.context_mut().unwrap().entities[1].property_sets.remove(3);
            }
            1 => add_set(&mut l, "gCNPC_PS", 1, vec![1, 0], vec![]),
            2 => body(&mut l).props.list[12].value[2..6].copy_from_slice(&128u32.to_le_bytes()),
            3 => body(&mut l).props.list[13].value[0] = 0,
            4 => {
                let ClassData::Raw(raw) = &mut body(&mut l).data else {
                    unreachable!()
                };
                raw[2] = 1;
            }
            5 => {
                l.context_mut().unwrap().entities[1].creator =
                    crate::lrent::Creator::Proxy(crate::lrent::EntityProxy {
                        version: 1,
                        id: None,
                    })
            }
            6 => l.context_mut().unwrap().entities[1].world_matrix[0] = 2.,
            7 => add_set(&mut l, "gCProjectile2_PS", 1, vec![1, 0], vec![]),
            8 => add_set(&mut l, "eCAnimation_PS", 1, vec![1, 0], vec![]),
            _ => unreachable!(),
        }
        write(&f.game.0, SOURCE, &l.write());
        let refs =
            references::Index::from_vfs(&GameVfs::open(&f.game.0).unwrap(), "data/common/projects")
                .unwrap();
        let result = ps::plan_layer_in_project(
            &l,
            1,
            &[Edit::Replace(
                Donor::from_layer(&mass(&l, 150.), 1, CLASS).unwrap(),
            )],
            &mut GameVfs::open(&f.game.0).unwrap(),
            &refs,
            SOURCE,
        );
        assert!(result.is_err(), "case {case}");
        assert_eq!(std::fs::read(f.game.0.join(SOURCE)).unwrap(), l.write());
    }
}

#[test]
fn rigid_body_stale_disk_creator_resource_and_mount_refuse_before_backup() {
    for template in [false, true] {
        for staged in [false, true] {
            for case in 0..7 {
                let f = Fixture::new(true);
                let op = f.operation(template);
                let p = f.save_late(&op, template, staged, op.after_bytes().to_vec());
                match case {
                    0 => {
                        let mut b = std::fs::read(f.game.0.join(RESOURCE)).unwrap();
                        *b.last_mut().unwrap() ^= 1;
                        write(&f.game.0, RESOURCE, &b);
                    }
                    1 => std::fs::remove_file(f.game.0.join(RESOURCE)).unwrap(),
                    2 => write(
                        &f.game.0,
                        "data/common/physics/other/fixture._xcom",
                        &std::fs::read(f.game.0.join(RESOURCE)).unwrap(),
                    ),
                    3 => {
                        let p = f.game.0.join("bin/mountlist_packed.ini");
                        let mut b = std::fs::read(&p).unwrap();
                        b.extend(b"\n; changed mount bytes\n");
                        std::fs::write(p, b).unwrap();
                    }
                    4 => write(&f.game.0, CREATOR, &template_mass(&f.creator, 70.).write()),
                    5 => std::fs::remove_file(f.game.0.join(CREATOR)).unwrap(),
                    6 => write(
                        &f.game.0,
                        "data/common/templates/Duplicate.tple",
                        &f.creator.write(),
                    ),
                    _ => unreachable!(),
                }
                let error = f.refuse(p, &format!("disk {template}/{staged}/{case}"));
                if case == 0 {
                    assert!(error.contains("resource"), "{error}");
                }
            }
        }
    }
    eprintln!("RigidBody atomic disk refusals: 28");
}
fn successful_restore(f: &Fixture, p: SavePlan, template: bool, staged: bool, expected: &[u8]) {
    let source = f.game.0.join(if template { CREATOR } else { SOURCE });
    let output = f.game.0.join(if template {
        "risen-mods/build/stage/body.tple"
    } else {
        "risen-mods/build/stage/body.lrent"
    });
    let result = p.apply().unwrap();
    assert_eq!(
        std::fs::read(if staged { &output } else { &source }).unwrap(),
        expected
    );
    crate::project::restore_documents(&result.backup.unwrap(), false).unwrap();
    assert_eq!(
        std::fs::read(f.game.0.join(SOURCE)).unwrap(),
        f.layer.write()
    );
    assert_eq!(
        std::fs::read(f.game.0.join(CREATOR)).unwrap(),
        f.creator.write()
    );
    if staged {
        assert!(!output.exists())
    }
}
#[test]
fn rigid_body_positive_composed_and_appended_string_saves_restore_exactly() {
    for staged in [false, true] {
        {
            let f = Fixture::new(false);
            let op = f.operation(false);
            let mut t = f.creator.clone();
            t.archive.strings.push("unused append".into());
            successful_restore(
                &f,
                f.compose_creator(&op, staged, &t),
                false,
                staged,
                op.after_bytes(),
            );
        }
        {
            let f = Fixture::new(false);
            let op = f.operation(true);
            let mut t = template_mass(&f.creator, 150.);
            t.archive.strings.push("unused append".into());
            successful_restore(
                &f,
                f.save_late(&op, true, staged, t.write()),
                true,
                staged,
                &t.write(),
            );
        }
        for template in [false, true] {
            let f = Fixture::new(false);
            let op = f.operation(template);
            let mut p = f.save_late(&op, template, staged, op.after_bytes().to_vec());
            let mut other = f.creator.clone();
            for e in &mut other.entities {
                e.id.guid = crate::lrent::new_guid();
            }
            let source = "data/common/templates/Unrelated.tple";
            let dest = f.game.0.join(if staged {
                "risen-mods/build/stage/unrelated.tple"
            } else {
                source
            });
            let mut side = SavePlan::write(&f.game.0, &dest, None, other.write(), false).unwrap();
            if staged {
                side.stage_reference_document(source).unwrap();
            }
            p.merge(side).unwrap();
            successful_restore(&f, p, template, staged, op.after_bytes());
            assert!(!dest.exists());
        }
    }
    eprintln!("RigidBody positive composed save/restore cycles: 8");
}
#[test]
fn rigid_body_template_pose_and_unmounted_operations_refuse() {
    let f = Fixture::new(false);
    let donor = Donor::from_template(&f.creator, 1, CLASS).unwrap();
    assert!(
        ps::plan_template(
            &f.creator,
            &[Edit::Replace(donor)],
            &mut GameVfs::open(&f.game.0).unwrap()
        )
        .is_err()
    );
    for rotation in [[0f32; 4], [0., 0., 0., 0.5], [f32::NAN, 0., 0., 1.]] {
        let mut t = f.creator.clone();
        t.entities[1].rotation = rotation;
        write(&f.game.0, CREATOR, &t.write());
        let refs =
            references::Index::from_vfs(&GameVfs::open(&f.game.0).unwrap(), "data/common/projects")
                .unwrap();
        let result = ps::plan_template_with_name_dependencies(
            &t,
            &[Edit::Replace(
                Donor::from_template(&template_mass(&t, 150.), 1, CLASS).unwrap(),
            )],
            &mut GameVfs::open(&f.game.0).unwrap(),
            &refs,
            CREATOR,
        );
        assert!(result.is_err());
    }
}
