use super::*;
use risen_formats::project_list::ProjectList;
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
pub(super) fn staged(local: bool) -> Temp {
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

fn system_donor() -> Lrent {
    let mut layer = super::persistence::persistence([7; 16], &[("A", 0), ("Old", 1)]);
    let owner = &mut layer.context_mut().unwrap().entities[1];
    owner.id.extra = 0;
    owner.local_box = [-1e18, -1e18, -1e18, 1e18, 1e18, 1e18];
    owner.world_box = owner.local_box;
    owner.geo_box = owner.local_box;
    owner.geo_sphere = [1.7320508e18, 0., 0., 0.];
    owner.world_sphere = owner.geo_sphere;
    owner.property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .class_version = 1;
    let name = layer.archive.intern("ContextBox");
    let ty = layer.archive.intern("bCBox");
    let ClassData::DynamicLayer(header) = &mut layer.root.body.as_mut().unwrap().data else {
        unreachable!()
    };
    header
        .context
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(Property {
            name,
            ty,
            version: 30,
            value: [42f32; 6].iter().flat_map(|v| v.to_le_bytes()).collect(),
        });
    layer
}

#[test]
fn persistence_world_keeps_system_selected_fresh_ids_and_exact_restore() {
    for selection in [None, Some(false), Some(true)] {
        let t = staged(false);
        let donor = system_donor().write();
        t.write(&format!("{BASE}/sys.lrent"), &donor);
        let (vfs, graph, refs) = open(&t);
        let plan = graph
            .create_world_with_persistence("Fresh", DONORS, selection, "sys")
            .unwrap();
        assert_eq!(plan.changes().len(), 6 + usize::from(selection.is_some()));
        let preview = plan.preview().unwrap();
        let view = preview.world_view("Fresh").unwrap();
        assert_eq!(view.sectors.len(), 2);
        assert_eq!(view.sectors[0].local_value, selection);
        let system = &view.sectors[1];
        assert!(system.name.starts_with("SysDyn_{"));
        assert!(system.selected_by_world);
        let entries = preview.sector_persistence();
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.layer.contains("/fresh/"))
                .count(),
            2
        );
        let sys_path = system.layers[0].resolution.require().unwrap();
        let layer = Lrent::read(&plan.changes()[sys_path]).unwrap();
        assert_eq!(layer.entities().len(), 2);
        for (i, entity) in layer.entities().iter().enumerate() {
            assert_ne!(entity.id, system_donor().entities()[i].id);
        }
        assert_eq!(layer.entities()[1].property_sets.len(), 1);
        assert!(!layer.strings().iter().any(|s| s == "A" || s == "Old"));
        assert_eq!(
            layer.context().unwrap().context_box,
            Some(layer.entities()[0].geo_box)
        );
        let ClassData::DynamicLayer(header) = &layer.root.body.as_ref().unwrap().data else {
            unreachable!()
        };
        let bounds = header
            .context
            .body
            .as_ref()
            .unwrap()
            .props
            .get(layer.strings(), "ContextBox")
            .unwrap()
            .typed(layer.strings())
            .unwrap();
        assert!(
            matches!(bounds, risen_formats::value::Value::Box(b) if b == layer.entities()[0].geo_box)
        );
        let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
        let (_, after, after_refs) = open(&t);
        assert!(after_refs.duplicates().next().is_none());
        assert_eq!(after.world_view("Fresh").unwrap().sectors.len(), 2);
        assert_eq!(read(&t, "sys.lrent"), donor);
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert!(!t.0.join(NEW).exists());
        assert_eq!(read(&t, "sys.lrent"), donor);
    }
}

#[test]
fn persistence_creation_compacts_full_donor_string_table_before_adding_new_entries() {
    let t = staged(false);
    let mut donor = system_donor();
    donor.archive.strings.resize(65536, "Unused".into());
    t.write(&format!("{BASE}/sys.lrent"), &donor.write());
    let (vfs, graph, refs) = open(&t);
    let edit = graph
        .create_world_with_persistence("Fresh", DONORS, None, "sys")
        .unwrap();
    let after = edit.preview().unwrap();
    let entry = after
        .sector_persistence()
        .iter()
        .find(|e| e.layer.contains("/fresh/"))
        .unwrap();
    let layer = Lrent::read(&edit.changes()[&entry.layer]).unwrap();
    assert!(layer.strings().len() < 32);
    edit.save(&vfs, &refs).unwrap();
}

#[test]
fn stock_null_context_ids_and_physics_bounds_are_supported_but_other_valid_ids_refuse() {
    for nonzero in [false, true] {
        let t = staged(false);
        let mut donor = system_donor();
        let name = donor.archive.intern("ID");
        let ty = donor.archive.intern("bCGuid");
        let ClassData::DynamicLayer(header) = &mut donor.root.body.as_mut().unwrap().data else {
            unreachable!()
        };
        let mut value = vec![0u8; 20];
        value[0] = u8::from(nonzero);
        value[16] = 1;
        header
            .context
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .push(Property {
                name,
                ty,
                version: 30,
                value,
            });
        let owner = &mut donor.context_mut().unwrap().entities[1];
        owner.local_box = [-1e10, -1e10, -1e10, 1e10, 1e10, 1e10];
        owner.world_box = owner.local_box;
        owner.geo_box = owner.local_box;
        owner.geo_sphere = [17320507000., 0., 0., 0.];
        owner.world_sphere = owner.geo_sphere;
        t.write(&format!("{BASE}/sys.lrent"), &donor.write());
        let (vfs, graph, refs) = open(&t);
        let plan = graph.create_world_with_persistence("Fresh", DONORS, None, "sys");
        if nonzero {
            assert!(plan
                .err()
                .unwrap()
                .contains("unreviewed empty-layer donor metadata: ID"));
        } else {
            plan.unwrap().save(&vfs, &refs).unwrap().apply().unwrap();
        }
    }
}

#[test]
fn persistence_creation_rechecks_donor_and_fresh_system_paths_before_any_write() {
    for mutate_donor in [false, true] {
        let t = staged(false);
        t.write(&format!("{BASE}/sys.lrent"), &system_donor().write());
        let (vfs, graph, refs) = open(&t);
        let edit = graph
            .create_world_with_persistence("Fresh", DONORS, None, "sys")
            .unwrap();
        let system_path = edit
            .changes()
            .keys()
            .find(|p| p.contains("sysdyn_") && p.ends_with(".lrent"))
            .unwrap()
            .clone();
        let save = edit.save(&vfs, &refs).unwrap();
        if mutate_donor {
            let mut changed = system_donor();
            changed.context_mut().unwrap().entities[1].data_changed += 1;
            t.write(&format!("{BASE}/sys.lrent"), &changed.write());
        } else {
            t.write(&system_path, &system_donor().write());
        }
        assert!(save.apply().is_err());
        assert!(!t.0.join(format!("{NEW}/fresh.wrl")).exists());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn new_persistence_world_accepts_composed_transfer_with_disabled_state_and_restores() {
    let t = staged(false);
    let mut donor = system_donor();
    // This fixture's old unmatched entry is harmless and must remain in the source.
    t.write(&format!("{BASE}/sys.lrent"), &donor.write());
    t.write(&format!("{BASE}/sys.sec"), &sector(&["sys"], 1, Some(1)));
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"[Sector.List]\na=true\nsys=true\n",
    );
    let (vfs, graph, refs) = open(&t);
    let originals = [
        read(&t, "w.wrldatasc"),
        read(&t, "sys.lrent"),
        read(&t, "one.lrent"),
    ];
    let mut plan = graph
        .create_world_with_persistence("Fresh", DONORS, Some(false), "sys")
        .unwrap();
    let transfer = plan
        .preview()
        .unwrap()
        .transfer_sector("a", "w", "Fresh", true, Some(true))
        .unwrap();
    plan.then(transfer).unwrap();
    let preview = plan.preview().unwrap();
    assert!(preview
        .sector_persistence()
        .iter()
        .any(|e| e.layer.contains("/fresh/") && e.spelling == "a" && !e.enabled));
    assert!(!preview
        .sector_persistence()
        .iter()
        .any(|e| e.layer == format!("{BASE}/sys.lrent") && e.spelling == "A"));
    let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, after, _) = open(&t);
    assert_eq!(after.world_view("Fresh").unwrap().sectors.len(), 3);
    assert_eq!(read(&t, "one.lrent"), originals[2]);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(NEW).exists());
    assert_eq!(
        [
            read(&t, "w.wrldatasc"),
            read(&t, "sys.lrent"),
            read(&t, "one.lrent")
        ],
        originals
    );
    // A malformed payload cannot be replaced with a clean one through this API.
    donor.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(vec![1, 0]);
    t.write(&format!("{BASE}/sys.lrent"), &donor.write());
    let (_, graph, _) = open(&t);
    assert!(graph
        .create_world_with_persistence("Fresh", DONORS, None, "sys")
        .is_err());
}

#[test]
fn new_files_and_transferred_list_entries_keep_native_spelling() {
    // gCWorld::GetSystemSector finds "SysDyn" in the file base name case-sensitively.
    let t = staged(false);
    t.write(&format!("{BASE}/sys.lrent"), &system_donor().write());
    t.write(&format!("{BASE}/Plane_Intern.sec"), &sector(&[], 1, Some(1)));
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"[Sector.List]
a=true
Plane_Intern=true
",
    );
    let (vfs, graph, refs) = open(&t);
    let mut plan = graph
        .create_world_with_persistence("Fresh", DONORS, None, "sys")
        .unwrap();
    let transfer = plan
        .preview()
        .unwrap()
        .transfer_sector("plane_intern", "w", "Fresh", true, None)
        .unwrap();
    plan.then(transfer).unwrap();
    let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
    let mut names: Vec<_> = std::fs::read_dir(t.0.join(NEW))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let dir = std::fs::read_dir(t.0.join(BASE))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .find(|n| n.eq_ignore_ascii_case("fresh"));
    assert_eq!(dir.as_deref(), Some("Fresh"), "{names:?}");
    assert_eq!(names[..4], ["Fresh.wrl", "Fresh.wrldatasc", "Fresh_Main.lrent", "Fresh_Main.sec"]);
    assert!(names[4].starts_with("SysDyn_") && names[4].ends_with(".lrent"), "{names:?}");
    assert!(names[5].starts_with("SysDyn_") && names[5].ends_with(".sec"), "{names:?}");
    let list = WorldData::read(&std::fs::read(t.0.join(NEW).join("Fresh.wrldatasc")).unwrap()).unwrap();
    let listed: Vec<_> = list.sectors().iter().map(|s| s.name.clone()).collect();
    assert!(listed.contains(&"Plane_Intern".to_owned()), "{listed:?}");
    assert!(listed.iter().any(|n| n.starts_with("SysDyn_")), "{listed:?}");
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(NEW).exists());
}

#[test]
fn persistence_donor_refuses_unreviewed_owner_headers_properties_and_hierarchy() {
    for mode in 0..8 {
        let t = staged(false);
        let mut donor = system_donor();
        let name = donor.archive.intern("UnreviewedOwner");
        let owner = &mut donor.context_mut().unwrap().entities[1];
        match mode {
            0 => owner.local_matrix[12] = 5.,
            1 => owner.name = name,
            2 => {
                owner.creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(PropertyId {
                        guid: [9; 16],
                        extra: 0,
                    }),
                })
            }
            3 => owner.property_sets.push(owner.property_sets[0].clone()),
            4 => {
                owner.property_sets[0]
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .class_version = 2
            }
            5 => owner.property_sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .push(Property {
                    name: StrRef(0),
                    ty: StrRef(0),
                    version: 30,
                    value: vec![],
                }),
            6 => owner.save_game_relevant = Some(0),
            _ => donor.context_mut().unwrap().hierarchy = vec![(-1, -1)],
        }
        t.write(&format!("{BASE}/sys.lrent"), &donor.write());
        let (_, graph, _) = open(&t);
        assert!(
            graph
                .create_world_with_persistence("Fresh", DONORS, None, "sys")
                .is_err(),
            "mode {mode}"
        );
        assert!(!t.0.join(NEW).exists());
    }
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
    assert!(graph
        .create_world(
            "Fresh",
            WorldDonors {
                world: "missing",
                ..DONORS
            },
            None
        )
        .is_err());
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

fn project_list(worlds: &[&str]) -> Vec<u8> {
    // Stock gCProject layout: empty Worlds property, names in the class data.
    let mut file = ProjectFile::read(&world("x.wrldatasc")).unwrap();
    file.archive.strings = vec!["gCProject".into()];
    let mut data = risen_formats::bin_io::Writer::default();
    data.u16(200);
    data.u32(worlds.len() as u32);
    for w in worlds {
        let index = file.archive.intern(w);
        index.write(&mut data);
    }
    let body = file.root.body.as_mut().unwrap();
    body.class = risen_formats::archive::StrRef(0);
    body.props.list.clear();
    body.data = ClassData::Raw(data.buf);
    let mut w = risen_formats::bin_io::Writer::default();
    w.u32(0xD0DE_FADE);
    file.root.write(&mut w);
    risen_formats::archive::Archive { body: w.buf, ..file.archive.clone() }.write()
}

fn listed(t: &Temp) -> Vec<String> {
    let list = ProjectList::read(&read(t, "Projects.prj")).unwrap();
    list.world_names().into_iter().map(str::to_owned).collect()
}

#[test]
fn listed_world_is_written_to_the_project_list_in_the_same_transaction() {
    for persistence in [false, true] {
        let t = staged(false);
        let original = project_list(&["w"]);
        t.write(&format!("{BASE}/Projects.prj"), &original);
        t.write(&format!("{BASE}/sys.lrent"), &system_donor().write());
        let (vfs, graph, refs) = open(&t);
        let mut edit = if persistence {
            graph.create_world_with_persistence("Fresh", DONORS, None, "sys")
        } else {
            graph.create_world("Fresh", DONORS, None)
        }
        .unwrap();
        let files = edit.changes().len();
        edit.list_world(&vfs, "Fresh").unwrap();
        assert_eq!(edit.changes().len(), files + 1);
        // The same name in any case, or a name without a world document, refuses unchanged.
        for name in ["fresh", "W", "Other"] {
            assert!(edit.list_world(&vfs, name).is_err(), "{name}");
            assert_eq!(edit.changes().len(), files + 1);
        }
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        assert_eq!(listed(&t), ["w", "Fresh"]);
        let after = ProjectList::read(&read(&t, "Projects.prj")).unwrap();
        assert_eq!(after.archive.strings[..2], ["gCProject", "w"]);
        assert!(t.0.join(format!("{NEW}/fresh.wrl")).exists());
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "Projects.prj"), original);
        assert!(!t.0.join(NEW).exists());
    }
}

#[test]
fn project_list_needs_a_mounted_file_and_is_rechecked_before_any_write() {
    let t = staged(false);
    let (vfs, graph, _) = open(&t);
    let mut edit = graph.create_world("Fresh", DONORS, None).unwrap();
    assert!(edit.list_world(&vfs, "Fresh").is_err());
    let files = edit.changes().len();
    assert_eq!(files, 4);
    t.write(&format!("{BASE}/Projects.prj"), &project_list(&["w"]));
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.create_world("Fresh", DONORS, None).unwrap();
    edit.list_world(&vfs, "Fresh").unwrap();
    let plan = edit.save(&vfs, &refs).unwrap();
    t.write(&format!("{BASE}/Projects.prj"), &project_list(&["w", "Late"]));
    assert!(plan.apply().is_err());
    assert!(!t.0.join("risen-mods/backup").exists());
    assert!(!t.0.join(format!("{NEW}/fresh_main.sec")).exists());
    assert_eq!(listed(&t), ["w", "Late"]);
}

#[test]
fn project_list_edits_compose_through_then_and_merge() {
    let t = staged(false);
    t.write(&format!("{BASE}/Projects.prj"), &project_list(&["w"]));
    let (vfs, graph, _) = open(&t);
    let mut first = graph.create_world("Fresh", DONORS, None).unwrap();
    first.list_world(&vfs, "Fresh").unwrap();
    let mut second = first.preview().unwrap().create_world("Second", DONORS, None).unwrap();
    // A later plan binds the mounted list, not the first plan's output.
    second.list_world(&vfs, "Second").unwrap();
    assert!(first.then(second).is_err());
    let mut other = graph.create_world("Other", DONORS, None).unwrap();
    other.list_world(&vfs, "Other").unwrap();
    // Both independent outputs are different lists of the same file.
    assert!(first.merge(other).is_err());
    let unlisted = graph.create_world("Other", DONORS, None).unwrap();
    first.merge(unlisted).unwrap();
    first.list_world(&vfs, "Other").unwrap();
    let list = ProjectList::read(&first.changes()[risen_formats::registry::PROJECT_LIST]).unwrap();
    assert_eq!(list.world_names(), ["w", "Fresh", "Other"]);
}

fn environment_donor() -> Lrent {
    let mut layer = system_donor();
    let float = layer.archive.intern("float");
    let value = layer.archive.intern("Intensity");
    let mut sets = Vec::new();
    for class in [
        "eCDirectionalLight_PS",
        "eCHemisphere_PS",
        "gCClock_PS",
        "eCSkydome_PS",
        "eCSpeedTreeWind_PS",
        "gCGameScript_PS",
        "eCPhysicsScene_PS",
        "eCPrecipitation_PS",
    ] {
        let data = match class {
            "gCClock_PS" | "gCGameScript_PS" => vec![],
            "eCSpeedTreeWind_PS" => vec![1, 0, 1, 0],
            _ => vec![1, 0],
        };
        let class = layer.archive.intern(class);
        let props = vec![Property { name: value, ty: float, version: 30, value: 4.25f32.to_le_bytes().to_vec() }];
        sets.push(EntityPropertySet { unknown: 12, magic: 0xDEADC0DE, object: object(class.0, ClassData::Raw(data), props) });
    }
    let owner = &mut layer.context_mut().unwrap().entities[1];
    // Persistence between the clock and the sky, as in the stock World SysDyn.
    let persistence = owner.property_sets.pop().unwrap();
    owner.property_sets = sets;
    owner.property_sets.insert(3, persistence);
    layer
}

#[test]
fn environment_world_copies_only_reviewed_environment_sets_in_donor_order() {
    let t = staged(false);
    t.write(&format!("{BASE}/sys.lrent"), &system_donor().write());
    let (_, graph, _) = open(&t);
    let Err(error) = graph.create_world_with_environment("Fresh", DONORS, None, "sys") else {
        panic!("donor without environment sets was accepted")
    };
    assert!(error.to_string().contains("eCDirectionalLight_PS"), "{error}");

    let donor = environment_donor();
    t.write(&format!("{BASE}/sys.lrent"), &donor.write());
    let (vfs, graph, refs) = open(&t);
    let bare = graph.create_world_with_persistence("Fresh", DONORS, None, "sys").unwrap();
    let plan = graph.create_world_with_environment("Fresh", DONORS, None, "sys").unwrap();
    for (plan, expected) in [
        (&bare, vec!["gCSectorPersistence_PS"]),
        (
            &plan,
            vec![
                "eCDirectionalLight_PS",
                "eCHemisphere_PS",
                "gCClock_PS",
                "gCSectorPersistence_PS",
                "eCSkydome_PS",
                "eCSpeedTreeWind_PS",
                "eCPhysicsScene_PS",
                "eCPrecipitation_PS",
            ],
        ),
    ] {
        let preview = plan.preview().unwrap();
        let entry = preview.sector_persistence().iter().find(|e| e.layer.contains("/fresh/")).unwrap();
        let layer = Lrent::read(&plan.changes()[&entry.layer]).unwrap();
        let owner = &layer.entities()[1];
        assert_eq!(owner.set_classes(layer.strings()), expected);
        assert_ne!(owner.id, donor.entities()[1].id);
        for set in &owner.property_sets {
            let source = donor.entities()[1]
                .property_sets
                .iter()
                .find(|s| s.object.class(donor.strings()) == set.object.class(layer.strings()))
                .unwrap();
            let body = set.object.body.as_ref().unwrap();
            if set.object.class(layer.strings()) != "gCSectorPersistence_PS" {
                let (ClassData::Raw(a), ClassData::Raw(b)) = (&body.data, &source.object.body.as_ref().unwrap().data) else {
                    panic!("not raw class data")
                };
                assert_eq!(a, b);
                assert_eq!(layer.strings()[body.props.list[0].name.0 as usize], "Intensity");
                assert_eq!(body.props.list[0].value, 4.25f32.to_le_bytes());
            }
        }
    }
    let report = plan.save(&vfs, &refs).unwrap().apply().unwrap();
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join(NEW).exists());
}