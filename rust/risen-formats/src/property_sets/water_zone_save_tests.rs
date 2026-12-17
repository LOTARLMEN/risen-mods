//! Composed final-save refusals use a temporary game tree, never the installed game.
use super::*;
use crate::{
    archive::Archive,
    lrent::*,
    references::{Builder, Key, Namespace},
    tple::{TemplateEntity, TemplateSet, Tple},
};
fn entity(at: f32) -> DynamicEntity {
    let matrix = quat_matrix([0., 0., 0., 1.], [at, 0., 0.]);
    let local_box = [-1.; 3]
        .into_iter()
        .chain([1.; 3])
        .collect::<Vec<_>>()
        .try_into()
        .unwrap();
    let b = transform_box(local_box, &matrix);
    DynamicEntity {
        version: 214,
        version2: None,
        id: PropertyId {
            guid: new_guid(),
            extra: 23,
        },
        name: StrRef(0),
        local_matrix: matrix,
        world_box: b,
        world_sphere: box_sphere(b),
        local_box,
        creator: Creator::Proxy(EntityProxy {
            version: 1,
            id: None,
        }),
        geo_version: 214,
        geo_unknown: None,
        world_matrix: matrix,
        geo_box: b,
        geo_sphere: box_sphere(b),
        render_alpha_view_range: Some([1., 1.]),
        geo_unknown16: None,
        cache_in_range: Some(0.),
        entity_version: 217,
        node_version: 210,
        enabled: 1,
        rendering_enabled: 1,
        unknown_b1: 0,
        flags_4000_8000_10000: Some([1; 3]),
        unknown_b2: None,
        unknown_b3: 1,
        picking_enabled: 1,
        collision_enabled: 1,
        insert_type: 0,
        locked: 0,
        unknown_b4: None,
        flag_200: 0,
        unknown_b5: None,
        data_changed: 12345,
        unknown_b67: None,
        flag_40000: Some(0),
        save_game_relevant: Some(1),
        property_sets: Vec::new(),
    }
}
fn template(l: &Lrent) -> Tple {
    let make = |e: &DynamicEntity| TemplateEntity {
        version: 217,
        id: e.id,
        flags: vec![1; 8],
        ref_template: None,
        render_alpha: 1.,
        view_range: 1.,
        insert_type: 0,
        name: e.name,
        position: [1., 2., 3.],
        rotation: [0., 0., 0., 1.],
        old_a: Vec::new(),
        data_changed: 999,
        old_b: Vec::new(),
        tail: vec![0, 0, 0, 100],
        sets: e
            .property_sets
            .iter()
            .map(|s| TemplateSet {
                id: s.unknown,
                class: s.object.body.as_ref().unwrap().class,
                object: s.object.clone(),
                magic: s.magic,
            })
            .collect(),
    };
    Tple {
        archive: l.archive.clone(),
        version: 1,
        entities: vec![make(&l.entities()[0]), make(&l.entities()[1])],
        hierarchy: vec![(0, 1), (-1, -1)],
    }
}

fn object(strings: &mut Vec<String>, class: &str, data: ClassData) -> PropertyObject {
    let (mut o, _) = fixture();
    let b = body(&mut o);
    b.class = intern(strings, class);
    b.class_version = 1;
    b.props.list.clear();
    b.data = data;
    o
}
fn layer() -> Lrent {
    let (stock, mut strings) = fixture();
    let mut entities: Vec<_> = [0., 10., 30.].map(entity).into();
    let mut sets = vec![stock];
    for c in ["eCMesh_PS", "eCIlluminated_PS"] {
        sets.push(object(&mut strings, c, ClassData::Raw(vec![])));
    }
    entities[1].property_sets = sets
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    let mut context = DynamicContext {
        version: 212,
        enabled: Some(1),
        unknown: None,
        context_box: Some(EMPTY_BOX),
        entities,
        hierarchy: vec![(0, 1), (1, 2), (-1, -1)],
    };
    context.update_root_bounds();
    let context = object(
        &mut strings,
        "eCEntityDynamicContext",
        ClassData::DynamicContext(Box::new(context)),
    );
    let root = object(
        &mut strings,
        "gCDynamicLayer",
        ClassData::DynamicLayer(Box::new(DynamicLayer {
            magic: u64::from_le_bytes(*b"GENOMEDL"),
            version: 1,
            context,
        })),
    );
    Lrent {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        body_magic: 0xD0DEFADE,
        root,
    }
}
fn water(l: &mut Lrent) -> &mut PropertyObject {
    &mut l.context_mut().unwrap().entities[1].property_sets[0].object
}
fn raw(l: &mut Lrent, field: &str, value: Vec<u8>) {
    let strings = l.strings().to_vec();
    set_raw(water(l), &strings, field, value);
}
fn text(l: &mut Lrent, value: &str) {
    let mut strings = l.strings().to_vec();
    set_string(water(l), &mut strings, "EffectMaterial", value);
    l.archive.strings = strings;
}
const SOURCE: &str = "data/common/projects/World/water.lrent";
const EMITTER: &str = "data/common/templates/emitter.tple";
fn graph(l: &Lrent, t: &Tple) -> crate::references::Index {
    let mut b = Builder::new();
    b.add_layer(SOURCE, l).unwrap();
    b.add_template(EMITTER, t).unwrap();
    b.finish()
}

#[test]
fn water_zone_final_save_refuses_late_state_and_template_changes_atomically() {
    use crate::{
        document::{Plan, Target},
        property_sets::{self as ps, Donor, Edit},
        vfs::GameVfs,
    };
    let original = layer();
    let mut emitter = template(&original);
    emitter.entities[0].id.guid = [81; 16];
    emitter.entities[1].id.guid = FOG;
    emitter.entities[1].sets.clear();
    let mut changed = original.clone();
    raw(&mut changed, "DepthRange", floats(&[150.0]));
    text(&mut changed, "water");
    raw(&mut changed, "EmitterTemplate", super::template(FOG, 0));
    let root = std::env::temp_dir().join(format!(
        "risen-water-zone-atomic-{}",
        crate::props::format_guid(&new_guid(), true)
    ));
    let path = root.join(SOURCE);
    let template_path = root.join(EMITTER);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(template_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
    std::fs::write(&path, original.write()).unwrap();
    std::fs::write(&template_path, emitter.write()).unwrap();
    let mut vfs = GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = Donor::from_layer(&changed, 1, CLASS).unwrap();
    let plan = ps::plan_layer_in_project(
        &original,
        1,
        &[Edit::Replace(donor)],
        &mut vfs,
        &refs,
        SOURCE,
    )
    .unwrap();
    assert_eq!(plan.after_bytes(), changed.write());
    let key = Key {
        namespace: Namespace::Entity,
        guid: original.entities()[1].id.guid,
    };
    let mut policy = plan.report.water_zone_policy.clone().unwrap();
    policy.bind_owner(&refs, key).unwrap();
    policy.validate(&graph(&changed, &emitter), key).unwrap();
    let mut unused = changed.clone();
    unused
        .archive
        .strings
        .push("unused append is harmless".into());
    policy.validate(&graph(&unused, &emitter), key).unwrap();
    let staged = root.join("risen-mods/build/staged/water.lrent");
    let backup = root.join("risen-mods/backup");

    for mode in 0..30 {
        let mut late = changed.clone();
        match mode {
            0 => late = original.clone(),
            1 => late.context_mut().unwrap().entities[1].property_sets[1].magic ^= 1,
            2 => late.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1,
            3 => late.context_mut().unwrap().entities[1].enabled ^= 1,
            4 => late.context_mut().unwrap().entities[1].local_matrix[13] += 10.,
            5 => {
                let name = intern(&mut late.archive.strings, "Late owner");
                late.context_mut().unwrap().entities[1].name = name;
            }
            6 => late.context_mut().unwrap().hierarchy = vec![(0, 1), (0, 2), (-1, -1)],
            7 => late.context_mut().unwrap().entities[0].enabled ^= 1,
            8 => {
                let at = late.strings().iter().position(|s| s == "water").unwrap();
                late.archive.strings[at] = "fog".into();
            }
            9 => raw(&mut late, "DepthRange", floats(&[0.])),
            10 => raw(&mut late, "DepthRange", floats(&[160.])), // allowed, unplanned
            11 => raw(&mut late, "UseWadeMovement", vec![0]),    // allowed, unplanned
            12 => text(&mut late, "fog"),                        // allowed, unplanned
            13 => text(&mut late, "Water"),
            14 => raw(&mut late, "OnContact", vec![1, 0, 0]), // allowed, unplanned
            15 => {
                let mut strings = late.strings().to_vec();
                set_script(water(&mut late), &mut strings, Some("UnknownScript"));
                late.archive.strings = strings;
            }
            16 => raw(&mut late, "EmitterTemplate", proxy(None)), // allowed, unplanned
            17 => raw(&mut late, "EmitterTemplate", super::template(WATER, 0)),
            18 => raw(&mut late, "Emitter", proxy(Some(42))),
            19 => raw(&mut late, "SubZones", sub_zones(&[sub_zone(201, &[], 1)])),
            20 => body(water(&mut late)).data = ClassData::Raw(vec![2, 0]),
            21 => {
                late.context_mut().unwrap().entities[1]
                    .property_sets
                    .remove(0);
            }
            22 => {
                late.context_mut().unwrap().entities[1]
                    .property_sets
                    .remove(1);
            }
            23 => {
                let c = intern(&mut late.archive.strings, "gCNPC_PS");
                body(&mut late.context_mut().unwrap().entities[1].property_sets[1].object).class =
                    c;
            }
            24 => {
                let at = StrRef(late.strings().len() as u16);
                late.archive.strings.push("DepthRange".into());
                body(water(&mut late)).props.list[3].name = at;
            }
            25 => body(water(&mut late)).props.list[3].version += 1,
            26 => body(water(&mut late)).props.list[3].ty = body(water(&mut late)).props.list[1].ty,
            27 => late.context_mut().unwrap().entities[1].property_sets[0].unknown ^= 1,
            28 => {
                body(water(&mut late)).props.list.pop();
            }
            _ => {
                late.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(PropertyId {
                        guid: FOG,
                        extra: 0,
                    }),
                })
            }
        }
        let err = policy.validate(&graph(&late, &emitter), key).unwrap_err();
        assert!(err.contains(CLASS), "late {mode}: {err}");
        for out in [None, Some(&staged)] {
            let dest = out.unwrap_or(&path);
            let mut save = Plan::write(
                &root,
                dest,
                out.is_none().then(|| original.write()),
                late.write(),
                false,
            )
            .unwrap();
            if out.is_some() {
                save.stage_reference_document(SOURCE).unwrap();
            }
            save.guard_references(plan.reference_guard.clone().unwrap())
                .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(err.contains(CLASS), "late save {mode}: {err}");
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            assert_eq!(std::fs::read(&template_path).unwrap(), emitter.write());
            assert!(!staged.exists());
            assert!(!backup.exists());
        }
    }

    // The owner's planned bytes stay exact; only the composed template graph changes.
    for mode in 0..3 {
        let mut late = emitter.clone();
        match mode {
            0 => {
                late.entities.pop();
                late.hierarchy = vec![(-1, -1)];
            }
            1 => late.entities[1].id.guid = [99; 16],
            _ => {
                late.entities.push(late.entities[1].clone());
                late.hierarchy = vec![(0, 1), (0, 2), (-1, -1)];
            }
        }
        let err = policy.validate(&graph(&changed, &late), key).unwrap_err();
        assert!(err.contains("mounted templates"), "template {mode}: {err}");
        for out in [None, Some(&staged)] {
            let mut save = plan
                .save_plan(
                    &Target::file(&vfs, &path, &original.write()),
                    out.map(|p| p.as_path()),
                )
                .unwrap();
            let template_out = root.join("risen-mods/build/staged/emitter.tple");
            let mut dependency = Plan::write(
                &root,
                if out.is_some() {
                    &template_out
                } else {
                    &template_path
                },
                out.is_none().then(|| emitter.write()),
                late.write(),
                false,
            )
            .unwrap();
            if out.is_some() {
                dependency.stage_reference_document(EMITTER).unwrap();
            }
            save.merge(dependency).unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(
                err.contains("mounted templates"),
                "composed template {mode}: {err}"
            );
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            assert_eq!(std::fs::read(&template_path).unwrap(), emitter.write());
            assert!(!staged.exists());
            assert!(!template_out.exists());
            assert!(!backup.exists());
        }
    }

    // Disk changes must also be noticed despite the still-valid plan-time graph.
    for missing in [false, true] {
        if missing {
            std::fs::remove_file(&template_path).unwrap();
        } else {
            let mut late = emitter.clone();
            late.entities[1].id.guid = [99; 16];
            std::fs::write(&template_path, late.write()).unwrap();
        }
        refs.require(Key {
            namespace: Namespace::Template,
            guid: FOG,
        })
        .unwrap();
        policy.validate(&graph(&changed, &emitter), key).unwrap(); // cached target still resolves
        let mounted_template = std::fs::read(&template_path).ok();
        for out in [None, Some(&staged)] {
            let save = plan
                .save_plan(
                    &Target::file(&vfs, &path, &original.write()),
                    out.map(|p| p.as_path()),
                )
                .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(
                err.contains("reference dependency changed")
                    || err.contains("document set changed"),
                "{err}"
            );
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            assert_eq!(std::fs::read(&template_path).ok(), mounted_template);
            assert!(!staged.exists());
            assert!(!backup.exists());
        }
        std::fs::write(&template_path, emitter.write()).unwrap();
    }
    for out in [Some(&staged), None] {
        let saved = plan
            .save_plan(
                &Target::file(&vfs, &path, &original.write()),
                out.map(|p| p.as_path()),
            )
            .unwrap()
            .apply()
            .unwrap();
        let bytes = std::fs::read(out.unwrap_or(&path)).unwrap();
        assert_eq!(Lrent::read(&bytes).unwrap().write(), changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert_eq!(std::fs::read(&template_path).unwrap(), emitter.write());
        assert!(!staged.exists());
    }
    // An unrelated template value can be composed when the chosen GUID stays unique.
    let mut allowed = emitter.clone();
    allowed.entities[1].view_range = 2.;
    for out in [Some(&staged), None] {
        let mut save = plan
            .save_plan(
                &Target::file(&vfs, &path, &original.write()),
                out.map(|p| p.as_path()),
            )
            .unwrap();
        let template_out = root.join("risen-mods/build/staged/emitter.tple");
        let dest = if out.is_some() {
            &template_out
        } else {
            &template_path
        };
        let mut dependency = Plan::write(
            &root,
            dest,
            out.is_none().then(|| emitter.write()),
            allowed.write(),
            false,
        )
        .unwrap();
        if out.is_some() {
            dependency.stage_reference_document(EMITTER).unwrap();
        }
        save.merge(dependency).unwrap();
        let saved = save.apply().unwrap();
        assert_eq!(
            std::fs::read(out.unwrap_or(&path)).unwrap(),
            changed.write()
        );
        assert_eq!(std::fs::read(dest).unwrap(), allowed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert_eq!(std::fs::read(&template_path).unwrap(), emitter.write());
        assert!(!staged.exists());
        assert!(!template_out.exists());
    }
    let resolved = std::fs::canonicalize(&root).unwrap();
    assert_eq!(
        resolved.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-water-zone-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
