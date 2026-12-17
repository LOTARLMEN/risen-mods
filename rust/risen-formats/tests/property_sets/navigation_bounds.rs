use super::*;
use risen_formats::bounds::{self, navigation};

fn nav(l: &mut Lrent, class: &str, schema_at: usize) -> PropertyObject {
    let catalogue: serde_json::Value = serde_json::from_str(include_str!("../../data/navigation-schemas-rev2045.json")).unwrap();
    let c = &catalogue["classes"][class]; let frame = &c["schemas"][schema_at];
    let s = &mut l.archive.strings;
    let fields = frame["fields"].as_array().unwrap().iter().map(|f| {
        let name = f[0].as_str().unwrap(); let ty = f[1].as_str().unwrap();
        let value = match ty {
            "bool" => vec![1], "float" => floats(&[1000.]), "bCVector" => floats(&[1e6; 3]),
            "long" => 0i32.to_le_bytes().to_vec(),
            "eCEntityProxy" => vec![1, 0, 0],
            ty if ty.starts_with("bTPropertyContainer<") => [vec![201, 0], u32::MAX.to_le_bytes().to_vec()].concat(),
            ty if ty.starts_with("bT") => vec![1,0,0,0,0],
            _ => panic!("unexpected fixture field {ty}"),
        };
        prop(s, name, ty, value)
    }).collect();
    let mut raw = (frame["wire_version"].as_u64().unwrap() as u16).to_le_bytes().to_vec();
    if c["raw_len"] == 10 { raw.extend([0xff,0x80,0,0x7f,1,2,3,4]); }
    object(s, class, frame["class_version"].as_u64().unwrap() as u16, ClassData::Raw(raw), fields)
}
fn field(o: &mut PropertyObject, strings: &[String], name: &str, bytes: Vec<u8>) {
    o.body.as_mut().unwrap().props.list.iter_mut().find(|p| strings[p.name.0 as usize] == name).unwrap().value = bytes;
}
fn array(items: &[&[f32]]) -> Vec<u8> {
    let mut bytes = vec![1]; bytes.extend((items.len() as u32).to_le_bytes());
    for item in items { bytes.extend(floats(item)); } bytes
}
fn add(l: &mut Lrent, o: PropertyObject) {
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {
        unknown: 1, object: o, magic: 0xdeadc0de,
    });
}
fn inspect(l: &Lrent) -> bounds::Bounds {
    bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut |_: &str, _: &str| Ok(None)).unwrap()
}

#[test]
fn nav_offset_uses_motion_positions_and_origin_ignoring_rotation_circle_and_directions() {
    let mut l = layer(&[]); let mut o = nav(&mut l, "gCNavOffset_PS", 0);
    field(&mut o, l.strings(), "OffsetPose", array(&[&[10.,20.,30.,f32::MAX,0.,1.,-1.], &[-2.,-3.,-4.,0.,0.,0.,1.]]));
    // AniDirection remains empty: its cardinality is not read by this callback.
    let expected = [-2.,-3.,-4.,10.,20.,30.];
    assert_eq!(navigation::local_boundary(&o, l.strings()).unwrap(), expected);
    add(&mut l, o); let before = l.write();
    assert_eq!(inspect(&l).local_box, expected); assert!(!inspect(&l).approximate);
    assert_eq!(Lrent::read(&before).unwrap().write(), before);
    assert_eq!(l.write(), before);
}

#[test]
fn nav_zone_and_neg_zone_merge_points_without_radius_or_tolerance_expansion() {
    for class in ["gCNavZone_PS", "gCNegZone_PS"] {
        let mut l = layer(&[]); let mut o = nav(&mut l, class, 0);
        field(&mut o, l.strings(), "Point", array(&[&[10.,20.,30.]]));
        let expected = [0.,0.,0.,10.,20.,30.];
        assert_eq!(navigation::local_boundary(&o, l.strings()).unwrap(), expected);
        add(&mut l, o); let before = l.write();
        let t = template(&l); let bytes = t.write(); let read = Tple::read(&bytes).unwrap();
        assert_eq!(read.write(), bytes);
        let b = bounds::template_bounds(&read, |_, _| Ok(None)).unwrap();
        assert_eq!(b.local_box, expected); assert!(!b.approximate);
        assert_eq!(l.write(), before);
    }
}

#[test]
fn nav_paths_merge_full_3d_radius_boxes_including_historical_frame_and_keep_raw_dates() {
    for (class, frame) in [("gCNavPath_PS", 0), ("gCNavPath_PS", 1), ("gCPrefPath_PS", 0)] {
        let mut l = layer(&[]); let mut o = nav(&mut l, class, frame);
        field(&mut o, l.strings(), "Point", array(&[&[10.,20.,30.], &[-10.,-20.,-30.]]));
        field(&mut o, l.strings(), if class == "gCPrefPath_PS" { "PointRadius" } else { "Radius" }, array(&[&[2.], &[3.]]));
        let expected = [-13.,-23.,-33.,12.,22.,32.];
        let original = format!("{:?}", o);
        assert_eq!(navigation::local_boundary(&o, l.strings()).unwrap(), expected);
        assert_eq!(format!("{:?}", o), original);
        add(&mut l, o); let before = l.write(); let read = Lrent::read(&before).unwrap();
        assert_eq!(read.write(), before); assert_eq!(inspect(&read).local_box, expected);
        assert!(!inspect(&read).approximate);
        assert_eq!(l.write(), before);
    }
}

#[test]
fn nav_empty_and_signed_zero_geometry_keeps_native_origin_bits() {
    for class in navigation::CLASSES {
        let mut l = layer(&[]); let mut o = nav(&mut l, class, 0);
        assert_eq!(navigation::local_boundary(&o, l.strings()).unwrap().map(f32::to_bits), [0; 6]);
        field(&mut o, l.strings(), if *class == "gCNavOffset_PS" { "OffsetPose" } else { "Point" },
            if *class == "gCNavOffset_PS" { array(&[&[-0.,-0.,-0.,0.,0.,0.,1.]]) } else { array(&[&[-0.; 3]]) });
        if ["gCNavPath_PS", "gCPrefPath_PS"].contains(class) {
            field(&mut o, l.strings(), if *class == "gCPrefPath_PS" { "PointRadius" } else { "Radius" }, array(&[&[0.]]));
        }
        assert_eq!(navigation::local_boundary(&o, l.strings()).unwrap().map(f32::to_bits), [0; 6]);
    }
}

#[test]
fn nav_malformed_or_incomplete_geometry_cannot_be_masked_by_effect_origin() {
    for variant in 0..10 {
        let mut l = layer(&["gCEffect_PS"]); let mut o = nav(&mut l, "gCNavPath_PS", 1);
        field(&mut o, l.strings(), "Point", array(&[&[10.,20.,30.]]));
        field(&mut o, l.strings(), "Radius", array(&[&[2.]]));
        match variant {
            0 => field(&mut o, l.strings(), "Radius", array(&[])),
            1 => field(&mut o, l.strings(), "Radius", array(&[&[2.], &[3.]])),
            2 => field(&mut o, l.strings(), "Radius", array(&[&[-2.]])),
            3 => field(&mut o, l.strings(), "Radius", array(&[&[f32::NAN]])),
            4 => field(&mut o, l.strings(), "Point", array(&[&[f32::INFINITY,0.,0.]])),
            5 => { field(&mut o, l.strings(), "Point", array(&[&[f32::MAX; 3]])); field(&mut o, l.strings(), "Radius", array(&[&[f32::MAX]])); }
            6 => { let b = o.body.as_mut().unwrap(); b.props.list.push(b.props.list[0].clone()); }
            7 => o.body.as_mut().unwrap().data = ClassData::Raw(vec![43,0]),
            8 => field(&mut o, l.strings(), "Point", vec![1,1,0,0,0]),
            _ => o.body.as_mut().unwrap().class_version = 99,
        }
        add(&mut l, o); let before = l.write();
        assert!(inspect(&l).approximate, "variant {variant}"); assert_eq!(l.write(), before);
    }
}

#[test]
fn nav_boundary_inspection_does_not_enable_structural_navigation_peers() {
    for class in navigation::CLASSES.iter().copied().chain(["gCAnchor_PS"]) {
        let mut l = layer(&["eCMesh_PS"]); let o = nav(&mut l, class, 0); add(&mut l, o);
        let before = l.write(); let mut source = layer(&["eCMesh_PS"]);
        let file = intern(&mut source.archive.strings, "changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list[0].value = file.0.to_le_bytes().to_vec();
        let error = ps::plan_layer(&l, 1, &[Edit::Replace(donor(&source, "eCMesh_PS"))], &mut Assets::default()).unwrap_err();
        assert!(error.contains(class), "{class}: {error}"); assert_eq!(l.write(), before);
    }
}

#[test]
fn anchor_seed_is_partial_with_zero_users_in_both_layer_and_template() {
    let mut l = layer(&["gCEffect_PS"]);
    let o = nav(&mut l, "gCAnchor_PS", 0);
    let expected = [-300., -300., -300., 300., 300., 300.];
    assert_eq!(bounds::anchor::seed_boundary(&o, l.strings()).unwrap(), expected);
    assert_eq!(bounds::visual_presence(&[&o], l.strings()), None);
    add(&mut l, o);
    let before = l.write(); let read = Lrent::read(&before).unwrap();
    let b = inspect(&read);
    assert!(b.approximate); assert_eq!(b.local_box, expected);
    assert!(b.sources.iter().any(|s| s.contains("runtime Interaction list unresolved")));
    assert!(!b.sources.iter().any(|s| s.contains("default")));
    assert_eq!(read.write(), before); assert_eq!(l.write(), before);
    let t = template(&l); let bytes = t.write(); let read = Tple::read(&bytes).unwrap();
    let b = bounds::template_bounds(&read, |_, _| panic!("Anchor has no resource lookup")).unwrap();
    assert!(b.approximate); assert_eq!(b.local_box, expected); assert_eq!(read.write(), bytes);
}

#[test]
fn anchor_malformed_frames_do_not_supply_a_seed_or_hide_incompleteness() {
    for variant in 0..6 {
        let mut l = layer(&["gCEffect_PS"]); let mut o = nav(&mut l, "gCAnchor_PS", 0);
        match variant {
            0 => o.body.as_mut().unwrap().data = ClassData::Raw(vec![1, 0]),
            1 => o.body.as_mut().unwrap().data = ClassData::Raw(vec![2, 0, 0]),
            2 => o.body.as_mut().unwrap().class_version = 1,
            3 => { let b = o.body.as_mut().unwrap(); b.props.list.push(b.props.list[0].clone()); }
            4 => field(&mut o, l.strings(), "MaxUsers", vec![0]),
            _ => o.body.as_mut().unwrap().props.list[0].version = 31,
        }
        assert!(bounds::anchor::seed_boundary(&o, l.strings()).is_err());
        add(&mut l, o); let before = l.write();
        let b = inspect(&l); assert!(b.approximate); assert_eq!(b.local_box, [0.; 6]);
        assert!(!b.sources.iter().any(|s| s.contains("gCAnchor_PS.seed")));
        assert_eq!(l.write(), before);
    }
}

#[test]
fn anchor_seed_expands_visual_union_without_becoming_complete() {
    let mut l = layer(&["eCMesh_PS"]); let o = nav(&mut l, "gCAnchor_PS", 0); add(&mut l, o);
    let before = l.write();
    let b = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
        &mut |_: &str, _: &str| Ok(Some(([-1000., -2., -3., 500., 2., 3.], "fixture mesh".into())))).unwrap();
    assert_eq!(b.local_box, [-1000., -300., -300., 500., 300., 300.]);
    assert!(b.approximate); assert_eq!(b.sources.len(), 2); assert_eq!(l.write(), before);
}

#[test]
fn anchor_runtime_preview_merges_only_explicit_finite_world_positions() {
    let mut layer = layer(&[]);
    let mut anchor = nav(&mut layer, "gCAnchor_PS", 0);
    let strings = layer.strings();
    let preview = |members: &[[f32; 3]]| {
        bounds::anchor::preview_runtime_boundary(&anchor, strings, members)
    };
    assert_eq!(preview(&[]).unwrap(), [-300., -300., -300., 300., 300., 300.]);
    assert_eq!(
        preview(&[[1300., 700., 300.], [-850., -420., -1500.], [0., 0., 0.]]).unwrap(),
        [-850., -420., -1500., 1300., 700., 300.]
    );
    for invalid in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(preview(&[[0., 0., 0.], [invalid, 0., 0.]]).is_err());
    }
    anchor.body.as_mut().unwrap().class_version = 1;
    assert!(bounds::anchor::preview_runtime_boundary(&anchor, strings, &[]).is_err());
}
