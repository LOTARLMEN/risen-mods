use super::entities::{nested, staged};
use super::*;
use risen_formats::registry::NameReferencePolicy::{RejectIncoming, RewriteLayers};

pub(super) fn name_ref(l: &mut Lrent, owner: usize, name: &str) {
    let slot = l.archive.intern(name);
    dep(
        l,
        owner,
        "eCEntityStringProxy",
        [vec![1, 0, 1], slot.0.to_le_bytes().to_vec()].concat(),
    );
}
pub(super) fn dep(l: &mut Lrent, owner: usize, ty: &str, value: Vec<u8>) {
    dependency(l, ty, value);
    if owner != 0 {
        let ps = l.context_mut().unwrap().entities[0]
            .property_sets
            .pop()
            .unwrap();
        l.context_mut().unwrap().entities[owner]
            .property_sets
            .push(ps);
    }
}
pub(super) fn template(l: &Lrent) -> Vec<u8> {
    use risen_formats::tple::{TemplateEntity, TemplateSet, Tple};
    let e = &l.entities()[0];
    Tple {
        archive: l.archive.clone(),
        version: 1,
        hierarchy: vec![(-1, -1)],
        entities: vec![TemplateEntity {
            version: 217,
            id: e.id,
            flags: vec![1; 8],
            ref_template: None,
            render_alpha: 1.,
            view_range: 1.,
            insert_type: 0,
            name: e.name,
            position: [0.; 3],
            rotation: [0., 0., 0., 1.],
            old_a: vec![],
            data_changed: 999,
            old_b: vec![],
            tail: vec![0, 0, 0, 100],
            sets: e
                .property_sets
                .iter()
                .map(|ps| TemplateSet {
                    id: ps.unknown,
                    class: ps.object.body.as_ref().unwrap().class,
                    object: ps.object.clone(),
                    magic: ps.magic,
                })
                .collect(),
        }],
    }
    .write()
}

#[test]
fn rename_changes_only_name_slot_and_appends_string_then_restores() {
    let t = staged();
    let original = read(&t, "one.lrent");
    let mut expected = nested();
    let name = expected.archive.intern("Nouveau_é");
    expected.context_mut().unwrap().entities[2].name = name;
    let (vfs, graph, refs) = open(&t);
    let edit = graph
        .rename_entity("one", 2, "Nouveau_é", RejectIncoming)
        .unwrap();
    assert_eq!(edit.changes().len(), 1);
    assert_eq!(read(&t, "one.lrent"), original);
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(read(&t, "one.lrent"), expected.write());
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), original);
}

#[test]
fn rewrite_updates_typed_array_and_raw_nested_sites_but_leaves_ordinary_strings_exact() {
    let t = staged();
    let mut l = nested();
    name_ref(&mut l, 3, "Moved_é");
    let mut incoming = populated([31; 16], "Incoming");
    name_ref(&mut incoming, 0, "Moved_é");
    let slot = incoming.archive.intern("Moved_é");
    dep(&mut incoming, 0, "bCString", slot.0.to_le_bytes().to_vec());
    let proxy = [vec![1, 0, 1], slot.0.to_le_bytes().to_vec()].concat();
    dep(
        &mut incoming,
        0,
        "bTObjArray<class eCEntityStringProxy>",
        [
            vec![1],
            2u32.to_le_bytes().to_vec(),
            proxy.clone(),
            proxy.clone(),
        ]
        .concat(),
    );
    let mut props = Writer::default();
    Properties {
        version: 201,
        list: vec![Property {
            name: incoming.archive.intern("RawTarget"),
            ty: incoming.archive.intern("eCEntityStringProxy"),
            version: 30,
            value: proxy,
        }],
    }
    .write(&mut props);
    props.u16(1);
    let mut raw = Writer::default();
    raw.bytes(&[1, 0, 0, 0, 0]);
    raw.u32(1);
    raw.u16(1);
    raw.u32(props.buf.len() as u32);
    raw.bytes(&props.buf);
    raw.u16(2);
    raw.u8(0);
    let class = incoming.archive.intern("gCInventory_PS");
    incoming.context_mut().unwrap().entities[0]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object: object(class.0, ClassData::Raw(raw.buf), vec![]),
        });
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
    let (vfs, graph, refs) = open(&t);
    assert_eq!(refs.name_references().len(), 5);
    assert!(refs.gaps().is_empty(), "{:?}", refs.gaps());
    assert!(
        graph
            .rename_entity("one", 2, "Renamed", RejectIncoming)
            .is_err()
    );
    let edit = graph
        .rename_entity("one", 2, "Renamed", RewriteLayers)
        .unwrap();
    assert_eq!(edit.changes().len(), 2);
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, _, final_refs) = open(&t);
    assert_eq!(final_refs.name_references().len(), 5);
    assert!(
        final_refs
            .name_references()
            .iter()
            .all(|r| r.name == "Renamed")
    );
    let out = Lrent::read(&read(&t, "incoming.lrent")).unwrap();
    assert_eq!(
        &out.strings()[..incoming.strings().len()],
        incoming.strings()
    );
    assert_eq!(
        out.entities()[0].property_sets[1]
            .object
            .body
            .as_ref()
            .unwrap()
            .props
            .list[0]
            .value,
        slot.0.to_le_bytes().to_vec()
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "incoming.lrent"), incoming.write());
    assert_eq!(read(&t, "one.lrent"), l.write());
}

#[test]
fn string_validation_capacity_reuse_and_refusal_are_atomic() {
    for name in [
        "",
        " ",
        "bad\0name",
        "bad\nname",
        "bad\u{85}name",
        "世界",
        &"x".repeat(65536),
    ] {
        let mut l = nested();
        let before = l.write();
        assert!(l.set_entity_name(2, name).is_err());
        assert_eq!(l.write(), before);
    }
    for entity in [0, 999] {
        let mut l = nested();
        let before = l.write();
        assert!(l.set_entity_name(entity, "New").is_err());
        assert_eq!(l.write(), before);
    }
    let mut l = nested();
    l.archive.strings.resize(65536, "Padding".into());
    let before = l.write();
    assert!(l.set_entity_name(2, "New").is_err());
    assert_eq!(l.write(), before);
    l.set_entity_name(2, "Parent").unwrap();
    assert_eq!(l.strings().len(), 65536);
    let before = l.write();
    l.set_entity_name(2, "Parent").unwrap();
    assert_eq!(l.write(), before);
}

#[test]
fn ambiguous_original_or_destination_guid_and_unknown_retained_payloads_refuse_save() {
    for mode in 0..5 {
        let t = staged();
        let mut incoming = populated([32; 16], "Incoming");
        match mode {
            0 => {
                t.write(
                    &format!("{BASE}/duplicate.lrent"),
                    &populated([33; 16], "Moved_é").write(),
                );
                name_ref(&mut incoming, 0, "Moved_é");
            }
            1 => {
                t.write(
                    &format!("{BASE}/duplicate.lrent"),
                    &populated([33; 16], "New").write(),
                );
            }
            2 => {
                t.write(
                    &format!("{BASE}/duplicate.lrent"),
                    &populated([12; 16], "Duplicate").write(),
                );
            }
            3 => dependency(&mut incoming, "UnknownLayout", vec![1, 2, 3]),
            _ => dependency(
                &mut incoming,
                "bCGuid",
                [vec![9; 16], vec![1], vec![0; 3]].concat(),
            ),
        }
        t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
        let (vfs, graph, refs) = open(&t);
        let edit = graph.rename_entity("one", 2, "New", RewriteLayers).unwrap();
        assert!(edit.save(&vfs, &refs).is_err(), "mode {mode}");
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn template_incoming_refuses_and_template_name_collision_is_visible() {
    for incoming in [false, true] {
        let t = staged();
        t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
        let mut l = populated([91; 16], if incoming { "Template" } else { "New" });
        if incoming {
            name_ref(&mut l, 0, "Moved_é");
        }
        t.write("data/common/templates/reference.tple", &template(&l));
        let (vfs, graph, refs) = open(&t);
        assert_eq!(refs.document_count(), 3);
        let edit = graph.rename_entity("one", 2, "New", RewriteLayers).unwrap();
        assert!(edit.save(&vfs, &refs).is_err());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn rename_chain_and_transfer_keep_reference_target_identity_after_owner_reindexing() {
    let t = staged();
    let mut l = nested();
    name_ref(&mut l, 5, "Moved_é");
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph
        .rename_entity("one", 2, "First", RewriteLayers)
        .unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .rename_entity("one", 2, "Final", RewriteLayers)
            .unwrap(),
    )
    .unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .transfer_entity("one", 2, "two", 1)
            .unwrap(),
    )
    .unwrap();
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, _, final_refs) = open(&t);
    assert_eq!(final_refs.name_references()[0].name, "Final");
    assert!(
        matches!(final_refs.resolve_name("Final"), references::Resolution::Unique(n) if n.key.guid==[12;16])
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), l.write());
}

#[test]
fn rename_then_delete_owner_or_target_uses_final_graph_and_preserves_guid_dependencies() {
    for delete_target in [false, true] {
        let t = staged();
        let mut l = nested();
        name_ref(&mut l, 5, "Moved_é");
        dep(&mut l, 5, "eCEntityProxy", guid_ref([12; 16]));
        t.write(&format!("{BASE}/one.lrent"), &l.write());
        let (vfs, graph, refs) = open(&t);
        let mut edit = graph.rename_entity("one", 2, "New", RewriteLayers).unwrap();
        edit.then(edit.preview().unwrap().delete_entity("one", 5).unwrap())
            .unwrap();
        if delete_target {
            edit.then(edit.preview().unwrap().delete_entity("one", 2).unwrap())
                .unwrap();
        }
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), l.write());
    }
}

#[test]
fn archive_rename_masks_pak_and_restore_reveals_original_name() {
    let t = staged();
    let original = read(&t, "one.lrent");
    std::fs::remove_file(t.0.join(format!("{BASE}/one.lrent"))).unwrap();
    let packed = pak("one.lrent", &original);
    let archive = t.write("data/common/projects.pak", &packed);
    let (vfs, graph, refs) = open(&t);
    let report = graph
        .rename_entity("one", 2, "New", RejectIncoming)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(format!("{BASE}/one.lrent")).exists());
    let fresh = GameVfs::open(&t.0).unwrap();
    assert_eq!(
        fresh.read(fresh.find(BASE, "one.lrent").unwrap()).unwrap(),
        original
    );
}

#[test]
fn stale_dependency_sets_and_mountlist_refuse_before_backup() {
    for mode in 0..4 {
        let t = staged();
        t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
        let (vfs, graph, refs) = open(&t);
        let plan = graph
            .rename_entity("one", 2, "New", RejectIncoming)
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        match mode {
            0 => {
                t.write(
                    &format!("{BASE}/two.lrent"),
                    &populated([92; 16], "New").write(),
                );
            }
            1 => {
                t.write(
                    "data/common/templates/new.tple",
                    &template(&populated([92; 16], "New")),
                );
            }
            2 => {
                t.write(&format!("{BASE}/new.lrent"), &layer());
            }
            _ => {
                t.write("bin/mountlist_packed.ini", b"[Root]\nNoPhysical=true\n");
            }
        }
        assert!(plan.apply().is_err());
        assert!(!t.0.join("risen-mods/backup").exists());
        assert_eq!(read(&t, "one.lrent"), nested().write());
    }
}

#[test]
fn naming_unnamed_entity_leaves_empty_proxies_and_case_distinct_names_untouched() {
    let t = staged();
    let mut l = nested();
    let empty = l.archive.intern("");
    l.context_mut().unwrap().entities[2].name = empty;
    name_ref(&mut l, 3, "");
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (vfs, graph, refs) = open(&t);
    assert!(refs.name_references().is_empty());
    graph
        .rename_entity("one", 2, "parent", RewriteLayers)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let (_, _, final_refs) = open(&t);
    assert!(final_refs.name_references().is_empty());
    assert!(
        matches!(final_refs.resolve_name("Parent"),references::Resolution::Unique(n) if n.key.guid==[11;16])
    );
}

#[test]
fn renaming_to_missing_proxy_name_cannot_silently_bind_existing_reference() {
    let t = staged();
    let mut incoming = populated([93; 16], "Incoming");
    name_ref(&mut incoming, 0, "New");
    t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
    let (vfs, graph, refs) = open(&t);
    let edit = graph.rename_entity("one", 2, "New", RewriteLayers).unwrap();
    assert!(edit.save(&vfs, &refs).is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn shared_unreferenced_original_name_can_be_made_unique() {
    let t = staged();
    t.write(
        &format!("{BASE}/duplicate.lrent"),
        &populated([94; 16], "Moved_é").write(),
    );
    let (vfs, graph, refs) = open(&t);
    graph
        .rename_entity("one", 2, "Unique", RewriteLayers)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let (_, _, final_refs) = open(&t);
    assert!(
        matches!(final_refs.resolve_name("Moved_é"),references::Resolution::Unique(n) if n.key.guid==[94;16])
    );
    assert!(
        matches!(final_refs.resolve_name("Unique"),references::Resolution::Unique(n) if n.key.guid==[12;16])
    );
}

#[test]
fn name_swap_via_temporary_name_preserves_each_existing_reference_target() {
    let t = staged();
    let mut l = nested();
    name_ref(&mut l, 3, "Moved_é");
    name_ref(&mut l, 5, "Other");
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph
        .rename_entity("one", 2, "Temporary", RewriteLayers)
        .unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .rename_entity("one", 4, "Moved_é", RewriteLayers)
            .unwrap(),
    )
    .unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .rename_entity("one", 2, "Other", RewriteLayers)
            .unwrap(),
    )
    .unwrap();
    edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, _, after) = open(&t);
    assert!(
        matches!(after.resolve_name("Other"),references::Resolution::Unique(n) if n.key.guid==[12;16])
    );
    assert!(
        matches!(after.resolve_name("Moved_é"),references::Resolution::Unique(n) if n.key.guid==[14;16])
    );
    assert_eq!(after.name_references()[0].name, "Other");
    assert_eq!(after.name_references()[1].name, "Moved_é");
}

#[test]
fn incoming_string_table_overflow_refuses_whole_plan_without_writes() {
    let t = staged();
    let mut incoming = populated([95; 16], "Incoming");
    name_ref(&mut incoming, 0, "Moved_é");
    incoming.archive.strings.resize(65536, "Padding".into());
    t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
    let (_, graph, _) = open(&t);
    assert!(graph.rename_entity("one", 2, "New", RewriteLayers).is_err());
    assert_eq!(read(&t, "one.lrent"), nested().write());
    assert_eq!(read(&t, "incoming.lrent"), incoming.write());
}
