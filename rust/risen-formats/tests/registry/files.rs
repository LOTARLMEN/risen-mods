use super::*;

fn exists(t: &Temp, name: &str) -> bool {
    t.0.join(format!("{BASE}/{name}")).exists()
}

#[test]
fn unregistered_loose_file_is_deleted_and_restore_recreates_it() {
    let t = fixture(false);
    t.write(&format!("{BASE}/three.lrent"), &layer());
    let (vfs, graph, refs) = open(&t);
    let edit = graph.delete_file(&vfs, "three.lrent").unwrap();
    assert_eq!(
        edit.removals().collect::<Vec<_>>(),
        [(format!("{BASE}/three.lrent").as_str(), false)]
    );
    assert!(edit.preview().unwrap().resolve(FileKind::Layer, "three.lrent") == Resolution::Missing);
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert!(!exists(&t, "three.lrent"));
    let (_, after, _) = open(&t);
    assert_eq!(after.files().count(), graph.files().count() - 1);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "three.lrent"), layer());
}

#[test]
fn deletion_refuses_registered_ambiguous_archive_only_and_wrong_extension() {
    let t = fixture(false);
    t.write(&format!("{BASE}/A/x.lrent"), &layer());
    t.write(&format!("{BASE}/B/x.lrent"), &layer());
    t.write(&format!("{BASE}/c.sec"), &sector(&["x"], 0, None));
    let (vfs, graph, _) = open(&t);
    // Registered in a.sec; deleting would leave a missing registration.
    assert!(graph.delete_file(&vfs, "one.lrent").is_err());
    // c.sec's ambiguous "x" would silently become unique.
    assert!(graph.delete_file(&vfs, "A/x.lrent").is_err());
    assert!(graph.delete_file(&vfs, "x.lrent").is_err());
    assert!(graph.delete_file(&vfs, "one").is_err());
    assert!(graph.revert_override(&vfs, "two.lrent").is_err());
    // An unregistered sector's outgoing edges go with it.
    graph.delete_file(&vfs, "c.sec").unwrap();

    let t = fixture(false);
    let original = read(&t, "two.lrent");
    std::fs::remove_file(t.0.join(format!("{BASE}/two.lrent"))).unwrap();
    t.write("data/common/projects.pak", &pak("two.lrent", &original));
    let (vfs, graph, _) = open(&t);
    assert!(graph.delete_file(&vfs, "two.lrent").is_err());
    assert!(graph.revert_override(&vfs, "two.lrent").is_err());
}

#[test]
fn unregistration_then_deletion_composes_and_restores_both_documents() {
    let t = fixture(false);
    let sector_before = read(&t, "a.sec");
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.unregister_layer("a", "one").unwrap();
    let next = edit.preview().unwrap().delete_file(&vfs, "one.lrent").unwrap();
    edit.then(next).unwrap();
    // Deleting first is refused, the same pair merged on one snapshot too.
    assert!(graph.delete_file(&vfs, "one.lrent").is_err());
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(report.files.len(), 2);
    assert!(!exists(&t, "one.lrent"));
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "a.sec"), sector_before);
    assert_eq!(read(&t, "one.lrent"), layer());
}

#[test]
fn deleting_a_layer_assesses_incoming_guid_and_name_references() {
    for by_name in [false, true] {
        let t = fixture(false);
        let mut source = populated([2; 16], "Source");
        if by_name {
            let name = source.archive.intern("Target");
            dependency(
                &mut source,
                "eCEntityStringProxy",
                [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
            );
        } else {
            dependency(&mut source, "eCEntityProxy", guid_ref([1; 16]));
        }
        t.write(&format!("{BASE}/two.lrent"), &source.write());
        t.write(&format!("{BASE}/three.lrent"), &populated([1; 16], "Target").write());
        t.write(&format!("{BASE}/four.lrent"), &populated([4; 16], "Free").write());
        let (vfs, graph, refs) = open(&t);
        assert!(refs.gaps().is_empty());
        let edit = graph.delete_file(&vfs, "three.lrent").unwrap();
        assert!(edit.save(&vfs, &refs).is_err());
        assert!(edit.preview_references(&refs).is_ok());
        graph
            .delete_file(&vfs, "four.lrent")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn reverting_an_override_reveals_the_packed_copy_and_restore_reinstates_it() {
    let t = fixture(false);
    let packed_layer = populated([7; 16], "Stock").write();
    let archive = t.write("data/common/projects.pak", &pak("two.lrent", &packed_layer));
    let override_bytes = read(&t, "two.lrent");
    let (vfs, graph, refs) = open(&t);
    let edit = graph.revert_override(&vfs, "two.lrent").unwrap();
    assert_eq!(
        edit.removals().collect::<Vec<_>>(),
        [(format!("{BASE}/two.lrent").as_str(), true)]
    );
    let preview = edit.preview_references(&refs).unwrap();
    assert!(preview.nodes().any(|n| n.name == "Stock"));
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert!(report.files[0].after.is_none());
    assert!(!exists(&t, "two.lrent"));
    let fresh = GameVfs::open(&t.0).unwrap();
    assert_eq!(
        fresh.read(fresh.find(BASE, "two.lrent").unwrap()).unwrap(),
        packed_layer
    );
    assert_eq!(std::fs::read(&archive).unwrap(), pak("two.lrent", &packed_layer));
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "two.lrent"), override_bytes);
}

#[test]
fn reverting_checks_the_revealed_copy_and_the_save_guard() {
    // The override holds an identity that another layer needs; the stock copy lacks it.
    let t = fixture(false);
    t.write(&format!("{BASE}/one.lrent"), &populated([1; 16], "Target").write());
    t.write("data/common/projects.pak", &pak("one.lrent", &layer()));
    let mut source = populated([2; 16], "Source");
    dependency(&mut source, "eCEntityProxy", guid_ref([1; 16]));
    t.write(&format!("{BASE}/two.lrent"), &source.write());
    let (vfs, graph, refs) = open(&t);
    assert!(
        graph
            .revert_override(&vfs, "one.lrent")
            .unwrap()
            .save(&vfs, &refs)
            .is_err()
    );

    // A reference already missing in the override may stay; one new in the copy refuses.
    for retained in [true, false] {
        let t = fixture(false);
        let mut packed = populated([1; 16], "Target");
        dependency(&mut packed, "eCEntityProxy", guid_ref([99; 16]));
        let mut over = populated([1; 16], "Target");
        if retained {
            dependency(&mut over, "eCEntityProxy", guid_ref([99; 16]));
        }
        over.archive.intern("Unused");
        t.write(&format!("{BASE}/one.lrent"), &over.write());
        t.write("data/common/projects.pak", &pak("one.lrent", &packed.write()));
        let (vfs, graph, refs) = open(&t);
        let result = graph
            .revert_override(&vfs, "one.lrent")
            .unwrap()
            .save(&vfs, &refs);
        assert_eq!(result.is_ok(), retained);
    }

    // A revealed owner the override lacked may bring an already-missing target only in a
    // runtime-tolerated navigation field (OpenSpec 3.2: stock NPC with sentinel routines).
    for (property, allowed) in [("LastUseableNavigationZoneProxy", true), ("Dependency", false)] {
        let t = fixture(false);
        let mut packed = populated([1; 16], "Target");
        super::retained_missing::navigation_dep(&mut packed, 0, "gCNavigation_PS", property, [99; 16]);
        t.write(&format!("{BASE}/one.lrent"), &populated([5; 16], "Replacement").write());
        t.write("data/common/projects.pak", &pak("one.lrent", &packed.write()));
        let (vfs, graph, refs) = open(&t);
        assert!(refs.gaps().is_empty());
        let result = graph
            .revert_override(&vfs, "one.lrent")
            .unwrap()
            .save(&vfs, &refs);
        assert_eq!(result.is_ok(), allowed, "{property}");
    }

    // A changed packed copy or override between planning and apply refuses before backup.
    for mode in 0..2 {
        let t = fixture(false);
        t.write("data/common/projects.pak", &pak("two.lrent", &layer()));
        t.write(&format!("{BASE}/two.lrent"), &populated([7; 16], "Mine").write());
        let (vfs, graph, refs) = open(&t);
        let plan = graph
            .revert_override(&vfs, "two.lrent")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        if mode == 0 {
            t.write(
                "data/common/projects.pak",
                &pak("two.lrent", &populated([8; 16], "Other").write()),
            );
        } else {
            t.write(&format!("{BASE}/two.lrent"), &populated([9; 16], "Late").write());
        }
        assert!(plan.apply().is_err());
        assert!(exists(&t, "two.lrent"));
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}
