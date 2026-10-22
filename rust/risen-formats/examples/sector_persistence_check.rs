//! Read-only audit of gCSectorPersistence_PS dependencies and dry-save plans on the full
//! mounted snapshot. Plans are never applied.
use risen_formats::{
    references,
    registry::{FileKind, Index, Resolution},
    vfs::GameVfs,
};
use serde_json::json;

fn main() {
    let game = std::env::args().nth(1).expect("sector_persistence_check GAME");
    let vfs = GameVfs::open(&game).unwrap();
    let graph = Index::from_vfs(&vfs).unwrap();
    let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    assert!(graph.gaps().is_empty(), "{:?}", graph.gaps());
    let mut worlds = Vec::new();
    let mut noop = 0usize;
    for world in graph.files().filter(|f| f.kind == FileKind::World) {
        let view = graph.world_view(&world.path).unwrap();
        let layers: Vec<_> = view
            .sectors
            .iter()
            .flat_map(|s| &s.layers)
            .filter_map(|e| e.resolution.require().ok().map(str::to_owned))
            .collect();
        let entries: Vec<_> = graph
            .sector_persistence()
            .iter()
            .filter(|e| layers.contains(&e.layer))
            .collect();
        let mut unmatched = Vec::new();
        let mut differs_from_sec = Vec::new();
        let mut differs_from_startup = Vec::new();
        for entry in &entries {
            match view
                .sectors
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(&entry.spelling))
            {
                None => unmatched.push(entry.spelling.clone()),
                Some(sector) => {
                    if sector.sector_enabled.map(|v| v != 0) != Some(entry.enabled) {
                        differs_from_sec.push(json!({"sector":sector.name,
                            "persisted":entry.enabled,"sec_enabled":sector.sector_enabled}));
                    }
                    if sector.sector_startup_enabled != Some(entry.enabled) {
                        differs_from_startup.push(json!({"sector":sector.name,
                            "persisted":entry.enabled,"startup":sector.sector_startup_enabled}));
                    }
                    // Re-encoding the unchanged list must be byte-identical.
                    let error = graph
                        .set_sector_persistence(&view.world, &sector.name, Some(entry.enabled))
                        .err()
                        .unwrap();
                    assert!(error.contains("already has this state"), "{error}");
                    noop += 1;
                }
            }
        }
        let unlisted: Vec<_> = view
            .sectors
            .iter()
            .filter(|s| {
                !entries
                    .iter()
                    .any(|e| e.spelling.eq_ignore_ascii_case(&s.name))
            })
            .map(|s| s.name.clone())
            .collect();
        let without_entry: Vec<_> = view
            .sectors
            .iter()
            .filter(|s| {
                !entries
                    .iter()
                    .any(|e| e.spelling.eq_ignore_ascii_case(&s.name))
            })
            .map(|s| {
                json!({"sector":s.name,"startup":s.sector_startup_enabled,
                "sec_enabled":s.sector_enabled,"selected_by_world":s.selected_by_world})
            })
            .collect();
        worlds.push(json!({"world":view.world,"main_sectors":view.sectors.len(),
            "entries":entries.len(),"layers":entries.iter().map(|e| &e.layer).collect::<std::collections::BTreeSet<_>>(),
            "unmatched_entries":unmatched,"registered_without_entry":unlisted,
            "without_entry_inputs":without_entry,
            "persisted_differs_from_startup":differs_from_startup,
            "persisted_differs_from_sec_flag":differs_from_sec}));
    }
    let missing: Vec<_> = graph
        .sector_persistence()
        .iter()
        .filter(|e| !matches!(e.resolution, Resolution::Unique(_)))
        .map(|e| json!({"layer":e.layer,"spelling":e.spelling,"resolution":e.resolution}))
        .collect();

    let world = "data/common/projects/world/world.wrl";
    let story = "Monastery_Story_NoviceStart_Off";
    let sysdyn = "data/common/projects/world/sysdyn_{c3960f11-2a7f-42ba-b9f6-5d8bfa392e82}.lrent";
    let mut dry = Vec::new();
    // Some(ok): exact expectation. None: stock layers may still have real incoming GUID refs,
    // but a refusal must come from those prior guards, not from sector persistence.
    let mut check = |label: &str, plan: Result<risen_formats::registry::EditPlan, String>, ok: Option<bool>| {
        let result = plan.and_then(|p| {
            let files = p.changes().keys().cloned().collect::<Vec<_>>();
            p.save(&vfs, &refs).map(|_| files).map_err(|e| e.to_string())
        });
        match (ok, &result) {
            (Some(ok), _) => assert_eq!(result.is_ok(), ok, "{label}: {result:?}"),
            (None, Err(e)) => assert!(!e.contains("persist"), "{label}: {e}"),
            (None, Ok(_)) => {}
        }
        dry.push(json!({"plan":label,"saved":result.is_ok(),"result":match result {
            Ok(files) => json!(files), Err(e) => json!(e)}}));
    };
    let renamed = graph.rename_sector(story, "Monastery_Story_NoviceStart_Renamed").unwrap();
    let preview = renamed.preview().unwrap();
    let entry = |g: &Index, name: &str| {
        g.sector_persistence()
            .iter()
            .find(|e| e.layer == sysdyn && e.spelling.eq_ignore_ascii_case(name))
            .map(|e| (e.entry, e.enabled))
    };
    assert_eq!(entry(&graph, story), Some((36, false)));
    assert_eq!(entry(&preview, "Monastery_Story_NoviceStart_Renamed"), Some((36, false)));
    assert_eq!(entry(&preview, story), None);
    check("rename story sector", Ok(renamed), Some(true));
    let unregister = graph.unregister_sector(world, story).unwrap();
    assert_eq!(entry(&unregister.preview().unwrap(), story), None);
    check("unregister story sector", Ok(unregister), None);
    check("set story sector enabled", graph.set_sector_persistence(world, story, Some(true)), Some(true));
    let kurt = "Testlevel_Kurt_01";
    let testlevel = "data/common/projects/testlevel/sysdyn_{3d7677a8-3dce-4d3d-9a29-78258029ccd2}.lrent";
    let plane = "data/common/projects/testlevel_plane/sysdyn_{55a13cc5-d0ec-430f-a6be-ef89459db356}.lrent";
    let transfer = graph
        .transfer_sector(kurt, "Testlevel", "Testlevel_Plane", true, None)
        .unwrap();
    let moved = transfer.preview().unwrap();
    let find = |layer: &str| {
        moved
            .sector_persistence()
            .iter()
            .any(|e| e.layer == layer && e.spelling.eq_ignore_ascii_case(kurt))
    };
    assert!(!find(testlevel) && find(plane));
    check("transfer Testlevel_Kurt_01 to Testlevel_Plane", Ok(transfer), None);
    check("delete World_MCP", graph.delete_entity(sysdyn, 1), Some(false));
    // Compose a detach/re-register on the mounted stock project. No intermediate state
    // reaches disk; SEC bytes (including startup) and final registration stay identical.
    let world_view = graph.world_view(world).unwrap();
    let sector = world_view.sectors.iter().find(|s| s.name.eq_ignore_ascii_case(story)).unwrap();
    let original_sec = vfs
        .read(
            vfs.find("data/common/projects", &format!("{story}.sec"))
                .unwrap(),
        )
        .unwrap();
    for desired in [None, Some(false), Some(true)] {
        let mut plan = graph.unregister_sector(world, story).unwrap();
        let attach = plan
            .preview()
            .unwrap()
            .register_sector_with_persistence(
                world,
                story,
                sector.listed_value,
                world_view
                    .local_world_data
                    .as_ref()
                    .map(|_| sector.local_value.unwrap_or(false)),
                desired,
            )
            .unwrap();
        plan.then(attach).unwrap();
        let preview = plan.preview().unwrap();
        assert_eq!(entry(&preview, story).map(|(_, value)| value), desired);
        let after = preview.world_view(world).unwrap();
        let after = after.sectors.iter().find(|s| s.name.eq_ignore_ascii_case(story)).unwrap();
        assert_eq!(after.sector_startup_enabled, sector.sector_startup_enabled);
        assert_eq!(after.sector_enabled, sector.sector_enabled);
        assert!(!plan.changes().keys().any(|p| p.ends_with(".sec")));
        check(
            &format!("re-register story with persistence {desired:?}"),
            Ok(plan),
            Some(true),
        );
    }
    assert_eq!(
        original_sec,
        vfs.read(
            vfs.find("data/common/projects", &format!("{story}.sec"))
                .unwrap()
        )
        .unwrap()
    );
    graph.verify_vfs(&GameVfs::open(&game).unwrap()).unwrap();
    refs.verify_vfs(&GameVfs::open(&game).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&json!({
        "registry_documents":graph.files().count(),"coverage_gaps":graph.gaps().len(),
        "persistence_entries":graph.sector_persistence().len(),
        "unresolved_entries":missing,"byte_identical_noop_reencodes":noop,
        "worlds":worlds,"dry_saves":dry,
    })).unwrap());
}
