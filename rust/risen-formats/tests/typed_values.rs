use risen_formats::{
    archive::StrRef,
    bin_io::Writer,
    lrent::PropertyId,
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
    value::{EnumDomain, Kind, Value},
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
