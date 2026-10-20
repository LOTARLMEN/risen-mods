use super::*;
use risen_formats::registry::WorldDonors;
const DONORS: WorldDonors<'static> = WorldDonors {
    world: "w",
    sector: "a",
    layer: "one",
};
const NEW: &str = "data/common/projects/fresh";

fn flag(file: &mut ProjectFile, name: &str, value: u8) {
    let name = file.archive.intern(name);
    let ty = file.archive.intern("bool");
    file.root.body.as_mut().unwrap().props.list.push(Property {
        name,
        ty,
        version: 30,
        value: vec![value],
    });
}
fn staged(local: bool) -> Temp {
    let t = fixture(local);
    let mut w = ProjectFile::read(&read(&t, "w.wrl")).unwrap();
    flag(&mut w, "IsPersistable", 0);
    t.write(&format!("{BASE}/w.wrl"), &w.write());
    let mut s = ProjectFile::read(&read(&t, "a.sec")).unwrap();
    flag(&mut s, "SaveGameRelevant", 0);
    flag(&mut s, "IsPersistable", 0);
    t.write(&format!("{BASE}/a.sec"), &s.write());
    let mut l = super::entities::nested();
    l.context_mut().unwrap().enabled = Some(0);
    l.context_mut().unwrap().entities[0].enabled = 0;
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    t
}

#[test]
fn creates_separate_world_with_explicit_local_selection_and_exact_restore() {
    for selection in [None, Some(false), Some(true)] {
        let t = staged(true);
        let originals = [
            read(&t, "w.wrl"),
            read(&t, "w.wrldatasc"),
            read(&t, "w_local.wrldatasc"),
            read(&t, "a.sec"),
            read(&t, "one.lrent"),
        ];
        let (vfs, graph, refs) = open(&t);
        let edit = graph.create_world("Fresh", DONORS, selection).unwrap();
        assert_eq!(edit.changes().len(), 4 + usize::from(selection.is_some()));
        assert!(!t.0.join(NEW).exists());
        let preview = edit.preview().unwrap();
        let view = preview.world_view("Fresh").unwrap();
        assert_eq!(view.sectors.len(), 1);
        assert_eq!(view.sectors[0].name, "Fresh_Main");
        assert_eq!(view.sectors[0].local_value, selection);
        assert_eq!(view.sectors[0].selected_by_world, selection.unwrap_or(true));
        assert_eq!(view.sectors[0].sector_enabled, Some(1));
        assert_eq!(view.sectors[0].sector_startup_enabled, Some(true));
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        let (_, after, final_refs) = open(&t);
        assert_eq!(after.world_view("w").unwrap().sectors.len(), 1);
        let layer =
            Lrent::read(&std::fs::read(t.0.join(format!("{NEW}/fresh_main.lrent"))).unwrap())
                .unwrap();
        assert_eq!(layer.entities().len(), 1);
        assert_eq!(layer.strings()[layer.entities()[0].name.0 as usize], "DRE");
        assert_ne!(
            layer.entities()[0].id.guid,
            super::entities::nested().entities()[0].id.guid
        );
        assert_eq!(layer.context().unwrap().enabled, Some(1));
        assert_eq!(layer.entities()[0].enabled, 1);
        assert_eq!(layer.context().unwrap().hierarchy, vec![(-1, -1)]);
        assert!(final_refs.duplicates().next().is_none());
        let world =
            ProjectFile::read(&std::fs::read(t.0.join(format!("{NEW}/fresh.wrl"))).unwrap())
                .unwrap();
        assert_eq!(
            world.root.body.as_ref().unwrap().props.list[0].value,
            vec![1]
        );
        for name in ["EnabledOnStartup", "SaveGameRelevant", "IsPersistable"] {
            let s = ProjectFile::read(
                &std::fs::read(t.0.join(format!("{NEW}/fresh_main.sec"))).unwrap(),
            )
            .unwrap();
            assert_eq!(
                s.root
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .get(&s.archive.strings, name)
                    .unwrap()
                    .value,
                vec![1]
            );
        }
        assert_eq!(
            [
                read(&t, "w.wrl"),
                read(&t, "w.wrldatasc"),
                read(&t, "w_local.wrldatasc"),
                read(&t, "a.sec"),
                read(&t, "one.lrent")
            ],
            originals
        );
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert!(!t.0.join(NEW).exists());
    }
}

#[test]
fn unsafe_names_missing_donors_legacy_or_unreviewed_metadata_refuse_without_writes() {
    let t = staged(false);
    let (_, graph, _) = open(&t);
    for name in [
        "",
        "1World",
        "CON",
        "COM1",
        "SysDynTest",
        "../Escape",
        "Fresh.wrl",
        "Fresh Local",
        "é",
        "Fresh=No",
        &"x".repeat(65),
    ] {
        assert!(graph.create_world(name, DONORS, None).is_err(), "{name}");
    }
    assert!(
        graph
            .create_world(
                "Fresh",
                WorldDonors {
                    world: "missing",
                    ..DONORS
                },
                None
            )
            .is_err()
    );
    for mode in 0..7 {
        let t = staged(false);
        let mut world = ProjectFile::read(&read(&t, "w.wrl")).unwrap();
        let mut sector = ProjectFile::read(&read(&t, "a.sec")).unwrap();
        match mode {
            0 => {
                world.root.body.as_mut().unwrap().props.list.clear();
            }
            1 => {
                flag(&mut world, "IsPersistable", 1);
            }
            2 => {
                flag(&mut world, "Unreviewed", 1);
            }
            3 => {
                let ClassData::World(w) = &mut world.root.body.as_mut().unwrap().data else {
                    unreachable!()
                };
                w.version = 35;
                w.world_data_file = None;
            }
            4 => {
                sector.root.body.as_mut().unwrap().props.list[0].value = vec![2];
            }
            5 => {
                let slot = sector.archive.intern("eCEntityProxy");
                sector.root.body.as_mut().unwrap().props.list[0].ty = slot;
                sector.root.body.as_mut().unwrap().props.list[0].value = guid_ref([10; 16]);
            }
            _ => {
                sector.root.body.as_mut().unwrap().props.list.pop();
            }
        }
        t.write(&format!("{BASE}/w.wrl"), &world.write());
        t.write(&format!("{BASE}/a.sec"), &sector.write());
        let (_, graph, _) = open(&t);
        assert!(
            graph.create_world("Fresh", DONORS, None).is_err(),
            "mode {mode}"
        );
        assert!(!t.0.join(NEW).exists());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn existing_global_basenames_including_absent_optional_local_are_reserved() {
    for suffix in [
        "fresh.wrl",
        "fresh.wrldatasc",
        "fresh_local.wrldatasc",
        "fresh_main.sec",
        "fresh_main.lrent",
    ] {
        let t = staged(false);
        let bytes = if suffix.ends_with(".wrl") {
            read(&t, "w.wrl")
        } else if suffix.ends_with(".sec") {
            read(&t, "a.sec")
        } else if suffix.ends_with(".lrent") {
            layer()
        } else {
            b"[Sector.List]\n".to_vec()
        };
        t.write(&format!("{BASE}/other/{suffix}"), &bytes);
        let (_, graph, _) = open(&t);
        assert!(
            graph.create_world("Fresh", DONORS, None).is_err(),
            "{suffix}"
        );
    }
}

#[test]
fn new_files_cannot_capture_old_missing_registrations_even_when_disabled_or_orphaned() {
    for sector_edge in [false, true] {
        let t = staged(false);
        if sector_edge {
            t.write(
                &format!("{BASE}/orphan.wrldatasc"),
                b"[Sector.List]\nFresh_Main=false\n",
            );
        } else {
            t.write(
                &format!("{BASE}/orphan.sec"),
                &sector(&["Fresh_Main"], 0, Some(0)),
            );
        }
        let (_, graph, _) = open(&t);
        let error = graph.create_world("Fresh", DONORS, None).err().unwrap();
        assert!(error.contains("capture"), "{error}");
        assert!(!t.0.join(NEW).exists());
    }
}

#[test]
fn create_only_guards_new_optional_list_donor_changes_and_config_before_backup() {
    for mode in 0..4 {
        let t = staged(false);
        let (vfs, graph, refs) = open(&t);
        let plan = graph
            .create_world("Fresh", DONORS, None)
            .unwrap()
            .save(&vfs, &refs)
            .unwrap();
        match mode {
            0 => {
                t.write(
                    &format!("{NEW}/fresh_local.wrldatasc"),
                    b"[Sector.List]\nFresh_Main=false\n",
                );
            }
            1 => {
                t.write(&format!("{NEW}/fresh.wrl"), &read(&t, "w.wrl"));
            }
            2 => {
                t.write(&format!("{BASE}/w.wrldatasc"), b"[Sector.List]\na=true\n");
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
        assert!(!t.0.join(format!("{NEW}/fresh_main.sec")).exists());
    }
}

#[test]
fn absent_destinations_must_be_mounted_at_the_exact_game_shaped_path() {
    for conflicting in [false, true] {
        let t = staged(false);
        let config = if conflicting {
            "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\n[Physical]\ndata/common/projects/fresh=data/elsewhere\n"
        } else {
            for name in [
                "w.wrl",
                "w.wrldatasc",
                "a.sec",
                "b.sec",
                "one.lrent",
                "two.lrent",
            ] {
                t.write(&format!("data/elsewhere/{name}"), &read(&t, name));
            }
            "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects=data/elsewhere\n"
        };
        t.write("bin/mountlist_packed.ini", config.as_bytes());
        let (vfs, graph, refs) = open(&t);
        let edit = graph.create_world("Fresh", DONORS, None).unwrap();
        assert!(edit.save(&vfs, &refs).is_err());
        assert!(!t.0.join(NEW).exists());
    }
}

#[test]
fn creation_composes_with_new_sector_rename_and_independent_world_creation() {
    let t = staged(false);
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.create_world("Fresh", DONORS, Some(true)).unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .rename_sector("Fresh_Main", "Fresh_Other")
            .unwrap(),
    )
    .unwrap();
    edit.merge(graph.create_world("Second", DONORS, None).unwrap())
        .unwrap();
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, graph, _) = open(&t);
    assert_eq!(
        graph.world_view("Fresh").unwrap().sectors[0].name,
        "Fresh_Other"
    );
    assert_eq!(
        graph.world_view("Second").unwrap().sectors[0].name,
        "Second_Main"
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(NEW).exists());
    assert!(!t.0.join(format!("{BASE}/second")).exists());
}

#[test]
fn later_changes_block_restore_of_new_world_until_newer_backup_is_restored() {
    let t = staged(false);
    let (vfs, graph, refs) = open(&t);
    let first = graph
        .create_world("Fresh", DONORS, None)
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    let (vfs, graph, refs) = open(&t);
    let second = graph
        .unregister_sector("Fresh", "Fresh_Main")
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert!(transactions::restore_documents(first.backup.as_ref().unwrap(), false).is_err());
    transactions::restore_documents(second.backup.as_ref().unwrap(), false).unwrap();
    transactions::restore_documents(first.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(NEW).exists());
}

#[test]
fn creating_new_dre_cannot_make_existing_incoming_name_ambiguous() {
    let t = staged(false);
    let mut incoming = populated([88; 16], "Incoming");
    let name = incoming.archive.intern("DRE");
    dependency(
        &mut incoming,
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
    let (vfs, graph, refs) = open(&t);
    let edit = graph.create_world("Fresh", DONORS, None).unwrap();
    assert!(edit.save(&vfs, &refs).is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn packed_donor_stays_exact_and_restore_removes_only_created_world_files() {
    let t = staged(false);
    let original = read(&t, "w.wrl");
    std::fs::remove_file(t.0.join(format!("{BASE}/w.wrl"))).unwrap();
    let packed = pak("w.wrl", &original);
    let archive = t.write("data/common/projects.pak", &packed);
    let (vfs, graph, refs) = open(&t);
    let report = graph
        .create_world("Fresh", DONORS, Some(true))
        .unwrap()
        .save(&vfs, &refs)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    let fresh = GameVfs::open(&t.0).unwrap();
    assert_eq!(
        fresh.read(fresh.find(BASE, "w.wrl").unwrap()).unwrap(),
        original
    );
    assert_eq!(std::fs::read(&archive).unwrap(), packed);
    assert!(!t.0.join(NEW).exists());
}

#[test]
fn new_layer_clears_cached_property_bounds_and_keeps_invalid_guid_payload_exact() {
    let t = staged(false);
    let mut l = Lrent::read(&read(&t, "one.lrent")).unwrap();
    let empty = l.archive.intern("");
    let mut property = |name: &str, ty: &str, value: Vec<u8>| Property {
        name: l.archive.intern(name),
        ty: l.archive.intern(ty),
        version: 30,
        value,
    };
    let root = vec![
        property(
            "EntityType",
            "bTPropertyContainer<enum gEEntityType>",
            vec![201, 0, 0, 0, 0, 0],
        ),
        property(
            "OriginImportName",
            "bCString",
            empty.0.to_le_bytes().to_vec(),
        ),
        property("IsPersistable", "bool", vec![0]),
    ];
    let mut invalid_id = vec![77; 20];
    invalid_id[16] = 0;
    let context = vec![
        property("ID", "bCGuid", invalid_id.clone()),
        property(
            "ContextBox",
            "bCBox",
            [0f32, 1., 2., 3., 4., 5.]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect(),
        ),
    ];
    let body = l.root.body.as_mut().unwrap();
    body.props.list = root;
    let ClassData::DynamicLayer(layer) = &mut body.data else {
        unreachable!()
    };
    layer.context.body.as_mut().unwrap().props.list = context;
    t.write(&format!("{BASE}/one.lrent"), &l.write());
    let (_, graph, _) = open(&t);
    let edit = graph.create_world("Fresh", DONORS, None).unwrap();
    let out = Lrent::read(&edit.changes()[&format!("{NEW}/fresh_main.lrent")]).unwrap();
    let body = out.root.body.as_ref().unwrap();
    assert_eq!(
        body.props
            .get(out.strings(), "IsPersistable")
            .unwrap()
            .value,
        vec![1]
    );
    let ClassData::DynamicLayer(layer) = &body.data else {
        unreachable!()
    };
    let props = &layer.context.body.as_ref().unwrap().props;
    assert_eq!(props.get(out.strings(), "ID").unwrap().value, invalid_id);
    assert_eq!(
        props.get(out.strings(), "ContextBox").unwrap().value,
        risen_formats::lrent::EMPTY_BOX
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    );
    assert_eq!(read(&t, "one.lrent"), l.write());
}

#[test]
fn imported_header_paths_and_nonempty_embedded_sector_arrays_refuse() {
    for header in [false, true] {
        let t = staged(false);
        if header {
            let mut l = Lrent::read(&read(&t, "one.lrent")).unwrap();
            let name = l.archive.intern("OriginImportName");
            let ty = l.archive.intern("bCString");
            let value = l.archive.intern("OldWorld/path").0.to_le_bytes().to_vec();
            l.root.body.as_mut().unwrap().props.list.push(Property {
                name,
                ty,
                version: 30,
                value,
            });
            t.write(&format!("{BASE}/one.lrent"), &l.write());
        } else {
            let mut s = ProjectFile::read(&read(&t, "a.sec")).unwrap();
            let name = s.archive.intern("EntityLayers");
            let ty = s.archive.intern("bTRefPtrArray<class gCDynamicLayer *>");
            s.root.body.as_mut().unwrap().props.list.push(Property {
                name,
                ty,
                version: 30,
                value: vec![1, 0, 0, 0, 1, 0, 0],
            });
            t.write(&format!("{BASE}/a.sec"), &s.write());
        }
        let (_, graph, _) = open(&t);
        assert!(graph.create_world("Fresh", DONORS, None).is_err());
        assert!(!t.0.join(NEW).exists());
    }
}
