use risen_formats::{
    archive::StrRef,
    bin_io::Writer,
    lrent::PropertyId,
    props::{Properties, Property},
    value::{ArrayElement, BezierKey, Kind, TrailElement, Value, VisitedNavCluster, WaterFields},
};

const ROUTINES: &str = "bTObjArray<struct gCNavigation_PS::gSRoutine>";
const WATER: &str = "bTObjArray<class gCWaterSubZone_PS>";
const REFS: &str = "bTRefPropertyArray<class gCStateGraphEventFilter *>";
const LINEAR3: &str =
    "bTInterpolatorLinear<class bCVector,struct bSKeyFrameLinearEx<class bCVector> >";
const LINEAR4: &str =
    "bTInterpolatorLinear<class bCQuaternion,struct bSKeyFrameLinearEx<class bCQuaternion> >";
const BEZIER3: &str =
    "bTInterpolatorBezier<class bCVector,struct bSKeyFrameBezier<class bCVector> >";
const BEZIER4: &str =
    "bTInterpolatorBezier<class bCQuaternion,struct bSKeyFrameBezier<class bCQuaternion> >";

fn property(ty: &str, bytes: Vec<u8>) -> (Property, Vec<String>) {
    (
        Property {
            name: StrRef(0),
            ty: StrRef(1),
            version: 17,
            value: bytes,
        },
        [
            "Test",
            ty,
            "Start",
            "Start",
            "ConcreteFilter",
            "Enabled",
            "bool",
            "Unknown",
            "Future",
            "Label",
            "bCString",
        ]
        .map(String::from)
        .to_vec(),
    )
}
fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|n| n.to_le_bytes()).collect()
}
fn array(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![1];
    out.extend_from_slice(&(items.len() as u32).to_le_bytes());
    for item in items {
        out.extend_from_slice(item);
    }
    out
}
fn proxy(header: u16, id: Option<PropertyId>) -> Vec<u8> {
    let mut out = header.to_le_bytes().to_vec();
    out.push(u8::from(id.is_some()));
    if let Some(id) = id {
        out.extend_from_slice(&id.guid);
        out.extend_from_slice(&id.extra.to_le_bytes());
    }
    out
}
fn routine(name: u16) -> Vec<u8> {
    [
        17u16.to_le_bytes().to_vec(),
        name.to_le_bytes().to_vec(),
        proxy(
            42,
            Some(PropertyId {
                guid: [0x55; 16],
                extra: 0x12345678,
            }),
        ),
        proxy(43, None),
        proxy(44, None),
    ]
    .concat()
}
fn water(version: u16, points: Vec<u8>) -> Vec<u8> {
    if version < 2 {
        return version.to_le_bytes().to_vec();
    }
    [
        version.to_le_bytes().to_vec(),
        floats(&[-0., 1., 0.]),
        points,
        floats(&[42., 1., 2., 3., 4., 5., 6., -0.]),
    ]
    .concat()
}
fn no_op(p: &mut Property, strings: &mut Vec<String>) {
    let raw = p.value.clone();
    let table = strings.clone();
    let value = p.typed(strings).unwrap();
    let edit = p.set_typed(strings, &value, None).unwrap();
    assert!(!edit.changed);
    assert_eq!(edit.before_bytes, raw);
    assert_eq!(edit.after_bytes, raw);
    assert_eq!(p.value, raw);
    assert_eq!(*strings, table);
}
fn refuse(p: &mut Property, strings: &mut Vec<String>, value: &Value) {
    let raw = p.value.clone();
    let table = strings.clone();
    assert!(p.set_typed(strings, value, None).is_err());
    assert_eq!(p.value, raw);
    assert_eq!(*strings, table);
}

#[test]
fn bool_container_has_three_bytes_and_keeps_its_header() {
    let (mut p, mut strings) = property("bTPropertyContainer<bool>", vec![0x34, 0x12, 0]);
    no_op(&mut p, &mut strings);
    p.set_typed(&mut strings, &Value::Bool(true), None).unwrap();
    assert_eq!(p.value, [0x34, 0x12, 1]);
    for raw in [vec![], vec![1, 0], vec![1, 0, 2], vec![201, 0, 1, 0, 0, 0]] {
        let (mut p, mut strings) = property("bTPropertyContainer<bool>", raw);
        assert!(p.typed(&strings).is_err());
        refuse(&mut p, &mut strings, &Value::Bool(false));
    }
}

#[test]
fn routine_strings_and_all_proxy_metadata_roundtrip_and_move_with_donors() {
    let first = routine(3);
    let mut second = routine(2);
    second[..2].copy_from_slice(&22u16.to_le_bytes());
    let (mut p, mut strings) = property(ROUTINES, array(&[first.clone(), second.clone()]));
    no_op(&mut p, &mut strings);
    let Value::Array(mut items) = p.typed(&strings).unwrap() else {
        panic!()
    };
    items.reverse();
    items.push(items[1].clone());
    let Value::Routine(ref mut changed) = items[2].value else {
        panic!()
    };
    changed.name = "New routine".into();
    changed.working_point = None;
    changed.sleeping_point = Some(PropertyId {
        guid: [0x77; 16],
        extra: 99,
    });
    let new_index = strings.len() as u16;
    p.set_typed(&mut strings, &Value::Array(items.clone()), None)
        .unwrap();
    let expected = [
        17u16.to_le_bytes().to_vec(),
        new_index.to_le_bytes().to_vec(),
        proxy(42, None),
        proxy(43, None),
        proxy(
            44,
            Some(PropertyId {
                guid: [0x77; 16],
                extra: 99,
            }),
        ),
    ]
    .concat();
    assert_eq!(p.value, array(&[second, first, expected]));
    assert_eq!(p.typed(&strings).unwrap(), Value::Array(items.clone()));
    refuse(
        &mut p,
        &mut strings,
        &Value::Array(vec![ArrayElement::new(items[0].value.clone())]),
    );
    no_op(&mut p, &mut strings);
}

#[test]
fn routine_array_late_string_and_table_errors_do_not_commit_earlier_text() {
    let (mut p, mut strings) = property(ROUTINES, array(&[routine(3), routine(2)]));
    let Value::Array(mut items) = p.typed(&strings).unwrap() else {
        panic!()
    };
    let Value::Routine(first) = &mut items[0].value else {
        panic!()
    };
    first.name = "pending".into();
    let Value::Routine(second) = &mut items[1].value else {
        panic!()
    };
    second.name = "нельзя".into();
    refuse(&mut p, &mut strings, &Value::Array(items.clone()));
    let Value::Routine(second) = &mut items[1].value else {
        panic!()
    };
    second.name = "second pending".into();
    strings.resize(65535, "filler".into());
    refuse(&mut p, &mut strings, &Value::Array(items.clone()));
    strings.truncate(11);
    strings[3] = "different donor string".into();
    refuse(&mut p, &mut strings, &Value::Array(items));
}

#[test]
fn routine_parser_checks_exact_lengths_presence_and_string_indices() {
    let good = routine(3);
    for end in 0..good.len() {
        let (p, strings) = property("gSRoutine", good[..end].to_vec());
        assert!(p.typed(&strings).is_err());
    }
    for offset in [6, 29, 32] {
        let mut raw = good.clone();
        raw[offset] = 2;
        let (p, strings) = property("gCNavigation_PS::gSRoutine", raw);
        assert!(p.typed(&strings).is_err());
    }
    let mut raw = good.clone();
    raw[2..4].copy_from_slice(&999u16.to_le_bytes());
    assert!(
        property("gSRoutine", raw)
            .0
            .typed(&property("gSRoutine", vec![]).1)
            .is_err()
    );
    let mut raw = good;
    raw.push(0);
    let (p, strings) = property("gSRoutine", raw);
    assert!(p.typed(&strings).is_err());
}

#[test]
fn navigation_history_has_explicit_integer_and_byte_fields_and_finite_poses() {
    let cluster = VisitedNavCluster {
        tag: -123,
        position: [-0., 2., 3.],
    };
    let trail = TrailElement {
        position: [1., 2., 3.],
        rotation: [0., 0., 0., 1.],
        tag: i32::MIN,
        marker: 255,
    };
    for (ty, value, raw) in [
        (
            "bTObjArray<struct gCNavigation_PS::gSVisitedNavCluster>",
            Value::VisitedNavCluster(cluster.clone()),
            [
                cluster.tag.to_le_bytes().to_vec(),
                floats(&cluster.position),
            ]
            .concat(),
        ),
        (
            "bTObjArray<struct gCNavigation_PS::gSTrailElement>",
            Value::TrailElement(trail.clone()),
            [
                floats(&trail.position),
                floats(&trail.rotation),
                trail.tag.to_le_bytes().to_vec(),
                vec![trail.marker],
            ]
            .concat(),
        ),
    ] {
        let (mut p, mut strings) = property(ty, vec![0]);
        p.set_typed(
            &mut strings,
            &Value::Array(vec![ArrayElement::new(value.clone())]),
            None,
        )
        .unwrap();
        assert_eq!(p.value, array(&[raw]));
        assert_eq!(
            p.typed(&strings).unwrap(),
            Value::Array(vec![ArrayElement::new(value)])
        );
        no_op(&mut p, &mut strings);
    }
    let (mut p, mut strings) = property(
        "gSVisitedNavCluster",
        [vec![0; 4], floats(&[0.; 3])].concat(),
    );
    refuse(
        &mut p,
        &mut strings,
        &Value::VisitedNavCluster(VisitedNavCluster {
            tag: 0,
            position: [f32::NAN, 0., 0.],
        }),
    );
    let (p, strings) = property(
        "gSTrailElement",
        [floats(&[0., 0., 0., 0., 0., f32::INFINITY, 1.]), vec![0; 5]].concat(),
    );
    assert!(p.typed(&strings).is_err());
}

#[test]
fn water_versions_point_arrays_float_bits_and_donor_metadata_are_preserved() {
    let a = water(201, array(&[floats(&[1., 2., 3.]), floats(&[4., 5., 6.])]));
    let b = water(2, vec![0]);
    let legacy = water(1, vec![]);
    let (mut p, mut strings) = property(WATER, array(&[a.clone(), b.clone(), legacy.clone()]));
    no_op(&mut p, &mut strings);
    let Value::Array(mut items) = p.typed(&strings).unwrap() else {
        panic!()
    };
    let Value::WaterSubZone(Some(fields)) = &mut items[0].value else {
        panic!()
    };
    fields.points.reverse();
    fields.points.push([7., 8., 9.]);
    items.swap(1, 2);
    items.push(items[0].clone());
    p.set_typed(&mut strings, &Value::Array(items.clone()), None)
        .unwrap();
    let changed = water(
        201,
        array(&[
            floats(&[4., 5., 6.]),
            floats(&[1., 2., 3.]),
            floats(&[7., 8., 9.]),
        ]),
    );
    assert_eq!(p.value, array(&[changed.clone(), legacy, b, changed]));
    assert_eq!(p.typed(&strings).unwrap(), Value::Array(items));
    no_op(&mut p, &mut strings);
    for empty in [vec![0], vec![1, 0, 0, 0, 0]] {
        let (mut p, mut strings) = property("gCWaterSubZone_PS", water(201, empty));
        no_op(&mut p, &mut strings);
    }
}

#[test]
fn water_rejects_version_shape_changes_bad_point_counts_and_nonfinite_values() {
    let raw = water(201, array(&[floats(&[1., 2., 3.])]));
    for end in 0..raw.len() {
        let (p, strings) = property("gCWaterSubZone_PS", raw[..end].to_vec());
        assert!(p.typed(&strings).is_err());
    }
    let (mut p, mut strings) = property("gCWaterSubZone_PS", raw.clone());
    let Value::WaterSubZone(Some(mut fields)) = p.typed(&strings).unwrap() else {
        panic!()
    };
    fields.points.push([f32::INFINITY, 0., 0.]);
    refuse(&mut p, &mut strings, &Value::WaterSubZone(Some(fields)));
    refuse(&mut p, &mut strings, &Value::WaterSubZone(None));
    let mut bad = raw.clone();
    bad[15..19].copy_from_slice(&u32::MAX.to_le_bytes());
    let (p, strings) = property("gCWaterSubZone_PS", bad);
    assert!(p.typed(&strings).is_err());
    let mut bad = raw;
    bad[14] = 2;
    let (p, strings) = property("gCWaterSubZone_PS", bad);
    assert!(p.typed(&strings).is_err());
    let (mut p, mut strings) = property("gCWaterSubZone_PS", vec![1, 0]);
    refuse(
        &mut p,
        &mut strings,
        &Value::WaterSubZone(Some(WaterFields {
            vector0: [0.; 3],
            points: vec![],
            scalar: 0.,
            vector1: [0.; 3],
            vector2: [0.; 4],
        })),
    );
}

fn linear_key(time: f32, values: &[f32], flags: [u8; 2]) -> Vec<u8> {
    [floats(&[time]), floats(values), flags.to_vec()].concat()
}
#[test]
fn linear_keys_preserve_uninterpreted_bytes_through_reorder_resize_and_value_changes() {
    for (ty, n) in [(LINEAR3, 3), (LINEAR4, 4)] {
        let a = linear_key(-0., &vec![1.; n], [0xA5, 0x5A]);
        let b = linear_key(7., &vec![2.; n], [0x12, 0x34]);
        let (mut p, mut strings) = property(ty, array(&[a.clone(), b.clone()]));
        no_op(&mut p, &mut strings);
        let mut value = p.typed(&strings).unwrap();
        match &mut value {
            Value::LinearVector(keys) => {
                assert_eq!(keys[0].flags(), [0xA5, 0x5A]);
                keys.reverse();
                keys.push(keys[1].clone());
                keys[2].value[0] = 99.;
            }
            Value::LinearQuaternion(keys) => {
                keys.reverse();
                keys.push(keys[1].clone());
                keys[2].value[0] = 99.;
            }
            _ => panic!(),
        }
        p.set_typed(&mut strings, &value, None).unwrap();
        let mut values = vec![1.; n];
        values[0] = 99.;
        assert_eq!(
            p.value,
            array(&[b, a, linear_key(-0., &values, [0xA5, 0x5A])])
        );
        assert_eq!(p.typed(&strings).unwrap(), value);
        no_op(&mut p, &mut strings);
        let empty = if n == 3 {
            Value::LinearVector(vec![])
        } else {
            Value::LinearQuaternion(vec![])
        };
        p.set_typed(&mut strings, &empty, None).unwrap();
        assert_eq!(p.value, [1, 0, 0, 0, 0]);
        p.set_typed(&mut strings, &value, None).unwrap();
    }
}

#[test]
fn bezier_keys_keep_five_wire_values_without_normalizing_or_sorting() {
    let keys = vec![
        BezierKey {
            time: 8.,
            values: [[1., 2., -0.]; 5],
        },
        BezierKey {
            time: -3.,
            values: [[4., 5., 6.]; 5],
        },
    ];
    let (mut p, mut strings) = property(BEZIER3, vec![1, 0, 0, 0, 0]);
    p.set_typed(&mut strings, &Value::BezierVector(keys.clone()), None)
        .unwrap();
    let raw: Vec<Vec<u8>> = keys
        .iter()
        .map(|key| {
            [
                floats(&[key.time]),
                key.values.iter().flat_map(|v| floats(v)).collect(),
            ]
            .concat()
        })
        .collect();
    assert_eq!(p.value, array(&raw));
    assert_eq!(p.typed(&strings).unwrap(), Value::BezierVector(keys));
    no_op(&mut p, &mut strings);
    let keys = vec![BezierKey {
        time: 1.,
        values: [[0., 0., 0., 2.]; 5],
    }];
    let (mut p, mut strings) = property(BEZIER4, vec![1, 0, 0, 0, 0]);
    p.set_typed(&mut strings, &Value::BezierQuaternion(keys.clone()), None)
        .unwrap();
    assert_eq!(p.typed(&strings).unwrap(), Value::BezierQuaternion(keys));
    no_op(&mut p, &mut strings);
}

#[test]
fn interpolator_exact_types_lengths_and_finite_components_are_checked() {
    for (ty, n, stride) in [
        (LINEAR3, 3, 18),
        (LINEAR4, 4, 22),
        (BEZIER3, 15, 64),
        (BEZIER4, 20, 84),
    ] {
        let mut key = floats(&[0.]);
        key.extend(floats(&vec![0.; n]));
        key.resize(stride, 0);
        let raw = array(&[key]);
        for end in 0..raw.len() {
            let (p, s) = property(ty, raw[..end].to_vec());
            assert!(p.typed(&s).is_err());
        }
        let mut bad = raw.clone();
        bad[0] = 0;
        assert!(property(ty, bad).0.typed(&property(ty, vec![]).1).is_err());
        let mut bad = raw.clone();
        bad[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(property(ty, bad).0.typed(&property(ty, vec![]).1).is_err());
        let mut bad = raw;
        bad[5..9].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(property(ty, bad).0.typed(&property(ty, vec![]).1).is_err());
    }
    let (mut p, mut s) = property(BEZIER3, vec![1, 0, 0, 0, 0]);
    refuse(&mut p, &mut s, &Value::BezierQuaternion(vec![]));
    refuse(
        &mut p,
        &mut s,
        &Value::BezierVector(vec![BezierKey {
            time: 0.,
            values: [[f32::INFINITY; 3]; 5],
        }]),
    );
    assert_eq!(
        Kind::of("bTInterpolatorLinear<class bCVector,struct bSKeyFrameBezier<class bCVector> >"),
        Kind::Opaque
    );
    assert_eq!(
        Kind::of("bTObjArray<struct other::gSRoutine>"),
        Kind::Opaque
    );
}

fn accessor(version: u16, props: Vec<Property>, tail: &[u8]) -> Vec<u8> {
    let mut out = Writer::default();
    out.u16(version);
    out.u8(1);
    out.u16(42);
    out.u8(77);
    out.u16(4);
    out.u16(43);
    out.u8(78);
    out.u16(201);
    out.u16(44);
    out.sized(|w| {
        Properties {
            version: 19,
            list: props,
        }
        .write(w);
        w.bytes(tail);
    });
    out.buf
}
fn nested(name: u16, ty: u16, bytes: Vec<u8>) -> Property {
    Property {
        name: StrRef(name),
        ty: StrRef(ty),
        version: 39,
        value: bytes,
    }
}
fn ref_array(items: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = (items.len() as u32).to_le_bytes().to_vec();
    for item in items {
        bytes.extend(item);
    }
    bytes
}

#[test]
fn ref_arrays_use_count_without_presence_and_preserve_accessor_headers_unknowns_and_class_data() {
    let a = accessor(
        211,
        vec![
            nested(5, 6, vec![0]),
            nested(7, 8, vec![0xAA, 0xBB]),
            nested(9, 10, 3u16.to_le_bytes().to_vec()),
        ],
        &[0xFE, 0xED, 3, 0],
    );
    let b = accessor(212, vec![nested(5, 6, vec![1])], &[0xAB, 0xCD]);
    let invalid = vec![17, 0, 0];
    let (mut p, mut s) = property(REFS, ref_array(&[a.clone(), b.clone(), invalid.clone()]));
    no_op(&mut p, &mut s);
    let Value::ReferenceArray(mut items) = p.typed(&s).unwrap() else {
        panic!()
    };
    assert_eq!(items[0].version(), 211);
    assert_eq!(items[0].body().unwrap().type_name(), "ConcreteFilter");
    assert!(items[2].body().is_none());
    items.reverse();
    items.push(items[2].clone());
    *items[3].body_mut().unwrap().get_mut("Enabled").unwrap() = Value::Bool(true);
    p.set_typed(&mut s, &Value::ReferenceArray(items.clone()), None)
        .unwrap();
    let changed = accessor(
        211,
        vec![
            nested(5, 6, vec![1]),
            nested(7, 8, vec![0xAA, 0xBB]),
            nested(9, 10, 3u16.to_le_bytes().to_vec()),
        ],
        &[0xFE, 0xED, 3, 0],
    );
    assert_eq!(p.value, ref_array(&[invalid, b, a, changed]));
    assert_eq!(p.typed(&s).unwrap(), Value::ReferenceArray(items.clone()));
    no_op(&mut p, &mut s);
    p.set_typed(&mut s, &Value::ReferenceArray(vec![]), None)
        .unwrap();
    assert_eq!(p.value, [0, 0, 0, 0]);
    p.set_typed(&mut s, &Value::ReferenceArray(items), None)
        .unwrap();
    for ty in [
        REFS,
        "bTRefPtrArray<class gCStateGraphState *>",
        "bTRefPtrArray<class gCDynamicLayer *>",
        "bTRefPtrArray<class gCGeometryLayer *>",
    ] {
        for raw in [vec![], vec![0, 0, 0, 0]] {
            let (mut p, mut s) = property(ty, raw);
            no_op(&mut p, &mut s);
        }
    }
}

#[test]
fn ref_array_rejects_corrupt_objects_wrong_donors_and_late_string_or_opaque_edits_atomically() {
    let raw = ref_array(&[
        accessor(
            211,
            vec![
                nested(9, 10, 3u16.to_le_bytes().to_vec()),
                nested(7, 8, vec![7, 8]),
            ],
            &[2, 0],
        ),
        vec![1, 0, 0],
    ]);
    for end in 1..raw.len() {
        let (p, s) = property(REFS, raw[..end].to_vec());
        assert!(p.typed(&s).is_err());
    }
    let (mut p, mut s) = property(REFS, raw.clone());
    let Value::ReferenceArray(mut items) = p.typed(&s).unwrap() else {
        panic!()
    };
    *items[0].body_mut().unwrap().get_mut("Label").unwrap() = Value::String("pending".into());
    if let Value::Opaque { bytes, .. } = items[0].body_mut().unwrap().get_mut("Unknown").unwrap() {
        bytes.push(9);
    }
    refuse(&mut p, &mut s, &Value::ReferenceArray(items));
    let Value::ReferenceArray(mut items) = p.typed(&s).unwrap() else {
        panic!()
    };
    s[2] = "changed hidden index".into();
    let Value::ReferenceArray(current) = p.typed(&s).unwrap() else {
        panic!()
    };
    *items[0].body_mut().unwrap() = current[0].body().unwrap().clone();
    refuse(&mut p, &mut s, &Value::ReferenceArray(items));
    let (value, wrong_strings) = property("bTRefPtrArray<class gCStateGraphState *>", raw);
    refuse(&mut p, &mut s, &value.typed(&wrong_strings).unwrap());
    for raw in [
        vec![255, 255, 255, 255],
        vec![1, 0, 0, 0, 1, 0, 2],
        vec![0, 0, 0, 0, 0],
    ] {
        let (p, s) = property(REFS, raw);
        assert!(p.typed(&s).is_err());
    }
    assert_eq!(Kind::of("bTRefPtrArray<class Unknown *>"), Kind::Opaque);
}

#[test]
fn reference_array_depth_is_bounded_even_through_opaque_class_data_headers() {
    let (mut p, mut s) = property(REFS, vec![]);
    s.push(REFS.into());
    let index = (s.len() - 1) as u16;
    let mut raw = vec![0, 0, 0, 0];
    for _ in 0..40 {
        raw = ref_array(&[accessor(211, vec![nested(5, index, raw)], &[1, 0])]);
    }
    p.value = raw;
    assert!(p.typed(&s).unwrap_err().reason.contains("depth"));
    refuse(&mut p, &mut s, &Value::ReferenceArray(vec![]));
}
