use risen_formats::{
    archive::StrRef,
    bin_io::Writer,
    props::{Properties, Property},
    value::{ArrayElement, EnumDomain, Kind, Value},
};

fn table() -> Vec<String> {
    [
        "Test",
        "gCSkillValue",
        "Amount",
        "long",
        "Text",
        "bCString",
        "Future",
        "UnknownType",
        "Other",
        "bTObjArray<class gCSkillValue>",
        "Nested",
        "Gender",
        "bTPropertyContainer<enum gEGender>",
        "same",
        "same",
        "bTObjArray<class bCString>",
    ]
    .map(String::from)
    .to_vec()
}

fn prop(name: u16, ty: u16, value: Vec<u8>) -> Property {
    Property {
        name: StrRef(name),
        ty: StrRef(ty),
        version: 17,
        value,
    }
}

fn base(properties: Vec<Property>, tail: &[u8]) -> Vec<u8> {
    let mut payload = Writer::default();
    Properties {
        version: 37,
        list: properties,
    }
    .write(&mut payload);
    payload.bytes(tail);
    let mut out = Writer::default();
    out.u16(211);
    out.u32(payload.buf.len().try_into().unwrap());
    out.bytes(&payload.buf);
    out.buf
}

fn array(elements: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Writer::default();
    out.u8(1);
    out.u32(elements.len().try_into().unwrap());
    for item in elements {
        out.bytes(item);
    }
    out.buf
}

fn value_property(raw: Vec<u8>) -> Property {
    prop(0, 1, raw)
}

fn unchanged(p: &mut Property, strings: &mut Vec<String>) {
    let before = p.value.clone();
    let table = strings.clone();
    let value = p.typed(strings).unwrap();
    let edit = p.set_typed(strings, &value, None).unwrap();
    assert!(!edit.changed);
    assert_eq!(p.value, before);
    assert_eq!(edit.before_bytes, before);
    assert_eq!(edit.after_bytes, before);
    assert_eq!(*strings, table);
}

fn refusal(p: &mut Property, strings: &mut Vec<String>, next: &Value) {
    let before = p.value.clone();
    let table = strings.clone();
    assert!(p.set_typed(strings, next, None).is_err());
    assert_eq!(p.value, before);
    assert_eq!(*strings, table);
}

#[test]
fn object_fields_retain_versions_duplicate_indices_unknown_values_and_class_data() {
    let mut strings = table();
    let mut p = value_property(base(
        vec![
            prop(2, 3, 42i32.to_le_bytes().to_vec()),
            prop(4, 5, 14u16.to_le_bytes().to_vec()),
            prop(6, 7, vec![0xDE, 0xAD, 0xBE, 0xEF]),
        ],
        &[0x34, 0x12, 0xFE, 0xBA, 0xCD],
    ));
    unchanged(&mut p, &mut strings);
    let Value::Object(mut object) = p.typed(&strings).unwrap() else {
        panic!()
    };
    assert_eq!(object.version(), 211);
    assert_eq!(object.properties_version(), 37);
    assert_eq!(object.type_name(), "gCSkillValue");
    assert_eq!(object.fields().len(), 3);
    assert_eq!(object.fields()[0].name(), "Amount");
    assert_eq!(object.fields()[0].type_name(), "long");
    assert_eq!(object.fields()[0].version(), 17);
    *object.get_mut("Amount").unwrap() = Value::Integer(-75);
    let edit = p
        .set_typed(&mut strings, &Value::Object(object.clone()), None)
        .unwrap();
    assert!(edit.changed);
    assert_eq!(
        edit.after_bytes,
        base(
            vec![
                prop(2, 3, (-75i32).to_le_bytes().to_vec()),
                prop(4, 5, 14u16.to_le_bytes().to_vec()),
                prop(6, 7, vec![0xDE, 0xAD, 0xBE, 0xEF]),
            ],
            object.class_data()
        )
    );
    assert_eq!(p.typed(&strings).unwrap(), Value::Object(object));
    unchanged(&mut p, &mut strings);
}

#[test]
fn nested_strings_stage_together_and_late_errors_roll_back_everything() {
    let mut strings = table();
    let nested = base(vec![prop(4, 5, 13u16.to_le_bytes().to_vec())], &[1, 0]);
    let mut p = value_property(base(
        vec![
            prop(4, 5, 14u16.to_le_bytes().to_vec()),
            prop(10, 1, nested),
            prop(2, 3, vec![0; 4]),
        ],
        &[],
    ));
    let Value::Object(mut object) = p.typed(&strings).unwrap() else {
        panic!()
    };
    *object.get_mut("Text").unwrap() = Value::String("new text".into());
    let Value::Object(child) = object.get_mut("Nested").unwrap() else {
        panic!()
    };
    *child.get_mut("Text").unwrap() = Value::String("another text".into());
    *object.get_mut("Amount").unwrap() = Value::Integer(i32::MAX as i64 + 1);
    refusal(&mut p, &mut strings, &Value::Object(object.clone()));
    *object.get_mut("Amount").unwrap() = Value::Integer(75);
    let count = strings.len();
    p.set_typed(&mut strings, &Value::Object(object.clone()), None)
        .unwrap();
    assert_eq!(&strings[count..], &["new text", "another text"]);
    assert_eq!(p.typed(&strings).unwrap(), Value::Object(object));
    unchanged(&mut p, &mut strings);
}

#[test]
fn object_arrays_reorder_clone_resize_and_retain_each_donors_class_data() {
    let mut strings = table();
    let a = base(vec![prop(2, 3, 1i32.to_le_bytes().to_vec())], &[0xAB, 0xCD]);
    let mut b = base(vec![prop(2, 3, 2i32.to_le_bytes().to_vec())], &[0xEF, 0x12]);
    b[..2].copy_from_slice(&219u16.to_le_bytes());
    let mut p = prop(0, 9, array(&[a.clone(), b.clone()]));
    unchanged(&mut p, &mut strings);
    let Value::Array(mut items) = p.typed(&strings).unwrap() else {
        panic!()
    };
    items.reverse();
    let mut donor = items[1].clone();
    let Value::Object(object) = &mut donor.value else {
        panic!()
    };
    *object.get_mut("Amount").unwrap() = Value::Integer(99);
    items.push(donor);
    let changed = base(
        vec![prop(2, 3, 99i32.to_le_bytes().to_vec())],
        &[0xAB, 0xCD],
    );
    p.set_typed(&mut strings, &Value::Array(items.clone()), None)
        .unwrap();
    assert_eq!(p.value, array(&[b, a, changed]));
    assert_eq!(p.typed(&strings).unwrap(), Value::Array(items.clone()));
    let donorless = Value::Array(vec![ArrayElement::new(items[0].value.clone())]);
    refusal(&mut p, &mut strings, &donorless);
    p.set_typed(&mut strings, &Value::Array(vec![]), None)
        .unwrap();
    assert_eq!(p.value, array(&[]));
    p.set_typed(&mut strings, &Value::Array(items), None)
        .unwrap();
    unchanged(&mut p, &mut strings);
}

#[test]
fn object_donors_refuse_other_string_tables_even_if_known_fields_resolve_identically() {
    let mut strings = table();
    let mut donor = value_property(base(vec![prop(2, 3, vec![0; 4])], &[13, 0]));
    let value = donor.typed(&strings).unwrap();
    strings[13] = "different hidden text".into();
    refusal(&mut donor, &mut strings, &value);

    let array_raw = array(&[base(vec![prop(2, 3, vec![0; 4])], &[1, 0])]);
    let mut source = prop(0, 9, array_raw);
    let Value::Array(mut elements) = source.typed(&strings).unwrap() else {
        panic!()
    };
    elements.push(elements[0].clone());
    strings[8] = "changed unused entry".into();
    refusal(&mut source, &mut strings, &Value::Array(elements));
}

#[test]
fn replacing_a_stale_array_donors_value_does_not_validate_its_hidden_string_indices() {
    let mut strings = table();
    let raw = array(&[base(vec![prop(2, 3, vec![0; 4])], &[13, 0])]);
    let mut p = prop(0, 9, raw);
    let Value::Array(mut donors) = p.typed(&strings).unwrap() else {
        panic!()
    };
    strings[13] = "changed hidden text".into();
    let Value::Array(current) = p.typed(&strings).unwrap() else {
        panic!()
    };
    donors[0].value = current[0].value.clone();
    donors.push(donors[0].clone());
    refusal(&mut p, &mut strings, &Value::Array(donors));
}

#[test]
fn opaque_fields_and_object_layouts_are_read_only_but_do_not_block_other_fields() {
    let mut strings = table();
    let mut p = value_property(base(
        vec![prop(6, 7, vec![8, 9]), prop(2, 3, vec![0; 4])],
        &[1, 0],
    ));
    let Value::Object(mut object) = p.typed(&strings).unwrap() else {
        panic!()
    };
    *object.get_mut("Amount").unwrap() = Value::Integer(20);
    p.set_typed(&mut strings, &Value::Object(object.clone()), None)
        .unwrap();
    if let Value::Opaque { bytes, .. } = object.get_mut("Future").unwrap() {
        bytes.push(7);
    }
    refusal(&mut p, &mut strings, &Value::Object(object));

    // Replacing an object with one having different fields or class data is not a field edit.
    let another = value_property(base(vec![prop(2, 3, vec![0; 4])], &[2, 0]));
    let next = another.typed(&strings).unwrap();
    refusal(&mut p, &mut strings, &next);
    let another = value_property(base(vec![prop(2, 3, vec![0; 4])], &[1, 0]));
    let next = another.typed(&strings).unwrap();
    refusal(&mut p, &mut strings, &next);
}

#[test]
fn malformed_headers_counts_indices_supported_fields_and_trailing_bytes_refuse() {
    let strings = table();
    let good = base(vec![prop(2, 3, vec![0; 4])], &[1, 0]);
    for cut in 0..good.len() {
        let mut p = value_property(good[..cut].to_vec());
        assert!(p.typed(&strings).is_err(), "cut={cut}");
        refusal(&mut p, &mut strings.clone(), &Value::Bool(false));
    }
    let mut bad_count = good.clone();
    bad_count[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut trailing = good.clone();
    trailing.push(0);
    let mut bad_size = good.clone();
    bad_size[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
    for raw in [
        bad_count,
        trailing,
        bad_size,
        base(vec![prop(999, 3, vec![0; 4])], &[]),
        base(vec![prop(2, 999, vec![0; 4])], &[]),
        base(vec![prop(2, 3, vec![0; 3])], &[]),
        base(vec![prop(4, 5, 999u16.to_le_bytes().to_vec())], &[]),
    ] {
        let mut p = value_property(raw);
        assert!(p.typed(&strings).is_err());
        refusal(&mut p, &mut strings.clone(), &Value::Bool(false));
    }
    for raw in [
        array(&[good[..good.len() - 1].to_vec()]),
        vec![1, 255, 255, 255, 255],
    ] {
        let p = prop(0, 9, raw);
        assert!(p.typed(&strings).is_err());
    }
}

#[test]
fn duplicate_names_and_depth_limit_are_bounded_and_noop_retains_duplicate_fields() {
    let mut strings = table();
    let mut p = value_property(base(
        vec![prop(2, 3, vec![0; 4]), prop(2, 3, vec![0; 4])],
        &[],
    ));
    unchanged(&mut p, &mut strings);
    let Value::Object(mut object) = p.typed(&strings).unwrap() else {
        panic!()
    };
    assert!(object.get("Amount").is_err());
    assert!(object.get_mut("Amount").is_err());
    assert!(object.get("Absent").is_err());
    let mut raw = base(vec![], &[1, 0]);
    for _ in 0..15 {
        raw = base(vec![prop(10, 1, raw)], &[1, 0]);
    }
    let mut p = value_property(raw.clone());
    unchanged(&mut p, &mut strings);
    for _ in 0..30 {
        raw = base(vec![prop(10, 1, raw)], &[1, 0]);
    }
    let mut p = value_property(raw);
    assert!(p.typed(&strings).unwrap_err().reason.contains("depth"));
    refusal(&mut p, &mut strings, &Value::Bool(false));
}

#[test]
fn nested_enum_changes_use_domains_and_nested_arrays_keep_duplicate_string_indices() {
    let mut strings = table();
    let mut p = value_property(base(
        vec![
            prop(11, 12, vec![0x34, 0x12, 0xFF, 0xFF, 0xFF, 0xFF]),
            prop(
                4,
                15,
                array(&[14u16.to_le_bytes().to_vec(), 13u16.to_le_bytes().to_vec()]),
            ),
        ],
        &[],
    ));
    unchanged(&mut p, &mut strings);
    let Value::Object(mut object) = p.typed(&strings).unwrap() else {
        panic!()
    };
    *object.get_mut("Gender").unwrap() = Value::Enum {
        name: "gEGender".into(),
        value: 0,
    };
    let wrong = EnumDomain::Values {
        name: "Other",
        values: &[0],
    };
    assert!(
        p.set_typed(&mut strings, &Value::Object(object.clone()), Some(&wrong))
            .is_err()
    );
    p.set_typed(&mut strings, &Value::Object(object), None)
        .unwrap();
    assert_eq!(
        p.value,
        base(
            vec![
                prop(11, 12, vec![0x34, 0x12, 0, 0, 0, 0]),
                prop(
                    4,
                    15,
                    array(&[14u16.to_le_bytes().to_vec(), 13u16.to_le_bytes().to_vec()])
                ),
            ],
            &[]
        )
    );
}

#[test]
fn only_exact_object_base_names_are_supported_and_all_reference_layouts_roundtrip() {
    for ty in [
        "gCInteractionSlot",
        "gCSkillValue",
        "gCModifySkill",
        "gCSkillRange",
        "gCCraftIngredient",
        "gCMapEntry",
        "gCFlightPathSeeking",
        "gCFlightPathBallistic",
        "gCInventoryStack",
        "gCInventorySlot",
    ] {
        let mut strings = table();
        strings[1] = ty.into();
        assert_eq!(Kind::of(ty), Kind::ObjectBase);
        let mut p = value_property(base(vec![prop(2, 3, vec![0; 4])], &[1, 0]));
        unchanged(&mut p, &mut strings);
    }
    assert_eq!(Kind::of("other::gCSkillValue"), Kind::Opaque);
    assert_eq!(
        Kind::of("bTObjArray<class other::gCSkillValue>"),
        Kind::Opaque
    );
    assert_eq!(
        Kind::of("bTObjArray<class bTObjArray<class gCSkillValue>>"),
        Kind::Opaque
    );
}
