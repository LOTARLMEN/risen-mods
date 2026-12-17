use risen_formats::archive::StrRef;
use risen_formats::bin_io::Writer;
use risen_formats::bounds::{object_bounds, visual_presence};
use risen_formats::collision::shapes;
use risen_formats::props::{ClassData, ObjectBody, Properties, Property, PropertyObject};

fn intern(strings: &mut Vec<String>, name: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == name) { return StrRef(i as u16); }
    strings.push(name.into()); StrRef((strings.len() - 1) as u16)
}
fn object(strings: &mut Vec<String>, class: &str, props: Vec<(&str, Vec<u8>)>, data: Vec<u8>) -> PropertyObject {
    let class = intern(strings, class); let ty = intern(strings, "raw");
    let list = props.into_iter().map(|(name, value)| Property { name: intern(strings, name), ty, version: 30, value }).collect();
    PropertyObject { version: 1, body: Some(ObjectBody { unknown1: 1, unknown2: 1, class, unknown3: 1, unknown4: 0,
        class_version: 74, unknown5: 201, props: Properties { version: 201, list }, data: ClassData::Raw(data) }) }
}
fn floats(v: &[f32]) -> Vec<u8> { v.iter().flat_map(|v| v.to_le_bytes()).collect() }
fn enumeration(v: u32) -> Vec<u8> { [1u16.to_le_bytes().to_vec(), v.to_le_bytes().to_vec()].concat() }
fn boolean(object: &mut PropertyObject, strings: &mut Vec<String>, name: &str, b: u8) {
    let name = intern(strings, name);
    let ty = intern(strings, "bool");
    object.body.as_mut().unwrap().props.list.push(Property { name, ty, version: 30, value: vec![b] });
}
fn circle(strings: &mut Vec<String>, points: &[[f32; 3]], radii: &[f32]) -> PropertyObject {
    let mut offset = vec![1];
    offset.extend_from_slice(&(points.len() as u32).to_le_bytes());
    for p in points { offset.extend(floats(p)); }
    let mut radius = vec![1];
    radius.extend_from_slice(&(radii.len() as u32).to_le_bytes());
    radius.extend(floats(radii));
    let fields = [
        ("EnabledAsObstacle", "bool", vec![0]),
        ("CircleCount", "long", (points.len() as i32).to_le_bytes().to_vec()),
        ("DefaultRadius", "float", floats(&[200.])),
        ("Offset", "bTValArray<class bCVector>", offset),
        ("Radius", "bTValArray<float>", radius),
        ("Type", "bTPropertyContainer<enum gENavObstacleType>", enumeration(0)),
        ("ZoneEntityProxies", "bTObjArray<class eCEntityProxy>", vec![1,0,0,0,0]),
    ];
    let mut result = object(strings, "gCCollisionCircle_PS", Vec::new(), vec![40,0,0,0,0,0,0,0,0,0]);
    result.body.as_mut().unwrap().class_version = 1;
    for (name, ty, value) in fields {
        let name = intern(strings, name);
        let ty = intern(strings, ty);
        result.body.as_mut().unwrap().props.list.push(Property { name, ty, version: 30, value });
    }
    result
}
fn collider(strings: &mut Vec<String>, override_bounds: bool) -> PropertyObject {
    let mut raw = Writer::default(); raw.u16(74); raw.bytes(&[0; 60]); raw.u16(1);
    raw.f32s(&[-100., -200., -300., 100., 200., 300.]); raw.f32s(&[0., 0., 0.]);
    let shape = object(strings, "eCCollisionShape", vec![("ShapeType", enumeration(3)), ("OverrideEntityAABB", vec![override_bounds as u8]),
        ("DisableCollision", vec![0]), ("DisableResponse", vec![1])], raw.buf);
    let mut raw = Writer::default(); raw.u16(64); raw.u32(1); shape.write(&mut raw);
    object(strings, "eCCollisionShape_PS", Vec::new(), raw.buf)
}

#[test]
fn visual_bounds_ignore_nonoverriding_colliders_but_include_trails() {
    let mut strings = Vec::new(); let name = intern(&mut strings, "model.xmsh");
    let mesh = object(&mut strings, "eCMesh_PS", vec![("MeshFileName", name.0.to_le_bytes().to_vec())], Vec::new());
    let strip = object(&mut strings, "eCStrip_PS", vec![("OffsetLeft", floats(&[0., 0., 10.])), ("OffsetRight", floats(&[0., 0., 80.]))], Vec::new());
    let collision = collider(&mut strings, false);
    let loader = |_: &str, _: &str| Ok(Some(([-5., -6., -7., 5., 6., 7.], "model".into())));
    let b = object_bounds(&[&mesh, &strip, &collision], &strings, loader).unwrap();
    assert_eq!(b.local_box, [-5., -6., -7., 5., 6., 80.]);
    let overriding = collider(&mut strings, true);
    let b = object_bounds(&[&mesh, &overriding], &strings, loader).unwrap();
    assert_eq!(b.local_box, [-100., -200., -300., 100., 200., 300.]);
    let b = object_bounds(&[&collision], &strings, loader).unwrap();
    assert_eq!(b.local_box, [-100., -200., -300., 100., 200., 300.]);
}

#[test]
fn native_decal_billboard_and_audio_volumes_do_not_use_an_arbitrary_cube() {
    let mut strings = Vec::new();
    let decal = object(&mut strings, "eCDecal_PS", vec![("Size", floats(&[100., 20., 10.])), ("Offset", floats(&[1., 2., 3.]))], Vec::new());
    assert_eq!(object_bounds(&[&decal], &strings, |_, _| Ok(None)).unwrap().local_box, [-49., -8., -2., 51., 12., 8.]);
    let billboard = object(&mut strings, "eCBillboard_PS", vec![("Size", floats(&[6., 8.])), ("Offset", floats(&[1., 2., 3.]))], Vec::new());
    assert_eq!(object_bounds(&[&billboard], &strings, |_, _| Ok(None)).unwrap().local_box, [-4., -3., -2., 6., 7., 8.]);
    let audio = object(&mut strings, "eCAudioEmitter_PS", vec![("Shape", enumeration(0)), ("MinDistance", floats(&[25.]))], Vec::new());
    assert_eq!(object_bounds(&[&audio], &strings, |_, _| Ok(None)).unwrap().local_box, [-250., -250., -250., 250., 250., 250.]);
    let audio = object(&mut strings, "eCAudioEmitter_PS", vec![("Shape", enumeration(1)),
        ("BoxShape", floats(&[-1., -2., -3., 4., 5., 6.])), ("MinDistance", floats(&[25.]))], Vec::new());
    assert_eq!(object_bounds(&[&audio], &strings, |_, _| Ok(None)).unwrap().local_box, [-1., -2., -3., 4., 5., 6.]);
}

#[test]
fn missing_bounds_are_marked_approximate_and_resource_errors_are_not_silenced() {
    let mut strings = Vec::new(); let name = intern(&mut strings, "missing.xmsh");
    let mesh = object(&mut strings, "eCMesh_PS", vec![("MeshFileName", name.0.to_le_bytes().to_vec())], Vec::new());
    let b = object_bounds(&[&mesh], &strings, |_, _| Ok(None)).unwrap();
    assert!(b.approximate); assert_eq!(b.local_box, [-50., -50., -50., 50., 50., 50.]);
    assert!(object_bounds(&[&mesh], &strings, |_, _| Err("ambiguous resource".into())).is_err());
}

#[test]
fn native_zero_point_callbacks_extend_off_center_geometry_and_preserve_all_bytes() {
    for class in ["gCEffect_PS", "gCDynamicCollisionCircle_PS", "gCNavHelper_PS", "eCSpeedTreeWind_PS", "gCArena_PS"] {
        let mut strings = Vec::new();
        let point = object(&mut strings, class, Vec::new(), vec![0xff, 0x80, 0x11]);
        let name = intern(&mut strings, "offset.xmsh");
        let mesh = object(&mut strings, "eCMesh_PS", vec![("MeshFileName", name.0.to_le_bytes().to_vec())], Vec::new());
        let mut original = Writer::default(); point.write(&mut original);
        for (box_, expected) in [
            ([10.,20.,30.,40.,50.,60.], [0.,0.,0.,40.,50.,60.]),
            ([-60.,-50.,-40.,-30.,-20.,-10.], [-60.,-50.,-40.,0.,0.,0.]),
        ] {
            for objects in [[&mesh, &point], [&point, &mesh]] {
                let b = object_bounds(&objects, &strings, |_, _| Ok(Some((box_, "offset".into())))).unwrap();
                assert_eq!(b.local_box, expected, "{class}");
                assert!(!b.approximate);
            }
        }
        let b = object_bounds(&[&point], &strings, |_, _| panic!("constant callback has no resource")).unwrap();
        assert_eq!(b.local_box, [0.; 6]);
        assert!(!b.approximate);
        let mut after = Writer::default(); point.write(&mut after);
        assert_eq!(original.buf, after.buf);
    }
}

#[test]
fn native_visual_predicates_control_collider_contributions_and_unknowns_stay_approximate() {
    let mut strings = Vec::new();
    let interaction = object(&mut strings, "gCInteraction_PS", Vec::new(), vec![]);
    let effect = object(&mut strings, "gCEffect_PS", Vec::new(), vec![]);
    let particle = object(&mut strings, "eCParticle_PS", Vec::new(), vec![]);
    let collision = collider(&mut strings, false);
    let mut billboard = object(&mut strings, "eCBillboard_PS", vec![("Size", floats(&[6., 8.])), ("Offset", floats(&[1., 2., 3.]))], vec![]);
    let helper = object(&mut strings, "gCAIHelper_FreePoint_PS", Vec::new(), vec![]);
    assert_eq!(visual_presence(&[&interaction], &strings), Some(true));
    assert_eq!(visual_presence(&[&particle], &strings), Some(false));
    assert_eq!(visual_presence(&[&billboard], &strings), None);
    assert_eq!(visual_presence(&[&helper], &strings), None);
    assert_eq!(visual_presence(&[&helper, &interaction], &strings), Some(true));
    let b = object_bounds(&[&interaction, &effect, &collision], &strings, |_, _| Ok(None)).unwrap();
    assert_eq!(b.local_box, [0.; 6]);
    assert!(!b.approximate);
    let b = object_bounds(&[&particle, &collision], &strings, |_, _| Ok(None)).unwrap();
    assert_eq!(b.local_box, [-100., -200., -300., 100., 200., 300.]);
    assert!(b.approximate);
    boolean(&mut billboard, &mut strings, "EditorBillboard", 0);
    assert_eq!(visual_presence(&[&billboard], &strings), Some(true));
    let b = object_bounds(&[&billboard, &collision], &strings, |_, _| Ok(None)).unwrap();
    assert_eq!(b.local_box, [-4., -3., -2., 6., 7., 8.]);
    assert!(!b.approximate);
    billboard.body.as_mut().unwrap().props.list.last_mut().unwrap().value[0] = 1;
    assert_eq!(visual_presence(&[&billboard], &strings), Some(false));
    let b = object_bounds(&[&billboard, &collision], &strings, |_, _| Ok(None)).unwrap();
    assert_eq!(b.local_box, [-100., -200., -300., 100., 200., 300.]);
    assert!(b.approximate, "nonvisual collider branch needs the owner's native scale factor");
    billboard.body.as_mut().unwrap().props.list.last_mut().unwrap().value[0] = 2;
    assert_eq!(visual_presence(&[&billboard], &strings), None);
    boolean(&mut billboard, &mut strings, "EditorBillboard", 0);
    assert_eq!(visual_presence(&[&billboard], &strings), None, "duplicate flags cannot mask one another");
}

#[test]
fn circle_bounds_include_origin_flatten_height_and_obey_native_visual_suppression() {
    let mut strings = Vec::new();
    let circle = circle(&mut strings, &[[10., 20., 30.], [-10., -20., -30.]], &[2., 3.]);
    let before = { let mut w = Writer::default(); circle.write(&mut w); w.buf };
    let b = object_bounds(&[&circle], &strings, |_, _| panic!("circle has no resource")).unwrap();
    assert_eq!(b.local_box, [-13., -20., -33., 12., 20., 32.]);
    assert!(!b.approximate, "EnabledAsObstacle=false does not suppress GetBoundary");
    let single = self::circle(&mut strings, &[[10., 20., 30.]], &[2.]);
    assert_eq!(object_bounds(&[&single], &strings, |_, _| Ok(None)).unwrap().local_box, [0., 0., 0., 12., 20., 32.]);
    let interaction = object(&mut strings, "gCInteraction_PS", Vec::new(), vec![]);
    let effect = object(&mut strings, "gCEffect_PS", Vec::new(), vec![]);
    let b = object_bounds(&[&circle, &interaction, &effect], &strings, |_, _| Ok(None)).unwrap();
    assert_eq!(b.local_box, [0.; 6]);
    assert!(!b.approximate);
    let mismatch = self::circle(&mut strings, &[[1., 2., 3.]], &[]);
    let invalid = self::circle(&mut strings, &[[1., 2., 3.]], &[-1.]);
    let overflow = self::circle(&mut strings, &[[f32::MAX, 2., 3.]], &[f32::MAX]);
    for bad in [&mismatch, &invalid, &overflow] {
        assert!(object_bounds(&[bad, &effect], &strings, |_, _| Ok(None)).unwrap().approximate);
    }
    let mut after = Writer::default(); circle.write(&mut after);
    assert_eq!(after.buf, before);
}

#[test]
fn reviewed_constant_boxes_are_independent_of_property_payload_and_keep_bytes() {
    for (class, radius) in [("gCWaterZone_PS", 1.), ("gCAIHelper_FreePoint_PS", 50.), ("gCAIHelper_Label_PS", 50.)] {
        let mut strings = Vec::new();
        let object = object(&mut strings, class, Vec::new(), vec![0xff, 0x71]);
        let mut before = Writer::default(); object.write(&mut before);
        let b = object_bounds(&[&object], &strings, |_, _| panic!("native constant box has no resource")).unwrap();
        assert_eq!(b.local_box, [-radius, -radius, -radius, radius, radius, radius]);
        assert!(!b.approximate);
        let mut after = Writer::default(); object.write(&mut after);
        assert_eq!(before.buf, after.buf);
    }
}

#[test]
fn a_valid_primary_lod_header_does_not_prove_the_complete_native_mesh_extent() {
    for file in ["off-center_L01.xmsh", "#g3:/data/raw/Mesh_L01._xmsh"] {
        let mut strings = Vec::new();
        let file = intern(&mut strings, file);
        let mesh = object(&mut strings, "eCMesh_PS", vec![("MeshFileName", file.0.to_le_bytes().to_vec())], vec![]);
        let effect = object(&mut strings, "gCEffect_PS", Vec::new(), vec![]);
        let b = object_bounds(&[&mesh, &effect], &strings, |_, _| Ok(Some(([10., 20., 30., 40., 50., 60.], "primary LOD".into())))).unwrap();
        assert_eq!(b.local_box, [0., 0., 0., 40., 50., 60.]);
        assert!(b.approximate, "native GetBoundary merges all loaded LODs");
    }
    assert!(!risen_formats::bounds::mesh_lod::is_lod_name("mesh_l01.xmsh"));
}

#[test]
fn unknown_or_incomplete_contributions_cannot_be_masked_by_a_valid_point() {
    let mut strings = Vec::new();
    let effect = object(&mut strings, "gCEffect_PS", Vec::new(), vec![]);
    let unknown = object(&mut strings, "UnknownBounds_PS", Vec::new(), vec![]);
    let missing_mesh = object(&mut strings, "eCMesh_PS", Vec::new(), vec![]);
    let missing_decal = object(&mut strings, "eCDecal_PS", Vec::new(), vec![]);
    let missing_strip = object(&mut strings, "eCStrip_PS", vec![("OffsetLeft", floats(&[1.,2.,3.]))], vec![]);
    let invalid_audio = object(&mut strings, "eCAudioEmitter_PS", vec![("Shape", enumeration(0)), ("MinDistance", floats(&[-1.]))], vec![]);
    let invalid_collider = object(&mut strings, "eCMesh_PS", vec![("MeshFileName", vec![0,0])], vec![]);
    for incomplete in [&unknown, &missing_mesh, &missing_decal, &missing_strip, &invalid_audio, &invalid_collider] {
        let b = object_bounds(&[&effect, incomplete], &strings, |_, _| Ok(Some(([1.,1.,1.,-1.,-1.,-1.], "invalid".into())))).unwrap();
        assert!(b.approximate);
    }
    let npc = object(&mut strings, "gCNPC_PS", Vec::new(), vec![]);
    let b = object_bounds(&[&effect, &npc], &strings, |_, _| panic!("native base callback has no resource")).unwrap();
    assert_eq!(b.local_box, [0.; 6]);
    assert!(!b.approximate, "native base-invalid callback must stay distinct from an unknown callback");
}

#[test]
fn collision_metadata_is_separate_from_render_bounds_and_rejects_truncated_objects() {
    let mut strings = Vec::new(); let o = collider(&mut strings, false);
    let s = shapes(&o, &strings).unwrap();
    assert_eq!(s.len(), 1); assert_eq!(s[0].kind, 3); assert_eq!(s[0].version, 74);
    assert_eq!(s[0].outer_box, Some([-100., -200., -300., 100., 200., 300.]));
    assert_eq!(s[0].override_entity_aabb, Some(false)); assert_eq!(s[0].response_disabled, Some(true));
    let ClassData::Raw(raw) = &o.body.as_ref().unwrap().data else { panic!() };
    for n in 0..raw.len() {
        let mut o = o.clone(); o.body.as_mut().unwrap().data = ClassData::Raw(raw[..n].to_vec());
        assert!(shapes(&o, &strings).is_err(), "prefix {n}");
    }
}
