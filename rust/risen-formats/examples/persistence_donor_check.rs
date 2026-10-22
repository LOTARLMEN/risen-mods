//! Mounted donor/dry-save audit and isolated real-donor install/transfer/restore.
//! Never writes to GAME. NEW_STAGE must not exist.
use risen_formats::{
    lrent::Lrent,
    project, references,
    registry::{FileKind, Index, WorldDonors},
    vfs::GameVfs,
    world::ProjectFile,
    wrldatasc::WorldData,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
const PROJECTS: &str = "data/common/projects";
const LAYER: &str = "data/common/projects/testlevel/_testkram/testlevel_kurt_01.lrent";
const SECTOR: &str = "data/common/projects/testlevel/_dyn/testlevel_events.sec";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(
        args.next()
            .ok_or("persistence_donor_check GAME NEW_STAGE")?,
    );
    let stage = std::path::absolute(args.next().ok_or("missing NEW_STAGE")?)?;
    if stage.exists() {
        return Err("NEW_STAGE must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let read = |path: &str| vfs.read(vfs.find(PROJECTS, path)?);
    // Audit all donor profiles before the more expensive full-snapshot save guards.
    for world in graph.files().filter(|f| f.kind == FileKind::World) {
        let view = graph.world_view(&world.path)?;
        let layers: BTreeSet<_> = view
            .sectors
            .iter()
            .flat_map(|s| &s.layers)
            .filter_map(|e| e.resolution.require().ok())
            .collect();
        let donor = graph
            .sector_persistence()
            .iter()
            .find(|e| layers.contains(e.layer.as_str()))
            .ok_or("world has no persistence donor")?;
        graph.create_world_with_persistence(
            "EditorPersistenceProbe",
            WorldDonors {
                world: &world.path,
                sector: SECTOR,
                layer: LAYER,
            },
            None,
            &donor.layer,
        )?;
        eprintln!("donor profile accepted: {}", donor.layer);
    }
    let mut roundtrips = BTreeMap::<String, usize>::new();
    for file in graph.files() {
        let bytes = read(&file.path)?;
        let output = match file.kind {
            FileKind::Layer => Lrent::read(&bytes)?.write(),
            FileKind::World | FileKind::Sector => ProjectFile::read(&bytes)?.write(),
            FileKind::WorldData => WorldData::read(&bytes)?.write(),
        };
        assert_eq!(output, bytes);
        *roundtrips.entry(format!("{:?}", file.kind)).or_default() += 1;
    }
    let mut dry = vec![];
    let mut donors = vec![];
    for world in graph.files().filter(|f| f.kind == FileKind::World) {
        let view = graph.world_view(&world.path)?;
        let layers: BTreeSet<_> = view
            .sectors
            .iter()
            .flat_map(|s| &s.layers)
            .filter_map(|e| e.resolution.require().ok())
            .collect();
        let donor = graph
            .sector_persistence()
            .iter()
            .find(|e| layers.contains(e.layer.as_str()))
            .ok_or("world has no persistence donor")?
            .layer
            .clone();
        let donor_layer = Lrent::read(&read(&donor)?)?;
        let owner = &donor_layer.entities()[1];
        donors.push(
            json!({"world":world.path,"donor":donor,"entities":donor_layer.entities().len(),
            "owner_guid":owner.id.text(),"source_sets":owner.set_classes(donor_layer.strings()),
            "hierarchy":donor_layer.context().unwrap().hierarchy}),
        );
        for selection in [None, Some(false), Some(true)] {
            eprintln!("review {} local={selection:?}", world.path);
            let mut edit = graph.create_world_with_persistence(
                "EditorPersistenceProbe",
                WorldDonors {
                    world: &world.path,
                    sector: SECTOR,
                    layer: LAYER,
                },
                selection,
                &donor,
            )?;
            let files = edit.changes().len();
            // Local-selection variants and donor headers have independent fixture
            // coverage. Exercise the expensive full mounted save/reference guards
            // once here, then install every selection in the isolated tree below.
            let reviewed = dry.is_empty();
            if reviewed {
                let after_refs = edit.preview_references(&refs)?;
                assert_eq!(after_refs.gaps().len(), refs.gaps().len());
                edit.list_world(&vfs, "EditorPersistenceProbe")?;
                let checked = edit.save(&vfs, &refs)?;
                assert_eq!(checked.files().len(), 7 + usize::from(selection.is_some()));
            }
            let content = view.sectors.iter().find(|s| {
                !s.name.to_ascii_lowercase().starts_with("sysdyn")
                    && matches!(s.sector, risen_formats::registry::Resolution::Unique(_))
                    && graph
                        .sector_persistence()
                        .iter()
                        .any(|e| e.layer == donor && e.spelling.eq_ignore_ascii_case(&s.name))
            });
            let transfer = if let Some(content) = content.filter(|_| reviewed) {
                let next = edit.preview()?.transfer_sector(
                    &content.name,
                    &world.path,
                    "EditorPersistenceProbe",
                    true,
                    selection.map(|_| true),
                )?;
                edit.then(next)?;
                edit.save(&vfs, &refs)?;
                Some(content.name.clone())
            } else {
                None
            };
            dry.push(json!({"world":world.path,"donor":donor,"local_selection":selection,
                "create_files":files,"save_reviewed":reviewed,"transfer_sector":transfer,"applied":false}));
        }
    }
    // Stage a real SysDyn (all original sets retained) and a content layer in a
    // small complete registration scope. Donor payloads are copied byte for byte.
    let world = donors[0]["world"].as_str().unwrap();
    let sys_path = donors[0]["donor"].as_str().unwrap();
    let sys_bytes = read(sys_path)?;
    let sys_stem = sys_path
        .rsplit('/')
        .next()
        .unwrap()
        .strip_suffix(".lrent")
        .unwrap();
    let source_sector = "Testlevel_Kurt_01";
    let mut sys_sector = ProjectFile::read(&read(SECTOR)?)?.sector_like(&[])?;
    let slot = sys_sector.archive.intern(sys_stem);
    let risen_formats::props::ClassData::Sector(data) =
        &mut sys_sector.root.body.as_mut().unwrap().data
    else {
        unreachable!()
    };
    data.layers.push(slot);
    let mut staged = BTreeMap::from([
        (
            format!("{PROJECTS}/donor.wrl"),
            ProjectFile::read(&read(world)?)?
                .world_like("#G3:/data/common/projects/donor.wrldatasc")?
                .write(),
        ),
        (
            format!("{PROJECTS}/donor.wrldatasc"),
            format!("[Sector.List]\n{sys_stem}=true\n{source_sector}=true\n").into_bytes(),
        ),
        (format!("{PROJECTS}/{sys_stem}.sec"), sys_sector.write()),
        (sys_path.to_owned(), sys_bytes.clone()),
        (
            format!("{PROJECTS}/{source_sector}.sec"),
            ProjectFile::read(&read(SECTOR)?)?
                .sector_like(&["Testlevel_Kurt_01"])?
                .write(),
        ),
        (LAYER.to_owned(), read(LAYER)?),
        // The real list: its stock names need no staged worlds, only new ones are checked.
        (
            format!("{PROJECTS}/Projects.prj"),
            vfs.read(vfs.find(PROJECTS, "Projects.prj")?)?,
        ),
    ]);
    let mut pending = vec![LAYER.to_owned()];
    while let Some(path) = pending.pop() {
        for r in refs
            .references()
            .iter()
            .filter(|r| r.source.document == path)
        {
            let target = refs.require(r.target)?;
            if target.document == LAYER {
                continue;
            }
            if !target.document.ends_with(".tple") {
                return Err("donor has external layer dependency".into());
            }
            if !staged.contains_key(&target.document) {
                staged.insert(
                    target.document.clone(),
                    vfs.read(vfs.find("data/common/templates", &target.document)?)?,
                );
                pending.push(target.document.clone());
            }
        }
    }
    std::fs::create_dir_all(stage.join("bin"))?;
    std::fs::write(stage.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n")?;
    for (path, bytes) in &staged {
        let output = stage.join(path);
        std::fs::create_dir_all(output.parent().unwrap())?;
        std::fs::write(output, bytes)?;
    }
    let mut operations = vec![];
    for selection in [None, Some(false), Some(true)] {
        let mounted = GameVfs::open(&stage)?;
        let index = Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let mut edit = index.create_world_with_persistence(
            "Fresh",
            WorldDonors {
                world: "donor",
                sector: source_sector,
                layer: LAYER,
            },
            selection,
            sys_path,
        )?;
        let next = edit.preview()?.transfer_sector(
            source_sector,
            "donor",
            "Fresh",
            true,
            selection.map(|_| true),
        )?;
        edit.then(next)?;
        edit.list_world(&mounted, "Fresh")?;
        let planned = edit.changes().clone();
        let expected = index
            .sector_persistence()
            .iter()
            .find(|e| e.spelling.eq_ignore_ascii_case(source_sector))
            .unwrap()
            .enabled;
        let report = edit.save(&mounted, &refs)?.apply()?;
        let mounted = GameVfs::open(&stage)?;
        let after = Index::from_vfs(&mounted)?;
        let after_refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        assert!(after_refs.duplicates().next().is_none());
        let view = after.world_view("Fresh")?;
        assert_eq!(view.sectors.len(), 3);
        let sys = view
            .sectors
            .iter()
            .find(|s| s.name.starts_with("SysDyn_"))
            .unwrap();
        assert!(sys.selected_by_world);
        let sys_layer_path = sys.layers[0].resolution.require()?;
        let fresh = Lrent::read(&planned[sys_layer_path])?;
        assert_eq!(fresh.entities()[1].property_sets.len(), 1);
        assert_ne!(
            fresh.entities()[1].id,
            Lrent::read(&sys_bytes)?.entities()[1].id
        );
        assert!(after
            .sector_persistence()
            .iter()
            .any(|e| e.layer == sys_layer_path
                && e.spelling.eq_ignore_ascii_case(source_sector)
                && e.enabled == expected));
        for (path, bytes) in &planned {
            assert_eq!(mounted.read(mounted.find(PROJECTS, path)?)?, *bytes);
        }
        assert_eq!(std::fs::read(stage.join(LAYER))?, staged[LAYER]);
        let list = risen_formats::project_list::ProjectList::read(
            &mounted.read(mounted.find(PROJECTS, "Projects.prj")?)?,
        )?;
        let stock = risen_formats::project_list::ProjectList::read(
            &staged[&format!("{PROJECTS}/Projects.prj")],
        )?;
        assert_eq!(list.world_names()[..stock.worlds.len()], stock.world_names()[..]);
        assert_eq!(list.world_names().last(), Some(&"Fresh"));
        project::restore_documents(report.backup.as_ref().ok_or("missing backup")?, false)?;
        assert!(!stage.join("data/common/projects/fresh").exists());
        for (path, bytes) in &staged {
            assert_eq!(std::fs::read(stage.join(path))?, *bytes);
        }
        operations.push(json!({"local_selection":selection,"files":report.files.len(),"persisted_state":expected,"backup":report.backup,"listed_worlds":list.world_names(),"restored_exactly":true}));
    }
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"donors":donors,"roundtrips":roundtrips,
        "dry_plans":dry,"isolated_operations":operations,"source_registry_documents":graph.files().count(),
        "source_reference_documents":refs.document_count(),"source_baselines_unchanged":true,
        "game_files_written":false,"runtime_tested":false}))?
    );
    Ok(())
}
