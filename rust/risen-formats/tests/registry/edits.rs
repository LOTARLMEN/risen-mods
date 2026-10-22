use super::*;
#[path = "structural.rs"]
mod structural;
#[path = "entities.rs"]
mod entities;
#[path = "deletion.rs"]
mod deletion;
#[path = "names.rs"]
mod names;
#[path = "template_names.rs"]
mod template_names;
#[path = "retained_missing.rs"]
mod retained_missing;
#[path = "creation.rs"]
mod creation;
#[path = "persistence.rs"]
mod persistence;
#[path = "files.rs"]
mod files;
#[path = "compatibility.rs"]
mod compatibility;
use risen_formats::lrent::{Creator, DynamicEntity, EntityPropertySet, EntityProxy, PropertyId};
use risen_formats::{
    document, project as transactions, references, world::ProjectFile, wrldatasc::WorldData,
};

fn fixture(local: bool) -> Temp {
    let t = Temp::new();
    t.write(&format!("{BASE}/w.wrl"), &world("w.wrldatasc"));
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"; keep\r\n[Sector.List]\r\na=false ; saved\r\n[Other]\r\nKeep=1\r\n",
    );
    if local {
        t.write(
            &format!("{BASE}/w_local.wrldatasc"),
            b"; local\r\n[Sector.List]\r\nA=true ; selected\r\n",
        );
    }
    t.write(&format!("{BASE}/a.sec"), &sector(&["One"], 0, Some(0)));
    t.write(&format!("{BASE}/b.sec"), &sector(&["Two"], 1, Some(1)));
    t.write(&format!("{BASE}/one.lrent"), &layer());
    t.write(&format!("{BASE}/two.lrent"), &layer());
    t
}
fn open(t: &Temp) -> (GameVfs, registry::Index, references::Index) {
    let vfs = GameVfs::open(&t.0).unwrap();
    let graph = registry::Index::from_vfs(&vfs).unwrap();
    let refs = references::Index::from_vfs(&vfs, BASE).unwrap();
    (vfs, graph, refs)
}
fn read(t: &Temp, name: &str) -> Vec<u8> {
    std::fs::read(t.0.join(format!("{BASE}/{name}"))).unwrap()
}

#[test]
fn full_string_table_refuses_growth_but_reuses_existing_slots() {
    for existing in [false, true] {
        let mut sec = ProjectFile::read(&sector(&["One"], 0, Some(0))).unwrap();
        if existing {
            sec.archive.intern("Two");
        }
        sec.archive.strings.resize(65536, "Unused".into());
        let mut builder = Builder::new();
        builder.add(&format!("{BASE}/a.sec"), &sec.write()).unwrap();
        builder.add(&format!("{BASE}/one.lrent"), &layer()).unwrap();
        builder.add(&format!("{BASE}/two.lrent"), &layer()).unwrap();
        let graph = builder.finish();
        let result = graph.register_layer("a", "two");
        assert_eq!(result.is_ok(), existing);
        if let Ok(edit) = result {
            let out = ProjectFile::read(edit.changes().values().next().unwrap()).unwrap();
            assert_eq!(out.archive.strings, sec.archive.strings);
            assert_eq!(
                out.archive
                    .str(*out.sector().unwrap().layers.last().unwrap()),
                "Two"
            );
        }
    }
}

#[test]
fn unrelated_tab_merge_succeeds_and_restores_in_both_orders() {
    for registry_first in [false, true] {
        let t = fixture(false);
        let original = read(&t, "a.sec");
        let (vfs, graph, refs) = open(&t);
        let registration = graph
            .unregister_layer("a", "one")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        let tab = risen_formats::tab::Tab {
            version: 1,
            format: 1,
            filetime: 7,
            columns: vec![risen_formats::tab::Column {
                version: 1,
                name: "ID".into(),
                rows: vec!["Test".into()],
            }],
        }
        .write();
        let output = t.0.join("data/compiled/strings/test.tab");
        let other = document::Plan::write(&t.0, &output, None, tab.clone(), true).unwrap();
        let (mut plan, remaining) = if registry_first {
            (registration, other)
        } else {
            (other, registration)
        };
        plan.merge(remaining).unwrap();
        let result = plan.apply().unwrap();
        assert_eq!(result.files.len(), 2);
        assert_eq!(std::fs::read(&output).unwrap(), tab);
        transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
        assert!(!output.exists());
        assert_eq!(read(&t, "a.sec"), original);
    }
}

fn populated(guid: [u8; 16], name: &str) -> Lrent {
    let mut l = Lrent::read(&layer()).unwrap();
    let name = l.archive.intern(name);
    let matrix = risen_formats::lrent::quat_matrix([0., 0., 0., 1.], [0.; 3]);
    l.context_mut().unwrap().entities.push(DynamicEntity {
        version: 214,
        version2: None,
        id: PropertyId { guid, extra: 19 },
        name,
        local_matrix: matrix,
        world_matrix: matrix,
        world_box: [0.; 6],
        world_sphere: [0.; 4],
        local_box: [0.; 6],
        geo_box: [0.; 6],
        geo_sphere: [0.; 4],
        creator: Creator::Proxy(EntityProxy {
            version: 1,
            id: None,
        }),
        geo_version: 214,
        geo_unknown: None,
        render_alpha_view_range: Some([1.; 2]),
        geo_unknown16: None,
        cache_in_range: Some(0.),
        entity_version: 217,
        node_version: 210,
        enabled: 1,
        rendering_enabled: 1,
        unknown_b1: 0,
        flags_4000_8000_10000: Some([1; 3]),
        unknown_b2: None,
        unknown_b3: 1,
        picking_enabled: 1,
        collision_enabled: 1,
        insert_type: 0,
        locked: 0,
        unknown_b4: None,
        flag_200: 0,
        unknown_b5: None,
        data_changed: 12345,
        unknown_b67: None,
        flag_40000: Some(0),
        save_game_relevant: Some(1),
        property_sets: vec![],
    });
    l
}
fn dependency(l: &mut Lrent, ty: &str, value: Vec<u8>) {
    let class = l.archive.intern("eCIlluminated_PS");
    let name = l.archive.intern("Dependency");
    let ty = l.archive.intern(ty);
    let mut raw = vec![0; 248];
    raw[..2].copy_from_slice(&12u16.to_le_bytes());
    l.context_mut().unwrap().entities[0]
        .property_sets
        .push(EntityPropertySet {
            unknown: 12,
            magic: 0xDEADC0DE,
            object: object(
                class.0,
                ClassData::Raw(raw),
                vec![Property {
                    name,
                    ty,
                    version: 30,
                    value,
                }],
            ),
        });
}

fn guid_ref(guid: [u8; 16]) -> Vec<u8> {
    [vec![1, 0, 1], guid.to_vec(), 19u32.to_le_bytes().to_vec()].concat()
}

#[test]
fn nonempty_unregistration_checks_guid_and_name_incoming_and_preserves_other_registrations() {
    for by_name in [false, true] {
        let t = fixture(false);
        let target = populated([1; 16], "Target");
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
        t.write(&format!("{BASE}/one.lrent"), &target.write());
        t.write(&format!("{BASE}/two.lrent"), &source.write());
        let (vfs, graph, refs) = open(&t);
        assert!(refs.gaps().is_empty());
        for edit in [
            graph.unregister_layer("a", "one").unwrap(),
            graph.unregister_sector("w", "a").unwrap(),
        ] {
            let error = match edit.save(&vfs, &refs) {
                Err(e) => e.to_string(),
                Ok(_) => panic!("incoming dependency was accepted"),
            };
            assert!(error.contains("reference removal blocked"), "{error}");
        }
        assert!(!t.0.join("risen-mods/backup").exists());
        // An independent world registration retains the target even after this sector goes.
        t.write(&format!("{BASE}/other.wrl"), &world("other.wrldatasc"));
        t.write(
            &format!("{BASE}/other.wrldatasc"),
            b"[Sector.List]\nb=false\n",
        );
        t.write(
            &format!("{BASE}/b.sec"),
            &sector(&["One", "Two"], 0, Some(0)),
        );
        let (vfs, graph, refs) = open(&t);
        graph
            .unregister_sector("w", "a")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(read(&t, "one.lrent"), target.write());
    }
}

#[test]
fn group_detachment_excludes_removed_owners_but_unknown_coverage_and_duplicates_refuse() {
    let t = fixture(false);
    let target = populated([1; 16], "Target");
    let mut source = populated([2; 16], "Source");
    dependency(&mut source, "eCEntityProxy", guid_ref([1; 16]));
    t.write(&format!("{BASE}/one.lrent"), &target.write());
    t.write(&format!("{BASE}/two.lrent"), &source.write());
    t.write(
        &format!("{BASE}/a.sec"),
        &sector(&["One", "Two"], 0, Some(0)),
    );
    let (vfs, graph, refs) = open(&t);
    graph
        .unregister_sector("w", "a")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(read(&t, "two.lrent"), source.write());

    t.write(&format!("{BASE}/w.wrldatasc"), b"[Sector.List]\na=false\n");
    t.write(&format!("{BASE}/a.sec"), &sector(&["One"], 0, Some(0)));
    let mut unknown = populated([3; 16], "Unknown");
    dependency(&mut unknown, "bCGuid", [vec![1], vec![4; 16]].concat());
    t.write(&format!("{BASE}/two.lrent"), &unknown.write());
    let (vfs, graph, refs) = open(&t);
    assert!(!refs.gaps().is_empty());
    assert!(
        graph
            .unregister_layer("a", "one")
            .unwrap()
            .save(&vfs, &refs)
            .is_err()
    );
    // Duplicate identities are not silently reduced to the first target.
    t.write(&format!("{BASE}/two.lrent"), &target.write());
    let (vfs, graph, refs) = open(&t);
    assert!(
        graph
            .unregister_layer("a", "one")
            .unwrap()
            .save(&vfs, &refs)
            .is_err()
    );
}

#[test]
fn new_registrations_require_resolved_guid_name_and_raw_dependencies() {
    for mode in ["guid", "name", "gap", "duplicate", "valid"] {
        let t = fixture(false);
        let mut source = populated([2; 16], "Source");
        match mode {
            "guid" => dependency(&mut source, "eCEntityProxy", guid_ref([9; 16])),
            "name" => {
                let name = source.archive.intern("MissingTarget");
                dependency(
                    &mut source,
                    "eCEntityStringProxy",
                    [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
                );
            }
            "gap" => dependency(&mut source, "bCGuid", [vec![1], vec![4; 16]].concat()),
            "duplicate" => {
                t.write(&format!("{BASE}/one.lrent"), &source.write());
            }
            _ => {}
        }
        t.write(&format!("{BASE}/two.lrent"), &source.write());
        let (vfs, graph, refs) = open(&t);
        for edit in [
            graph.register_layer("a", "two").unwrap(),
            graph.register_sector("w", "b", true, None).unwrap(),
        ] {
            assert_eq!(edit.save(&vfs, &refs).is_ok(), mode == "valid", "{mode}");
        }
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn template_set_guard_survives_merge_and_refuses_added_dependencies() {
    let t = fixture(false);
    t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
    let (vfs, graph, refs) = open(&t);
    let mut plan = graph
        .unregister_layer("a", "one")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap();
    // Merge an unrelated, valid document; registry/reference guards must survive.
    let tab = risen_formats::tab::Tab {
        version: 1,
        format: 1,
        filetime: 7,
        columns: vec![risen_formats::tab::Column {
            version: 1,
            name: "ID".into(),
            rows: vec!["Test".into()],
        }],
    }
    .write();
    let output = t.0.join("data/compiled/strings/test.tab");
    plan.merge(document::Plan::write(&t.0, &output, None, tab, true).unwrap())
        .unwrap();
    t.write(
        "data/common/templates/new.tple",
        b"new external file after planning",
    );
    assert!(plan.apply().is_err());
    assert!(!output.exists());
    assert!(!t.0.join("risen-mods/backup").exists());
}

fn pak(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut dir = Writer::default();
    dir.u32(0);
    dir.u64(0);
    dir.u64(0);
    dir.u64(0);
    dir.u32(16);
    dir.u32(1);
    dir.u32(0);
    dir.u32(name.len() as u32);
    dir.bytes(name.as_bytes());
    dir.u8(0);
    dir.u64(48);
    dir.u64(0);
    dir.u64(0);
    dir.u64(200);
    dir.u32(0);
    dir.u32(0);
    dir.u32(0);
    dir.u32(bytes.len() as u32);
    dir.u32(bytes.len() as u32);
    let mut out = Writer::default();
    out.u32(1);
    out.bytes(b"G3V0");
    out.u64(0);
    out.u32(0);
    out.u32(0);
    out.u64(48);
    out.u64(48 + bytes.len() as u64);
    out.u64(48 + bytes.len() as u64 + dir.buf.len() as u64);
    out.bytes(bytes);
    out.bytes(&dir.buf);
    out.buf
}

#[test]
fn archive_inputs_use_overrides_and_unregistration_never_hides_or_deletes_pak_files() {
    for archive_sector in [false, true] {
        let t = fixture(false);
        let name = if archive_sector { "a.sec" } else { "one.lrent" };
        let bytes = read(&t, name);
        std::fs::remove_file(t.0.join(format!("{BASE}/{name}"))).unwrap();
        let packed = pak(name, &bytes);
        let archive = t.write("data/common/projects.pak", &packed);
        let (vfs, graph, refs) = open(&t);
        let result = graph
            .unregister_layer("a", "one")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(result.files[0].before.is_none(), archive_sector);
        assert!(result.files[0].after.is_some());
        if !archive_sector {
            let fresh = GameVfs::open(&t.0).unwrap();
            assert_eq!(fresh.read(fresh.find(BASE, name).unwrap()).unwrap(), bytes);
            assert!(!t.0.join(format!("{BASE}/{name}")).exists());
        }
        assert_eq!(std::fs::read(&archive).unwrap(), packed);
        transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(
            GameVfs::open(&t.0)
                .unwrap()
                .read(GameVfs::open(&t.0).unwrap().find(BASE, name).unwrap())
                .unwrap(),
            bytes
        );
        assert_eq!(std::fs::read(archive).unwrap(), packed);
    }
}

#[test]
fn layer_registration_and_detachment_preserve_flags_payloads_and_restore() {
    let t = fixture(false);
    let original = read(&t, "a.sec");
    let layer_bytes = read(&t, "two.lrent");
    let (vfs, graph, refs) = open(&t);
    assert!(graph.register_layer("a", "one").is_err());
    assert!(graph.unregister_layer("a", "two").is_err());
    let edit = graph.register_layer("A.SEC", "TWO.LRENT").unwrap();
    assert_eq!(edit.changes().len(), 1);
    let result = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let added = read(&t, "a.sec");
    let parsed = ProjectFile::read(&added).unwrap();
    assert_eq!(parsed.sector().unwrap().enabled, Some(0));
    assert_eq!(parsed.sector().unwrap().reserved, Some(0xDEADBEEF));
    assert_eq!(parsed.root.body.as_ref().unwrap().props.list[0].value, [0]);
    assert_eq!(
        parsed.archive.strings[..4],
        ProjectFile::read(&original).unwrap().archive.strings
    );
    let (vfs, graph, refs) = open(&t);
    let detached = graph
        .unregister_layer("a", "two")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let parsed = ProjectFile::read(&read(&t, "a.sec")).unwrap();
    assert_eq!(parsed.sector().unwrap().layers.len(), 1);
    assert!(parsed.archive.strings.contains(&"two".into())); // no compaction of unknown references
    assert_eq!(read(&t, "two.lrent"), layer_bytes);
    assert!(transactions::restore_documents(result.backup.as_ref().unwrap(), false).is_err());
    transactions::restore_documents(detached.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "a.sec"), added);
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "a.sec"), original);
}

#[test]
fn sector_registration_edits_main_and_local_atomically_with_explicit_selection() {
    let t = fixture(true);
    let original = read(&t, "w.wrldatasc");
    let local = read(&t, "w_local.wrldatasc");
    let sec = read(&t, "b.sec");
    let (vfs, graph, refs) = open(&t);
    assert!(graph.register_sector("w", "a", true, Some(true)).is_err());
    assert!(graph.register_sector("w", "b", true, None).is_err());
    let edit = graph.register_sector("w", "b", false, Some(true)).unwrap();
    let result = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(result.files.len(), 2);
    let (_, graph, _) = open(&t);
    let view = graph.world_view("w").unwrap();
    assert!(!view.sectors[1].listed_value);
    assert!(view.sectors[1].selected_by_world);
    assert_eq!(view.sectors[1].sector_enabled, Some(1));
    assert_eq!(read(&t, "b.sec"), sec);
    assert!(
        String::from_utf8(read(&t, "w.wrldatasc"))
            .unwrap()
            .contains("a=false ; saved\r\nb=false\r\n[Other]")
    );
    let (vfs, graph, refs) = open(&t);
    let detached = graph
        .unregister_sector("w", "b")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(read(&t, "w.wrldatasc"), original);
    assert_eq!(read(&t, "w_local.wrldatasc"), local);
    assert_eq!(read(&t, "b.sec"), sec);
    transactions::restore_documents(detached.backup.as_ref().unwrap(), false).unwrap();
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "w.wrldatasc"), original);
    assert_eq!(read(&t, "w_local.wrldatasc"), local);
}

#[test]
fn unrelated_missing_stock_entries_and_local_only_entries_are_preserved() {
    let t = fixture(true);
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"[Sector.List]\na=true\nMissingStock=false\n",
    );
    t.write(
        &format!("{BASE}/w_local.wrldatasc"),
        b"[Sector.List]\nB=false ; local only\nMissingLocal=false\n",
    );
    let (vfs, graph, refs) = open(&t);
    let result = graph
        .register_sector("w", "b", false, Some(true))
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(
        read(&t, "w_local.wrldatasc"),
        b"[Sector.List]\nB=true ; local only\nMissingLocal=false\n"
    );
    assert!(
        read(&t, "w.wrldatasc")
            .windows(b"MissingStock=false".len())
            .any(|w| w == b"MissingStock=false")
    );
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    let (vfs, graph, refs) = open(&t);
    graph
        .unregister_sector("w", "a")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(
        read(&t, "w.wrldatasc"),
        b"[Sector.List]\nMissingStock=false\n"
    );
}

#[test]
fn latin1_sector_names_use_single_byte_text_and_unsafe_keys_refuse() {
    let t = fixture(false);
    t.write(&format!("{BASE}/Dörf (Nord).sec"), &sector(&[], 0, Some(0)));
    let (vfs, graph, refs) = open(&t);
    assert!(graph.register_sector("w", "b", true, Some(true)).is_err());
    graph
        .register_sector("w", "Dörf (Nord)", true, None)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let bytes = read(&t, "w.wrldatasc");
    assert!(bytes.contains(&0xf6));
    assert!(!bytes.windows(2).any(|w| w == [0xc3, 0xb6]));
    assert!(
        WorldData::read(&bytes)
            .unwrap()
            .sectors()
            .iter()
            .any(|s| s.name == "Dörf (Nord)")
    );
    for name in [
        "bad=key", "bad;key", "bad#key", " bad", "bad ", "bad/dir", "世界",
    ] {
        let mut data = WorldData::read(b"[Sector.List]\n").unwrap();
        assert!(data.set_sector(name, true).is_err(), "{name}");
        assert_eq!(data.write(), b"[Sector.List]\n");
    }
}

#[test]
fn missing_ambiguous_duplicate_legacy_and_shared_world_inputs_refuse() {
    let t = fixture(false);
    t.write(&format!("{BASE}/elsewhere/two.lrent"), &layer());
    let (_, graph, _) = open(&t);
    assert!(
        graph
            .register_layer("a", &format!("{BASE}/two.lrent"))
            .is_err()
    );
    assert!(graph.register_layer("a", "missing").is_err());
    assert!(graph.register_sector("w", "missing", true, None).is_err());
    t.write(&format!("{BASE}/a.sec"), &sector(&["One", "ONE"], 0, None));
    let (_, graph, _) = open(&t);
    assert!(graph.unregister_layer("a", "one").is_err());
    t.write(
        &format!("{BASE}/a.sec"),
        &project("gCSector", &[199, 0, 1], &[], None),
    );
    let (_, graph, _) = open(&t);
    assert!(graph.register_layer("a", "one").is_err());
    t.write(&format!("{BASE}/other.wrl"), &world("w.wrldatasc"));
    let (_, graph, _) = open(&t);
    assert!(graph.register_sector("w", "b", true, None).is_err());
}

#[test]
fn baseline_guards_refuse_changed_added_removed_documents_before_backup() {
    for change in ["changed", "added", "removed"] {
        let t = fixture(true);
        let original = read(&t, "w.wrldatasc");
        let local = read(&t, "w_local.wrldatasc");
        let (vfs, graph, refs) = open(&t);
        let edit = graph.register_sector("w", "b", true, Some(true)).unwrap();
        let plan = edit.save(&vfs, &refs).unwrap();
        match change {
            "changed" => {
                t.write(&format!("{BASE}/b.sec"), &sector(&["Two"], 0, Some(1)));
            }
            "added" => {
                t.write(&format!("{BASE}/extra.sec"), &sector(&[], 1, None));
            }
            _ => {
                std::fs::remove_file(t.0.join(format!("{BASE}/two.lrent"))).unwrap();
            }
        }
        assert!(plan.apply().is_err());
        assert!(edit.save(&vfs, &refs).is_err());
        assert_eq!(read(&t, "w.wrldatasc"), original);
        assert_eq!(read(&t, "w_local.wrldatasc"), local);
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn guarded_merge_refuses_unassessed_project_changes_in_either_order() {
    for registry_first in [false, true] {
        let t = fixture(false);
        let original = read(&t, "a.sec");
        let (vfs, graph, refs) = open(&t);
        let registration = graph
            .unregister_layer("a", "one")
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        let other = document::Plan::write(
            &t.0,
            &t.0.join(format!("{BASE}/extra.sec")),
            None,
            sector(&[], 1, None),
            true,
        )
        .unwrap();
        let mut combined = if registry_first { registration } else { other };
        if registry_first {
            combined
                .merge(
                    document::Plan::write(
                        &t.0,
                        &t.0.join(format!("{BASE}/extra.sec")),
                        None,
                        sector(&[], 1, None),
                        true,
                    )
                    .unwrap(),
                )
                .unwrap();
        } else {
            combined
                .merge(
                    graph
                        .unregister_layer("a", "one")
                        .unwrap()
                        .save(&vfs, &refs)
                        .unwrap(),
                )
                .unwrap();
        }
        assert!(combined.apply().is_err());
        assert_eq!(read(&t, "a.sec"), original);
        assert!(!t.0.join(format!("{BASE}/extra.sec")).exists());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn full_reference_scope_same_game_and_mount_writability_are_required() {
    let t = fixture(false);
    let (vfs, graph, _) = open(&t);
    let edit = graph.register_layer("a", "two").unwrap();
    let narrow = references::Index::from_vfs(&vfs, &format!("{BASE}/empty")).unwrap();
    assert!(edit.save(&vfs, &narrow).is_err());
    let other = fixture(false);
    let (_, _, wrong) = open(&other);
    assert!(edit.save(&vfs, &wrong).is_err());
    let (_, _, refs) = open(&t);
    let plan = edit.save(&vfs, &refs).unwrap();
    t.write(
        "bin/mountlist_packed.ini",
        b"[Root]\nRootPath=..\nNoPhysical=true\n[Packed]\ndata/common/projects\n",
    );
    assert!(edit.save(&vfs, &refs).is_err());
    assert!(plan.apply().is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
}
