use super::*;

/// Like stock SysDyn layers: a DRE and a non-root World_MCP owning the set.
pub(super) fn persistence(guid: [u8; 16], entries: &[(&str, u8)]) -> Lrent {
    let mut l = populated([guid[0] ^ 0x80; 16], "DRE");
    let mut owner = populated(guid, "World_MCP").entities()[0].clone();
    owner.name = l.archive.intern("World_MCP");
    let class = l.archive.intern("gCSectorPersistence_PS");
    let mut raw = vec![1, 0, 1];
    raw.extend((entries.len() as u32).to_le_bytes());
    for (name, enabled) in entries {
        let name = l.archive.intern(name);
        raw.extend([1, 0]);
        raw.extend(name.0.to_le_bytes());
        raw.push(*enabled);
    }
    owner.property_sets.push(EntityPropertySet {
        unknown: 1,
        magic: 0xDEADC0DE,
        object: object(class.0, ClassData::Raw(raw), vec![]),
    });
    let context = l.context_mut().unwrap();
    context.entities.push(owner);
    context.hierarchy = vec![(0, 1), (-1, -1)];
    l
}

/// World w: a, sys (persists Sys=1, A=0, retained unmatched B=1). World v: vsys only.
fn staged(retained: bool) -> Temp {
    let t = fixture(false);
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"[Sector.List]\r\na=false\r\nsys=true\r\n",
    );
    t.write(&format!("{BASE}/sys.sec"), &sector(&["Sys"], 1, Some(1)));
    let mut entries = vec![("Sys", 1), ("A", 0)];
    if retained {
        entries.push(("B", 1));
    }
    t.write(
        &format!("{BASE}/sys.lrent"),
        &persistence([7; 16], &entries).write(),
    );
    t.write(&format!("{BASE}/v.wrl"), &world("v.wrldatasc"));
    t.write(
        &format!("{BASE}/v.wrldatasc"),
        b"[Sector.List]\r\nvsys=true\r\n",
    );
    t.write(&format!("{BASE}/vsys.sec"), &sector(&["VSys"], 1, Some(1)));
    t.write(
        &format!("{BASE}/vsys.lrent"),
        &persistence([8; 16], &[("vsys", 1)]).write(),
    );
    t
}

fn entries(graph: &registry::Index, layer: &str) -> Vec<(String, bool)> {
    graph
        .sector_persistence()
        .iter()
        .filter(|e| e.layer == format!("{BASE}/{layer}"))
        .map(|e| (e.spelling.clone(), e.enabled))
        .collect()
}
fn pairs(list: &[(&str, bool)]) -> Vec<(String, bool)> {
    list.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}
fn snapshot(t: &Temp) -> Vec<(String, Vec<u8>)> {
    ["w.wrldatasc", "v.wrldatasc", "sys.lrent", "vsys.lrent"]
        .iter()
        .map(|n| (n.to_string(), read(t, n)))
        .collect()
}

#[test]
fn graph_reports_entries_with_sector_resolution() {
    let t = staged(true);
    let (_, graph, _) = open(&t);
    assert!(graph.gaps().is_empty());
    let a = graph
        .sector_persistence()
        .iter()
        .find(|e| e.spelling == "A")
        .unwrap();
    assert_eq!(a.resolution, Resolution::Unique(format!("{BASE}/a.sec")));
    assert_eq!((a.entity, a.entry, a.enabled), (1, 1, false));
    // Persistence entries are not registrations: they never make a sector part of a world.
    assert!(graph.incoming(&format!("{BASE}/b.sec")).unwrap().is_empty());
    assert_eq!(entries(&graph, "sys.lrent").len(), 3);
}

#[test]
fn sector_rename_rewrites_persisted_name_and_restores_exactly() {
    let t = staged(false);
    let before = snapshot(&t);
    let (vfs, graph, refs) = open(&t);
    let plan = graph.rename_sector("a", "Renamed").unwrap();
    assert!(plan.changes().contains_key(&format!("{BASE}/sys.lrent")));
    let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, after, _) = open(&t);
    assert_eq!(
        entries(&after, "sys.lrent"),
        pairs(&[("Sys", true), ("Renamed", false)])
    );
    let old = Lrent::read(&before[2].1).unwrap();
    let new = Lrent::read(&read(&t, "sys.lrent")).unwrap();
    assert_eq!(&new.strings()[..old.strings().len()], old.strings());
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(snapshot(&t), before);
}

#[test]
fn unregister_drops_only_this_worlds_entry_and_transfer_carries_state() {
    let t = staged(false);
    let (vfs, graph, refs) = open(&t);
    let plan = graph.unregister_sector("w", "a").unwrap();
    assert_eq!(
        entries(&plan.preview().unwrap(), "sys.lrent"),
        pairs(&[("Sys", true)])
    );
    plan.save(&vfs, &refs).unwrap();

    let before = snapshot(&t);
    let report = graph
        .transfer_sector("a", "w", "v", true, None)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let (_, after, _) = open(&t);
    assert_eq!(entries(&after, "sys.lrent"), pairs(&[("Sys", true)]));
    assert_eq!(
        entries(&after, "vsys.lrent"),
        pairs(&[("vsys", true), ("a", false)])
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(snapshot(&t), before);
}

#[test]
fn transfer_refuses_destination_without_a_persistence_set() {
    let t = staged(false);
    t.write(&format!("{BASE}/vsys.lrent"), &layer());
    let (_, graph, _) = open(&t);
    let error = graph
        .transfer_sector("a", "w", "v", true, None)
        .err()
        .unwrap();
    assert!(error.contains("no sector persistence set"), "{error}");
}

#[test]
fn registration_cannot_capture_retained_entry_until_explicitly_cleared() {
    let t = staged(true);
    let (vfs, graph, refs) = open(&t);
    let error = graph
        .register_sector("w", "b", true, None)
        .unwrap()
        .save(&vfs, &refs)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("capture a retained persistence entry"),
        "{error}"
    );
    let mut plan = graph.set_sector_persistence("w", "b", None).unwrap();
    let attach = plan
        .preview()
        .unwrap()
        .register_sector("w", "b", true, None)
        .unwrap();
    plan.then(attach).unwrap();
    plan.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, after, _) = open(&t);
    assert_eq!(
        entries(&after, "sys.lrent"),
        pairs(&[("Sys", true), ("A", false)])
    );
}

#[test]
fn explicit_registration_selects_presence_and_value_and_restores_atomically() {
    for retained in [None, Some(false), Some(true)] {
        for desired in [None, Some(false), Some(true)] {
            for local in [false, true] {
                let t = staged(false);
                let mut source = vec![("Sys", 1), ("A", 0)];
                if let Some(value) = retained {
                    source.push(("B", value as u8));
                }
                t.write(
                    &format!("{BASE}/sys.lrent"),
                    &persistence([7; 16], &source).write(),
                );
                if local {
                    t.write(
                        &format!("{BASE}/w_local.wrldatasc"),
                        b"[Sector.List]\na=true\nsys=true\n",
                    );
                }
                // A stored SEC enabled byte is independent of EnabledOnStartup and persistence.
                t.write(&format!("{BASE}/b.sec"), &sector(&["Two"], 1, Some(0)));
                let before = snapshot(&t);
                let sec = read(&t, "b.sec");
                let local_before = local.then(|| read(&t, "w_local.wrldatasc"));
                let (vfs, graph, refs) = open(&t);
                let plan = graph
                    .register_sector_with_persistence(
                        "W.WRL",
                        &format!("{BASE}/B.SEC"),
                        false,
                        local.then_some(false),
                        desired,
                    )
                    .unwrap();
                assert_eq!(
                    plan.changes().contains_key(&format!("{BASE}/sys.lrent")),
                    retained != desired
                );
                let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
                let (_, after, _) = open(&t);
                let b = after
                    .world_view("w")
                    .unwrap()
                    .sectors
                    .into_iter()
                    .find(|s| s.name == "b")
                    .unwrap();
                assert!(!b.listed_value);
                assert_eq!(b.selected_by_world, !local);
                assert_eq!(b.sector_startup_enabled, Some(false));
                assert_eq!(b.sector_enabled, Some(1));
                let saved = entries(&after, "sys.lrent");
                assert_eq!(
                    saved
                        .iter()
                        .find(|(n, _)| n.eq_ignore_ascii_case("b"))
                        .map(|(_, v)| *v),
                    desired
                );
                assert_eq!(&saved[..2], pairs(&[("Sys", true), ("A", false)]));
                assert_eq!(read(&t, "b.sec"), sec);
                transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
                assert_eq!(snapshot(&t), before);
                assert_eq!(local.then(|| read(&t, "w_local.wrldatasc")), local_before);
            }
        }
    }
}

#[test]
fn explicit_registration_without_a_set_allows_only_absence() {
    let t = fixture(false);
    let before = read(&t, "w.wrldatasc");
    let (vfs, graph, refs) = open(&t);
    for value in [false, true] {
        assert!(
            graph
                .register_sector_with_persistence("w", "b", true, None, Some(value))
                .err()
                .unwrap()
                .contains("no sector persistence set")
        );
    }
    let plan = graph
        .register_sector_with_persistence("w", "b", true, None, None)
        .unwrap();
    plan.save(&vfs, &refs).unwrap();
    assert_eq!(read(&t, "w.wrldatasc"), before);

    // The sector being registered may itself introduce the world's single set.
    t.write(&format!("{BASE}/two.lrent"), &persistence([9; 16], &[("B", 0)]).write());
    let (vfs, graph, refs) = open(&t);
    let plan = graph.register_sector_with_persistence("w", "b", true, None, Some(true)).unwrap();
    assert_eq!(entries(&plan.preview().unwrap(), "two.lrent"), pairs(&[("B", true)]));
    plan.save(&vfs, &refs).unwrap();
}

#[test]
fn explicit_registration_refuses_unreviewed_persistence_owners() {
    for scenario in ["shared", "multiple", "malformed"] {
        let t = staged(false);
        match scenario {
            "shared" => {
                t.write(
                    &format!("{BASE}/v.wrldatasc"),
                    b"[Sector.List]\nvsys=true\nsys=true\n",
                );
                t.write(&format!("{BASE}/vsys.lrent"), &layer());
            }
            "multiple" => {
                t.write(
                    &format!("{BASE}/one.lrent"),
                    &persistence([9; 16], &[]).write(),
                );
            }
            _ => {
                t.write(
                    &format!("{BASE}/sys.lrent"),
                    &persistence([7; 16], &[("B", 2)]).write(),
                );
            }
        }
        let before = snapshot(&t);
        let (_, graph, _) = open(&t);
        for value in [None, Some(false)] {
            assert!(
                graph
                    .register_sector_with_persistence("w", "b", true, None, value)
                    .is_err(),
                "{scenario}"
            );
        }
        assert_eq!(snapshot(&t), before);
    }
}

#[test]
fn explicit_state_edits_and_owner_deletion_guard() {
    let t = staged(false);
    let (vfs, graph, refs) = open(&t);
    graph
        .set_sector_persistence("w", "a", Some(true))
        .unwrap()
        .save(&vfs, &refs)
        .unwrap();
    assert!(graph.set_sector_persistence("w", "a", Some(false)).is_err());
    assert!(graph.set_sector_persistence("w", "b", Some(true)).is_err());
    // Deleting the owner would silently change every registered sector's state.
    let error = graph
        .delete_entity("sys", 1)
        .unwrap()
        .save(&vfs, &refs)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("persisted state of a registered sector"),
        "{error}"
    );
}

#[test]
fn malformed_or_duplicate_persistence_is_a_coverage_gap() {
    for bad in [&[("A", 0), ("a", 1)][..], &[("A", 2)][..]] {
        let t = staged(false);
        t.write(
            &format!("{BASE}/sys.lrent"),
            &persistence([7; 16], bad).write(),
        );
        let (_, graph, _) = open(&t);
        assert!(
            graph
                .gaps()
                .iter()
                .any(|g| g.reason.contains("gCSectorPersistence_PS")),
            "{:?}",
            graph.gaps()
        );
        assert!(graph.rename_sector("a", "Renamed").is_err());
        assert!(graph.set_sector_persistence("w", "a", Some(true)).is_err());
    }
}

#[test]
fn shared_persistence_layer_refuses_world_specific_edits() {
    let t = staged(false);
    t.write(
        &format!("{BASE}/v.wrldatasc"),
        b"[Sector.List]\r\nvsys=true\r\nsys=true\r\n",
    );
    t.write(&format!("{BASE}/vsys.lrent"), &layer());
    let (_, graph, _) = open(&t);
    let error = graph
        .set_sector_persistence("w", "a", Some(true))
        .err()
        .unwrap();
    assert!(error.contains("shared"), "{error}");
    assert!(graph.unregister_sector("w", "a").is_err());
}
