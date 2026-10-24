use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ClassData, ObjectBody, Properties, Property, PropertyObject},
};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}

fn template(guid: u8) -> Vec<u8> {
    if guid == 0 {
        return vec![1, 0, 0];
    }
    [vec![1, 0, 1], vec![guid; 16], vec![0; 4]].concat()
}

fn int(n: i32) -> Vec<u8> {
    n.to_le_bytes().to_vec()
}

fn enumeration(n: u32) -> Vec<u8> {
    [vec![1, 0], n.to_le_bytes().to_vec()].concat()
}

/// Sized object-base record: u16 201, u32 size, properties v201, class data `01 00`.
fn record(strings: &mut Vec<String>, fields: &[(&str, &str, Vec<u8>)]) -> Vec<u8> {
    let mut props = Writer::default();
    Properties {
        version: 201,
        list: fields
            .iter()
            .map(|(name, ty, value)| Property {
                name: intern(strings, name),
                ty: intern(strings, ty),
                version: 30,
                value: value.clone(),
            })
            .collect(),
    }
    .write(&mut props);
    props.bytes(&[1, 0]);
    let mut out = Writer::default();
    out.u16(201);
    out.u32(props.buf.len() as u32);
    out.bytes(&props.buf);
    out.buf
}

fn stack(strings: &mut Vec<String>, amount: i32, selection: i32, limit: i32, item: u8) -> Vec<u8> {
    record(
        strings,
        &[
            ("Amount", "int", int(amount)),
            ("Selection", "int", int(selection)),
            ("SelectLimit", "int", int(limit)),
            ("QuickSlot", "int", int(-1)),
            (
                "Type",
                "bTPropertyContainer<enum gEStackType>",
                enumeration(0),
            ),
            (
                "EquipSlot",
                "bTPropertyContainer<enum gEEquipSlot>",
                enumeration(0),
            ),
            ("Template", "eCTemplateEntityProxy", template(item)),
        ],
    )
}

fn slot(strings: &mut Vec<String>, item: u8) -> Vec<u8> {
    record(
        strings,
        &[("Template", "eCTemplateEntityProxy", template(item))],
    )
}

/// v3 class data: stacks, then (index, slot) records.
fn data(stacks: &[Vec<u8>], slots: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(212);
    w.u16(2);
    w.u8(1);
    w.u32(stacks.len() as u32);
    for s in stacks {
        w.bytes(s);
    }
    w.u16(3);
    w.u32(slots.len() as u32);
    for (index, s) in slots {
        w.u32(*index);
        w.bytes(s);
    }
    w.buf
}

fn inventory(strings: &mut Vec<String>, raw: Vec<u8>) -> PropertyObject {
    let list = ["GeneratedPlunder", "GeneratedTrade"]
        .iter()
        .map(|name| Property {
            name: intern(strings, name),
            ty: intern(strings, "bool"),
            version: 30,
            value: vec![0],
        })
        .collect();
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, "gCInventory_PS"),
            unknown3: 1,
            unknown4: 0,
            class_version: 212,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(raw),
        }),
    }
}

fn check(strings: &mut Vec<String>, raw: Vec<u8>) -> Result<InventoryData> {
    let object = inventory(strings, raw);
    check_inventory_schema(&object, strings)
}

#[test]
fn inventory_schema_reads_native_layout_and_empty_inventory() {
    let mut strings = Vec::new();
    // The 15-byte empty inventory (900 corpus sets).
    let empty = data(&[], &[]);
    assert_eq!(empty.len(), 15);
    let parsed = check(&mut strings, empty).unwrap();
    assert!(parsed.stacks.is_empty() && parsed.slots.is_empty());

    let stacks = [
        stack(&mut strings, 3, 1, 2, 7),
        stack(&mut strings, 1, 0, 0, 8),
    ];
    let slots = [(10, slot(&mut strings, 9)), (11, slot(&mut strings, 10))];
    let parsed = check(&mut strings, data(&stacks, &slots)).unwrap();
    assert_eq!(parsed.stacks.len(), 2);
    assert_eq!(parsed.slot_version, 3);
    assert_eq!(
        parsed.slots.iter().map(|s| s.0).collect::<Vec<_>>(),
        [10, 11]
    );

    // v2 slot array: bool, positional records, legacy fields null.
    let legacy = record(
        &mut strings,
        &[
            ("Template", "eCTemplateEntityProxy", template(0)),
            ("Item", "eCEntityProxy", template(0)),
            ("CachedItem", "eCTemplateEntityProxy", template(0)),
            ("Slot", "bTPropertyContainer<enum gESlot>", enumeration(0)),
        ],
    );
    let mut raw = data(&[], &[]);
    raw.truncate(9);
    raw.extend([2, 0, 1]);
    raw.extend(2u32.to_le_bytes());
    raw.extend(&legacy);
    raw.extend(&legacy);
    let parsed = check(&mut strings, raw.clone()).unwrap();
    assert_eq!((parsed.slot_version, parsed.slot_flag), (2, Some(1)));
    assert_eq!(parsed.slots[1].0, 1);
    // The v2 reader writes record i into slot i without a bound.
    raw.truncate(12);
    raw.extend(16u32.to_le_bytes());
    for _ in 0..16 {
        raw.extend(&legacy);
    }
    let error = check(&mut strings, raw).unwrap_err();
    assert!(error.contains("15 native slots"), "{error}");
}

#[test]
fn inventory_schema_refuses_what_the_native_reader_drops_or_truncates() {
    let mut strings = Vec::new();
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (data(&[stack(&mut strings, 0, 0, 0, 7)], &[]), "Amount"),
        (
            data(&[stack(&mut strings, 0x20_0000, 0, 0, 7)], &[]),
            "Amount",
        ),
        (
            data(&[stack(&mut strings, 1, 0, 0, 0)], &[]),
            "null Template",
        ),
        (data(&[stack(&mut strings, 1, 2, 1, 7)], &[]), "Selection"),
        (data(&[], &[(0, slot(&mut strings, 9))]), "1..14"),
        (data(&[], &[(15, slot(&mut strings, 9))]), "1..14"),
        (
            data(
                &[],
                &[(11, slot(&mut strings, 9)), (10, slot(&mut strings, 9))],
            ),
            "increasing",
        ),
        (data(&[], &[(10, slot(&mut strings, 0))]), "null Template"),
    ];
    for (raw, expected) in cases {
        let error = check(&mut strings, raw).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    // Unknown stack field, trailing data, other array versions.
    let odd = record(&mut strings, &[("Amount", "int", int(1))]);
    let error = check(&mut strings, data(&[odd], &[])).unwrap_err();
    assert!(error.contains("field layout"), "{error}");
    let mut raw = data(&[], &[]);
    raw.push(0);
    assert!(check(&mut strings, raw).unwrap_err().contains("trailing"));
    let mut raw = data(&[], &[]);
    raw[2] = 1;
    assert!(
        check(&mut strings, raw)
            .unwrap_err()
            .contains("stack-array")
    );
    let mut raw = data(&[], &[]);
    raw[9] = 1;
    assert!(check(&mut strings, raw).unwrap_err().contains("slot-array"));
    let mut raw = data(&[], &[]);
    raw[4] = 0;
    assert!(check(&mut strings, raw).unwrap_err().contains("array flag"));
}

fn current_stack(strings: &mut Vec<String>, quick: i32, equip: u32, item: u8) -> Vec<u8> {
    record(
        strings,
        &[
            ("Amount", "int", int(1)),
            ("Selection", "int", int(0)),
            ("SelectLimit", "int", int(0)),
            ("QuickSlot", "int", int(quick)),
            (
                "Type",
                "bTPropertyContainer<enum gEStackType>",
                enumeration(1),
            ),
            (
                "EquipSlot",
                "bTPropertyContainer<enum gEEquipSlot>",
                enumeration(equip),
            ),
            ("Template", "eCTemplateEntityProxy", template(item)),
        ],
    )
}

#[test]
fn inventory_donors_use_the_native_write_layout_and_corpus_values() {
    let mut strings = Vec::new();
    let stacks = [
        current_stack(&mut strings, -1, 0, 7),
        current_stack(&mut strings, -1, 0, 8),
    ];
    let slots = [(10, slot(&mut strings, 9)), (12, slot(&mut strings, 7))];
    let donor = inventory(&mut strings, data(&stacks, &slots));
    validate_inventory_donor(&donor, &strings).unwrap();
    let targets = item_template_targets(&donor, &strings).unwrap();
    assert_eq!(targets.into_iter().collect::<Vec<_>>(), [[7; 16], [8; 16], [9; 16]]);

    let cases: Vec<(Vec<u8>, &str)> = vec![
        (data(&[current_stack(&mut strings, 0, 0, 7)], &[]), "quick-slot"),
        (data(&[current_stack(&mut strings, -1, 3, 7)], &[]), "equipped"),
        (data(&[stack(&mut strings, 2, 1, 1, 7)], &[]), "selection"),
    ];
    for (raw, expected) in cases {
        let object = inventory(&mut strings, raw);
        check_inventory_schema(&object, &strings).unwrap();
        let error = validate_inventory_donor(&object, &strings).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    let legacy = record(
        &mut strings,
        &[
            ("Amount", "int", int(1)),
            ("QuickSlot", "int", int(-1)),
            (
                "Type",
                "bTPropertyContainer<enum gEStackType>",
                enumeration(0),
            ),
            ("TransactionCount", "int", int(0)),
            (
                "EquipSlot",
                "bTPropertyContainer<enum gEEquipSlot>",
                enumeration(0),
            ),
            ("Template", "eCTemplateEntityProxy", template(7)),
        ],
    );
    let object = inventory(&mut strings, data(&[legacy], &[]));
    check_inventory_schema(&object, &strings).unwrap();
    let error = validate_inventory_donor(&object, &strings).unwrap_err();
    assert!(error.contains("legacy layout"), "{error}");
    let mut raw = data(&[], &[]);
    raw.truncate(9);
    raw.extend([2, 0, 1, 0, 0, 0, 0]);
    let object = inventory(&mut strings, raw);
    check_inventory_schema(&object, &strings).unwrap();
    let error = validate_inventory_donor(&object, &strings).unwrap_err();
    assert!(error.contains("v2 slot array"), "{error}");
    let mut object = inventory(&mut strings, data(&[], &[]));
    object.body.as_mut().unwrap().props.list[0].value = vec![1];
    check_inventory_schema(&object, &strings).unwrap();
    let error = validate_inventory_donor(&object, &strings).unwrap_err();
    assert!(error.contains("Generated"), "{error}");
}
