//! Wire fixtures independent of the implementation. Original bytes are never rewritten.
use super::*;
use risen_formats::savegame::{SavedReferenceKind as K, SavedReferenceLimits};

fn string(w: &mut Writer, text: &str) {
    w.u16(text.chars().count() as u16);
    for c in text.chars() {
        assert!(c as u32 <= 255);
        w.u8(c as u8);
    }
}

fn guid(w: &mut Writer, template: bool, id: Option<u8>) {
    w.u16(if template { 2 } else { 1 });
    w.u8(id.is_some() as u8);
    if let Some(id) = id {
        w.bytes(&[id; 16]);
        w.u32(99);
    }
}
fn script(w: &mut Writer, name: Option<&str>) {
    w.u16(1);
    w.u8(name.is_some() as u8);
    if let Some(name) = name {
        string(w, name);
    }
}
fn enumeration(w: &mut Writer) {
    w.u16(201);
    w.u32(u32::MAX);
}
fn prop(w: &mut Writer, name: &str, ty: &str, value: &[u8]) {
    string(w, name);
    string(w, ty);
    w.u16(30);
    w.u32(value.len() as u32);
    w.bytes(value);
}
fn nested(w: &mut Writer, tail: u16) {
    w.u16(201);
    w.sized(|w| {
        w.u16(201);
        w.u32(2);
        let mut p = Writer::default();
        guid(&mut p, true, Some(9));
        prop(w, "Template", "eCTemplateEntityProxy", &p.buf);
        p.buf.clear();
        guid(&mut p, false, Some(10));
        prop(w, "Entity", "eCEntityProxy", &p.buf);
        w.u16(tail);
    });
}
fn accessor(class: &str, props: &[(&str, &str, Vec<u8>)], data: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(&[1, 0, 1, 1, 0, 1]);
    string(&mut w, class);
    w.u16(1);
    w.u8(0);
    w.u16(1);
    w.u16(201);
    w.sized(|w| {
        w.u16(201);
        w.u32(props.len() as u32);
        for (name, ty, value) in props {
            prop(w, name, ty, value);
        }
        w.bytes(data);
    });
    w.buf
}
fn fixtures() -> Vec<(u8, Vec<u8>)> {
    let mut cases = Vec::new();
    let mut w = Writer::default();
    w.u16(40);
    w.bytes(&[0xff; 16]);
    w.u8(1);
    w.u32(1);
    w.u16(1);
    string(&mut w, "Routine_é");
    for id in [Some(7), None, Some(0)] {
        guid(&mut w, false, id);
    }
    for id in 1..=3 {
        guid(&mut w, false, Some(id));
    }
    w.bytes(&[0; 12]);
    guid(&mut w, false, None);
    w.bytes(&[0, 1]);
    w.u8(1);
    w.u32(1);
    w.u16(1);
    w.bytes(&[0xff; 16]);
    w.u8(1);
    w.u32(1);
    w.u16(1);
    w.bytes(&[0xff; 32]);
    w.u8(1);
    cases.push((5, std::mem::take(&mut w.buf)));
    for _ in 0..7 {
        enumeration(&mut w);
    }
    w.bytes(&[0xff; 12]);
    w.bytes(&[1, 0, 1]);
    for id in [Some(1), None, Some(0)] {
        guid(&mut w, false, id);
    }
    enumeration(&mut w);
    w.bytes(&[0xff; 4]);
    enumeration(&mut w);
    enumeration(&mut w);
    string(&mut w, "NPC");
    w.u32(1);
    w.u32(17);
    string(&mut w, "Entry");
    for name in [Some("Script"), None, Some("")] {
        script(&mut w, name);
    }
    guid(&mut w, false, Some(3));
    w.bytes(&[0; 8]);
    cases.push((30, std::mem::take(&mut w.buf)));
    script(&mut w, Some("RoutineScript"));
    string(&mut w, "Name");
    w.bytes(&[0; 8]);
    string(&mut w, "");
    string(&mut w, "Text");
    for _ in 0..5 {
        enumeration(&mut w);
    }
    w.u8(1);
    string(&mut w, "");
    guid(&mut w, false, Some(2));
    cases.push((36, std::mem::take(&mut w.buf)));
    w.u32(0x32435546);
    enumeration(&mut w);
    enumeration(&mut w);
    w.u32(11);
    w.u8(1);
    w.u32(1);
    nested(&mut w, 201);
    cases.push((40, std::mem::take(&mut w.buf)));
    string(&mut w, "State");
    cases.push((80, std::mem::take(&mut w.buf)));
    w.u16(212);
    w.u16(2);
    w.u8(1);
    w.u32(2);
    nested(&mut w, 1);
    nested(&mut w, 1);
    w.u16(3);
    w.u32(2);
    for _ in 0..2 {
        w.u32(4);
        nested(&mut w, 1);
    }
    cases.push((31, accessor("gCInventory_PS", &[], &w.buf)));
    w.buf.clear();
    w.u16(3);
    string(&mut w, "Party");
    w.u8(1);
    guid(&mut w, false, Some(4));
    cases.push((64, accessor("gCParty_PS", &[], &w.buf)));
    w.buf.clear();
    guid(&mut w, true, Some(8));
    let template = std::mem::take(&mut w.buf);
    script(&mut w, Some("Name"));
    let name = std::mem::take(&mut w.buf);
    string(&mut w, "");
    let empty = std::mem::take(&mut w.buf);
    let mut refs = Writer::default();
    refs.u32(2);
    guid(&mut refs, false, Some(1));
    guid(&mut refs, false, None);
    cases.push((
        39,
        accessor(
            "gCItem_PS",
            &[
                ("Template", "eCTemplateEntityProxy", template),
                ("Target", "eCEntityStringProxy", name.clone()),
                ("Script", "eCScriptProxyScript", name),
                ("Text", "bCString", empty),
                ("Guid", "bCGuid", vec![11; 16]),
                (
                    "PropertyId",
                    "bCPropertyID",
                    [vec![11; 16], 99u32.to_le_bytes().to_vec()].concat(),
                ),
                ("Array", "bTRefPtrArray<class eCEntityProxy>", refs.buf),
                ("Unknown", "FutureType", vec![12; 40]),
            ],
            &[57, 0, 0, 0, 0, 0, 1],
        ),
    ));
    cases
}

#[test]
fn saved_reference_profiles_preserve_namespaces_absence_duplicates_and_exact_wire_spans() {
    for (ty, bytes) in fixtures() {
        let save = save_with_payload(&entity_payload(false, &[(1, ty, &bytes)]));
        let records = save.entity_records("First.lrent").unwrap().unwrap();
        let payload = records[0].decode_payload().unwrap().unwrap();
        let set = &payload.sets[0];
        let scan = set.references().unwrap();
        assert!(!scan.references.is_empty(), "{ty}");
        for reference in &scan.references {
            assert!(
                set.range().start + 7 <= reference.range.start
                    && reference.range.end <= set.range().end
            );
            if matches!(reference.kind, K::Entity | K::Template) {
                assert_eq!(
                    reference.version,
                    Some(if reference.kind == K::Template { 2 } else { 1 })
                );
                assert_eq!(reference.extra, reference.value.as_ref().map(|_| 99));
            }
        }
        if ty == 5 {
            assert_eq!(scan.references[0].kind, K::Text);
            assert_eq!(scan.references[0].value.as_deref(), Some("Routine_é"));
            assert_eq!(scan.references[2].value, None);
            assert!(
                scan.references[3]
                    .value
                    .as_ref()
                    .unwrap()
                    .contains("00000000-0000")
            );
        }
        if ty == 31 {
            assert_eq!(scan.references.len(), 8); // Duplicate stacks and slot indices survive.
            assert_eq!(scan.references[0].kind, K::Template);
            assert_eq!(scan.references[1].kind, K::Entity);
            assert_eq!(scan.references[0].value, scan.references[2].value);
        }
        if ty == 39 {
            assert_eq!(
                scan.references.iter().map(|r| r.kind).collect::<Vec<_>>(),
                [
                    K::Template,
                    K::EntityName,
                    K::ScriptName,
                    K::Text,
                    K::UnreviewedGuid,
                    K::UnreviewedGuid,
                    K::Entity,
                    K::Entity
                ]
            );
            assert_eq!(scan.references[3].value.as_deref(), Some(""));
            assert_eq!(scan.references[5].extra, Some(99));
            assert!(
                scan.opaque_ranges
                    .iter()
                    .any(|r| r.field.contains("Unknown"))
            );
            let object = set.object().unwrap().unwrap().object.unwrap();
            let refs = object.properties[0].references().unwrap();
            assert_eq!(refs.references[0].range, scan.references[0].range);
        }
        assert_eq!(set.payload, bytes);
    }
}

#[test]
fn saved_reference_readers_reject_truncation_versions_lengths_flags_and_budget_exhaustion() {
    for (ty, bytes) in fixtures() {
        for n in 0..bytes.len() {
            let save = save_with_payload(&entity_payload(false, &[(1, ty, &bytes[..n])]));
            let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
                .decode_payload()
                .unwrap()
                .unwrap();
            assert!(
                payload.sets[0].references().is_err(),
                "type {ty} prefix {n}"
            );
        }
        let save = save_with_payload(&entity_payload(false, &[(1, ty, &bytes)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        if ![36, 64, 80].contains(&ty) {
            assert!(
                payload.sets[0]
                    .references_with_limits(SavedReferenceLimits {
                        items: 0,
                        depth: 16
                    })
                    .is_err(),
                "{ty}"
            );
        }
        if ty == 31 || ty == 40 {
            assert!(
                payload.sets[0]
                    .references_with_limits(SavedReferenceLimits {
                        items: 65536,
                        depth: 0
                    })
                    .is_err()
            );
        }
    }
    let original = fixtures().remove(0).1;
    for (at, value) in [(0, 41), (18, 0), (18, 2), (25, 255)] {
        let mut bytes = original.clone();
        bytes[at] = value;
        let save = save_with_payload(&entity_payload(false, &[(1, 5, &bytes)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        let set = &payload.sets[0];
        let e = set.references().unwrap_err();
        assert!(e.offset >= set.range().start + 7 && e.offset <= set.range().end);
        assert_eq!(set.payload, bytes);
    }
}

#[test]
fn opaque_saved_types_are_not_scanned_for_guid_shaped_or_accessor_shaped_bytes() {
    let suspicious = accessor(
        "gCItem_PS",
        &[("Target", "eCEntityProxy", vec![1; 23])],
        &[1; 20],
    );
    for ty in [255, 14, 32, 56, 76, 82, 86, 100] {
        let save = save_with_payload(&entity_payload(false, &[(1, ty, &suspicious)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        let set = &payload.sets[0];
        let scan = set.references().unwrap();
        assert!(scan.references.is_empty());
        assert_eq!(scan.opaque_ranges.len(), 1);
        assert_eq!(
            &save.logical_bytes()[scan.opaque_ranges[0].range.clone()],
            suspicious
        );
        assert_eq!(set.payload, suspicious);
    }
}
