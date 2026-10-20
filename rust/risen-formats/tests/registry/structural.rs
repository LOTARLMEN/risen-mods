use super::*;

fn registered_b(t: &Temp) {
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"; keep\r\n[Sector.List]\r\na=false ; saved\r\nb=true\r\n[Other]\r\nKeep=1\r\n",
    );
}

fn dre_layer() -> Lrent {
    let mut l = populated([1; 16], "DRE");
    let mut entity = populated([2; 16], "Target").entities()[0].clone();
    entity.name = l.archive.intern("Target");
    let context = l.context_mut().unwrap();
    context.entities.push(entity);
    context.hierarchy = vec![(0, 1), (-1, -1)];
    l
}

fn incoming_layer(by_name: bool) -> Lrent {
    let mut source = populated([3; 16], "Source");
    if by_name {
        let name = source.archive.intern("Target");
        dependency(
            &mut source,
            "eCEntityStringProxy",
            [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
        );
    } else {
        dependency(&mut source, "eCEntityProxy", guid_ref([2; 16]));
    }
    source
}

#[test]
fn composition_assesses_net_graph_and_never_installs_an_intermediate_detach() {
    let t = fixture(false);
    let one = populated([2; 16], "Target").write();
    let two = incoming_layer(false).write();
    t.write(&format!("{BASE}/one.lrent"), &one);
    t.write(&format!("{BASE}/two.lrent"), &two);
    t.write(
        &format!("{BASE}/b.sec"),
        &sector(&["Two", "One"], 0, Some(0)),
    );
    let (vfs, graph, refs) = open(&t);
    let mut detach = graph.unregister_layer("a", "one").unwrap();
    assert!(detach.save(&vfs, &refs).is_err());
    detach
        .merge(graph.register_sector("w", "b", false, None).unwrap())
        .unwrap();
    assert_eq!(detach.changes().len(), 2);
    let report = detach.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(report.files.len(), 2);
    assert_eq!(read(&t, "one.lrent"), one);
    assert_eq!(read(&t, "two.lrent"), two);
    let (_, after, _) = open(&t);
    assert!(
        after
            .world_view("w")
            .unwrap()
            .sectors
            .iter()
            .any(|s| s.name == "b" && s.layers.len() == 2)
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "a.sec"), sector(&["One"], 0, Some(0)));
}

#[test]
fn sequential_composition_conflicts_and_stale_baselines_are_atomic() {
    let t = fixture(false);
    let (_, graph, _) = open(&t);
    let mut plan = graph.register_sector("w", "b", true, None).unwrap();
    let before = plan.changes().clone();
    assert!(
        plan.merge(graph.unregister_sector("w", "a").unwrap())
            .is_err()
    );
    assert_eq!(plan.changes(), &before);
    assert!(
        plan.then(graph.unregister_sector("w", "a").unwrap())
            .is_err()
    );
    assert_eq!(plan.changes(), &before);
    let next = plan.preview().unwrap().unregister_sector("w", "a").unwrap();
    plan.then(next).unwrap();
    assert_eq!(plan.changes().len(), 1); // same WRLDATASC written only once
    let (vfs, _, refs) = open(&t);
    plan.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(
        WorldData::read(&read(&t, "w.wrldatasc"))
            .unwrap()
            .sectors()
            .len(),
        1
    );
    let (_, fresh, _) = open(&t);
    let before = plan.changes().clone();
    assert!(
        plan.merge(fresh.register_sector("w", "a", false, None).unwrap())
            .is_err()
    );
    assert_eq!(plan.changes(), &before);
}

#[test]
fn reparent_layer_preserves_entities_refs_and_both_sector_flags() {
    for by_name in [false, true] {
        let t = fixture(false);
        registered_b(&t);
        let one = populated([2; 16], "Target").write();
        let two = incoming_layer(by_name).write();
        t.write(&format!("{BASE}/one.lrent"), &one);
        t.write(&format!("{BASE}/two.lrent"), &two);
        let (vfs, graph, refs) = open(&t);
        assert!(graph.reparent_layer("one", "a", "a").is_err());
        assert!(
            graph
                .unregister_layer("a", "one")
                .unwrap()
                .save(&vfs, &refs)
                .is_err()
        );
        let plan = graph.reparent_layer("one", "a", "b").unwrap();
        let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
        assert_eq!(report.files.len(), 2);
        assert_eq!(read(&t, "one.lrent"), one);
        assert_eq!(read(&t, "two.lrent"), two);
        let (_, graph, _) = open(&t);
        let incoming = graph.incoming(&format!("{BASE}/one.lrent")).unwrap();
        assert_eq!(incoming.len(), 1);
        assert!(incoming[0].source.ends_with("/b.sec"));
        assert_eq!(
            ProjectFile::read(&read(&t, "a.sec"))
                .unwrap()
                .sector()
                .unwrap()
                .enabled,
            Some(0)
        );
        assert_eq!(
            ProjectFile::read(&read(&t, "b.sec"))
                .unwrap()
                .sector()
                .unwrap()
                .enabled,
            Some(1)
        );
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    }
}

#[test]
fn transfer_sector_moves_main_local_with_explicit_destination_selection() {
    let t = fixture(true);
    registered_b(&t);
    t.write(&format!("{BASE}/other.wrl"), &world("other.wrldatasc"));
    t.write(
        &format!("{BASE}/other.wrldatasc"),
        b"; main\n[Sector.List]\n",
    );
    t.write(
        &format!("{BASE}/other_local.wrldatasc"),
        b"; local\n[Sector.List]\n",
    );
    t.write(
        &format!("{BASE}/one.lrent"),
        &populated([2; 16], "Target").write(),
    );
    t.write(&format!("{BASE}/two.lrent"), &incoming_layer(true).write());
    let original = read(&t, "w.wrldatasc");
    let local = read(&t, "w_local.wrldatasc");
    let (vfs, graph, refs) = open(&t);
    assert!(
        graph
            .transfer_sector("a", "w", "w", true, Some(true))
            .is_err()
    );
    assert!(
        graph
            .transfer_sector("a", "w", "other", true, None)
            .is_err()
    );
    let plan = graph
        .transfer_sector("a", "w", "other", false, Some(false))
        .unwrap();
    let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(report.files.len(), 4);
    let (_, graph, _) = open(&t);
    assert_eq!(graph.world_view("w").unwrap().sectors.len(), 1);
    let view = graph.world_view("other").unwrap();
    assert!(!view.sectors[0].listed_value);
    assert!(!view.sectors[0].selected_by_world);
    assert_eq!(view.sectors[0].sector_enabled, Some(0));
    assert_eq!(read(&t, "a.sec"), sector(&["One"], 0, Some(0)));
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "w.wrldatasc"), original);
    assert_eq!(read(&t, "w_local.wrldatasc"), local);
}

#[test]
fn sector_rename_rewrites_all_main_local_and_orphan_lists_losslessly() {
    let t = fixture(true);
    t.write(
        &format!("{BASE}/orphan.wrldatasc"),
        b"[Sector.List]\n A = 0 ; local only\nOther=false\n",
    );
    let old_sec = read(&t, "a.sec");
    let (vfs, graph, refs) = open(&t);
    let edit = graph.rename_sector("a", "Dörf (Nord)").unwrap();
    assert_eq!(edit.changes().len(), 4);
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(read(&t, "a.sec"), old_sec);
    assert_eq!(read(&t, "dörf (nord).sec"), old_sec);
    assert_eq!(
        read(&t, "w.wrldatasc"),
        b"; keep\r\n[Sector.List]\r\nD\xf6rf (Nord)=false ; saved\r\n[Other]\r\nKeep=1\r\n"
    );
    assert_eq!(
        read(&t, "w_local.wrldatasc"),
        b"; local\r\n[Sector.List]\r\nD\xf6rf (Nord)=true ; selected\r\n"
    );
    assert_eq!(
        read(&t, "orphan.wrldatasc"),
        b"[Sector.List]\n D\xf6rf (Nord) = 0 ; local only\nOther=false\n"
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(format!("{BASE}/dörf (nord).sec")).exists());
}

#[test]
fn layer_rename_preserves_guid_name_and_payload_and_retires_old_path() {
    for by_name in [false, true] {
        let t = fixture(false);
        registered_b(&t);
        let original = dre_layer().write();
        let source = incoming_layer(by_name).write();
        t.write(&format!("{BASE}/one.lrent"), &original);
        t.write(&format!("{BASE}/two.lrent"), &source);
        t.write(&format!("{BASE}/extra.sec"), &sector(&["One"], 0, Some(0)));
        let (vfs, graph, refs) = open(&t);
        let edit = graph.rename_layer("one", "Grüner Wald").unwrap();
        assert_eq!(edit.changes().len(), 4);
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        assert_eq!(read(&t, "grüner wald.lrent"), original);
        assert_eq!(read(&t, "two.lrent"), source);
        let retired = Lrent::read(&read(&t, "one.lrent")).unwrap();
        assert_eq!(retired.entities().len(), 1);
        assert_ne!(retired.entities()[0].id.guid, [1; 16]);
        let (_, graph, refs) = open(&t);
        assert_eq!(
            graph
                .incoming(&format!("{BASE}/grüner wald.lrent"))
                .unwrap()
                .len(),
            2
        );
        assert!(
            graph
                .incoming(&format!("{BASE}/one.lrent"))
                .unwrap()
                .is_empty()
        );
        let key = references::Key {
            namespace: references::Namespace::Entity,
            guid: [2; 16],
        };
        assert!(
            refs.require(key)
                .unwrap()
                .document
                .ends_with("/grüner wald.lrent")
        );
        assert!(matches!(
            refs.resolve_name("Target"),
            references::Resolution::Unique(_)
        ));
        assert!(refs.duplicates().next().is_none());
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), original);
        assert!(!t.0.join(format!("{BASE}/grüner wald.lrent")).exists());
    }
}

#[test]
fn final_assessment_rejects_rename_followed_by_losing_the_target_registration() {
    let t = fixture(false);
    registered_b(&t);
    t.write(&format!("{BASE}/one.lrent"), &dre_layer().write());
    t.write(&format!("{BASE}/two.lrent"), &incoming_layer(false).write());
    let (vfs, graph, refs) = open(&t);
    let mut plan = graph.rename_layer("one", "Renamed").unwrap();
    let next = plan.preview().unwrap().unregister_sector("w", "a").unwrap();
    plan.then(next).unwrap();
    assert!(plan.save(&vfs, &refs).is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
    assert!(!t.0.join(format!("{BASE}/renamed.lrent")).exists());
}

#[test]
fn layer_rename_cannot_introduce_or_choose_an_ambiguous_incoming_name() {
    for ambiguous_before in [false, true] {
        let t = fixture(false);
        t.write(&format!("{BASE}/one.lrent"), &dre_layer().write());
        let mut source = populated([3; 16], "Source");
        let name = source
            .archive
            .intern(if ambiguous_before { "Target" } else { "DRE" });
        dependency(
            &mut source,
            "eCEntityStringProxy",
            [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
        );
        t.write(&format!("{BASE}/two.lrent"), &source.write());
        if ambiguous_before {
            t.write(
                &format!("{BASE}/extra.lrent"),
                &populated([4; 16], "Target").write(),
            );
        }
        let (vfs, graph, refs) = open(&t);
        assert!(
            graph
                .rename_layer("one", "Renamed")
                .unwrap()
                .save(&vfs, &refs)
                .is_err()
        );
        assert!(!t.0.join("risen-mods/backup").exists());
        assert!(!t.0.join(format!("{BASE}/renamed.lrent")).exists());
    }
}

#[test]
fn unsafe_rename_inputs_root_profiles_and_basename_collisions_refuse() {
    let t = fixture(false);
    let (_, graph, _) = open(&t);
    for name in [
        "b",
        "A",
        "../Escape",
        "bad/dir",
        "new.sec",
        "bad\nkey",
        "bad=key",
        "CON",
        "LPT1.txt",
        "new.",
        "sysdyn_probe",
        "世界",
    ] {
        assert!(graph.rename_sector("a", name).is_err(), "{name}");
    }
    assert!(graph.rename_layer("one", "two").is_err());
    t.write(
        &format!("{BASE}/one.lrent"),
        &populated([1; 16], "NonDreRoot").write(),
    );
    let (_, graph, _) = open(&t);
    assert!(graph.rename_layer("one", "Renamed").is_err());
    t.write(&format!("{BASE}/duplicate/a.sec"), &sector(&[], 1, None));
    let (_, graph, _) = open(&t);
    assert!(
        graph
            .rename_sector(&format!("{BASE}/a.sec"), "Renamed")
            .is_err()
    );
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn archive_rename_creates_guarded_overrides_and_restore_reveals_original() {
    for is_layer in [false, true] {
        let t = fixture(false);
        let original_layer = dre_layer().write();
        t.write(&format!("{BASE}/one.lrent"), &original_layer);
        let name = if is_layer { "one.lrent" } else { "a.sec" };
        let original = read(&t, name);
        std::fs::remove_file(t.0.join(format!("{BASE}/{name}"))).unwrap();
        let packed = pak(name, &original);
        let archive = t.write("data/common/projects.pak", &packed);
        let (vfs, graph, refs) = open(&t);
        let edit = if is_layer {
            graph.rename_layer("one", "Renamed")
        } else {
            graph.rename_sector("a", "Renamed")
        }
        .unwrap();
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        assert!(report.files.iter().all(|f| f.after.is_some()));
        assert_eq!(
            read(
                &t,
                if is_layer {
                    "renamed.lrent"
                } else {
                    "renamed.sec"
                }
            ),
            original
        );
        assert_eq!(std::fs::read(&archive).unwrap(), packed);
        if is_layer {
            assert!(t.0.join(format!("{BASE}/one.lrent")).exists());
        }
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert!(!t.0.join(format!("{BASE}/{name}")).exists());
        assert!(
            !t.0.join(format!(
                "{BASE}/renamed{}",
                if is_layer { ".lrent" } else { ".sec" }
            ))
            .exists()
        );
        let fresh = GameVfs::open(&t.0).unwrap();
        assert_eq!(
            fresh.read(fresh.find(BASE, name).unwrap()).unwrap(),
            original
        );
        assert_eq!(std::fs::read(archive).unwrap(), packed);
    }
}

#[test]
fn newly_created_destinations_and_mount_configuration_are_save_preconditions() {
    for change in ["new-path", "mount"] {
        let t = fixture(false);
        let original = read(&t, "w.wrldatasc");
        let (vfs, graph, refs) = open(&t);
        let edit = graph.rename_sector("a", "Renamed").unwrap();
        let plan = edit.save(&vfs, &refs).unwrap();
        if change == "new-path" {
            t.write(&format!("{BASE}/renamed.sec"), &sector(&[], 1, None));
        } else {
            let file = t.0.join("bin/mountlist_packed.ini");
            let bytes = std::fs::read(&file).unwrap();
            std::fs::write(file, [bytes, b"; external writer\n".to_vec()].concat()).unwrap();
        }
        assert!(plan.apply().is_err());
        assert_eq!(read(&t, "w.wrldatasc"), original);
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}
