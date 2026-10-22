use super::entities::{nested, staged};
use super::names::dep;
use super::names::name_ref;
use super::*;

#[test]
fn name_edits_and_deletion_retain_exact_already_missing_guid_dependencies_after_reindexing() {
    for delete in [false, true] {
        let t = staged();
        let mut l = nested();
        dep(&mut l, 5, "eCEntityProxy", guid_ref([81; 16]));
        dep(&mut l, 5, "eCTemplateEntityProxy", guid_ref([82; 16]));
        t.write(&format!("{BASE}/one.lrent"), &l.write());
        let (vfs, index, refs) = open(&t);
        assert_eq!(refs.unresolved().count(), 2);
        let edit = if delete {
            index.delete_entity("one", 2).unwrap()
        } else {
            index
                .rename_entity_with_templates("one", 2, "Renamed", &refs)
                .unwrap()
        };
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        let (_, _, after) = open(&t);
        assert_eq!(after.unresolved().count(), 2);
        for reference in after.unresolved() {
            assert!(
                refs.references()
                    .iter()
                    .any(|old| old.target == reference.target && old.extra == reference.extra)
            );
            assert_eq!(reference.source.entity, Some(if delete { 3 } else { 5 }));
        }
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), l.write());
    }
}

#[test]
fn registrations_transfers_and_mixed_plans_still_require_resolved_dependencies() {
    let t = staged();
    let mut l = nested();
    dep(&mut l, 5, "eCEntityProxy", guid_ref([81; 16]));
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (vfs, index, refs) = open(&t);
    assert!(
        index
            .transfer_entity("one", 5, "two", 1)
            .unwrap()
            .save(&vfs, &refs)
            .is_err()
    );
    let mut rename = index
        .rename_entity_with_templates("one", 2, "Renamed", &refs)
        .unwrap();
    rename
        .then(
            rename
                .preview()
                .unwrap()
                .reparent_entity("one", 5, 1)
                .unwrap(),
        )
        .unwrap();
    assert!(rename.save(&vfs, &refs).is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
    assert_eq!(read(&t, "one.lrent"), l.write());
}

pub(super) fn navigation_dep(l: &mut Lrent, owner: usize, class: &str, property: &str, guid: [u8; 16]) {
    let class = l.archive.intern(class);
    let name = l.archive.intern(property);
    let ty = l.archive.intern("eCEntityProxy");
    l.context_mut().unwrap().entities[owner]
        .property_sets
        .push(EntityPropertySet {
            unknown: 12,
            magic: 0xDEADC0DE,
            object: object(
                class.0,
                ClassData::Raw(201u16.to_le_bytes().to_vec()),
                vec![Property {
                    name,
                    ty,
                    version: 30,
                    value: guid_ref(guid),
                }],
            ),
        });
}

#[test]
fn transfers_carry_already_missing_runtime_navigation_targets_but_not_other_fields() {
    for (class, property, allowed) in [
        ("gCNavigation_PS", "LastUseableNavigationZoneProxy", true),
        ("gCWaterZone_PS", "Emitter", true),
        ("gCNavigation_PS", "Dependency", false),
    ] {
        let t = staged();
        let mut l = nested();
        navigation_dep(&mut l, 5, class, property, [81; 16]);
        t.write(&format!("{BASE}/one.lrent"), &l.write());
        let (vfs, index, refs) = open(&t);
        assert_eq!(refs.gaps().len(), 0, "{class}.{property}");
        assert_eq!(refs.unresolved().count(), 1);
        let saved = index.transfer_entity("one", 5, "two", 1).unwrap().save(&vfs, &refs);
        assert_eq!(saved.is_ok(), allowed, "{class}.{property}");
        let Ok(saved) = saved else { continue };
        let report = saved.apply().unwrap();
        let (_, _, after) = open(&t);
        let moved: Vec<_> = after.unresolved().collect();
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].target.guid, [81; 16]);
        assert!(moved[0].source.document.ends_with("two.lrent"));
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), l.write());
    }
}

#[test]
#[cfg(windows)]
fn packed_case_spelling_uses_the_real_loose_destination_and_restores_without_touching_pak() {
    let t = staged();
    let original = read(&t, "one.lrent");
    std::fs::remove_file(t.0.join(format!("{BASE}/one.lrent"))).unwrap();
    let packed = pak("OnE.lrent", &original);
    let archive = t.write("data/common/projects.pak", &packed);
    let (vfs, index, refs) = open(&t);
    let report = index
        .rename_entity_with_templates("one", 2, "Renamed", &refs)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert!(t.0.join(format!("{BASE}/OnE.lrent")).is_file());
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(format!("{BASE}/OnE.lrent")).exists());
    assert_eq!(std::fs::read(archive).unwrap(), packed);
}

#[test]
fn retained_name_ambiguity_requires_exact_candidate_records_not_an_unchanged_whole_file() {
    for shift_candidate in [false, true] {
        let t = staged();
        let mut l = nested();
        let slot = l.archive.intern("Shared");
        l.context_mut().unwrap().entities[if shift_candidate { 4 } else { 0 }].name = slot;
        let mut other = Lrent::read(&read(&t, "two.lrent")).unwrap();
        let slot = other.archive.intern("Shared");
        other.context_mut().unwrap().entities[0].name = slot;
        name_ref(&mut l, 5, "Shared");
        t.write(&format!("{BASE}/one.lrent"), &l.write());
        t.write(&format!("{BASE}/two.lrent"), &other.write());
        let (vfs, index, refs) = open(&t);
        let rename = index
            .rename_entity_with_templates("one", 2, "Renamed", &refs)
            .unwrap();
        let report = rename.save(&vfs, &refs).unwrap().apply().unwrap();
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        let edit = index.delete_entity("one", 2).unwrap();
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        if shift_candidate {
            assert!(
                index
                    .delete_entity("one", 4)
                    .unwrap()
                    .save(&vfs, &refs)
                    .is_err()
            );
        }
        assert_eq!(read(&t, "one.lrent"), l.write());
    }
}

#[test]
fn retained_missing_name_stays_missing_but_implicit_binding_is_refused() {
    let t = staged();
    let mut l = nested();
    name_ref(&mut l, 5, "NotMounted");
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (vfs, index, refs) = open(&t);
    let edit = index
        .rename_entity_with_templates("one", 2, "Renamed", &refs)
        .unwrap();
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(
        index
            .rename_entity_with_templates("one", 2, "NotMounted", &refs)
            .unwrap()
            .save(&vfs, &refs)
            .is_err()
    );
    assert_eq!(read(&t, "one.lrent"), l.write());
}
