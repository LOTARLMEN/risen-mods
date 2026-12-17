use super::*;
use risen_formats::bounds::{self, simple};

fn short(l: &mut Lrent, class: &str, fields: &[(&str, &str, Vec<u8>)]) -> PropertyObject {
    let strings = &mut l.archive.strings;
    let props = fields.iter().map(|(n, t, v)| prop(strings, n, t, v.clone())).collect();
    object(strings, class, 1, ClassData::Raw(vec![0xa7, 0x55]), props)
}
fn body(l: &mut Lrent) -> PropertyObject {
    use ps::rigid_body::{CLASS, FIELDS};
    let strings = &mut l.archive.strings;
    let fields = FIELDS.iter().map(|&(name, ty)| {
        let value = match ty {
            "bool" => vec![0],
            "float" => floats(&[1.]),
            "bCVector" => vec![0; 12],
            _ => [vec![1, 0], vec![0; 4]].concat(),
        };
        prop(strings, name, ty, value)
    }).collect();
    let mut raw = vec![0; 86]; raw[..2].copy_from_slice(&65u16.to_le_bytes());
    object(strings, CLASS, 65, ClassData::Raw(raw), fields)
}
fn add(l: &mut Lrent, object: PropertyObject) {
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {
        unknown: object.body.as_ref().unwrap().class_version, object, magic: 0xdeadc0de,
    });
}
fn inspect(l: &Lrent) -> bounds::Bounds {
    bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap()
}

#[test]
fn short_light_and_area_callbacks_use_registered_values_and_preserve_bytes() {
    for class in ["eCPointLight_PS", "eCStaticPointLight_PS", "eCStaticAmbientLight_PS"] {
        let mut l = layer(&[]);
        let o = short(&mut l, class, &[("Range", "float", floats(&[5.])),
            ("Offset", "bCVector", floats(&[10., 20., 30.]))]);
        add(&mut l, o);
        let before = l.write();
        let b = inspect(&l);
        assert_eq!(b.local_box, [5., 15., 25., 15., 25., 35.]);
        assert!(!b.approximate);
        assert_eq!(l.write(), before);
        let read = Lrent::read(&before).unwrap();
        assert_eq!(read.write(), before);
        assert_eq!(inspect(&read).local_box, b.local_box);
    }
    let mut l = layer(&[]);
    let o = short(&mut l, "eCArea_StringProperty_PS", &[("AreaBox", "bCRange3", floats(&[-1., -2., -3., 4., 5., 6.]))]);
    add(&mut l, o);
    assert_eq!(inspect(&l).local_box, [-1., -2., -3., 4., 5., 6.]);
    assert!(!inspect(&l).approximate);
}

#[test]
fn sky_and_directional_constants_have_distinct_native_finite_extents() {
    for (class, radius) in [("eCDirectionalLight_PS", f32::from_bits(0x5d5e0b6b)),
        ("eCHemisphere_PS", f32::from_bits(0x5d5e0b6b)),
        ("eCSkydome_PS", 1e10), ("eCPrecipitation_PS", 1e10)] {
        let mut l = layer(&[]);
        let o = short(&mut l, class, &[]); add(&mut l, o);
        let before = l.write();
        let b = inspect(&l);
        assert_eq!(b.local_box, [-radius, -radius, -radius, radius, radius, radius]);
        assert!(!b.approximate);
        assert_eq!(l.write(), before);
    }
}

#[test]
fn invalid_short_callback_inputs_cannot_be_hidden_by_an_effect() {
    for variant in 0..10 {
        let mut l = layer(&["gCEffect_PS"]);
        let mut o = short(&mut l, "eCStaticPointLight_PS", &[("Range", "float", floats(&[5.])),
            ("Offset", "bCVector", floats(&[10., 20., 30.]))]);
        let b = o.body.as_mut().unwrap();
        match variant {
            0 => { b.props.list.remove(0); }
            1 => b.props.list.push(b.props.list[0].clone()),
            2 => b.props.list[0].version = 29,
            3 => b.props.list[0].ty = intern(&mut l.archive.strings, "long"),
            4 => b.props.list[0].value = floats(&[-1.]),
            5 => b.props.list[0].value = floats(&[f32::INFINITY]),
            6 => b.props.list[1].value = floats(&[f32::NAN, 0., 0.]),
            7 => { b.props.list[0].value = floats(&[f32::MAX]); b.props.list[1].value = floats(&[f32::MAX; 3]); }
            8 => b.props.list[1].value.pop().map(|_| ()).unwrap(),
            _ => { b.props.list[1].name = b.props.list[0].name; }
        }
        add(&mut l, o);
        let before = l.write();
        assert!(inspect(&l).approximate, "variant {variant}");
        assert_eq!(l.write(), before);
    }
    let mut l = layer(&["gCEffect_PS"]);
    let o = short(&mut l, "eCArea_StringProperty_PS", &[("AreaBox", "bCRange3", floats(&[2., 0., 0., 1., 1., 1.]))]);
    add(&mut l, o);
    assert!(inspect(&l).approximate);
}

#[test]
fn direct_template_body_skips_visual_suppression_but_keeps_collider_lookup() {
    let mut l = layer(&["gCInteraction_PS"]); // A proven native visual.
    let rb = body(&mut l);
    assert_eq!(simple::template_rigid_body_boundary(&rb, l.strings(), false).unwrap(), Some([0.; 6]));
    assert_eq!(simple::template_rigid_body_boundary(&rb, l.strings(), true).unwrap(), None);
    add(&mut l, rb);
    let t = template(&l);
    let before = t.write();
    let attached = bounds::template_attached_bounds_with_loader(&t.entities[1], t.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap();
    assert!(attached.sources.iter().any(|s| s.starts_with("eCRigidBody_PS.origin")));
    assert!(!inspect(&l).sources.iter().any(|s| s.starts_with("eCRigidBody_PS.origin")));
    let read = Tple::read(&before).unwrap();
    assert_eq!(read.write(), before);
    assert_eq!(bounds::template_attached_bounds_with_loader(&read.entities[1], read.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap().local_box, attached.local_box);
    let mut bad = t.clone();
    bad.entities[1].sets[1].object.body.as_mut().unwrap().class_version = 64;
    assert!(bounds::template_attached_bounds_with_loader(&bad.entities[1], bad.strings(),
        &mut |_: &str, _: &str| Ok(None)).unwrap().approximate);
    assert!(ps::plan_template(&t, &[Edit::Remove("gCInteraction_PS".into())], &mut Assets::default()).is_err());
    assert_eq!(t.write(), before);
}

#[test]
fn attached_rigid_body_contributes_only_without_visual_or_collider() {
    let mut l = layer(&["gCWaterZone_PS"]);
    let rb = body(&mut l);
    let before = l.write();
    for (visual, collider, expected) in [(Some(false), false, Some([0.; 6])),
        (Some(true), false, None), (Some(false), true, None), (None, true, None)] {
        assert_eq!(simple::attached_rigid_body_boundary(&rb, l.strings(), visual, collider).unwrap(), expected);
    }
    assert!(simple::attached_rigid_body_boundary(&rb, l.strings(), None, false).is_err());
    assert_eq!(l.write(), before);
    let mut bad = rb.clone(); bad.body.as_mut().unwrap().class_version = 64;
    assert!(simple::attached_rigid_body_boundary(&bad, l.strings(), Some(true), true).is_err());
    add(&mut l, rb);
    assert!(!inspect(&l).approximate);
    let objects = l.entities()[1].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>();
    assert!(bounds::object_bounds(&objects, l.strings(), |_, _| Ok(None)).unwrap().approximate);
}

#[test]
fn native_billboard_and_decal_overflow_cannot_mask_incomplete_geometry() {
    assert_eq!(simple::billboard_radius([6., 8.]).unwrap(), 5.);
    assert!(simple::billboard_radius([1e20, 1e20]).is_err());
    assert!(simple::billboard_radius([f32::MAX, 0.]).is_err());
    for class in ["eCBillboard_PS", "eCDecal_PS"] {
        for overflow in [false, true] {
            let original = layer(&[class, "gCEffect_PS"]);
            let mut l = original.clone();
            let strings = l.strings().to_vec();
            let o = &mut l.context_mut().unwrap().entities[1].property_sets[0].object;
            for p in &mut o.body.as_mut().unwrap().props.list {
                match strings[p.name.0 as usize].as_str() {
                    "Size" => p.value = if class == "eCBillboard_PS" { floats(&[if overflow { f32::MAX } else { 1e20 }; 2]) }
                        else { floats(&[f32::MAX; 3]) },
                    "Offset" => p.value = floats(&[f32::MAX; 3]),
                    _ => {},
                }
            }
            let before = l.write();
            assert!(inspect(&l).approximate);
            assert_eq!(l.write(), before);
            let original_bytes = original.write();
            let error = ps::plan_layer(&original, 1, &[Edit::Replace(donor(&l, class))], &mut Assets::default()).unwrap_err();
            assert!(error.contains("exact bounds"), "{error}");
            assert_eq!(original.write(), original_bytes);
            assert_eq!(l.write(), before);
        }
    }
}

#[test]
fn native_billboard_arithmetic_reaches_layer_and_template_plan_readback() {
    let original = layer(&["eCBillboard_PS", "gCEffect_PS"]);
    let mut source = original.clone();
    let strings = source.strings().to_vec();
    source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list
        .iter_mut().find(|p| strings[p.name.0 as usize] == "Size").unwrap().value = floats(&[1., 1.]);
    let edit = Edit::Replace(donor(&source, "eCBillboard_PS"));
    let radius = f32::from_bits(0x3f3504f3); // Native sqrtf(2) * 0.5 probe.
    let expected = [0., 0., 0., 1. + radius, 2. + radius, 3. + radius];
    let before = original.write();
    let layer_plan = ps::plan_layer(&original, 1, &[edit.clone()], &mut Assets::default()).unwrap();
    assert_eq!(layer_plan.report().bounds.as_ref().unwrap().local_box, expected);
    let read = Lrent::read(layer_plan.after_bytes()).unwrap();
    assert_eq!(read.write(), layer_plan.after_bytes());
    assert_eq!(read.entities()[1].local_box, expected);
    let template = template(&original);
    let template_before = template.write();
    let template_plan = ps::plan_template(&template, &[edit], &mut Assets::default()).unwrap();
    assert_eq!(template_plan.report().bounds.as_ref().unwrap().local_box, expected);
    let read = Tple::read(template_plan.after_bytes()).unwrap();
    assert_eq!(read.write(), template_plan.after_bytes());
    assert_eq!(bounds::template_bounds(&read, |_, _| Ok(None)).unwrap().local_box, expected);
    assert_eq!(original.write(), before);
    assert_eq!(template.write(), template_before);
}
