//! Structural mutations are offline and atomic; these fixtures never open the installed game.
use risen_formats::{
    archive::{Archive, StrRef},
    bin_io::Writer,
    document::Target,
    lrent::*,
    property_sets::{self as ps, Donor, Edit, ResourceRef, Resources},
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
    tple::{TemplateEntity, TemplateSet, Tple},
    value::Value,
    vfs::GameVfs,
};

#[path = "property_sets/names.rs"]
mod names;
#[path = "property_sets/coverage.rs"]
mod coverage;
#[path = "property_sets/gameplay.rs"]
mod gameplay;
#[path = "property_sets/npc.rs"]
mod npc;
#[path = "property_sets/dialog.rs"]
mod dialog;
#[path = "property_sets/damage_door.rs"]
mod damage_door;
#[path = "property_sets/character_movement.rs"]
mod character_movement;
#[path = "property_sets/combat_system.rs"]
mod combat_system;
#[path = "property_sets/skills.rs"]
mod skills;
#[path = "property_sets/party.rs"]
mod party;
#[path = "property_sets/script_routine.rs"]
mod script_routine;
#[path = "property_sets/effect.rs"]
mod effect;
#[path = "property_sets/map.rs"]
mod map;
#[path = "property_sets/projectile.rs"]
mod projectile;
#[path = "property_sets/water_zone.rs"]
mod water_zone;
#[path = "property_sets/clock.rs"]
mod clock;
#[path = "property_sets/collider.rs"]
mod collider;
#[path = "property_sets/mesh_lod.rs"]
mod mesh_lod;
#[path = "property_sets/last_source.rs"]
mod last_source;
#[path = "property_sets/simple_bounds.rs"]
mod simple_bounds;
#[path = "property_sets/spatial_bounds.rs"]
mod spatial_bounds;
#[path = "property_sets/navigation_bounds.rs"]
mod navigation_bounds;
#[path = "property_sets/runtime_bounds.rs"]
mod runtime_bounds;
#[path = "property_sets/animation_bounds.rs"]
mod animation_bounds;
#[path = "property_sets/special_bounds.rs"]
mod special_bounds;
#[path = "property_sets/editor_bounds.rs"]
mod editor_bounds;
#[path = "property_sets/spatial_mesh.rs"]
mod spatial_mesh;
#[path = "property_sets/template_chain.rs"]
mod template_chain;
#[path = "property_sets/collider_adaptation.rs"]
mod collider_adaptation;
#[path = "property_sets/collider_resources.rs"]
mod collider_resources;
#[path = "property_sets/template_edits.rs"]
mod template_edits;

fn intern(strings: &mut Vec<String>, s: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|v| v == s) {
        return StrRef(i as u16);
    }
    strings.push(s.into());
    StrRef((strings.len() - 1) as u16)
}
fn object(
    strings: &mut Vec<String>,
    class: &str,
    version: u16,
    data: ClassData,
    list: Vec<Property>,
) -> PropertyObject {
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: version,
            unknown5: 201,
            props: Properties { version: 201, list },
            data,
        }),
    }
}
fn prop(strings: &mut Vec<String>, name: &str, ty: &str, value: Vec<u8>) -> Property {
    Property {
        name: intern(strings, name),
        ty: intern(strings, ty),
        version: 30,
        value,
    }
}
fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn static_mesh_file(fields: &[(&str, &str, Vec<u8>)]) -> Vec<u8> {
    let text = |out: &mut Writer, value: &str| {
        out.u16(value.len() as u16);
        out.bytes(value.as_bytes());
    };
    let mut body = Writer::default();
    body.u16(201);
    body.u32(fields.len() as u32);
    for (name, ty, value) in fields {
        text(&mut body, name);
        text(&mut body, ty);
        body.u16(30);
        body.u32(value.len() as u32);
        body.bytes(value);
    }
    body.u16(201);

    let mut object = Writer::default();
    object.bytes(&[1, 0, 1, 1, 0, 1]);
    text(&mut object, "eCMeshResource2");
    object.bytes(&[1, 0, 0, 201, 0, 201, 0]);
    object.u32(body.buf.len() as u32);
    object.bytes(&body.buf);

    let mut file = Writer::default();
    let object_size = object.buf.len() as u32;
    file.bytes(b"GR01MS02");
    file.u32(40);
    file.u32(object_size);
    file.u32(40 + object_size);
    file.u32(1);
    file.bytes(&[0; 16]);
    file.bytes(&object.buf);
    file.u8(0);
    file.buf
}
fn set(strings: &mut Vec<String>, class: &str, file: &str) -> EntityPropertySet {
    let reference = intern(strings, file).0.to_le_bytes().to_vec();
    let (version, raw, props) = match class {
        "eCMesh_PS" => (
            3,
            vec![1, 0, 2, 0, 0],
            vec![prop(strings, "MeshFileName", "bCString", reference)],
        ),
        "eCIlluminated_PS" => {
            let mut raw = vec![0; 248];
            raw[..2].copy_from_slice(&12u16.to_le_bytes());
            // Raw lighting floats must never be scanned/replaced as GUIDs.
            raw[8..24].fill(0x11);
            (
                12,
                raw,
                vec![prop(strings, "Probe", "float", floats(&[2.5]))],
            )
        }
        "eCBillboard_PS" => (
            1,
            vec![1, 0],
            vec![
                prop(strings, "Size", "bCVector2", floats(&[6., 8.])),
                prop(strings, "Offset", "bCVector", floats(&[1., 2., 3.])),
                prop(
                    strings,
                    "ImageOrMaterial",
                    "bCImageOrMaterialResourceString",
                    reference,
                ),
            ],
        ),
        "eCDecal_PS" => (
            1,
            vec![1, 0],
            vec![
                prop(strings, "Size", "bCVector", floats(&[6., 8., 10.])),
                prop(strings, "Offset", "bCVector", floats(&[1., 2., 3.])),
                prop(
                    strings,
                    "ImageOrMaterial",
                    "bCImageOrMaterialResourceString",
                    reference,
                ),
            ],
        ),
        "eCStrip_PS" => (
            1,
            vec![1, 0],
            vec![
                prop(strings, "OffsetLeft", "bCVector", floats(&[-10., 0., 0.])),
                prop(strings, "OffsetRight", "bCVector", floats(&[10., 0., 90.])),
                prop(strings, "Material", "bCString", reference),
            ],
        ),
        _ => (1, vec![1, 0], Vec::new()),
    };
    EntityPropertySet {
        unknown: version,
        magic: 0xDEADC0DE,
        object: object(strings, class, version, ClassData::Raw(raw), props),
    }
}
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
fn layer(classes: &[&str]) -> Lrent {
    let mut strings = vec!["Entity".into()];
    let mut entities: Vec<_> = [0., 10., 30., -100.].map(entity).into();
    entities[2].local_matrix = quat_matrix([0., 0., 0., 1.], [20., 0., 0.]);
    entities[1].property_sets = classes
        .iter()
        .map(|c| set(&mut strings, c, "model.xmsh"))
        .collect();
    entities[1].geo_box = box_union(entities[1].world_box, entities[2].geo_box);
    entities[1].geo_sphere = box_sphere(entities[1].geo_box);
    let mut context = DynamicContext {
        version: 212,
        enabled: Some(1),
        unknown: None,
        context_box: Some(EMPTY_BOX),
        entities,
        hierarchy: vec![(0, 1), (1, 2), (0, 3), (-1, -1)],
    };
    context.update_root_bounds();
    let context = object(
        &mut strings,
        "eCEntityDynamicContext",
        1,
        ClassData::DynamicContext(Box::new(context)),
        Vec::new(),
    );
    let root = object(
        &mut strings,
        "gCDynamicLayer",
        1,
        ClassData::DynamicLayer(Box::new(DynamicLayer {
            magic: u64::from_le_bytes(*b"GENOMEDL"),
            version: 1,
            context,
        })),
        Vec::new(),
    );
    Lrent {
        archive: Archive {
            version: 1,
            body: Vec::new(),
            table_version: 1,
            strings,
        },
        body_magic: 0xD0DEFADE,
        root,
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
#[derive(Default)]
struct Assets {
    missing: bool,
    fail: bool,
    huge: bool,
    calls: Vec<ResourceRef>,
}
impl Resources for Assets {
    fn resource(&mut self, r: &ResourceRef) -> ps::Result<String> {
        self.calls.push(r.clone());
        if self.fail {
            Err("missing/ambiguous resource".into())
        } else {
            Ok(r.name.clone())
        }
    }
    fn bounds(&mut self, _: &str, _: &str) -> ps::Result<Option<([f32; 6], String)>> {
        Ok(if self.missing {
            None
        } else {
            Some((
                if self.huge {
                    [-1e30, -1e30, -1e30, 1e30, 1e30, 1e30]
                } else {
                    [-4., -5., -6., 4., 5., 6.]
                },
                "verified mesh bounds".into(),
            ))
        })
    }
}
fn donor(l: &Lrent, class: &str) -> Donor {
    Donor::from_layer(l, 1, class).unwrap()
}
fn refusal(l: &Lrent, edits: &[Edit], reason: &str, assets: &mut Assets) {
    let before = l.write();
    let error = ps::plan_layer(l, 1, edits, assets).unwrap_err();
    assert!(error.contains(reason), "wanted {reason}, got {error}");
    assert_eq!(before, l.write());
}

#[test]
fn native_registry_is_separate_from_file_versions_and_preserves_evidence() {
    let catalog = ps::catalogue();
    assert_eq!(catalog.classes.len(), 88);
    assert!(
        catalog
            .classes
            .windows(2)
            .all(|w| w[0].class_name < w[1].class_name)
    );
    assert!(catalog.module_sha256.values().all(|s| s.len() == 64));
    for entry in &catalog.classes {
        assert!(entry.expected_bytes.ends_with("c3"));
        assert!(entry.rva != 0 && catalog.module_sha256.contains_key(&entry.module));
    }
    assert_eq!(ps::class_type("eCMesh_PS").unwrap().type_id, 2);
    let l = layer(&["eCMesh_PS"]);
    assert_eq!(l.entities()[1].property_sets[0].unknown, 3);
    for (a, b) in [
        ("eCCollisionShape_PS", "eCCollisionShapeBase_PS"),
        ("eCRigidBody_PS", "eCRigidBodyBase_PS"),
    ] {
        assert_eq!(
            ps::class_type(a).unwrap().type_id,
            ps::class_type(b).unwrap().type_id
        );
        assert_eq!(ps::class_type(a).unwrap().vtable_slot, Some(29));
    }
    assert!(ps::class_type("gCFocus_PS").is_none());
}

#[test]
fn illumination_noop_and_remove_add_preserve_entire_document_and_raw_data() {
    let mut l = layer(&["eCIlluminated_PS"]);
    // Keep duplicate string-table entries and a noncanonical magic exactly.
    l.archive.strings.push("eCIlluminated_PS".into());
    l.context_mut().unwrap().entities[1].property_sets[0].magic = 0x12345678;
    let original = l.write();
    let donor = donor(&l, "eCIlluminated_PS");
    let mut a = Assets::default();
    let p = ps::plan_layer(&l, 1, &[Edit::Replace(donor.clone())], &mut a).unwrap();
    assert!(p.report().changes.is_empty());
    assert_eq!(p.after_bytes(), original);
    ps::plan_layer(&l, 1, &[Edit::Remove("eCIlluminated_PS".into())], &mut a)
        .unwrap()
        .apply_layer(&mut l)
        .unwrap();
    assert!(l.entities()[1].property_sets.is_empty());
    ps::plan_layer(&l, 1, &[Edit::Add(donor)], &mut a)
        .unwrap()
        .apply_layer(&mut l)
        .unwrap();
    assert_eq!(l.write(), original);
    assert!(a.calls.is_empty());
}

#[test]
fn cross_table_donor_rebinds_only_typed_self_references() {
    let mut source = layer(&["eCIlluminated_PS"]);
    source.context_mut().unwrap().entities[1].id.guid = [0x11; 16];
    let self_ref = [
        vec![1, 0, 1],
        [0x11; 16].to_vec(),
        77u32.to_le_bytes().to_vec(),
    ]
    .concat();
    let p = prop(
        &mut source.archive.strings,
        "Owner",
        "eCEntityProxy",
        self_ref,
    );
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(p);
    let source_bytes = source.write();
    let source_donor = donor(&source, "eCIlluminated_PS");
    let mut target = layer(&[]);
    target.archive.strings.push("unrelated".into());
    let prefix = target.strings().to_vec();
    let plan = ps::plan_layer(
        &target,
        1,
        &[Edit::Add(source_donor)],
        &mut Assets::default(),
    )
    .unwrap();
    assert_eq!(plan.report().rebound_references, 1);
    assert!(!plan.report().appended_strings.is_empty());
    plan.apply_layer(&mut target).unwrap();
    assert!(target.strings().starts_with(&prefix));
    let object = &target.entities()[1].property_sets[0].object;
    let Value::EntityProxy(Some(id)) = object
        .body
        .as_ref()
        .unwrap()
        .props
        .typed(target.strings(), "Owner")
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(id.guid, target.entities()[1].id.guid);
    assert_eq!(id.extra, 77);
    let ClassData::Raw(raw) = &object.body.as_ref().unwrap().data else {
        panic!()
    };
    assert_eq!(&raw[8..24], &[0x11; 16]);
    assert_eq!(source.write(), source_bytes);
    let external = prop(
        &mut source.archive.strings,
        "ExternalEntity",
        "eCEntityProxy",
        [vec![1, 0, 1], vec![0x77; 16], 99u32.to_le_bytes().to_vec()].concat(),
    );
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(external);
    refusal(
        &layer(&[]),
        &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
        "unresolved entity",
        &mut Assets::default(),
    );
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .pop();
    let p = prop(
        &mut source.archive.strings,
        "External",
        "bCGuid",
        [vec![0x77; 16], vec![1, 0, 0, 0]].concat(),
    );
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(p);
    refusal(
        &layer(&[]),
        &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
        "reference schema not reviewed",
        &mut Assets::default(),
    );
}

#[test]
fn mesh_add_rebuilds_owner_parent_root_bounds_without_moving_children() {
    let mut l = layer(&[]);
    let original = l.clone();
    let d = donor(&layer(&["eCMesh_PS"]), "eCMesh_PS");
    let p = ps::plan_layer(&l, 1, &[Edit::Add(d)], &mut Assets::default()).unwrap();
    assert!(!p.report().conservative_aggregate_bounds);
    assert_eq!(l.write(), original.write());
    assert_eq!(
        p.report().bounds.as_ref().unwrap().local_box,
        [-4., -5., -6., 4., 5., 6.]
    );
    p.apply_layer(&mut l).unwrap();
    let owner = &l.entities()[1];
    assert_eq!(owner.local_box, [-4., -5., -6., 4., 5., 6.]);
    assert_eq!(owner.world_box, [6., -5., -6., 14., 5., 6.]);
    assert_eq!(
        owner.geo_box,
        box_union(owner.world_box, l.entities()[2].geo_box)
    );
    assert_eq!(owner.id, original.entities()[1].id);
    assert_eq!(owner.data_changed, original.entities()[1].data_changed);
    assert_eq!(owner.local_matrix, original.entities()[1].local_matrix);
    assert_eq!(owner.world_matrix, original.entities()[1].world_matrix);
    for i in [2, 3] {
        assert_eq!(
            format!("{:?}", l.entities()[i]),
            format!("{:?}", original.entities()[i])
        );
    }
    assert_eq!(
        l.context().unwrap().context_box,
        Some(l.context().unwrap().computed_root_bounds().0)
    );
    assert_eq!(Lrent::read(&l.write()).unwrap().write(), l.write());
}

#[test]
fn last_bounds_source_without_a_retained_contribution_refuses_in_both_formats() {
    let layer = layer(&["eCMesh_PS", "eCIlluminated_PS"]);
    let edits = [Edit::Remove("eCMesh_PS".into())];
    let mut assets = Assets::default();
    refusal(&layer, &edits, "empty contribution set", &mut assets);

    let template = template(&layer);
    let before = template.write();
    let error = ps::plan_template(&template, &edits, &mut assets).unwrap_err();
    assert!(error.contains("empty contribution set"), "{error}");
    assert_eq!(template.write(), before);
}

#[test]
fn effect_origin_survives_visual_save_restore_without_authorizing_last_source_removal() {
    struct OffCenterAssets;
    impl Resources for OffCenterAssets {
        fn resource(&mut self, r: &ResourceRef) -> ps::Result<String> {
            Ok(r.name.clone())
        }
        fn bounds(&mut self, _: &str, _: &str) -> ps::Result<Option<([f32; 6], String)>> {
            // A loader's descriptive label must not classify the geometry as a point.
            Ok(Some((
                [10., 20., 30., 40., 50., 60.],
                "off-center mesh (native zero-point boundary)".into(),
            )))
        }
    }
    let l = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let original = l.write();
    let mut source = layer(&["eCMesh_PS"]);
    let file = intern(&mut source.archive.strings, "off-center.xmsh");
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object.body.as_mut().unwrap().props.list[0].value = file.0.to_le_bytes().to_vec();
    let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
    let game = ReferenceGame::new();
    let vfs = GameVfs::open(&game.0).unwrap();
    let t = template(&l);
    for is_template in [false, true] {
        let (before, plan, removal_error) = if is_template {
            (t.write(),
             ps::plan_template(&t, &[edit.clone()], &mut OffCenterAssets).unwrap(),
             ps::plan_template(&t, &[Edit::Remove("eCMesh_PS".into())], &mut OffCenterAssets).unwrap_err())
        } else {
            (original.clone(),
             ps::plan_layer(&l, 1, &[edit.clone()], &mut OffCenterAssets).unwrap(),
             ps::plan_layer(&l, 1, &[Edit::Remove("eCMesh_PS".into())], &mut OffCenterAssets).unwrap_err())
        };
        assert!(removal_error.contains("zero-point-only"), "{removal_error}");
        assert_eq!(plan.report().bounds.as_ref().unwrap().local_box, [0., 0., 0., 40., 50., 60.]);
        let path = game.0.join(if is_template {
            "data/common/templates/staged.tple"
        } else {
            "data/common/projects/World/staged.lrent"
        });
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &before).unwrap();
        let saved = plan.save_plan(&Target::file(&vfs, &path, &before), None)
            .unwrap().apply().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(bytes, plan.after_bytes());
        let retained = if is_template {
            let after = Tple::read(&bytes).unwrap();
            assert_eq!(after.write(), bytes);
            after.template().unwrap().sets[1].object.clone()
        } else {
            let after = Lrent::read(&bytes).unwrap();
            assert_eq!(after.write(), bytes);
            assert_eq!(after.entities()[1].local_box, [0., 0., 0., 40., 50., 60.]);
            after.entities()[1].property_sets[1].object.clone()
        };
        let mut retained_bytes = Writer::default();
        retained.write(&mut retained_bytes);
        let mut effect_bytes = Writer::default();
        l.entities()[1].property_sets[1].object.write(&mut effect_bytes);
        assert_eq!(retained_bytes.buf, effect_bytes.buf);
        risen_formats::project::restore_documents(saved.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    assert_eq!(l.write(), original);
}

#[test]
fn incomplete_native_lod_dependencies_refuse_visual_plans_without_changing_sources() {
    let l = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let mut source = layer(&["eCMesh_PS"]);
    let file = intern(&mut source.archive.strings, "model_L01.xmsh");
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object.body.as_mut().unwrap().props.list[0].value = file.0.to_le_bytes().to_vec();
    let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
    refusal(&l, &[edit.clone()], "exact bounds", &mut Assets::default());
    let t = template(&l);
    let before = t.write();
    let error = ps::plan_template(&t, &[edit], &mut Assets::default()).unwrap_err();
    assert!(error.contains("exact bounds"), "{error}");
    assert_eq!(t.write(), before);
}

#[test]
fn replacing_nested_geometry_shrinks_parent_and_keeps_authored_extra_extents() {
    for authored in [false, true] {
        let mut l = layer(&[]);
        // Nested owner 2 has a large old box, fully represented by its parent's aggregate.
        let c = l.context_mut().unwrap();
        c.entities[2].local_box = [-90., -90., -90., 90., 90., 90.];
        c.entities[2].world_box =
            transform_box(c.entities[2].local_box, &c.entities[2].world_matrix);
        c.entities[2].geo_box = c.entities[2].world_box;
        c.entities[2].geo_sphere = box_sphere(c.entities[2].geo_box);
        c.entities[1].geo_box = box_union(c.entities[1].world_box, c.entities[2].geo_box);
        if authored {
            c.entities[1].geo_box = box_union(
                c.entities[1].geo_box,
                [-999., -999., -999., 999., 999., 999.],
            );
        }
        c.entities[1].geo_sphere = box_sphere(c.entities[1].geo_box);
        c.update_root_bounds();
        let original = l.clone();
        let plan = ps::plan_layer(
            &l,
            2,
            &[Edit::Add(donor(&layer(&["eCMesh_PS"]), "eCMesh_PS"))],
            &mut Assets::default(),
        )
        .unwrap();
        assert_eq!(plan.report().conservative_aggregate_bounds, authored);
        assert!(!plan.report().covered_aggregate_bounds);
        plan.apply_layer(&mut l).unwrap();
        let expected = if authored {
            original.entities()[1].geo_box
        } else {
            box_union(l.entities()[1].world_box, l.entities()[2].geo_box)
        };
        assert_eq!(l.entities()[1].geo_box, expected);
        assert_eq!(
            format!("{:?}", l.entities()[3]),
            format!("{:?}", original.entities()[3])
        );
        assert_eq!(
            l.entities()[2].local_matrix,
            original.entities()[2].local_matrix
        );
    }
}

#[test]
fn material_or_image_resolution_respects_explicit_extensions_and_rejects_short_ambiguity() {
    let dir = std::env::temp_dir().join(format!(
        "risen-sets-assets-{}",
        risen_formats::props::format_guid(&new_guid(), true)
    ));
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/materials\ndata/compiled/images\n").unwrap();
    for path in [
        "data/common/materials/asset._xmat",
        "data/compiled/images/asset._ximg",
    ] {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, [1]).unwrap();
    }
    let mut vfs = GameVfs::open(&dir).unwrap();
    let mut reference = ResourceRef {
        class_name: "eCDecal_PS".into(),
        field: "ImageOrMaterial".into(),
        kind: ps::ResourceKind::ImageOrMaterial,
        name: "asset.xshmat".into(),
    };
    assert!(vfs.resource(&reference).unwrap().ends_with("asset._xmat"));
    reference.name = "asset._xmat".into();
    assert!(vfs.resource(&reference).unwrap().ends_with("asset._xmat"));
    reference.name = "asset.DDS".into();
    assert!(vfs.resource(&reference).unwrap().ends_with("asset._ximg"));
    reference.name = "asset".into();
    assert!(vfs.resource(&reference).is_err());
    reference.name = "asset.unknown".into();
    assert!(vfs.resource(&reference).is_err());
    let path = std::fs::canonicalize(dir).unwrap();
    assert_eq!(
        path.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-sets-assets-")
    );
    std::fs::remove_dir_all(path).unwrap();
}

#[test]
fn reviewed_visual_profiles_check_resources_and_contributions() {
    for class in ["eCMesh_PS", "eCBillboard_PS", "eCDecal_PS", "eCStrip_PS"] {
        let source = layer(&[class]);
        let mut target = layer(&[]);
        let mut assets = Assets::default();
        let p =
            ps::plan_layer(&target, 1, &[Edit::Add(donor(&source, class))], &mut assets).unwrap();
        assert!(p.report().bounds.is_some());
        assert_eq!(assets.calls.len(), 1);
        p.apply_layer(&mut target).unwrap();
        // Removing the only bounds source must never substitute an arbitrary default cube.
        refusal(
            &target,
            &[Edit::Remove(class.into())],
            "exact bounds",
            &mut assets,
        );
        refusal(
            &layer(&[]),
            &[Edit::Add(donor(&source, class))],
            "resource",
            &mut Assets {
                fail: true,
                ..Default::default()
            },
        );
    }
}

#[test]
fn unchanged_missing_resources_survive_noop_and_offset_edits_but_new_names_refuse() {
    let original = layer(&["eCBillboard_PS"]);
    let mut assets = Assets {
        fail: true,
        ..Default::default()
    };
    let plan = ps::plan_layer(
        &original,
        1,
        &[Edit::Replace(donor(&original, "eCBillboard_PS"))],
        &mut assets,
    )
    .unwrap();
    assert_eq!(plan.after_bytes(), original.write());
    assert_eq!(plan.report().retained_resources.len(), 1);
    assert!(plan.report().resources.is_empty());
    assert!(assets.calls.is_empty());

    let mut source = original.clone();
    let strings = source.strings().to_vec();
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "Offset")
        .unwrap()
        .value = floats(&[100., 20., 30.]);
    let changed_donor = donor(&source, "eCBillboard_PS");
    let plan = ps::plan_layer(
        &original,
        1,
        &[Edit::Replace(changed_donor.clone())],
        &mut assets,
    )
    .unwrap();
    assert_eq!(plan.report().changes.len(), 1);
    assert_eq!(plan.report().retained_resources.len(), 1);
    assert_eq!(
        plan.report().bounds.as_ref().unwrap().local_box,
        [95., 15., 25., 105., 25., 35.]
    );
    let template = template(&original);
    let plan = ps::plan_template(&template, &[Edit::Replace(changed_donor)], &mut assets).unwrap();
    assert_eq!(plan.report().retained_resources.len(), 1);
    assert_eq!(plan.report().changes.len(), 1);
    assert!(assets.calls.is_empty());

    let new_name = intern(&mut source.archive.strings, "new-missing._xmat");
    source.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "ImageOrMaterial")
        .unwrap()
        .value = new_name.0.to_le_bytes().to_vec();
    refusal(
        &original,
        &[Edit::Replace(donor(&source, "eCBillboard_PS"))],
        "resource",
        &mut assets,
    );
    assert_eq!(assets.calls.len(), 1);
    assert!(
        ps::plan_template(
            &template,
            &[Edit::Replace(donor(&source, "eCBillboard_PS"))],
            &mut assets
        )
        .is_err()
    );
}

#[test]
fn unclassified_guids_and_template_proxies_never_become_entity_self_references() {
    for ty in [
        "bCGuid",
        "eCTemplateEntityProxy",
        "bTObjArray<class eCTemplateEntityProxy>",
    ] {
        let mut source = layer(&["eCIlluminated_PS"]);
        let guid = source.entities()[1].id.guid;
        let value = if ty == "bCGuid" {
            [guid.to_vec(), vec![1, 0, 0, 0]].concat()
        } else {
            let proxy = [vec![1, 0, 1], guid.to_vec(), 77u32.to_le_bytes().to_vec()].concat();
            if ty.starts_with("bTObjArray") {
                [vec![1, 1, 0, 0, 0], proxy].concat()
            } else {
                proxy
            }
        };
        let p = prop(&mut source.archive.strings, "NonEntity", ty, value);
        source.context_mut().unwrap().entities[1].property_sets[0]
            .object
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .push(p);
        let before = source.write();
        // Template proxies have a reviewed schema but need the project's template resolver.
        let reason = if ty == "bCGuid" {
            "reference schema not reviewed"
        } else {
            "template references need a project resolver"
        };
        refusal(
            &layer(&[]),
            &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
            reason,
            &mut Assets::default(),
        );
        assert_eq!(source.write(), before);
    }
}

#[test]
fn authored_owner_extent_is_reported_and_preserved_after_geometry_shrinks() {
    let mut original = layer(&["eCMesh_PS"]);
    let owner = &mut original.context_mut().unwrap().entities[1];
    owner.geo_box = [-999., -999., -999., 999., 999., 999.];
    owner.geo_sphere = box_sphere(owner.geo_box);
    owner.geo_sphere[0] = owner.geo_sphere[0].next_up();
    original.context_mut().unwrap().update_root_bounds();
    let d = donor(&layer(&["eCBillboard_PS"]), "eCBillboard_PS");
    let plan = ps::plan_layer(
        &original,
        1,
        &[Edit::Remove("eCMesh_PS".into()), Edit::Add(d)],
        &mut Assets::default(),
    )
    .unwrap();
    assert!(plan.report().conservative_aggregate_bounds);
    let mut changed = original.clone();
    plan.apply_layer(&mut changed).unwrap();
    assert_eq!(changed.entities()[1].local_box, [-4., -3., -2., 6., 7., 8.]);
    assert_eq!(
        changed.entities()[1].geo_box,
        original.entities()[1].geo_box
    );
    assert_eq!(changed.entities()[1].geo_sphere, original.entities()[1].geo_sphere);
    assert_ne!(changed.entities()[1].world_box, original.entities()[1].world_box);
    assert_eq!(changed.entities()[1].world_sphere, box_sphere(changed.entities()[1].world_box));
    assert_eq!(changed.entities()[1].unknown_b3, 0);
}

#[test]
fn geometry_edit_preserves_serialized_spheres_when_their_boxes_stay_equal() {
    let mut source = layer(&[]);
    let context = source.context_mut().unwrap();
    let owner = &mut context.entities[2];
    let new_local = [-4., -3., -2., 6., 7., 8.];
    owner.local_box = new_local;
    owner.world_box = transform_box(new_local, &owner.world_matrix);
    owner.world_sphere = box_sphere(owner.world_box);
    owner.world_sphere[0] = owner.world_sphere[0].next_up();
    owner.geo_box = owner.world_box;
    let child_box = owner.geo_box;
    let parent = &mut context.entities[1];
    parent.geo_box = box_union(parent.world_box, child_box);
    context.update_root_bounds();
    for entity in &mut context.entities[..3] {
        entity.geo_sphere = box_sphere(entity.geo_box);
        entity.geo_sphere[0] = entity.geo_sphere[0].next_up();
    }

    let donor = donor(&layer(&["eCBillboard_PS"]), "eCBillboard_PS");
    let plan = ps::plan_layer(&source, 2, &[Edit::Add(donor)], &mut Assets::default()).unwrap();
    assert!(!plan.report().conservative_aggregate_bounds);
    let changed = Lrent::read(plan.after_bytes()).unwrap();
    assert_ne!(plan.before_bytes(), plan.after_bytes());
    assert_eq!(changed.entities()[2].local_box, new_local);
    assert_eq!(changed.entities()[2].world_box, source.entities()[2].world_box);
    assert_eq!(changed.entities()[2].world_sphere, source.entities()[2].world_sphere);
    for (old, new) in source.entities().iter().zip(changed.entities()) {
        assert_eq!(new.geo_box, old.geo_box);
        assert_eq!(new.geo_sphere, old.geo_sphere);
    }
    assert_eq!(changed.context().unwrap().context_box, source.context().unwrap().context_box);
    assert_eq!(changed.write(), plan.after_bytes());
}

#[test]
fn geometry_edit_narrows_owner_parent_and_root_with_native_sphere_rounding() {
    let mut source = layer(&[]);
    let context = source.context_mut().unwrap();
    let old_box = [-199., -10., -10., 199., 10., 10.];
    let owner = &mut context.entities[2];
    owner.local_matrix = quat_matrix([0., 0., 0., 1.], [-10., 0., 0.]);
    owner.world_matrix = risen_formats::lrent::IDENTITY;
    owner.local_box = old_box;
    owner.world_box = old_box;
    owner.world_sphere = box_sphere(old_box);
    owner.geo_box = old_box;
    owner.geo_sphere = owner.world_sphere;
    context.entities[1].geo_box = old_box;
    context.entities[1].geo_sphere = box_sphere(old_box);
    context.update_root_bounds();

    let left = (-101.0_f32).next_down();
    let bounds = [left, -3., -2., 31., 7., 8.];
    let mut strip = layer(&["eCStrip_PS"]);
    let properties = &mut strip.context_mut().unwrap().entities[1].property_sets[0]
        .object.body.as_mut().unwrap().props.list;
    properties[0].value = floats(&bounds[..3]);
    properties[1].value = floats(&bounds[3..]);
    let edit = Edit::Add(donor(&strip, "eCStrip_PS"));
    let plan = ps::plan_layer(&source, 2, &[edit], &mut Assets::default()).unwrap();
    assert!(!plan.report().conservative_aggregate_bounds);
    let changed = Lrent::read(plan.after_bytes()).unwrap();
    let expected_center = (-35.0_f32).next_down().to_bits();
    assert_ne!(box_sphere(bounds)[1].to_bits(), expected_center);
    let owner = &changed.entities()[2];
    assert_eq!(owner.world_box, bounds);
    assert_eq!(owner.world_sphere[1].to_bits(), expected_center);
    for entity in &changed.entities()[..3] {
        assert_eq!(entity.geo_box, bounds);
        assert_eq!(entity.geo_sphere[1].to_bits(), expected_center);
    }
    assert_eq!(changed.context().unwrap().context_box, Some(bounds));
    assert_eq!(changed.write(), plan.after_bytes());
}

#[test]
fn geometry_edit_only_narrows_layer_boxes_explained_by_the_old_aggregate() {
    let game = ReferenceGame::new();
    let donor = donor(&layer(&["eCBillboard_PS"]), "eCBillboard_PS");
    let edits = [Edit::Remove("eCMesh_PS".into()), Edit::Add(donor)];
    for root_has_extra in [true, false] {
        let mut source = layer(&["eCMesh_PS"]);
        let context = source.context_mut().unwrap();
        let child_bounds = context.entities[2].geo_box;
        let owner = &mut context.entities[1];
        owner.local_box = [-5., -3., -8., 100., 200., 15.];
        owner.world_box = transform_box(owner.local_box, &owner.world_matrix);
        owner.world_sphere = box_sphere(owner.world_box);
        owner.geo_box = box_union(owner.world_box, child_bounds);
        owner.geo_sphere = box_sphere(owner.geo_box);
        context.update_root_bounds();
        if root_has_extra {
            let root = &mut context.entities[0];
            root.geo_box[0] = -250.;
            root.geo_sphere = box_sphere(root.geo_box);
        } else {
            context.context_box.as_mut().unwrap()[4] = 400.;
        }

        let before = source.write();
        let plan = ps::plan_layer(&source, 1, &edits, &mut Assets::default()).unwrap();
        assert!(plan.report().conservative_aggregate_bounds);
        assert_eq!(source.write(), before);
        let changed = Lrent::read(plan.after_bytes()).unwrap();
        let result = changed.context().unwrap();
        let original = source.context().unwrap();
        let derived = result.computed_root_bounds().0;
        assert_eq!(derived, [-101., -3., -2., 31., 7., 8.]);
        if root_has_extra {
            assert_eq!(result.entities[0].geo_box, original.entities[0].geo_box);
            assert_eq!(result.entities[0].geo_sphere, original.entities[0].geo_sphere);
            assert_eq!(result.context_box, Some(derived));
        } else {
            assert_eq!(result.entities[0].geo_box, derived);
            assert_eq!(result.entities[0].geo_sphere, box_sphere(derived));
            assert_eq!(result.context_box, original.context_box);
        }

        let path = game.write("aggregate", &source);
        let vfs = GameVfs::open(&game.0).unwrap();
        let target = Target::file(&vfs, &path, &before);
        let stage = game.0.join("risen-mods/stage/aggregate.lrent");
        let saved = plan.save_plan(&target, Some(&stage)).unwrap().apply().unwrap();
        assert_eq!(std::fs::read(&stage).unwrap(), plan.after_bytes());
        assert_eq!(changed.write(), plan.after_bytes());
        risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert!(!stage.exists());
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}

#[test]
fn geometry_edit_reports_when_a_save_covers_previously_visible_extents() {
    let mut source = layer(&[]);
    let without_extra_extents = source.clone();
    let context = source.context_mut().unwrap();
    let owner = &mut context.entities[1];
    owner.geo_box[1] = -2.;
    owner.geo_box[5] = 2.;
    owner.geo_sphere = box_sphere(owner.geo_box);
    context.update_root_bounds();
    context.entities[0].geo_box[1] = -2.5;
    context.entities[0].geo_sphere = box_sphere(context.entities[0].geo_box);
    context.context_box.as_mut().unwrap()[4] = 3.;

    let edits = [Edit::Add(donor(&layer(&["eCBillboard_PS"]), "eCBillboard_PS"))];
    let plan = ps::plan_layer(&source, 1, &edits, &mut Assets::default()).unwrap();
    assert!(!plan.report().conservative_aggregate_bounds);
    assert!(plan.report().covered_aggregate_bounds);
    let comparison = ps::plan_layer(&without_extra_extents, 1, &edits, &mut Assets::default()).unwrap();
    assert!(!comparison.report().covered_aggregate_bounds);
    assert_ne!(comparison.before_bytes(), plan.before_bytes());
    assert_eq!(comparison.after_bytes(), plan.after_bytes());

    let mut incomplete_union = without_extra_extents;
    incomplete_union.context_mut().unwrap().entities[3].geo_box[1] = f32::NAN;
    let incomplete = ps::plan_layer(&incomplete_union, 1, &edits, &mut Assets::default()).unwrap();
    assert!(!incomplete.report().covered_aggregate_bounds);

    let game = ReferenceGame::new();
    let path = game.write("covered-bounds", &source);
    let vfs = GameVfs::open(&game.0).unwrap();
    let target = Target::file(&vfs, &path, plan.before_bytes());
    let stage = game.0.join("risen-mods/stage/covered-bounds.lrent");
    let grown = plan.save_plan(&target, Some(&stage)).unwrap().apply().unwrap();
    let saved_bytes = std::fs::read(&stage).unwrap();
    let after = Lrent::read(&saved_bytes).unwrap();
    let owner = &after.entities()[1];
    assert_eq!(owner.geo_box, box_union(owner.world_box, after.entities()[2].geo_box));
    let context = after.context().unwrap();
    let root_box = context.computed_root_bounds().0;
    assert_eq!(root_box, [-101., -3., -2., 31., 7., 8.]);
    assert_eq!(context.entities[0].geo_box, root_box);
    assert_eq!(context.context_box, Some(root_box));
    assert_eq!(after.write(), plan.after_bytes());

    let mut smaller = layer(&["eCBillboard_PS"]);
    let billboard = &mut smaller.context_mut().unwrap().entities[1].property_sets[0].object;
    billboard.body.as_mut().unwrap().props.list[0].value = floats(&[1., 0.]);
    let edits = [Edit::Replace(donor(&smaller, "eCBillboard_PS"))];
    let plan = ps::plan_layer(&after, 1, &edits, &mut Assets::default()).unwrap();
    assert!(!plan.report().conservative_aggregate_bounds);
    assert!(!plan.report().covered_aggregate_bounds);
    let target = Target::file(&vfs, &stage, &saved_bytes);
    let shrunk = plan.save_plan(&target, None).unwrap().apply().unwrap();
    let final_bytes = std::fs::read(&stage).unwrap();
    let final_layer = Lrent::read(&final_bytes).unwrap();
    let result = final_layer.context().unwrap();
    assert_eq!(result.entities[1].geo_box[1], -1.);
    assert_eq!(result.entities[0].geo_box[1], -1.);
    assert_eq!(result.context_box.unwrap()[4], 2.5);
    assert_eq!(final_layer.write(), final_bytes);

    risen_formats::project::restore_documents(&shrunk.backup.unwrap(), false).unwrap();
    assert_eq!(std::fs::read(&stage).unwrap(), saved_bytes);
    risen_formats::project::restore_documents(&grown.backup.unwrap(), false).unwrap();
    assert!(!stage.exists());
    assert_eq!(std::fs::read(path).unwrap(), source.write());
}

#[test]
fn missing_masked_bounds_nonfinite_and_overflow_refuse_atomically() {
    let target = layer(&[]);
    let mesh = donor(&layer(&["eCMesh_PS"]), "eCMesh_PS");
    refusal(
        &target,
        &[Edit::Add(mesh.clone())],
        "exact bounds",
        &mut Assets {
            missing: true,
            ..Default::default()
        },
    );
    refusal(
        &target,
        &[Edit::Add(mesh)],
        "overflow",
        &mut Assets {
            huge: true,
            ..Default::default()
        },
    );
    let mut malformed = layer(&["eCDecal_PS"]);
    malformed.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .remove(0);
    refusal(
        &layer(&["eCMesh_PS"]),
        &[Edit::Add(donor(&malformed, "eCDecal_PS"))],
        "Size",
        &mut Assets::default(),
    );
    let mut negative = layer(&["eCBillboard_PS"]);
    negative.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[0]
        .value = floats(&[-1., 5.]);
    refusal(
        &target,
        &[Edit::Add(donor(&negative, "eCBillboard_PS"))],
        "nonnegative",
        &mut Assets::default(),
    );
}

#[test]
fn protected_dependencies_duplicate_intents_and_late_failures_do_not_change_input() {
    let mesh = donor(&layer(&["eCMesh_PS"]), "eCMesh_PS");
    let illum = donor(&layer(&["eCIlluminated_PS"]), "eCIlluminated_PS");
    for peer in [
        "gCNPC_PS",
        "gCNavigation_PS",
        "eCRigidBody_PS",
        "eCMover_PS",
    ] {
        refusal(
            &layer(&[peer]),
            &[Edit::Add(illum.clone())],
            "dependencies",
            &mut Assets::default(),
        );
    }
    refusal(
        &layer(&["gCCollisionCircle_PS"]),
        &[Edit::Add(mesh.clone())],
        "collision-circle",
        &mut Assets::default(),
    );
    refusal(
        &layer(&[]),
        &[Edit::Add(illum.clone()), Edit::Add(mesh.clone())],
        "resource",
        &mut Assets {
            fail: true,
            ..Default::default()
        },
    );
    refusal(
        &layer(&[]),
        &[Edit::Add(illum.clone()), Edit::Add(illum.clone())],
        "multiple edits",
        &mut Assets::default(),
    );
    refusal(
        &layer(&[]),
        &[Edit::Replace(illum.clone())],
        "missing",
        &mut Assets::default(),
    );
    refusal(
        &layer(&["eCIlluminated_PS"]),
        &[Edit::Add(illum)],
        "already exists",
        &mut Assets::default(),
    );
    refusal(
        &layer(&[]),
        &[Edit::Remove("gCGameScript_PS".into())],
        "not reviewed",
        &mut Assets::default(),
    );
    let mut duplicate = layer(&["eCRigidBody_PS", "eCRigidBodyBase_PS"]);
    refusal(&duplicate, &[], "duplicate native", &mut Assets::default());
    duplicate.context_mut().unwrap().entities[1].property_sets[0].unknown += 1;
    refusal(
        &duplicate,
        &[],
        "wrapper class version",
        &mut Assets::default(),
    );
}

#[test]
fn unreadable_donors_and_string_table_overflow_are_refused() {
    for case in 0..5 {
        let mut source = layer(&["eCIlluminated_PS"]);
        match case {
            0 => {
                source.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .data = ClassData::Raw(vec![12, 0])
            }
            1 => source.archive.strings[0] = "invalid\0text".into(), // reference it explicitly below
            2 => {
                let props = &mut source.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list;
                props.push(props[0].clone());
            }
            3 => {
                source.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[0]
                    .value = vec![1]
            }
            4 => {
                source.context_mut().unwrap().entities[1].property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[0]
                    .name = StrRef(65535)
            }
            _ => unreachable!(),
        }
        if case == 1 {
            source.context_mut().unwrap().entities[1].property_sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list[0]
                .name = StrRef(0);
        }
        assert!(
            Donor::from_layer(&source, 1, "eCIlluminated_PS").is_err(),
            "case {case}"
        );
    }
    let mut target = layer(&[]);
    target.archive.strings.resize(65536, "filler".into());
    refusal(
        &target,
        &[Edit::Add(donor(
            &layer(&["eCIlluminated_PS"]),
            "eCIlluminated_PS",
        ))],
        "string",
        &mut Assets::default(),
    );
}

#[test]
fn templates_keep_outer_class_indices_versions_and_support_both_donor_directions() {
    let mut t = template(&layer(&["eCIlluminated_PS"]));
    t.archive.strings.push("eCIlluminated_PS".into());
    t.entities[1].sets[0].class = StrRef((t.strings().len() - 1) as u16);
    t.entities[1].sets[0].magic = 0xABCD1234;
    let original = t.write();
    let d = Donor::from_template(&t, 1, "eCIlluminated_PS").unwrap();
    let mut assets = Assets::default();
    ps::plan_template(&t, &[Edit::Replace(d.clone())], &mut assets)
        .unwrap()
        .apply_template(&mut t)
        .unwrap();
    assert_eq!(original, t.write());
    ps::plan_template(&t, &[Edit::Remove("eCIlluminated_PS".into())], &mut assets)
        .unwrap()
        .apply_template(&mut t)
        .unwrap();
    ps::plan_template(&t, &[Edit::Add(d.clone())], &mut assets)
        .unwrap()
        .apply_template(&mut t)
        .unwrap();
    assert_eq!(original, t.write());
    ps::plan_layer(&layer(&[]), 1, &[Edit::Add(d)], &mut assets).unwrap();
    let empty = template(&layer(&[]));
    ps::plan_template(
        &empty,
        &[Edit::Add(donor(&layer(&["eCMesh_PS"]), "eCMesh_PS"))],
        &mut assets,
    )
    .unwrap();
    t.entities.push(t.entities[0].clone());
    assert!(ps::plan_template(&t, &[], &mut assets).is_err());
    assert!(Donor::from_template(&t, 1, "eCIlluminated_PS").is_err());
}

#[test]
fn stale_wrong_kind_root_and_invalid_graph_are_refused() {
    let l = layer(&["eCIlluminated_PS"]);
    let mut assets = Assets::default();
    let edits = [Edit::Remove("eCIlluminated_PS".into())];
    let p = ps::plan_layer(&l, 1, &edits, &mut assets).unwrap();
    let mut stale = l.clone();
    stale.context_mut().unwrap().entities[2].data_changed += 1;
    let bytes = stale.write();
    assert!(p.apply_layer(&mut stale).is_err());
    assert_eq!(bytes, stale.write());
    let p = ps::plan_layer(&l, 1, &edits, &mut assets).unwrap();
    let mut t = template(&l);
    let bytes = t.write();
    assert!(p.apply_template(&mut t).is_err());
    assert_eq!(bytes, t.write());
    assert!(ps::plan_layer(&l, 0, &[], &mut assets).is_err());
    let mut l = l;
    l.context_mut().unwrap().hierarchy.insert(0, (3, 1));
    refusal(&l, &edits, "parent", &mut assets);
}

#[test]
fn collision_adaptation_is_a_hard_dependency_even_with_an_exact_mesh() {
    let mut l = layer(&[]);
    let strings = &mut l.archive.strings;
    let mut raw = Writer::default();
    raw.u16(74);
    raw.bytes(&[0; 60]);
    raw.u16(1);
    raw.f32s(&[-1., -2., -3., 1., 2., 3.]);
    raw.f32s(&[0.; 3]);
    let props = vec![
        prop(
            strings,
            "ShapeType",
            "bTPropertyContainer<enum eECollisionShapeType>",
            [1u16.to_le_bytes().to_vec(), 3u32.to_le_bytes().to_vec()].concat(),
        ),
        prop(strings, "AdaptToAABB", "bool", vec![1]),
    ];
    let shape = object(
        strings,
        "eCCollisionShape",
        74,
        ClassData::Raw(raw.buf),
        props,
    );
    let mut data = Writer::default();
    data.u16(64);
    data.u32(1);
    shape.write(&mut data);
    let object = object(
        strings,
        "eCCollisionShape_PS",
        64,
        ClassData::Raw(data.buf),
        Vec::new(),
    );
    l.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 64,
            magic: 0xDEADC0DE,
            object,
        });
    refusal(
        &l,
        &[Edit::Add(donor(&layer(&["eCMesh_PS"]), "eCMesh_PS"))],
        "adaptation",
        &mut Assets::default(),
    );
}

#[test]
fn collider_metadata_rejects_duplicate_modes_and_accepts_explicit_static_shapes() {
    for duplicate in [false, true] {
        let mut l = layer(&[]);
        let strings = &mut l.archive.strings;
        let mut raw = Writer::default();
        raw.u16(74);
        raw.bytes(&[0; 60]);
        raw.u16(1);
        raw.f32s(&[-1., -2., -3., 1., 2., 3.]);
        raw.f32s(&[0.; 3]);
        let mode = prop(
            strings,
            "ShapeAABBAdaptMode",
            "bTPropertyContainer<enum eEShapeAABBAdaptMode>",
            [1u16.to_le_bytes().to_vec(), 0u32.to_le_bytes().to_vec()].concat(),
        );
        let mut props = vec![
            prop(
                strings,
                "ShapeType",
                "bTPropertyContainer<enum eECollisionShapeType>",
                [1u16.to_le_bytes().to_vec(), 3u32.to_le_bytes().to_vec()].concat(),
            ),
            prop(strings, "AdaptToAABB", "bool", vec![0]),
            prop(strings, "OverrideEntityAABB", "bool", vec![0]),
            mode.clone(),
        ];
        if duplicate {
            props.push(mode);
        }
        let shape = object(
            strings,
            "eCCollisionShape",
            74,
            ClassData::Raw(raw.buf),
            props,
        );
        let mut raw = Writer::default();
        raw.u16(64);
        raw.u32(1);
        shape.write(&mut raw);
        let object = object(
            strings,
            "eCCollisionShape_PS",
            64,
            ClassData::Raw(raw.buf),
            Vec::new(),
        );
        l.context_mut().unwrap().entities[1]
            .property_sets
            .push(EntityPropertySet {
                unknown: 64,
                magic: 0xDEADC0DE,
                object,
            });
        let edits = [Edit::Add(donor(&layer(&["eCMesh_PS"]), "eCMesh_PS"))];
        if duplicate {
            refusal(
                &l,
                &edits,
                "duplicate property ShapeAABBAdaptMode",
                &mut Assets::default(),
            );
        } else {
            let p = ps::plan_layer(&l, 1, &edits, &mut Assets::default()).unwrap();
            assert_eq!(
                p.report().bounds.as_ref().unwrap().local_box,
                [-4., -5., -6., 4., 5., 6.]
            );
            let mut billboard = layer(&["eCBillboard_PS"]);
            let editor = prop(&mut billboard.archive.strings, "EditorBillboard", "bool", vec![1]);
            billboard.context_mut().unwrap().entities[1].property_sets[0]
                .object.body.as_mut().unwrap().props.list.push(editor);
            let edit = Edit::Add(donor(&billboard, "eCBillboard_PS"));
            // A native nonvisual billboard leaves the owner-dependent collider scale branch.
            refusal(&l, &[edit.clone()], "exact bounds", &mut Assets::default());
            let t = template(&l);
            let before = t.write();
            let error = ps::plan_template(&t, &[edit], &mut Assets::default()).unwrap_err();
            assert!(error.contains("exact bounds"), "{error}");
            assert_eq!(t.write(), before);
        }
    }
}

#[test]
fn structural_save_uses_document_baseline_backup_and_guarded_restore() {
    let directory = std::env::temp_dir().join(format!(
        "risen-sets-{}",
        risen_formats::props::format_guid(&new_guid(), true)
    ));
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    std::fs::write(
        directory.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n",
    )
    .unwrap();
    let vfs = GameVfs::open(&directory).unwrap();
    let l = layer(&["eCIlluminated_PS"]);
    let bytes = l.write();
    let path = directory.join("risen-mods/build/scratch.lrent");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let target = Target::file(&vfs, &path, &bytes);
    let p = ps::plan_layer(
        &l,
        1,
        &[Edit::Remove("eCIlluminated_PS".into())],
        &mut Assets::default(),
    )
    .unwrap();
    assert!(
        p.save_plan(&Target::file(&vfs, &path, b"different input"), None)
            .is_err()
    );
    let save = p.save_plan(&target, None).unwrap().apply().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), p.after_bytes());
    let backup = save.backup.unwrap();
    let mut later = l.clone();
    later.context_mut().unwrap().entities[2].data_changed += 1;
    std::fs::write(&path, later.write()).unwrap();
    assert!(risen_formats::project::restore_documents(&backup, false).is_err());
    std::fs::write(&path, p.after_bytes()).unwrap();
    risen_formats::project::restore_documents(&backup, false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let save = p.save_plan(&target, None).unwrap();
    std::fs::write(&path, p.after_bytes()).unwrap();
    assert!(save.apply().is_err());
    // Verify the absolute deletion target before cleanup; it is a unique direct child of temp.
    let resolved = std::fs::canonicalize(&directory).unwrap();
    assert_eq!(
        resolved.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-sets-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}

#[test]
fn packed_source_identity_is_checked_even_without_a_loose_baseline() {
    let dir = std::env::temp_dir().join(format!(
        "risen-sets-packed-{}",
        risen_formats::props::format_guid(&new_guid(), true)
    ));
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::create_dir_all(dir.join("data/common")).unwrap();
    std::fs::write(
        dir.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\n",
    )
    .unwrap();
    let l = layer(&["eCIlluminated_PS"]);
    let bytes = l.write();
    let name = b"source.lrent";
    let mut d = Writer::default();
    d.u32(0);
    d.u64(0);
    d.u64(0);
    d.u64(0);
    d.u32(16);
    d.u32(1);
    d.u32(0);
    d.u32(name.len() as u32);
    d.bytes(name);
    d.u8(0);
    d.u64(48);
    d.u64(0);
    d.u64(0);
    d.u64(0);
    d.u32(0);
    d.u32(0);
    d.u32(0);
    d.u32(bytes.len() as u32);
    d.u32(bytes.len() as u32);
    let mut packed = Writer::default();
    packed.u32(1);
    packed.bytes(b"G3V0");
    packed.u64(0);
    packed.u32(0);
    packed.u32(0);
    packed.u64(48);
    packed.u64(48 + bytes.len() as u64);
    packed.u64(48 + bytes.len() as u64 + d.buf.len() as u64);
    packed.bytes(&bytes);
    packed.bytes(&d.buf);
    let pak = dir.join("data/common/projects.pak");
    std::fs::write(&pak, &packed.buf).unwrap();
    let vfs = GameVfs::open(&dir).unwrap();
    let entry = vfs.find("data/common/projects", "source.lrent").unwrap();
    let p = ps::plan_layer(
        &l,
        1,
        &[Edit::Remove("eCIlluminated_PS".into())],
        &mut Assets::default(),
    )
    .unwrap();
    let wrong = Target::mounted(&vfs, entry, b"different packed document").unwrap();
    assert!(p.save_plan(&wrong, None).is_err());
    assert!(!entry.loose.exists());
    let target = Target::mounted(&vfs, entry, &vfs.read(entry).unwrap()).unwrap();
    let report = p.save_plan(&target, None).unwrap().apply().unwrap();
    assert_eq!(std::fs::read(&entry.loose).unwrap(), p.after_bytes());
    risen_formats::project::restore_documents(&report.backup.unwrap(), false).unwrap();
    assert!(!entry.loose.exists());
    assert_eq!(std::fs::read(pak).unwrap(), packed.buf);
    let resolved = std::fs::canonicalize(dir).unwrap();
    assert_eq!(
        resolved.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-sets-packed-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}

fn proxy_bytes(id: PropertyId) -> Vec<u8> {
    [
        vec![1, 0, 1],
        id.guid.to_vec(),
        id.extra.to_le_bytes().to_vec(),
    ]
    .concat()
}
fn add_reference(l: &mut Lrent, name: &str, ty: &str, bytes: Vec<u8>) {
    let p = prop(&mut l.archive.strings, name, ty, bytes);
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(p);
}
fn entity_key(id: PropertyId) -> risen_formats::references::Key {
    risen_formats::references::Key {
        namespace: risen_formats::references::Namespace::Entity,
        guid: id.guid,
    }
}

#[test]
fn reference_graph_separates_namespaces_and_locates_cross_document_incoming_refs() {
    use risen_formats::references::{Builder, Key, Namespace, Resolution};
    let mut a = layer(&["eCIlluminated_PS"]);
    let b = layer(&["eCIlluminated_PS"]);
    let t = template(&layer(&["eCIlluminated_PS"]));
    let id = b.entities()[1].id;
    add_reference(&mut a, "WorldTarget", "eCEntityProxy", proxy_bytes(id));
    add_reference(
        &mut a,
        "TemplateTarget",
        "eCTemplateEntityProxy",
        proxy_bytes(t.entities[1].id),
    );
    let before = a.write();
    let mut builder = Builder::new();
    builder.add_layer("world/A.lrent", &a).unwrap();
    builder.add_layer("world/B.lrent", &b).unwrap();
    builder.add_template("templates/B.tple", &t).unwrap();
    let graph = builder.finish();
    assert!(matches!(
        graph.resolve(entity_key(id)),
        Resolution::Unique(_)
    ));
    assert!(matches!(
        graph.resolve(Key {
            namespace: Namespace::Template,
            guid: t.entities[1].id.guid
        }),
        Resolution::Unique(_)
    ));
    let incoming: Vec<_> = graph.incoming(entity_key(id)).collect();
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].source.document, "world/a.lrent");
    assert_eq!(incoming[0].source.entity, Some(1));
    assert!(incoming[0].source.field.ends_with(":WorldTarget"));
    assert_eq!(incoming[0].extra, id.extra);
    assert!(graph.gaps().is_empty(), "{:?}", graph.gaps());
    assert_eq!(
        graph
            .nodes()
            .filter(|n| n.key.namespace == Namespace::Template)
            .count(),
        2
    );
    graph.verify_layer("WORLD\\A.LRENT", &a).unwrap();
    let mut stale = a.clone();
    stale.context_mut().unwrap().entities[1].enabled = 0;
    assert!(graph.verify_layer("world/a.lrent", &stale).is_err());
    assert!(graph.verify_layer("world/b.lrent", &a).is_err());
    assert_eq!(a.write(), before);
}

#[test]
fn raw_party_inventory_and_nested_values_share_reference_layouts_without_byte_searches() {
    use risen_formats::references::{Builder, Key, Namespace};
    let mut a = layer(&["eCIlluminated_PS"]);
    let b = layer(&[]);
    let t = template(&layer(&[]));
    let id = b.entities()[1].id;
    let name = intern(&mut a.archive.strings, "party");
    let raw = [
        3u16.to_le_bytes().to_vec(),
        name.0.to_le_bytes().to_vec(),
        vec![0],
        proxy_bytes(id),
    ]
    .concat();
    let party = object(
        &mut a.archive.strings,
        "gCParty_PS",
        1,
        ClassData::Raw(raw),
        vec![],
    );
    a.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object: party,
        });

    let template_ref = prop(
        &mut a.archive.strings,
        "Template",
        "eCTemplateEntityProxy",
        proxy_bytes(t.entities[1].id),
    );
    let mut payload = Writer::default();
    Properties {
        version: 201,
        list: vec![template_ref],
    }
    .write(&mut payload);
    payload.u16(1);
    let mut inventory = Writer::default();
    inventory.bytes(&[1, 0, 0, 0, 0]);
    inventory.u32(1);
    inventory.u16(1);
    inventory.u32(payload.buf.len() as u32);
    inventory.bytes(&payload.buf);
    inventory.u16(2);
    inventory.u8(0);
    let inventory = object(
        &mut a.archive.strings,
        "gCInventory_PS",
        1,
        ClassData::Raw(inventory.buf),
        vec![],
    );
    a.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object: inventory,
        });

    let inner = prop(
        &mut a.archive.strings,
        "Target",
        "eCEntityProxy",
        proxy_bytes(id),
    );
    let mut payload = Writer::default();
    Properties {
        version: 201,
        list: vec![inner],
    }
    .write(&mut payload);
    payload.u16(1);
    let mut nested = Writer::default();
    nested.u16(1);
    nested.u32(payload.buf.len() as u32);
    nested.bytes(&payload.buf);
    add_reference(&mut a, "Slot", "gCInteractionSlot", nested.buf);
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    builder.add_template("b.tple", &t).unwrap();
    let graph = builder.finish();
    assert!(graph.gaps().is_empty(), "{:?}", graph.gaps());
    let incoming: Vec<_> = graph.incoming(entity_key(id)).collect();
    assert_eq!(incoming.len(), 2);
    assert!(
        incoming
            .iter()
            .any(|r| r.source.field.ends_with("gCParty_PS/class_data/+0x8"))
    );
    assert!(
        incoming
            .iter()
            .any(|r| r.source.field.ends_with("Slot/Target"))
    );
    let template_incoming: Vec<_> = graph
        .incoming(Key {
            namespace: Namespace::Template,
            guid: t.entities[1].id.guid,
        })
        .collect();
    assert_eq!(template_incoming.len(), 1);
    assert!(
        template_incoming[0]
            .source
            .field
            .contains("gCInventory_PS/class_data/+0x")
    );
}

#[test]
fn graph_preserves_ambiguities_unknown_guid_schemas_and_incomplete_coverage() {
    use risen_formats::references::{Builder, Resolution};
    let mut a = layer(&["eCIlluminated_PS"]);
    let mut b = layer(&[]);
    let id = a.entities()[1].id;
    b.context_mut().unwrap().entities[1].id = id;
    add_reference(
        &mut a,
        "Guid",
        "bCGuid",
        [id.guid.to_vec(), vec![1, 0, 0, 0]].concat(),
    );
    let unknown = object(
        &mut a.archive.strings,
        "eCFuture_PS",
        1,
        ClassData::Raw(id.guid.to_vec()),
        vec![],
    );
    a.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            object: unknown,
            magic: 0xDEADC0DE,
        });
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    assert!(builder.add_layer("A.LRENT", &a).is_err());
    assert!(builder.add_layer("../a.lrent", &a).is_err());
    builder.add_layer("b.lrent", &b).unwrap();
    let graph = builder.finish();
    assert!(
        matches!(graph.resolve(entity_key(id)), Resolution::Ambiguous(nodes) if nodes.len() == 2)
    );
    assert_eq!(graph.duplicates().count(), 1);
    assert!(!graph.unique_entity_guids().any(|guid| guid == id.guid));
    assert_eq!(graph.gaps().len(), 2);
    assert!(
        graph
            .gaps()
            .iter()
            .any(|g| g.possible_guid == Some(id.guid))
    );
    assert_eq!(graph.references().len(), 0); // GUID-looking lighting/raw bytes are not edges.
    let assessment = graph.assess_removal(&[entity_key(b.entities()[2].id)].into());
    assert!(assessment.incoming.is_empty());
    assert!(assessment.require_clear_guid_graph().is_err());
}

#[test]
fn removal_assessment_excludes_removed_owners_but_keeps_retained_incoming_refs() {
    use risen_formats::references::Builder;
    let mut a = layer(&["eCIlluminated_PS"]);
    let mut b = layer(&["eCIlluminated_PS"]);
    add_reference(
        &mut a,
        "B",
        "eCEntityProxy",
        proxy_bytes(b.entities()[1].id),
    );
    add_reference(
        &mut b,
        "A",
        "eCEntityProxy",
        proxy_bytes(a.entities()[1].id),
    );
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    let graph = builder.finish();
    let one = graph.assess_removal(&[entity_key(a.entities()[1].id)].into());
    assert_eq!(one.incoming.len(), 1);
    assert!(one.require_clear_guid_graph().is_err());
    graph
        .assess_removal(
            &[
                entity_key(a.entities()[1].id),
                entity_key(b.entities()[1].id),
            ]
            .into(),
        )
        .require_clear_guid_graph()
        .unwrap();
    assert!(
        graph
            .assess_removal(
                &[entity_key(PropertyId {
                    guid: [0x77; 16],
                    extra: 0
                })]
                .into()
            )
            .require_clear_guid_graph()
            .is_err()
    );
}

#[test]
fn generic_entity_proxies_resolve_templates_and_ambiguity_never_prefers_world_entities() {
    use risen_formats::references::{Builder, Key, Namespace, Resolution};
    let mut a = layer(&["eCIlluminated_PS"]);
    let t = template(&layer(&[]));
    let id = t.entities[1].id;
    add_reference(&mut a, "TemplateAsEntity", "eCEntityProxy", proxy_bytes(id));
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_template("t.tple", &t).unwrap();
    let graph = builder.finish();
    let key = Key {
        namespace: Namespace::Template,
        guid: id.guid,
    };
    assert!(matches!(graph.resolve(entity_key(id)), Resolution::Unique(n) if n.key == key));
    assert_eq!(graph.incoming(key).count(), 1);
    assert!(
        graph
            .assess_removal(&[key].into())
            .require_clear_guid_graph()
            .is_err()
    );
    assert!(!graph.unique_entity_guids().any(|guid| guid == id.guid));

    let mut b = layer(&[]);
    b.context_mut().unwrap().entities[1].id = id;
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    builder.add_template("t.tple", &t).unwrap();
    let graph = builder.finish();
    assert!(matches!(graph.resolve(entity_key(id)), Resolution::Ambiguous(n) if n.len() == 2));
    assert!(matches!(graph.resolve(key), Resolution::Unique(_)));
    assert_eq!(graph.unresolved().count(), 1);
    assert!(!graph.unique_entity_guids().any(|guid| guid == id.guid));
}

#[test]
fn reference_arrays_and_entity_names_are_traversed_separately() {
    use risen_formats::references::Builder;
    let mut a = layer(&["eCIlluminated_PS"]);
    let b = layer(&[]);
    let id = b.entities()[1].id;
    let inner = prop(
        &mut a.archive.strings,
        "Target",
        "eCEntityProxy",
        proxy_bytes(id),
    );
    let accessor = object(
        &mut a.archive.strings,
        "gCStateGraphEventFilterScript",
        1,
        ClassData::Raw(vec![1, 0]),
        vec![inner],
    );
    let mut array = Writer::default();
    array.u32(1);
    accessor.write(&mut array);
    add_reference(
        &mut a,
        "Filters",
        "bTRefPropertyArray<class gCStateGraphEventFilter *>",
        array.buf,
    );
    let name = intern(&mut a.archive.strings, "OtherEntity");
    add_reference(
        &mut a,
        "NameTarget",
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    let graph = builder.finish();
    let incoming: Vec<_> = graph.incoming(entity_key(id)).collect();
    assert_eq!(incoming.len(), 1);
    assert!(incoming[0].source.field.ends_with("Filters/[0]/Target"));
    assert!(graph.gaps().is_empty());
    assert_eq!(graph.name_references().len(), 1);
    assert_eq!(graph.name_references()[0].name, "OtherEntity");
    assert_eq!(graph.unresolved_names().count(), 1);
}

#[test]
fn entity_names_are_exact_and_incoming_names_block_removal_without_first_match_selection() {
    use risen_formats::references::{Builder, Resolution};
    let mut a = layer(&["eCIlluminated_PS"]);
    let mut b = layer(&[]);
    let target_name = intern(&mut b.archive.strings, "Héro");
    b.context_mut().unwrap().entities[1].name = target_name;
    let name = intern(&mut a.archive.strings, "Héro");
    add_reference(
        &mut a,
        "NamedTarget",
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    let graph = builder.finish();
    assert!(
        matches!(graph.resolve_name("Héro"), Resolution::Unique(node) if node.key == entity_key(b.entities()[1].id))
    );
    assert!(matches!(graph.resolve_name("héro"), Resolution::Missing));
    assert_eq!(graph.unresolved_names().count(), 0);
    assert_eq!(
        graph.incoming_names(entity_key(b.entities()[1].id)).count(),
        1
    );
    let assessment = graph.assess_removal(&[entity_key(b.entities()[1].id)].into());
    assert_eq!(assessment.incoming_names.len(), 1);
    assert!(assessment.require_clear_guid_graph().is_err());
    graph
        .assess_removal(
            &[
                entity_key(a.entities()[1].id),
                entity_key(b.entities()[1].id),
            ]
            .into(),
        )
        .require_clear_guid_graph()
        .unwrap();

    let mut c = layer(&[]);
    let name = intern(&mut c.archive.strings, "Héro");
    c.context_mut().unwrap().entities[1].name = name;
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    builder.add_layer("b.lrent", &b).unwrap();
    builder.add_layer("c.lrent", &c).unwrap();
    let graph = builder.finish();
    assert!(matches!(graph.resolve_name("Héro"), Resolution::Ambiguous(nodes) if nodes.len()==2));
    assert_eq!(graph.unresolved_names().count(), 1);
    assert_eq!(
        graph.incoming_names(entity_key(c.entities()[1].id)).count(),
        1
    );
    // An audit resolver does not yet authorize adding name-based donor dependencies.
    refusal(
        &layer(&[]),
        &[Edit::Add(donor(&a, "eCIlluminated_PS"))],
        "entity-name donor dependencies",
        &mut Assets::default(),
    );
}

#[test]
fn raw_inventory_entity_names_share_string_remap_sites_and_empty_names_are_not_dependencies() {
    use risen_formats::references::Builder;
    let mut a = layer(&["eCIlluminated_PS"]);
    let name = intern(&mut a.archive.strings, "NamedTarget");
    let property = prop(
        &mut a.archive.strings,
        "Entity",
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    let mut payload = Writer::default();
    Properties {
        version: 201,
        list: vec![property],
    }
    .write(&mut payload);
    payload.u16(1);
    let mut data = Writer::default();
    data.bytes(&[1, 0, 0, 0, 0]);
    data.u32(1);
    data.u16(1);
    data.u32(payload.buf.len() as u32);
    data.bytes(&payload.buf);
    data.u16(2);
    data.u8(0);
    let inventory = object(
        &mut a.archive.strings,
        "gCInventory_PS",
        1,
        ClassData::Raw(data.buf),
        vec![],
    );
    a.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            object: inventory,
            magic: 0xDEADC0DE,
        });
    let empty = intern(&mut a.archive.strings, "");
    add_reference(
        &mut a,
        "Empty",
        "eCEntityStringProxy",
        [vec![1, 0, 1], empty.0.to_le_bytes().to_vec()].concat(),
    );
    let before = a.write();
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    let graph = builder.finish();
    assert!(graph.gaps().is_empty(), "{:?}", graph.gaps());
    assert_eq!(graph.name_references().len(), 1);
    assert!(
        graph.name_references()[0]
            .source
            .field
            .contains("gCInventory_PS/class_data/+0x")
    );
    assert_eq!(graph.name_references()[0].name, "NamedTarget");
    let last = a.strings().len() as u16 - 1;
    assert!(a.walk_strs(&mut |r| r.0 = last - r.0).is_empty());
    a.archive.strings.reverse();
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &a).unwrap();
    let remapped = builder.finish();
    assert_eq!(remapped.name_references()[0].name, "NamedTarget");
    assert!(a.walk_strs(&mut |r| r.0 = last - r.0).is_empty());
    a.archive.strings.reverse();
    assert_eq!(a.write(), before);
}

#[test]
fn invalid_entity_name_indices_are_explicit_gaps_in_layers_and_templates() {
    use risen_formats::references::Builder;
    let mut l = layer(&[]);
    l.context_mut().unwrap().entities[1].name = StrRef(u16::MAX);
    let mut t = template(&layer(&[]));
    t.entities[1].name = StrRef(u16::MAX);
    let mut builder = Builder::new();
    builder.add_layer("a.lrent", &l).unwrap();
    builder.add_template("a.tple", &t).unwrap();
    let graph = builder.finish();
    assert_eq!(
        graph
            .gaps()
            .iter()
            .filter(|g| g.reason == "invalid entity-name index")
            .count(),
        2
    );
}

struct ReferenceGame(std::path::PathBuf);
impl ReferenceGame {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "risen-reference-test-{}",
            risen_formats::props::format_guid(&new_guid(), true)
        ));
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::create_dir_all(root.join("data/common/projects/World")).unwrap();
        std::fs::write(root.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
        Self(root)
    }
    fn write(&self, name: &str, layer: &Lrent) -> std::path::PathBuf {
        let path = self
            .0
            .join(format!("data/common/projects/World/{name}.lrent"));
        std::fs::write(&path, layer.write()).unwrap();
        path
    }
    fn graph(&self) -> risen_formats::references::Index {
        risen_formats::references::Index::from_vfs(
            &GameVfs::open(&self.0).unwrap(),
            "data/common/projects/World",
        )
        .unwrap()
    }
}
impl Drop for ReferenceGame {
    fn drop(&mut self) {
        let path = std::fs::canonicalize(&self.0).unwrap();
        assert_eq!(
            path.parent().unwrap(),
            std::fs::canonicalize(std::env::temp_dir()).unwrap()
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("risen-reference-test-")
        );
        std::fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn project_reference_snapshot_detects_changed_added_and_removed_effective_documents() {
    let game = ReferenceGame::new();
    let a = layer(&[]);
    let path = game.write("a", &a);
    let graph = game.graph();
    graph.verify_vfs(&GameVfs::open(&game.0).unwrap()).unwrap();
    let mut changed = a.clone();
    changed.context_mut().unwrap().entities[1].enabled = 0;
    game.write("a", &changed);
    assert!(graph.verify_vfs(&GameVfs::open(&game.0).unwrap()).is_err());
    game.write("a", &a);
    let extra = game.write("b", &layer(&[]));
    assert!(graph.verify_vfs(&GameVfs::open(&game.0).unwrap()).is_err());
    std::fs::remove_file(extra).unwrap();
    graph.verify_vfs(&GameVfs::open(&game.0).unwrap()).unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(graph.verify_vfs(&GameVfs::open(&game.0).unwrap()).is_err());
}

#[test]
fn project_resolved_property_sets_save_and_restore_with_guarded_external_refs() {
    let game = ReferenceGame::new();
    let a = layer(&[]);
    let b = layer(&[]);
    let path = game.write("a", &a);
    game.write("b", &b);
    let mut source = layer(&["eCIlluminated_PS"]);
    add_reference(
        &mut source,
        "External",
        "eCEntityProxy",
        proxy_bytes(b.entities()[1].id),
    );
    let edits = [Edit::Add(donor(&source, "eCIlluminated_PS"))];
    assert!(ps::plan_layer(&a, 1, &edits, &mut Assets::default()).is_err());
    let graph = game.graph();
    let plan = ps::plan_layer_in_project(
        &a,
        1,
        &edits,
        &mut Assets::default(),
        &graph,
        "data/common/projects/World/a.lrent",
    )
    .unwrap();
    assert!(
        plan.report()
            .validated_entity_references
            .contains(&b.entities()[1].id.guid)
    );
    let vfs = GameVfs::open(&game.0).unwrap();
    let target = Target::file(&vfs, &path, &a.write());
    let report = plan.save_plan(&target, None).unwrap().apply().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), plan.after_bytes());
    risen_formats::project::restore_documents(&report.backup.unwrap(), false).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), a.write());
}

#[test]
fn template_proxies_resolve_against_project_templates_and_guard_the_save() {
    let game = ReferenceGame::new();
    let a = layer(&[]);
    let path = game.write("a", &a);
    let t = template(&layer(&[]));
    let tdir = game.0.join("data/common/templates");
    std::fs::create_dir_all(&tdir).unwrap();
    std::fs::write(tdir.join("t.tple"), t.write()).unwrap();
    let graph = game.graph();
    let plan_with = |ty: &str, id: PropertyId| {
        let mut source = layer(&["eCIlluminated_PS"]);
        let id = if id.guid == [0; 16] { source.entities()[1].id } else { id };
        let bytes = proxy_bytes(id);
        let bytes = if ty.starts_with("bTObjArray") { [vec![1, 1, 0, 0, 0], bytes].concat() } else { bytes };
        add_reference(&mut source, "Template", ty, bytes);
        ps::plan_layer_in_project(
            &a,
            1,
            &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
            &mut Assets::default(),
            &graph,
            "data/common/projects/World/a.lrent",
        )
    };
    let id = t.entities[1].id;
    for ty in ["eCTemplateEntityProxy", "bTObjArray<class eCTemplateEntityProxy>"] {
        let plan = plan_with(ty, id).unwrap();
        assert!(plan.report().validated_template_references.contains(&id.guid));
        assert_eq!(plan.report().rebound_references, 0);
    }
    let missing = PropertyId { guid: new_guid(), extra: 0 };
    let error = plan_with("eCTemplateEntityProxy", missing).unwrap_err();
    assert!(error.contains("unresolved template reference"), "{error}");
    let zero = PropertyId { guid: [0; 16], extra: 0 };
    let error = plan_with("eCTemplateEntityProxy", zero).unwrap_err();
    assert!(error.contains("donor-self template reference"), "{error}");
    // The template disappears after planning: the reference guard blocks the write.
    let plan = plan_with("eCTemplateEntityProxy", id).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let save = plan.save_plan(&Target::file(&vfs, &path, &a.write()), None).unwrap();
    std::fs::remove_file(tdir.join("t.tple")).unwrap();
    assert!(save.apply().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), a.write());
}

#[test]
fn project_reference_save_refuses_stale_dependencies_and_merged_target_deletion_or_duplicates() {
    for mode in [
        "changed",
        "new_document",
        "merged_removed_guid",
        "merged_duplicate_guid",
        "merged_template_collision",
    ] {
        let game = ReferenceGame::new();
        let a = layer(&[]);
        let b = layer(&[]);
        let path = game.write("a", &a);
        let bpath = game.write("b", &b);
        let mut source = layer(&["eCIlluminated_PS"]);
        add_reference(
            &mut source,
            "External",
            "eCEntityProxy",
            proxy_bytes(b.entities()[1].id),
        );
        let graph = game.graph();
        let plan = ps::plan_layer_in_project(
            &a,
            1,
            &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
            &mut Assets::default(),
            &graph,
            "data/common/projects/World/a.lrent",
        )
        .unwrap();
        let vfs = GameVfs::open(&game.0).unwrap();
        let mut save = plan
            .save_plan(&Target::file(&vfs, &path, &a.write()), None)
            .unwrap();
        match mode {
            "changed" => {
                let mut changed = b.clone();
                changed.context_mut().unwrap().entities[1].enabled = 0;
                game.write("b", &changed);
            }
            "new_document" => {
                game.write("c", &layer(&[]));
            }
            "merged_removed_guid" => {
                let mut changed = b.clone();
                changed.context_mut().unwrap().entities[1].id.guid = new_guid();
                save.merge(
                    risen_formats::document::Plan::write(
                        &game.0,
                        &bpath,
                        Some(b.write()),
                        changed.write(),
                        false,
                    )
                    .unwrap(),
                )
                .unwrap();
            }
            "merged_duplicate_guid" => {
                let mut duplicate = layer(&[]);
                duplicate.context_mut().unwrap().entities[1].id = b.entities()[1].id;
                save.merge(
                    risen_formats::document::Plan::write(
                        &game.0,
                        &game.0.join("data/common/projects/World/c.lrent"),
                        None,
                        duplicate.write(),
                        true,
                    )
                    .unwrap(),
                )
                .unwrap();
            }
            "merged_template_collision" => {
                let mut t = template(&layer(&[]));
                t.entities[1].id = b.entities()[1].id;
                save.merge(
                    risen_formats::document::Plan::write(
                        &game.0,
                        &game.0.join("data/common/templates/collision.tple"),
                        None,
                        t.write(),
                        true,
                    )
                    .unwrap(),
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        assert!(save.apply().is_err(), "{mode}");
        assert_eq!(std::fs::read(&path).unwrap(), a.write(), "{mode}");
        assert!(!game.0.join("risen-mods/backup").exists(), "{mode}");
    }
}
