use super::entities::{nested, staged};
use super::*;

fn at_dependency(l: &mut Lrent, entity: usize, ty: &str, value: Vec<u8>) {
    dependency(l, ty, value);
    if entity != 0 {
        let ps = l.context_mut().unwrap().entities[0]
            .property_sets
            .pop()
            .unwrap();
        l.context_mut().unwrap().entities[entity]
            .property_sets
            .push(ps);
    }
}

fn name_dependency(l: &mut Lrent, entity: usize, name: &str) {
    let name = l.archive.intern(name);
    at_dependency(
        l,
        entity,
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
}

#[test]
fn nested_deletion_preserves_retained_payloads_strings_and_authored_bounds_and_restores() {
    let t = staged();
    let mut donor = nested();
    donor.context_mut().unwrap().entities[1].geo_box[0] -= 999.;
    t.write(&format!("{BASE}/one.lrent"), &donor.write());
    let original = donor.write();
    let (vfs, graph, refs) = open(&t);
    let edit = graph.delete_entity("one", 2).unwrap();
    let plan = edit.save(&vfs, &refs).unwrap();
    assert_eq!(plan.files().len(), 1);
    assert_eq!(read(&t, "one.lrent"), original); // planning is read-only
    let report = plan.apply().unwrap();
    let out = Lrent::read(&read(&t, "one.lrent")).unwrap();
    assert_eq!(out.archive.strings, donor.archive.strings);
    assert_eq!(
        out.context().unwrap().hierarchy,
        vec![(0, 1), (0, 2), (0, 3), (-1, -1)]
    );
    for (new, old) in [0, 1, 4, 5].into_iter().enumerate() {
        let mut expected = donor.entities()[old].clone();
        if old == 0 {
            expected.geo_box = out.entities()[new].geo_box;
            expected.geo_sphere = out.entities()[new].geo_sphere;
        }
        assert_eq!(
            risen_formats::strs::resolved_entity(donor.strings(), &expected),
            risen_formats::strs::resolved_entity(out.strings(), &out.entities()[new])
        );
    }
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), original);
}

#[test]
fn incoming_guid_name_ambiguous_name_and_unknown_retained_payload_block_before_backup() {
    for mode in 0..6 {
        let t = staged();
        let mut incoming = populated([44; 16], "Incoming");
        match mode {
            0 => dependency(&mut incoming, "eCEntityProxy", guid_ref([12; 16])),
            1 | 2 => name_dependency(&mut incoming, 0, "Moved_é"),
            3 => dependency(&mut incoming, "UnknownReference", vec![0; 16]),
            4 => dependency(&mut incoming, "bCGuid", [12; 16].to_vec()),
            _ => dependency(&mut incoming, "eCEntityProxy", guid_ref([13; 16])),
        }
        if mode == 2 {
            t.write(
                &format!("{BASE}/duplicate.lrent"),
                &populated([45; 16], "Moved_é").write(),
            );
        }
        t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
        let before = read(&t, "one.lrent");
        let (vfs, graph, refs) = open(&t);
        let edit = graph.delete_entity("one", 2).unwrap();
        let error = edit
            .save(&vfs, &refs)
            .err()
            .expect("must refuse")
            .to_string();
        assert!(
            error.contains("reference removal blocked"),
            "mode {mode}: {error}"
        );
        assert_eq!(read(&t, "one.lrent"), before);
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn deleting_owners_together_discards_internal_guid_name_and_coverage_gaps() {
    let t = staged();
    let mut source = nested();
    at_dependency(&mut source, 2, "eCEntityProxy", guid_ref([13; 16]));
    name_dependency(&mut source, 3, "Moved_é");
    at_dependency(&mut source, 3, "UnknownRemovedType", vec![0; 16]);
    t.write(&format!("{BASE}/one.lrent"), &source.write());
    let (vfs, graph, refs) = open(&t);
    assert!(!refs.gaps().is_empty());
    graph
        .delete_entity("one", 2)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(
        Lrent::read(&read(&t, "one.lrent"))
            .unwrap()
            .entities()
            .len(),
        4
    );
}

#[test]
fn composition_assesses_final_owners_after_renumbering_in_both_orders() {
    for target_first in [false, true] {
        let t = staged();
        let mut source = nested();
        // Kept initially at old index 5; deleting index 2 renumbers it to 3.
        name_dependency(&mut source, 5, "Moved_é");
        at_dependency(&mut source, 5, "eCEntityProxy", guid_ref([12; 16]));
        t.write(&format!("{BASE}/one.lrent"), &source.write());
        let (vfs, graph, refs) = open(&t);
        let mut edit = graph
            .delete_entity("one", if target_first { 2 } else { 5 })
            .unwrap();
        if target_first {
            assert!(edit.save(&vfs, &refs).is_err());
        }
        let next = edit
            .preview()
            .unwrap()
            .delete_entity("one", if target_first { 3 } else { 2 })
            .unwrap();
        edit.then(next).unwrap();
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        assert_eq!(report.files.len(), 1);
        assert_eq!(
            Lrent::read(&read(&t, "one.lrent"))
                .unwrap()
                .entities()
                .len(),
            3
        );
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), source.write());
    }
}

#[test]
fn independent_cross_layer_deletions_merge_and_allow_mutual_dependencies() {
    let t = staged();
    let mut source = nested();
    let mut target = Lrent::read(&read(&t, "two.lrent")).unwrap();
    at_dependency(&mut source, 2, "eCEntityProxy", guid_ref([21; 16]));
    name_dependency(&mut target, 1, "Moved_é");
    t.write(&format!("{BASE}/one.lrent"), &source.write());
    t.write(&format!("{BASE}/two.lrent"), &target.write());
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.delete_entity("one", 2).unwrap();
    assert!(edit.save(&vfs, &refs).is_err());
    edit.merge(graph.delete_entity("two", 1).unwrap()).unwrap();
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(report.files.len(), 2);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), source.write());
    assert_eq!(read(&t, "two.lrent"), target.write());
}

#[test]
fn duplicate_identity_deletion_refuses_even_if_one_duplicate_would_remain() {
    for outside in [false, true] {
        let t = staged();
        if outside {
            t.write(
                &format!("{BASE}/duplicate.lrent"),
                &populated([12; 16], "Duplicate").write(),
            );
        } else {
            let mut source = nested();
            source.context_mut().unwrap().entities[3].id.guid = [12; 16];
            t.write(&format!("{BASE}/one.lrent"), &source.write());
        }
        let (vfs, graph, refs) = open(&t);
        let edit = graph.delete_entity("one", 2).unwrap();
        assert!(edit.save(&vfs, &refs).is_err());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn archived_deletion_masks_pak_and_restore_reveals_exact_original() {
    let t = staged();
    let original = read(&t, "one.lrent");
    std::fs::remove_file(t.0.join(format!("{BASE}/one.lrent"))).unwrap();
    let packed = pak("one.lrent", &original);
    let archive = t.write("data/common/projects.pak", &packed);
    let (vfs, graph, refs) = open(&t);
    let report = graph
        .delete_entity("one", 1)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let fresh = GameVfs::open(&t.0).unwrap();
    let out = Lrent::read(&fresh.read(fresh.find(BASE, "one.lrent").unwrap()).unwrap()).unwrap();
    assert_eq!(out.entities().len(), 3);
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(format!("{BASE}/one.lrent")).exists());
    let fresh = GameVfs::open(&t.0).unwrap();
    assert_eq!(
        fresh.read(fresh.find(BASE, "one.lrent").unwrap()).unwrap(),
        original
    );
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
}

#[test]
fn deletion_rejects_root_invalid_index_malformed_hierarchy_without_mutation() {
    for mode in 0..6 {
        let mut l = nested();
        match mode {
            2 => {
                l.context_mut().unwrap().hierarchy.pop();
            }
            3 => l.context_mut().unwrap().hierarchy.insert(0, (0, 2)),
            4 => l.context_mut().unwrap().hierarchy[0] = (3, 1),
            5 => l.context_mut().unwrap().hierarchy[0] = (100, 1),
            _ => (),
        }
        let before = l.write();
        assert!(
            l.remove_subtree(if mode == 0 {
                0
            } else if mode == 1 {
                999
            } else {
                2
            })
            .is_err()
        );
        assert_eq!(l.write(), before);
    }
}

#[test]
fn deleting_last_branch_keeps_dre_and_finite_empty_bounds() {
    let mut l = nested();
    l.reparent(4, 1).unwrap();
    l.reparent(5, 1).unwrap();
    let id = l.entities()[0].id;
    let strings = l.archive.strings.clone();
    let removed = l.remove_subtree(1).unwrap();
    assert_eq!(removed.len(), 5);
    assert_eq!(l.entities().len(), 1);
    assert_eq!(l.entities()[0].id, id);
    assert_eq!(l.archive.strings, strings);
    assert_eq!(l.entities()[0].geo_box, risen_formats::lrent::EMPTY_BOX);
    assert_eq!(l.entities()[0].geo_sphere, [-f32::MAX, 0., 0., 0.]);
    assert_eq!(Lrent::read(&l.write()).unwrap().write(), l.write());
}

#[test]
fn deletion_guards_stale_layers_new_files_mountlist_and_incomplete_registry() {
    for mode in 0..4 {
        let t = staged();
        if mode == 3 {
            t.write(
                &format!("{BASE}/bad.wrldatasc"),
                b"[Sector.List]\nx/path=true\n",
            );
        }
        let (vfs, graph, refs) = open(&t);
        let edit = graph.delete_entity("one", 2).unwrap();
        if mode == 3 {
            assert!(edit.save(&vfs, &refs).is_err());
            continue;
        }
        let plan = edit.save(&vfs, &refs).unwrap();
        match mode {
            0 => {
                t.write(
                    &format!("{BASE}/two.lrent"),
                    &populated([55; 16], "Stale").write(),
                );
            }
            1 => {
                t.write(&format!("{BASE}/new.lrent"), &layer());
            }
            _ => {
                t.write(
                    "bin/mountlist_packed.ini",
                    b"[Root]\nRootPath=..\nNoPhysical=true\n[Packed]\ndata/common/projects\n",
                );
            }
        }
        assert!(plan.apply().is_err());
        assert!(!t.0.join("risen-mods/backup").exists());
        assert_eq!(read(&t, "one.lrent"), nested().write());
    }
}

#[test]
fn deletion_composes_with_unregistration_and_transfer_before_delete() {
    for transfer in [false, true] {
        let t = staged();
        let (vfs, graph, refs) = open(&t);
        let mut edit = if transfer {
            graph.transfer_entity("one", 2, "two", 1).unwrap()
        } else {
            graph.delete_entity("one", 2).unwrap()
        };
        let next = if transfer {
            edit.preview().unwrap().delete_entity("two", 2).unwrap()
        } else {
            edit.preview()
                .unwrap()
                .unregister_layer("a", "one")
                .unwrap()
        };
        edit.then(next).unwrap();
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        let (_, _, final_refs) = open(&t);
        for guid in [[12; 16], [13; 16]] {
            assert!(matches!(
                final_refs.resolve(references::Key {
                    namespace: references::Namespace::Entity,
                    guid
                }),
                references::Resolution::Missing
            ));
        }
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), nested().write());
    }
}
