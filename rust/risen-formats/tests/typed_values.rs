use risen_formats::{
    archive::StrRef,
    bin_io::Writer,
    lrent::PropertyId,
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
    value::{ArrayElement, EnumDomain, Kind, Value},
};

fn object(ty: &str, value: Vec<u8>) -> (PropertyObject, Vec<String>) {
    let strings = vec!["UnparsedClass".into(), "Test".into(), ty.into()];
    let p = Property {
        name: StrRef(1),
        ty: StrRef(2),
        version: 77,
        value,
    };
    (
        PropertyObject {
            version: 9,
            body: Some(ObjectBody {
                unknown1: 12,
                unknown2: 3,
                class: StrRef(0),
                unknown3: 4,
                unknown4: 5,
                class_version: 6,
                unknown5: 7,
                props: Properties {
                    version: 8,
                    list: vec![p],
                },
                data: ClassData::Raw(vec![0xAB, 0xCD, 0xEF, 0x12, 0x34]),
            }),
        },
        strings,
    )
}

fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}
fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn refuse(ty: &str, original: Vec<u8>, value: Value, domain: Option<&EnumDomain<'_>>) {
    let (mut o, mut s) = object(ty, original);
    let original = bytes(&o);
    let table = s.clone();
    assert!(o.set_typed(&mut s, "Test", &value, domain).is_err(), "{ty}");
    assert_eq!(bytes(&o), original, "{ty}");
    assert_eq!(s, table);
}

fn array(raw: &[u8], count: u32) -> Vec<u8> {
    let mut b = vec![1];
    b.extend_from_slice(&count.to_le_bytes());
    b.extend_from_slice(raw);
    b
}

#[test]
fn ranges_euler_and_colours_have_strict_distinct_layouts_and_preserve_alignment() {
    let cases = [
        (
            "bCEulerAngles",
            floats(&[0.; 3]),
            Value::EulerAngles([1., 2., -0.]),
        ),
        ("bCRange1", floats(&[0.; 2]), Value::Range1([3., -4.])),
        (
            "bCRange2",
            floats(&[0.; 4]),
            Value::Range2([1., 2., 3., 4.]),
        ),
        (
            "bCRange3",
            floats(&[0.; 6]),
            Value::Range3([1., 2., 3., 4., 5., 6.]),
        ),
        ("bCRange4", floats(&[0.; 8]), Value::Range4([1.; 8])),
        (
            "bCFloatColor",
            [vec![12, 34, 56, 78], floats(&[0.; 3])].concat(),
            Value::FloatColor([2., -1., -0.]),
        ),
        (
            "bCFloatAlphaColor",
            [vec![87, 65, 43, 21], floats(&[0.; 4])].concat(),
            Value::FloatAlphaColor([2., -1., 0., 0.5]),
        ),
        ("bCByteColor", vec![0; 3], Value::ByteColor([255, 128, 1])),
        (
            "bCByteAlphaColor",
            vec![0; 4],
            Value::ByteAlphaColor([255, 128, 1, 99]),
        ),
    ];
    for (ty, raw, next) in cases {
        let (mut o, mut s) = object(ty, raw.clone());
        let before = o.typed(&s, "Test").unwrap();
        let edit = o.set_typed(&mut s, "Test", &next, None).unwrap();
        assert!(edit.changed);
        assert_eq!(o.typed(&s, "Test").unwrap(), next);
        if ty.starts_with("bCFloat") {
            assert_eq!(edit.after_bytes[..4], raw[..4]);
        }
        o.set_typed(&mut s, "Test", &before, None).unwrap();
        assert_eq!(o.body.unwrap().props.list[0].value, raw);
    }
    refuse("bCRange3", floats(&[0.; 2]), Value::Range3([1.; 6]), None);
    refuse(
        "bCRange1",
        floats(&[0.; 2]),
        Value::Range1([0., f32::NAN]),
        None,
    );
    refuse(
        "bCFloatColor",
        floats(&[0.; 3]),
        Value::FloatColor([1.; 3]),
        None,
    );
    refuse("bCFloatColor", vec![0; 16], Value::Vector3([1.; 3]), None);
    refuse(
        "bCByteAlphaColor",
        vec![0; 4],
        Value::ByteColor([1; 3]),
        None,
    );
}

#[test]
fn array_empty_forms_resize_and_float_bits_are_lossless() {
    for raw in [vec![], vec![0], vec![1, 0, 0, 0, 0]] {
        let (mut o, mut s) = object("bTValArray<float>", raw.clone());
        let empty = o.typed(&s, "Test").unwrap();
        assert_eq!(empty, Value::Array(vec![]));
        assert!(!o.set_typed(&mut s, "Test", &empty, None).unwrap().changed);
        let next = Value::Array(vec![
            ArrayElement::new(Value::Float(-0.)),
            ArrayElement::new(Value::Float(3.5)),
        ]);
        let edit = o.set_typed(&mut s, "Test", &next, None).unwrap();
        assert_eq!(edit.after_bytes, array(&floats(&[-0., 3.5]), 2));
        assert_eq!(o.typed(&s, "Test").unwrap(), next);
        o.set_typed(&mut s, "Test", &Value::Array(vec![]), None)
            .unwrap();
        assert_eq!(o.body.unwrap().props.list[0].value, [1, 0, 0, 0, 0]);
    }
    let (mut o, mut s) = object("bTValArray<float>", array(&floats(&[0.]), 1));
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    elements[0].value = Value::Float(-0.);
    assert!(
        o.set_typed(&mut s, "Test", &Value::Array(elements), None)
            .unwrap()
            .changed
    );
    assert_eq!(
        &o.body.unwrap().props.list[0].value[5..],
        &(-0.0f32).to_le_bytes()
    );
}

#[test]
fn array_strings_preserve_duplicate_indices_and_commit_all_new_text_atomically() {
    let (mut o, mut s) = object("bTObjArray<class bCString>", array(&[4, 0, 3, 0], 2));
    s.extend(["same".into(), "same".into()]);
    let original = bytes(&o);
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    assert!(
        !o.set_typed(&mut s, "Test", &Value::Array(elements.clone()), None)
            .unwrap()
            .changed
    );
    elements.swap(0, 1);
    elements.extend([
        ArrayElement::new(Value::String("new-a".into())),
        ArrayElement::new(Value::String("new-b".into())),
        ArrayElement::new(Value::String("new-a".into())),
    ]);
    let edit = o
        .set_typed(&mut s, "Test", &Value::Array(elements), None)
        .unwrap();
    assert_eq!(edit.after_bytes, array(&[3, 0, 4, 0, 5, 0, 6, 0, 5, 0], 5));
    assert_eq!(&s[5..], &["new-a", "new-b"]);
    let before = bytes(&o);
    let table = s.clone();
    let invalid = Value::Array(vec![
        ArrayElement::new(Value::String("pending".into())),
        ArrayElement::new(Value::String("bad\0".into())),
    ]);
    assert!(o.set_typed(&mut s, "Test", &invalid, None).is_err());
    assert_eq!(bytes(&o), before);
    assert_eq!(s, table);
    assert_ne!(before, original);

    let (mut o, mut s) = object("bTObjArray<class bCString>", vec![0]);
    s.resize(65535, "existing".into());
    let before = bytes(&o);
    let table = s.clone();
    let next = Value::Array(vec![
        ArrayElement::new(Value::String("last".into())),
        ArrayElement::new(Value::String("overflow".into())),
    ]);
    assert!(o.set_typed(&mut s, "Test", &next, None).is_err());
    assert_eq!(bytes(&o), before);
    assert_eq!(s, table);
    let next = Value::Array(vec![
        ArrayElement::new(Value::String("last".into())),
        ArrayElement::new(Value::String("last".into())),
    ]);
    let edit = o.set_typed(&mut s, "Test", &next, None).unwrap();
    assert_eq!(edit.after_bytes, array(&[255, 255, 255, 255], 2));
    assert_eq!(s.len(), 65536);
}

#[test]
fn array_donors_keep_proxy_guid_and_colour_metadata_during_reorder_and_clone() {
    let mut first = vec![42, 17, 1];
    first.extend_from_slice(&[0xAB; 16]);
    first.extend_from_slice(&123u32.to_le_bytes());
    let second = vec![51, 19, 0];
    let (mut o, mut s) = object(
        "bTObjArray<class eCEntityProxy>",
        array(&[first.clone(), second.clone()].concat(), 2),
    );
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    elements.swap(0, 1);
    let mut clone = elements[1].clone();
    clone.value = Value::EntityProxy(None);
    elements.push(clone);
    let next = Value::Array(elements);
    let edit = o.set_typed(&mut s, "Test", &next, None).unwrap();
    assert_eq!(
        edit.after_bytes,
        array(&[second, first, vec![42, 17, 0]].concat(), 3)
    );
    assert_eq!(o.typed(&s, "Test").unwrap(), next);
    refuse(
        "bTObjArray<class eCEntityProxy>",
        vec![0],
        Value::Array(vec![ArrayElement::new(Value::EntityProxy(None))]),
        None,
    );
    for (ty, raw, value) in [
        (
            "bTObjArray<class bCGuid>",
            [vec![0; 16], vec![1, 42, 43, 44]].concat(),
            Value::Guid {
                guid: [1; 16],
                valid: false,
            },
        ),
        (
            "bTObjArray<class bCFloatColor>",
            [vec![42, 43, 44, 45], floats(&[0.; 3])].concat(),
            Value::FloatColor([2., 3., 4.]),
        ),
    ] {
        let (mut o, mut s) = object(ty, array(&raw, 1));
        let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
            panic!()
        };
        elements[0].value = value;
        elements.push(elements[0].clone());
        let edit = o
            .set_typed(&mut s, "Test", &Value::Array(elements), None)
            .unwrap();
        let len = raw.len();
        assert_eq!(edit.after_bytes[5..5 + len], edit.after_bytes[5 + len..]);
        if ty.contains("bCGuid") {
            assert_eq!(&edit.after_bytes[22..25], &[42, 43, 44]);
        } else {
            assert_eq!(&edit.after_bytes[5..9], &[42, 43, 44, 45]);
        }
    }
}

#[test]
fn enum_arrays_use_raw_u32_and_validate_changes_and_new_members() {
    let ty = "bTValArray<enum gEGender>";
    let (mut o, mut s) = object(ty, array(&u32::MAX.to_le_bytes(), 1));
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    assert!(
        !o.set_typed(&mut s, "Test", &Value::Array(elements.clone()), None)
            .unwrap()
            .changed
    );
    elements[0].value = Value::Enum {
        name: "gEGender".into(),
        value: 0,
    };
    let edit = o
        .set_typed(&mut s, "Test", &Value::Array(elements), None)
        .unwrap();
    assert_eq!(edit.after_bytes, array(&0u32.to_le_bytes(), 1));
    refuse(
        ty,
        vec![0],
        Value::Array(vec![ArrayElement::new(Value::Enum {
            name: "gEGender".into(),
            value: u32::MAX,
        })]),
        None,
    );
    let unknown = "bTValArray<enum Future>";
    let next = Value::Array(vec![ArrayElement::new(Value::Enum {
        name: "Future".into(),
        value: 0,
    })]);
    refuse(unknown, vec![0], next.clone(), None);
    let domain = EnumDomain::Values {
        name: "Future",
        values: &[0, 7],
    };
    let (mut o, mut s) = object(unknown, vec![0]);
    assert!(o.set_typed(&mut s, "Test", &next, Some(&domain)).is_ok());

    let ty = "bTValArray<enum eERigidbody_Flag>";
    let (mut o, mut s) = object(ty, array(&0x100u32.to_le_bytes(), 1));
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    elements[0].value = Value::Enum {
        name: "eERigidbody_Flag".into(),
        value: 0x101,
    };
    let edit = o
        .set_typed(&mut s, "Test", &Value::Array(elements.clone()), None)
        .unwrap();
    assert_eq!(edit.after_bytes, array(&0x101u32.to_le_bytes(), 1));
    elements[0].value = Value::Enum {
        name: "eERigidbody_Flag".into(),
        value: 1,
    };
    assert!(
        o.set_typed(&mut s, "Test", &Value::Array(elements), None)
            .is_err()
    );
    refuse(
        ty,
        vec![0],
        Value::Array(vec![ArrayElement::new(Value::Enum {
            name: "eERigidbody_Flag".into(),
            value: 0x100,
        })]),
        None,
    );
}

#[test]
fn string_proxy_arrays_preserve_headers_and_roll_back_multiple_pending_strings() {
    let ty = "bTObjArray<class eCEntityStringProxy>";
    let raw = array(&[42, 17, 0, 51, 19, 1, 3, 0], 2);
    let (mut o, mut s) = object(ty, raw);
    s.push("".into());
    let Value::Array(mut elements) = o.typed(&s, "Test").unwrap() else {
        panic!()
    };
    assert_eq!(elements[0].value, Value::StringProxy(None));
    assert_eq!(elements[1].value, Value::StringProxy(Some("".into())));
    elements[0].value = Value::StringProxy(Some("first".into()));
    elements[1].value = Value::StringProxy(Some("second".into()));
    let edit = o
        .set_typed(&mut s, "Test", &Value::Array(elements.clone()), None)
        .unwrap();
    assert_eq!(
        edit.after_bytes,
        array(&[42, 17, 1, 4, 0, 51, 19, 1, 5, 0], 2)
    );
    assert_eq!(&s[4..], &["first", "second"]);
    elements[0].value = Value::StringProxy(Some("pending".into()));
    elements[1].value = Value::StringProxy(Some("\u{100}".into()));
    let before = bytes(&o);
    let table = s.clone();
    assert!(
        o.set_typed(&mut s, "Test", &Value::Array(elements), None)
            .is_err()
    );
    assert_eq!(bytes(&o), before);
    assert_eq!(s, table);
}

#[test]
fn malformed_arrays_and_incompatible_donors_refuse_without_partial_changes() {
    for raw in [
        vec![0, 0],
        vec![2],
        vec![2, 0, 0, 0, 0],
        vec![1],
        vec![1, 255, 255, 255, 255],
        array(&[0, 0, 0], 1),
        array(&[0; 5], 1),
    ] {
        refuse("bTValArray<float>", raw, Value::Array(vec![]), None);
    }
    refuse(
        "bTValArray<float>",
        array(&floats(&[f32::NAN]), 1),
        Value::Array(vec![]),
        None,
    );
    refuse(
        "bTObjArray<class eCEntityProxy>",
        array(&[1, 0, 2], 1),
        Value::Array(vec![]),
        None,
    );
    refuse(
        "bTObjArray<class bCString>",
        array(&[255, 255], 1),
        Value::Array(vec![]),
        None,
    );
    let (a, s) = object("bTValArray<int>", array(&0i32.to_le_bytes(), 1));
    let donor = a.typed(&s, "Test").unwrap();
    refuse("bTValArray<float>", vec![0], donor, None);
    for ty in [
        "bTObjArray<class Unknown>",
        "bTObjArray<class ns::bCString>",
        "bTValArray<class bTObjArray<int>>",
        "bTValArray<float",
        "bTRefPtrArray<class Unknown *>",
    ] {
        assert_eq!(Kind::of(ty), Kind::Opaque);
        refuse(ty, vec![0], Value::Array(vec![]), None);
    }
    let (a, mut s) = object("bTObjArray<class bCString>", array(&[3, 0], 1));
    s.push("original".into());
    let donor = a.typed(&s, "Test").unwrap();
    let (mut b, mut target) = object("bTObjArray<class bCString>", vec![0]);
    target.push("different".into());
    let before = bytes(&b);
    assert!(b.set_typed(&mut target, "Test", &donor, None).is_err());
    assert_eq!(bytes(&b), before);
}

#[test]
fn integer_wire_widths_ranges_and_types_are_checked_without_touching_metadata() {
    for (ty, raw, value, expected) in [
        ("char", vec![0], Value::Integer(255), vec![255]),
        (
            "short",
            vec![0; 2],
            Value::Integer(-32768),
            i16::MIN.to_le_bytes().to_vec(),
        ),
        (
            "int",
            vec![0; 4],
            Value::Integer(i32::MIN as i64),
            i32::MIN.to_le_bytes().to_vec(),
        ),
        (
            "long",
            vec![0; 4],
            Value::Integer(i32::MAX as i64),
            i32::MAX.to_le_bytes().to_vec(),
        ),
        ("bool", vec![0], Value::Bool(true), vec![1]),
    ] {
        let (mut o, mut s) = object(ty, raw.clone());
        let original = bytes(&o);
        let old = o.typed(&s, "Test").unwrap();
        let edit = o.set_typed(&mut s, "Test", &value, None).unwrap();
        assert!(edit.changed);
        assert_eq!(edit.name, "Test");
        assert_eq!(edit.type_name, ty);
        assert_eq!(o.body.as_ref().unwrap().props.list[0].value, expected);
        assert_eq!(o.typed(&s, "Test").unwrap(), value);
        o.set_typed(&mut s, "Test", &old, None).unwrap();
        assert_eq!(bytes(&o), original);
    }
    for value in [-1, 256, i64::MAX] {
        refuse("char", vec![0], Value::Integer(value), None);
    }
    for value in [-32769, 32768] {
        refuse("short", vec![0; 2], Value::Integer(value), None);
    }
    for ty in ["int", "long"] {
        for value in [i32::MIN as i64 - 1, i32::MAX as i64 + 1] {
            refuse(ty, vec![0; 4], Value::Integer(value), None);
        }
    }
    refuse("int", vec![0; 4], Value::Float(1.), None);
    refuse("bool", vec![2], Value::Bool(false), None);
    refuse("long", vec![0; 8], Value::Integer(5), None);
}

#[test]
fn float_vectors_quaternions_boxes_matrices_and_motions_preserve_exact_f32_bits() {
    let cases = [
        ("float", vec![0.; 1], Value::Float(-0.)),
        ("bCVector2", vec![0.; 2], Value::Vector2([1., -2.])),
        ("bCVector", vec![0.; 3], Value::Vector3([1., 2., 3.])),
        ("bCVector4", vec![0.; 4], Value::Vector4([1., 2., 3., 4.])),
        (
            "bCQuaternion",
            vec![0., 0., 0., 1.],
            Value::Quaternion([0., 1., 0., 0.]),
        ),
        (
            "bCBox",
            vec![0.; 6],
            Value::Box([-1., -2., -3., 4., 5., 6.]),
        ),
        ("bCMatrix", vec![0.; 16], Value::Matrix([1.; 16])),
        (
            "bCMotion",
            vec![0., 0., 0., 0., 0., 0., 1.],
            Value::Motion {
                position: [1., 2., 3.],
                rotation: [0., 1., 0., 0.],
            },
        ),
    ];
    for (ty, raw, value) in cases {
        let (mut o, mut s) = object(ty, floats(&raw));
        let original = bytes(&o);
        let old = o.typed(&s, "Test").unwrap();
        assert!(o.set_typed(&mut s, "Test", &value, None).unwrap().changed);
        assert_eq!(o.typed(&s, "Test").unwrap(), value);
        if ty == "float" {
            assert_eq!(
                o.body.as_ref().unwrap().props.list[0].value,
                (-0.0f32).to_le_bytes()
            );
        }
        o.set_typed(&mut s, "Test", &old, None).unwrap();
        assert_eq!(bytes(&o), original);
    }
    refuse("float", floats(&[0.]), Value::Float(f32::NAN), None);
    refuse("float", floats(&[f32::INFINITY]), Value::Float(0.), None);
    refuse(
        "bCVector",
        floats(&[0.; 3]),
        Value::Vector3([0., f32::NEG_INFINITY, 1.]),
        None,
    );
    refuse(
        "bCQuaternion",
        floats(&[0.; 4]),
        Value::Vector4([0.; 4]),
        None,
    );
    refuse(
        "bCMotion",
        floats(&[0.; 7]),
        Value::Motion {
            position: [0.; 3],
            rotation: [0., 0., f32::NAN, 1.],
        },
        None,
    );
}

#[test]
fn string_edits_append_or_reuse_without_remapping_unknown_data_or_duplicate_indices() {
    let (mut o, mut s) = object("bCString", 4u16.to_le_bytes().to_vec());
    s.extend(["same".into(), "same".into()]);
    let original = bytes(&o);
    let old = s.clone();
    assert!(
        !o.set_typed(&mut s, "Test", &Value::String("same".into()), None)
            .unwrap()
            .changed
    );
    assert_eq!(bytes(&o), original);
    assert_eq!(s, old);
    o.set_typed(&mut s, "Test", &Value::String("caf\u{e9}".into()), None)
        .unwrap();
    assert_eq!(s.last().unwrap(), "caf\u{e9}");
    assert_eq!(&s[..old.len()], &old);
    assert_eq!(
        o.body.as_ref().unwrap().props.list[0].value,
        5u16.to_le_bytes()
    );
    let before = bytes(&o);
    let table = s.clone();
    for text in ["Привет".into(), "bad\0text".into(), "a".repeat(65536)] {
        assert!(
            o.set_typed(&mut s, "Test", &Value::String(text), None)
                .is_err()
        );
        assert_eq!(bytes(&o), before);
        assert_eq!(s, table);
    }
    let latin1 = "\u{ff}".repeat(65535);
    o.set_typed(&mut s, "Test", &Value::String(latin1.clone()), None)
        .unwrap();
    assert_eq!(o.typed(&s, "Test").unwrap(), Value::String(latin1));
    refuse(
        "bCString",
        65535u16.to_le_bytes().to_vec(),
        Value::String("new".into()),
        None,
    );
}

#[test]
fn full_string_table_reuses_existing_values_but_refuses_overflow_atomically() {
    let (mut o, mut s) = object("bCString", 3u16.to_le_bytes().to_vec());
    s.push("old".into());
    s.resize(65536, "filler".into());
    let original = bytes(&o);
    let table = s.clone();
    assert!(
        o.set_typed(&mut s, "Test", &Value::String("new".into()), None)
            .is_err()
    );
    assert_eq!(bytes(&o), original);
    assert_eq!(s, table);
    o.set_typed(&mut s, "Test", &Value::String("filler".into()), None)
        .unwrap();
    assert_eq!(s.len(), 65536);
    s.pop();
    o.set_typed(&mut s, "Test", &Value::String("last slot".into()), None)
        .unwrap();
    assert_eq!(s.len(), 65536);
    assert_eq!(
        o.body.as_ref().unwrap().props.list[0].value,
        u16::MAX.to_le_bytes()
    );
}

#[test]
fn script_proxies_preserve_headers_and_distinguish_absent_and_empty_strings() {
    for ty in [
        "eCScriptProxyScript",
        "gCScriptProxyAIState",
        "gCScriptProxyAIFunction",
        "eCEntityStringProxy",
    ] {
        let (mut o, mut s) = object(ty, vec![0x34, 0x12, 0]);
        let original = bytes(&o);
        o.set_typed(
            &mut s,
            "Test",
            &Value::StringProxy(Some(String::new())),
            None,
        )
        .unwrap();
        assert_eq!(
            o.typed(&s, "Test").unwrap(),
            Value::StringProxy(Some(String::new()))
        );
        assert_eq!(
            &o.body.as_ref().unwrap().props.list[0].value[..3],
            &[0x34, 0x12, 1]
        );
        o.set_typed(&mut s, "Test", &Value::StringProxy(None), None)
            .unwrap();
        assert_eq!(bytes(&o), original);
        refuse(ty, vec![1, 0, 2], Value::StringProxy(None), None);
        refuse(ty, vec![1, 0, 1, 0], Value::StringProxy(None), None);
    }
}

#[test]
fn guid_padding_and_entity_proxy_versions_and_property_ids_are_retained() {
    let mut raw = vec![0x77; 16];
    raw.extend([1, 0xAB, 0xCD, 0xEF]);
    let (mut o, mut s) = object("bCGuid", raw);
    let original = bytes(&o);
    let old = o.typed(&s, "Test").unwrap();
    o.set_typed(
        &mut s,
        "Test",
        &Value::Guid {
            guid: [0x11; 16],
            valid: false,
        },
        None,
    )
    .unwrap();
    assert_eq!(
        &o.body.as_ref().unwrap().props.list[0].value[17..],
        &[0xAB, 0xCD, 0xEF]
    );
    o.set_typed(&mut s, "Test", &old, None).unwrap();
    assert_eq!(bytes(&o), original);
    for ty in ["eCEntityProxy", "eCTemplateEntityProxy"] {
        let (mut o, mut s) = object(ty, vec![0x34, 0x12, 0]);
        let original = bytes(&o);
        let id = PropertyId {
            guid: [0x55; 16],
            extra: 0xAABBCCDD,
        };
        o.set_typed(&mut s, "Test", &Value::EntityProxy(Some(id)), None)
            .unwrap();
        assert_eq!(o.typed(&s, "Test").unwrap(), Value::EntityProxy(Some(id)));
        assert_eq!(
            &o.body.as_ref().unwrap().props.list[0].value[..2],
            &[0x34, 0x12]
        );
        o.set_typed(&mut s, "Test", &Value::EntityProxy(None), None)
            .unwrap();
        assert_eq!(bytes(&o), original);
        refuse(ty, vec![1, 0, 1, 0], Value::EntityProxy(None), None);
    }
}

#[test]
fn enums_require_the_right_domain_and_flag_edits_preserve_unknown_bits_and_version() {
    let ty = "bTPropertyContainer<enum gEGender>";
    let raw = vec![0x34, 0x12, 0, 0, 0, 0];
    let value = Value::Enum {
        name: "gEGender".into(),
        value: 1,
    };
    let (mut automatic, mut strings) = object(ty, raw.clone());
    assert!(
        automatic
            .set_typed(&mut strings, "Test", &value, None)
            .unwrap()
            .changed
    );
    refuse(
        ty,
        raw.clone(),
        value.clone(),
        Some(&EnumDomain::Values {
            name: "Other",
            values: &[0, 1],
        }),
    );
    refuse(
        ty,
        raw.clone(),
        Value::Enum {
            name: "gEGender".into(),
            value: 2,
        },
        Some(&EnumDomain::Values {
            name: "gEGender",
            values: &[0, 1],
        }),
    );
    let (mut o, mut s) = object(ty, raw);
    o.set_typed(
        &mut s,
        "Test",
        &value,
        Some(&EnumDomain::Values {
            name: "gEGender",
            values: &[0, 1],
        }),
    )
    .unwrap();
    assert_eq!(
        &o.body.as_ref().unwrap().props.list[0].value[..2],
        &[0x34, 0x12]
    );
    let ty = "bTPropertyContainer<enum eERigidbody_Flag>";
    let mut raw = vec![201, 0];
    raw.extend_from_slice(&0x100u32.to_le_bytes());
    let rule = EnumDomain::Flags {
        name: "eERigidbody_Flag",
        mask: 0xFF,
    };
    refuse(
        ty,
        raw.clone(),
        Value::Enum {
            name: "eERigidbody_Flag".into(),
            value: 1,
        },
        Some(&rule),
    );
    let (mut o, mut s) = object(ty, raw);
    o.set_typed(
        &mut s,
        "Test",
        &Value::Enum {
            name: "eERigidbody_Flag".into(),
            value: 0x101,
        },
        Some(&rule),
    )
    .unwrap();
    assert_eq!(
        o.body.as_ref().unwrap().props.list[0].value,
        vec![201, 0, 1, 1, 0, 0]
    );
}

#[test]
fn opaque_missing_duplicate_and_malformed_properties_refuse_without_changing_the_object_or_strings()
{
    let (mut o, mut s) = object("FutureValue", vec![4, 5, 6]);
    let original = bytes(&o);
    let value = o.typed(&s, "Test").unwrap();
    assert!(matches!(value, Value::Opaque { .. }));
    assert!(o.set_typed(&mut s, "Test", &value, None).is_err());
    assert_eq!(bytes(&o), original);
    assert_eq!(Kind::of("bTPropertyContainer<enum >"), Kind::Opaque);
    let (mut o, mut s) = object("bool", vec![0]);
    let prop = o.body.as_ref().unwrap().props.list[0].clone();
    o.body.as_mut().unwrap().props.list.push(prop);
    let original = bytes(&o);
    let table = s.clone();
    assert!(
        o.set_typed(&mut s, "Test", &Value::Bool(true), None)
            .is_err()
    );
    assert!(
        o.set_typed(&mut s, "Absent", &Value::Bool(true), None)
            .is_err()
    );
    assert_eq!(bytes(&o), original);
    assert_eq!(s, table);
    o.body.as_mut().unwrap().props.list[1].name = StrRef(999);
    let original = bytes(&o);
    assert!(
        o.set_typed(&mut s, "Test", &Value::Bool(true), None)
            .is_err()
    );
    assert_eq!(bytes(&o), original);
    o.body = None;
    assert!(
        o.set_typed(&mut s, "Test", &Value::Bool(true), None)
            .is_err()
    );
}
