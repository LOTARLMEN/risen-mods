use super::*;
use risen_formats::{property_sets::collider as cl, references};
const SOURCE: &str = "data/common/projects/World/Collider.lrent";
const CREATOR: &str = "data/common/templates/Creator.tple";
const CREATOR_GUID: [u8; 16] = [91; 16];
const RESOURCE: &str = "data/common/physics/fixture._xcom";

fn xcom() -> Vec<u8> {
    // Minimal MESH1 triangle, same wire exercised by tests/xcom.rs.
    let mut c = Writer::default();
    c.bytes(b"NXS\x01MESH");
    c.u32(1);
    c.u32(2);
    c.u32(0.001f32.to_bits());
    c.u32(255);
    c.u32(0);
    c.u32(3);
    c.u32(1);
    for f in [0f32, 0., 0., 1., 0., 0., 0., 0., 1.] {
        c.u32(f.to_bits());
    }
    for n in [0, 1, 2, 0] {
        c.u32(n);
    }
    c.u8(0);
    c.u32(0);
    c.u32(0);
    c.u32(12);
    c.bytes(b"OPC\x01");
    c.u32(1);
    c.u32(4);
    for f in [0.001f32, 0., 0., 0., 2., -1., -1., -1., 1., 1., 1.] {
        c.u32(f.to_bits());
    }
    c.bytes(&[0; 52]);
    c.u32(1);
    c.u8(0x3f);
    let mut w = Writer::default();
    w.bytes(b"GR01CM00");
    w.bytes(&[0; 16]);
    let object = w.buf.len();
    w.u16(1);
    w.u8(1);
    w.u16(1);
    w.u8(1);
    let name = "eCCollisionMeshResource2";
    w.u16(name.len() as u16);
    w.bytes(name.as_bytes());
    w.bytes(&[1, 0, 0]);
    w.u16(201);
    w.u16(201);
    w.u32(0);
    w.u16(201);
    w.u32(0);
    w.u16(201);
    let payload = w.buf.len();
    w.u32(1);
    w.bytes(&c.buf);
    w.u32(0);
    w.u32(0);
    for (i, n) in [object, payload - object, payload, w.buf.len() - payload]
        .into_iter()
        .enumerate()
    {
        w.buf[8 + i * 4..12 + i * 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    risen_formats::xcom::CollisionMesh::read(&w.buf).unwrap();
    w.buf
}
fn mesh_owner(index: u16) -> Lrent {
    let mut l = owner(8);
    let s = &mut l.archive.strings;
    let name = intern(s, "fixture.xnvmsh");
    let mut raw = Writer::default();
    raw.u16(74);
    raw.u16(name.0);
    raw.u16(index);
    raw.u16(1);
    for f in [-100f32, -100., -100., 100., 100., 100., 0., 0., 0.] {
        raw.u32(f.to_bits());
    }
    let mut props = fields(s, cl::SHAPE_FIELDS, true);
    props[0].value[2..6].copy_from_slice(&1u32.to_le_bytes());
    let shape = object(s, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(1);
    shape.write(&mut raw);
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(raw.buf);
    l
}
fn with_resource(game: &ReferenceGame) {
    let mount = game.0.join("bin/mountlist_packed.ini");
    let mut text = std::fs::read_to_string(&mount).unwrap();
    text.push_str("data/common/physics\n");
    std::fs::write(mount, text).unwrap();
    write(game, RESOURCE, &xcom());
}
fn fields(s: &mut Vec<String>, schema: &[(&str, &str)], shape: bool) -> Vec<Property> {
    schema
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "bool" => vec![0],
                "float" => 0.1f32.to_le_bytes().to_vec(),
                "short" => 74u16.to_le_bytes().to_vec(),
                _ => [
                    vec![1, 0],
                    (if name == "ShapeType" {
                        3u32
                    } else if shape && name == "Group" {
                        1
                    } else {
                        0
                    })
                    .to_le_bytes()
                    .to_vec(),
                ]
                .concat(),
            };
            prop(s, name, ty, value)
        })
        .collect()
}
fn owner(count: usize) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let mut raw = Writer::default();
    raw.u16(74);
    for f in [0f32, 0., 0., 1., 1., 1., 1., 0., 0., 0., 1., 0., 0., 0., 1.] {
        raw.u32(f.to_bits());
    }
    raw.u16(1);
    for f in [-1f32, -1., -1., 1., 1., 1., 0., 0., 0.] {
        raw.u32(f.to_bits());
    }
    let props = fields(s, cl::SHAPE_FIELDS, true);
    let shape = object(s, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(1);
    shape.write(&mut raw);
    let props = fields(s, &cl::PS_FIELDS[..count], false);
    let ps = object(s, cl::CLASS, 63, ClassData::Raw(raw.buf), props);
    l.context_mut().unwrap().entities[1].property_sets = vec![EntityPropertySet {
        unknown: 63,
        object: ps,
        magic: 0xDEADC0DE,
    }];
    l
}

#[test]
fn live_aabb_parameter_preview_does_not_relax_missing_runtime_field_structural_refusals() {
    use risen_formats::bounds::collider::adaptation;
    let mut l = owner(8);
    let billboard = set(&mut l.archive.strings, "eCBillboard_PS", "");
    l.context_mut().unwrap().entities[1].property_sets.push(billboard);
    let before = l.write();
    adaptation::preview(l.entities()[1].local_box, 3, None).unwrap();
    let mut changed = l.clone(); let strings = changed.strings().to_vec();
    changed.context_mut().unwrap().entities[1].property_sets[1].object.body.as_mut().unwrap()
        .props.list.iter_mut().find(|p| strings[p.name.0 as usize] == "Size").unwrap().value = floats(&[9., 9.]);
    let edit = Edit::Replace(donor(&changed, "eCBillboard_PS"));
    let error = ps::plan_layer(&l, 1, &[edit.clone()], &mut Assets::default()).unwrap_err();
    assert!(error.contains("AABB adaptation"), "{error}");
    let t = template(&l); let bytes = t.write();
    let error = ps::plan_template(&t, &[edit], &mut Assets::default()).unwrap_err();
    assert!(error.contains("AABB adaptation"), "{error}");
    assert_eq!(l.write(), before); assert_eq!(Lrent::read(&before).unwrap().write(), before);
    assert_eq!(t.write(), bytes); assert_eq!(Tple::read(&bytes).unwrap().write(), bytes);
}

#[test]
fn direct_template_collider_attachment_differs_from_instance_and_generic_context() {
    use risen_formats::bounds;
    // A nonvisual instance takes all shapes and its world scale. The exact same
    // serialized collider on a template takes only explicitly overriding shapes.
    let mut l = owner(8);
    l.context_mut().unwrap().entities[1].world_matrix[0] = 5.;
    let effect = set(&mut l.archive.strings, "gCEffect_PS", "");
    l.context_mut().unwrap().entities[1].property_sets.push(effect);
    let t = template(&l);
    let before = t.write();
    let attached = bounds::template_attached_bounds_with_loader(&t.entities[1], t.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert_eq!(attached.local_box, [0.; 6]);
    assert!(!attached.approximate);
    assert!(!attached.sources.iter().any(|s| s.contains("CollisionShape")));
    assert_eq!(bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap().local_box, [-5., -5., -5., 5., 5., 5.]);
    let generic = bounds::template_bounds(&t, |_, _| Ok(None)).unwrap();
    assert!(generic.approximate);
    assert_eq!(generic.local_box, [-1., -1., -1., 1., 1., 1.]);
    let read = Tple::read(&before).unwrap();
    assert_eq!(read.write(), before);
    assert_eq!(bounds::template_attached_bounds_with_loader(&read.entities[1], read.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap().local_box, attached.local_box);
    let mut inherited = t.entities[1].clone();
    inherited.ref_template = Some(inherited.id);
    assert!(bounds::template_attached_bounds_with_loader(&inherited, t.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap_err().contains("unresolved"));
    // Even exact direct-attachment diagnostics do not authorize presence edits.
    assert!(ps::plan_template(&t, &[Edit::Remove(cl::CLASS.into())], &mut Assets::default()).is_err());
    assert_eq!(t.write(), before);
}

#[test]
fn template_collider_overrides_are_unscaled_and_malformed_frames_stay_incomplete() {
    use risen_formats::bounds::{self, collider::template_boundary};
    let mut l = owner(8);
    let strings = &mut l.archive.strings;
    let mut raw = Writer::default();
    raw.u16(74); raw.bytes(&[0; 60]); raw.u16(1);
    raw.f32s(&[2., 3., 4., 5., 6., 7.]); raw.f32s(&[0.; 3]);
    let mut props = fields(strings, cl::SHAPE_FIELDS, true);
    props.iter_mut().find(|p| strings[p.name.0 as usize] == "OverrideEntityAABB").unwrap().value = vec![1];
    let shape = object(strings, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default(); raw.u16(63); raw.u32(2); shape.write(&mut raw);
    let mut other = shape.clone();
    other.body.as_mut().unwrap().props.list.iter_mut()
        .find(|p| strings[p.name.0 as usize] == "OverrideEntityAABB").unwrap().value = vec![0];
    let ClassData::Raw(data) = &mut other.body.as_mut().unwrap().data else { unreachable!() };
    data[64..88].copy_from_slice(&[-9f32, -8., -7., -6., -5., -4.].map(f32::to_le_bytes).concat());
    other.write(&mut raw);
    l.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().data = ClassData::Raw(raw.buf);
    let mut t = template(&l);
    // Template position/quaternion do not supply an instance's world scale.
    t.entities[1].position = [f32::MAX; 3];
    t.entities[1].rotation = [5.; 4];
    let before = t.write();
    let expected = [2., 3., 4., 5., 6., 7.];
    assert_eq!(template_boundary(&t.entities[1].sets[0].object, t.strings()).unwrap(), Some(expected));
    let b = bounds::template_attached_bounds_with_loader(&t.entities[1], t.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert_eq!(b.local_box, expected); assert!(!b.approximate);
    assert_eq!(Tple::read(&before).unwrap().write(), before);
    for variant in 0..3 {
        let mut bad = t.clone();
        let body = bad.entities[1].sets[0].object.body.as_mut().unwrap();
        match variant {
            0 => body.class_version = 62,
            1 => body.props.list[0].version = 29,
            _ => { let ClassData::Raw(data) = &mut body.data else { unreachable!() }; data.pop(); }
        }
        assert!(template_boundary(&bad.entities[1].sets[0].object, bad.strings()).is_err());
        let bytes = bad.write();
        let result = bounds::template_attached_bounds_with_loader(&bad.entities[1], bad.strings(),
            &mut |_: &str, _: &str| Ok(None));
        assert!(result.is_err() || result.unwrap().approximate);
        assert_eq!(bad.write(), bytes);
    }
    assert_eq!(t.write(), before);
}

#[test]
fn attached_layer_collider_bounds_use_first_world_axis_without_changing_edit_policy() {
    use risen_formats::bounds::{self, collider::local_boundary};
    let mut l = owner(8);
    // Local matrix deliberately stays unit: the native callback reads the world basis.
    l.context_mut().unwrap().entities[1].world_matrix[..3].copy_from_slice(&[3., 4., 0.]);
    let before = l.write();
    let e = &l.entities()[1];
    let collision = &e.property_sets[0].object;
    let exact = bounds::layer_bounds_with_loader(e, l.strings(), &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert_eq!(exact.local_box, [-5., -5., -5., 5., 5., 5.]);
    assert!(!exact.approximate);
    let absent = bounds::object_bounds(&[collision], l.strings(), |_, _| Ok(None)).unwrap();
    assert_eq!(absent.local_box, [-1., -1., -1., 1., 1., 1.]);
    assert!(absent.approximate);
    assert_eq!(local_boundary(collision, l.strings(), &e.world_matrix, true).unwrap(), None);
    // Read-only callback availability does not enable presence operations or template edits.
    assert!(ps::plan_layer(&l, 1, &[Edit::Remove(cl::CLASS.into())], &mut Assets::default()).is_err());
    assert_eq!(l.write(), before);
    let reread = Lrent::read(&before).unwrap();
    assert_eq!(reread.write(), before);
    assert_eq!(bounds::layer_bounds_with_loader(&reread.entities()[1], reread.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap().local_box, exact.local_box);
}

#[test]
fn attached_collider_scale_applies_to_its_union_only_and_visual_overrides_stay_unscaled() {
    use risen_formats::bounds;
    let mut l = owner(8);
    let s = &mut l.archive.strings;
    let mut raw = Writer::default();
    raw.u16(74);
    raw.bytes(&[0; 60]);
    raw.u16(1);
    raw.f32s(&[2., 3., 4., 5., 6., 7.]);
    raw.f32s(&[0.; 3]);
    let mut props = fields(s, cl::SHAPE_FIELDS, true);
    props.iter_mut().find(|p| s[p.name.0 as usize] == "OverrideEntityAABB").unwrap().value = vec![1];
    let shape = object(s, cl::SHAPE, 74, ClassData::Raw(raw.buf), props);
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(2);
    shape.write(&mut raw);
    // A second, nonoverriding off-center shape must participate in the nonvisual union.
    let mut other = shape.clone();
    other.body.as_mut().unwrap().props.list.iter_mut()
        .find(|p| s[p.name.0 as usize] == "OverrideEntityAABB").unwrap().value = vec![0];
    let ClassData::Raw(data) = &mut other.body.as_mut().unwrap().data else { unreachable!() };
    data[64..88].copy_from_slice(&[-9f32, -8., -7., -6., -5., -4.].map(f32::to_le_bytes).concat());
    other.write(&mut raw);
    let water = set(s, "gCWaterZone_PS", "");
    let e = &mut l.context_mut().unwrap().entities[1];
    e.property_sets[0].object.body.as_mut().unwrap().data = ClassData::Raw(raw.buf);
    e.world_matrix[0] = 0.5;
    e.world_matrix[5] = 30.; // Other rows must not choose the scale.
    e.property_sets.push(water);
    let exact = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert_eq!(exact.local_box, [-4.5, -4., -3.5, 2.5, 3., 3.5]);
    assert!(!exact.approximate);
    let s = &mut l.archive.strings;
    let interaction = set(s, "gCInteraction_PS", "");
    l.context_mut().unwrap().entities[1].property_sets.push(interaction);
    let exact = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert_eq!(exact.local_box, [-1., -1., -1., 5., 6., 7.]);
    assert!(!exact.approximate);
}

#[test]
fn attached_collider_context_does_not_mask_bad_frames_unknown_visuals_or_overflow() {
    use risen_formats::bounds;
    let baseline = owner(8);
    for variant in 0..7 {
        let mut l = baseline.clone();
        let s = &mut l.archive.strings;
        let effect = set(s, "gCEffect_PS", "");
        let unknown = set(s, "gCAIHelper_FreePoint_PS", "");
        let e = &mut l.context_mut().unwrap().entities[1];
        e.property_sets.push(effect);
        match variant {
            0 => e.world_matrix[0] = f32::NAN,
            1 => e.world_matrix[0] = f32::MAX,
            2 => e.property_sets[0].object.body.as_mut().unwrap().class_version = 62,
            3 => { e.property_sets[0].object.body.as_mut().unwrap().props.list.remove(1); }
            4 => {
                let ClassData::Raw(raw) = &mut e.property_sets[0].object.body.as_mut().unwrap().data else { unreachable!() };
                raw.push(0); // A trailing legacy array cannot silently become an exact contribution.
            }
            5 => e.property_sets.push(unknown),
            _ => {
                e.world_matrix[0] = 2.;
                let ClassData::Raw(raw) = &mut e.property_sets[0].object.body.as_mut().unwrap().data else { unreachable!() };
                // Rebuild this shape below through parsing rather than relying on nested offsets.
                let mut r = risen_formats::bin_io::Reader::new(raw);
                r.u16().unwrap(); r.u32().unwrap();
                let mut shape = PropertyObject::read(&mut r, baseline.strings()).unwrap();
                let ClassData::Raw(data) = &mut shape.body.as_mut().unwrap().data else { unreachable!() };
                data[76..80].copy_from_slice(&f32::MAX.to_le_bytes());
                let mut w = Writer::default(); w.u16(63); w.u32(1); shape.write(&mut w); *raw = w.buf;
            }
        }
        let before = l.write();
        let result = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut |_: &str, _: &str| Ok(None));
        assert!(result.is_err() || result.unwrap().approximate, "variant {variant}");
        assert_eq!(l.write(), before);
    }
}
fn change(l: &Lrent, field: &str, value: Value) -> Lrent {
    let mut l = l.clone();
    let mut s = l.strings().to_vec();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| s[p.name.0 as usize] == field)
        .unwrap()
        .set_typed(&mut s, &value, None)
        .unwrap();
    l.archive.strings = s;
    l
}
fn write(game: &ReferenceGame, path: &str, bytes: &[u8]) {
    let path = game.0.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}
fn setup(mut l: Lrent) -> (ReferenceGame, Lrent, Tple) {
    let game = ReferenceGame::new();
    let mut t = template(&l);
    for (i, e) in t.entities.iter_mut().enumerate() {
        e.id.guid = [90 + i as u8; 16];
    }
    t.entities[1].id.guid = CREATOR_GUID;
    l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
        version: 1,
        id: Some(PropertyId {
            guid: CREATOR_GUID,
            extra: 7,
        }),
    });
    write(&game, SOURCE, &l.write());
    write(&game, CREATOR, &t.write());
    (game, l, t)
}
fn refs(game: &ReferenceGame) -> references::Index {
    references::Index::from_vfs(&GameVfs::open(&game.0).unwrap(), "data/common/projects").unwrap()
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        l,
        1,
        edits,
        &mut GameVfs::open(&game.0).unwrap(),
        &refs(game),
        SOURCE,
    )
}
fn replace(l: &Lrent, donor: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(
        l,
        &[Edit::Replace(Donor::from_layer(donor, 1, cl::CLASS)?)],
        game,
    )
}
#[test]
fn collider_replaces_only_climbable_and_saves_restores_both_forms() {
    for fields in [7, 8] {
        let (game, l, _) = setup(owner(fields));
        assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
        let after = change(&l, "IsClimbable", Value::Bool(true));
        let p = replace(&l, &after, &game).unwrap();
        assert_eq!(p.after_bytes(), after.write());
        assert!(p.report().bounds.is_none());
        let vfs = GameVfs::open(&game.0).unwrap();
        let source = game.0.join(SOURCE);
        for out in [
            None,
            Some(game.0.join("risen-mods/build/stage/collider.lrent")),
        ] {
            let saved = p
                .save_plan(&Target::file(&vfs, &source, &l.write()), out.as_deref())
                .unwrap()
                .apply()
                .unwrap();
            let bytes = std::fs::read(out.as_ref().unwrap_or(&source)).unwrap();
            assert_eq!(Lrent::read(&bytes).unwrap().write(), after.write());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&source).unwrap(), l.write());
            if let Some(out) = out {
                assert!(!out.exists());
            }
        }
    }
}
#[test]
fn collider_preserves_existing_save_flags_without_requiring_saved_entity_or_template() {
    let (game, mut l, mut t) = setup(owner(8));
    l.context_mut().unwrap().entities[1].save_game_relevant = Some(0);
    t.entities[1].flags[3] = 0;
    write(&game, SOURCE, &l.write());
    write(&game, CREATOR, &t.write());
    let after = change(&l, "IsClimbable", Value::Bool(true));
    let p = replace(&l, &after, &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let source = game.0.join(SOURCE);
    let saved = p
        .save_plan(&Target::file(&vfs, &source, &l.write()), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&source).unwrap(), after.write());
    risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert_eq!(std::fs::read(&source).unwrap(), l.write());
}

#[test]
fn collider_resolves_cooked_indices_and_rechecks_resource_bytes_before_save() {
    let (game, l, _) = setup(mesh_owner(0));
    with_resource(&game);
    let changed = change(&l, "IsClimbable", Value::Bool(true));
    let p = replace(&l, &changed, &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let source = game.0.join(SOURCE);
    for out in [None, Some(game.0.join("risen-mods/build/stage/mesh.lrent"))] {
        let saved = p
            .save_plan(&Target::file(&vfs, &source, &l.write()), out.as_deref())
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(
            std::fs::read(out.as_ref().unwrap_or(&source)).unwrap(),
            changed.write()
        );
        risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
    }
    let mut altered = xcom();
    *altered.last_mut().unwrap() ^= 1;
    write(&game, RESOURCE, &altered);
    for out in [
        None,
        Some(game.0.join("risen-mods/build/stage/stale-mesh.lrent")),
    ] {
        let error = p
            .save_plan(&Target::file(&vfs, &source, &l.write()), out.as_deref())
            .unwrap()
            .apply()
            .unwrap_err()
            .to_string();
        assert!(error.contains("resource baseline"), "{error}");
        assert_eq!(std::fs::read(&source).unwrap(), l.write());
        if let Some(out) = out {
            assert!(!out.exists());
        }
    }
    let (game, l, _) = setup(mesh_owner(1));
    with_resource(&game);
    assert!(replace(&l, &l, &game).unwrap_err().contains("kind/index"));
    let (game, l, _) = setup(mesh_owner(0));
    assert!(replace(&l, &l, &game).is_err());
}

#[test]
fn collider_refuses_fields_wrappers_presence_mixed_template_and_context() {
    let (game, l, _) = setup(owner(8));
    for (field, value) in [
        ("DisableCollision", Value::Bool(true)),
        ("IsUnique", Value::Bool(true)),
        ("HitByProjectile", Value::Bool(true)),
    ] {
        assert!(
            replace(&l, &change(&l, field, value), &game)
                .unwrap_err()
                .contains("frozen")
        );
    }
    let mut bad = l.clone();
    bad.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(replace(&l, &bad, &game).unwrap_err().contains("wrapper"));
    let donor = Donor::from_layer(&l, 1, cl::CLASS).unwrap();
    for edit in [Edit::Add(donor.clone()), Edit::Remove(cl::CLASS.into())] {
        assert!(
            plan(&l, &[edit], &game)
                .unwrap_err()
                .contains("adding/removing")
        );
    }
    assert!(
        plan(
            &l,
            &[
                Edit::Replace(donor.clone()),
                Edit::Remove("eCMesh_PS".into())
            ],
            &game
        )
        .unwrap_err()
        .contains("mixed")
    );
    assert!(
        ps::plan_layer(&l, 1, &[Edit::Replace(donor)], &mut Assets::default())
            .unwrap_err()
            .contains("snapshot")
    );
    let t = template(&l);
    assert!(
        ps::plan_template(
            &t,
            &[Edit::Replace(
                Donor::from_template(&t, 1, cl::CLASS).unwrap()
            )],
            &mut Assets::default()
        )
        .unwrap_err()
        .contains("template")
    );
    let (game, l, _) = setup(owner(6));
    assert!(
        replace(&l, &l, &game)
            .unwrap_err()
            .contains("missing IsClimbable")
    );
}
#[test]
fn collider_creator_and_pose_eligibility_remain_fail_closed() {
    let (game, mut l, _) = setup(owner(8));
    l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
        version: 1,
        id: None,
    });
    write(&game, SOURCE, &l.write());
    assert!(
        replace(&l, &l, &game)
            .unwrap_err()
            .contains("without creator")
    );
    let (game, l, mut t) = setup(owner(8));
    t.entities[1].sets.clear();
    write(&game, CREATOR, &t.write());
    assert!(replace(&l, &l, &game).unwrap_err().contains("creator"));
    let (game, mut l, _) = setup(owner(8));
    l.context_mut().unwrap().entities[1].world_matrix[0] = 2.;
    write(&game, SOURCE, &l.write());
    assert!(replace(&l, &l, &game).unwrap_err().contains("uniform"));
}
