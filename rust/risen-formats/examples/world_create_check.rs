//! Full mounted dry plans and isolated world creation/restore. Never installs in GAME.
use risen_formats::{
    lrent::Lrent,
    project, references,
    registry::{self, FileKind, WorldDonors},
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

fn dependencies(refs: &references::Index, path: &str) -> Result<BTreeSet<String>, String> {
    let mut included = BTreeSet::from([path.to_owned()]);
    let mut pending = vec![path.to_owned()];
    while let Some(doc) = pending.pop() {
        if refs.gaps().iter().any(|g| g.source.document == doc)
            || refs
                .name_references()
                .iter()
                .any(|r| r.source.document == doc)
        {
            return Err("unreviewed donor dependencies".into());
        }
        for r in refs
            .references()
            .iter()
            .filter(|r| r.source.document == doc)
        {
            let target = refs.require(r.target)?;
            if target.document != path && !target.document.ends_with(".tple") {
                return Err("external layer reference".into());
            }
            if included.insert(target.document.clone()) {
                pending.push(target.document.clone());
            }
        }
    }
    Ok(included)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(args.next().ok_or("world_create_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut roundtrips = BTreeMap::<String, usize>::new();
    let mut worlds = vec![];
    let mut sectors = vec![];
    let mut layers = vec![];
    for file in graph.files() {
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let output = match file.kind {
            FileKind::World | FileKind::Sector => ProjectFile::read(&bytes)?.write(),
            FileKind::WorldData => WorldData::read(&bytes)?.write(),
            FileKind::Layer => Lrent::read(&bytes)?.write(),
        };
        assert_eq!(output, bytes);
        *roundtrips.entry(format!("{:?}", file.kind)).or_default() += 1;
        match file.kind {
            FileKind::World => worlds.push(file.path.clone()),
            FileKind::Sector => sectors.push(file.path.clone()),
            FileKind::Layer => {
                let layer = Lrent::read(&bytes)?;
                if layer.entities().len() >= 2
                    && layer.empty_like().is_ok()
                    && let Ok(closure) = dependencies(&refs, &file.path)
                {
                    layers.push((layer.entities().len(), file.path.clone(), bytes, closure));
                }
            }
            _ => (),
        }
    }
    layers.sort_by_key(|c| c.0);
    let world_path = worlds.first().ok_or("no world donor")?;
    let sector_path = sectors.first().ok_or("no sector donor")?;
    let mut donor_refusals = BTreeMap::<String, usize>::new();
    let mut selected = None;
    for candidate in layers {
        match graph.create_world(
            "Editor_Donor_Probe",
            WorldDonors {
                world: world_path,
                sector: sector_path,
                layer: &candidate.1,
            },
            None,
        ) {
            Ok(_) => {
                selected = Some(candidate);
                break;
            }
            Err(reason) => {
                *donor_refusals.entry(reason).or_default() += 1;
            }
        }
    }
    let (_, layer_path, layer_bytes, closure) = selected
        .ok_or_else(|| format!("no reviewed world/sector/layer combination: {donor_refusals:?}"))?;
    let mut full_plans = vec![];
    for (i, world) in worlds.iter().enumerate() {
        for selection in [None, Some(false), Some(true)] {
            let name = format!("Editor_World_Probe_{i}");
            let edit = graph.create_world(
                &name,
                WorldDonors {
                    world,
                    sector: sector_path,
                    layer: &layer_path,
                },
                selection,
            )?;
            let preview = edit.preview()?;
            let view = preview.world_view(&name)?;
            assert_eq!(view.sectors.len(), 1);
            assert_eq!(view.sectors[0].selected_by_world, selection.unwrap_or(true));
            let file_count = edit.changes().len();
            assert_eq!(file_count, 4 + usize::from(selection.is_some()));
            let saved = if selection.is_none() {
                let plan = edit.save(&vfs, &refs)?;
                assert_eq!(plan.files().len(), file_count);
                true
            } else {
                false
            };
            full_plans.push(json!({"world_donor":world,"local_selection":selection,"files":file_count,"save_plan_reviewed":saved,"applied":false}));
        }
    }
    let world = ProjectFile::read(&vfs.read(vfs.find(PROJECTS, world_path)?)?)?
        .world_like("#G3:/data/common/projects/donor_world.wrldatasc")?;
    let sector = ProjectFile::read(&vfs.read(vfs.find(PROJECTS, sector_path)?)?)?
        .sector_like(&["donor_layer"])?;
    let mut staged = BTreeMap::from([
        (format!("{PROJECTS}/donor_world.wrl"), world.write()),
        (
            format!("{PROJECTS}/donor_world.wrldatasc"),
            b"[Sector.List]\ndonor_sector=true\n".to_vec(),
        ),
        (format!("{PROJECTS}/donor_sector.sec"), sector.write()),
        (format!("{PROJECTS}/donor_layer.lrent"), layer_bytes.clone()),
    ]);
    for path in closure.iter().filter(|p| p.ends_with(".tple")) {
        staged.insert(
            path.clone(),
            vfs.read(vfs.find("data/common/templates", path)?)?,
        );
    }
    std::fs::create_dir_all(stage.join("bin"))?;
    std::fs::write(
        stage.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n",
    )?;
    for (path, bytes) in &staged {
        let dest = stage.join(path);
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(dest, bytes)?;
    }
    let mut operations = vec![];
    for selection in [None, Some(false), Some(true)] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let edit = index.create_world(
            "EditorStandalone",
            WorldDonors {
                world: "donor_world",
                sector: "donor_sector",
                layer: "donor_layer",
            },
            selection,
        )?;
        let planned = edit.changes().clone();
        let report = edit.save(&mounted, &refs)?.apply()?;
        let mounted = GameVfs::open(&stage)?;
        let after = registry::Index::from_vfs(&mounted)?;
        let final_refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let view = after.world_view("EditorStandalone")?;
        assert_eq!(view.sectors.len(), 1);
        assert_eq!(view.sectors[0].local_value, selection);
        assert_eq!(view.sectors[0].selected_by_world, selection.unwrap_or(true));
        assert!(final_refs.duplicates().next().is_none());
        for (path, expected) in &planned {
            assert_eq!(mounted.read(mounted.find(PROJECTS, path)?)?, *expected);
        }
        let new_layer = Lrent::read(
            &planned["data/common/projects/editorstandalone/editorstandalone_main.lrent"],
        )?;
        assert_eq!(new_layer.entities().len(), 1);
        assert_ne!(
            new_layer.entities()[0].id.guid,
            Lrent::read(&layer_bytes)?.entities()[0].id.guid
        );
        assert!(
            new_layer.entities()[0]
                .geo_box
                .iter()
                .all(|v| v.is_finite())
        );
        let risen_formats::props::ClassData::DynamicLayer(layer) =
            &new_layer.root.body.as_ref().unwrap().data
        else {
            unreachable!()
        };
        if let Some(property) = layer
            .context
            .body
            .as_ref()
            .unwrap()
            .props
            .get(new_layer.strings(), "ContextBox")
        {
            let risen_formats::value::Value::Box(bounds) = property.typed(new_layer.strings())?
            else {
                unreachable!()
            };
            assert_eq!(bounds, risen_formats::lrent::EMPTY_BOX);
        }
        project::restore_documents(report.backup.as_ref().ok_or("missing backup")?, false)?;
        assert!(!stage.join("data/common/projects/editorstandalone").exists());
        for (path, bytes) in &staged {
            assert_eq!(std::fs::read(stage.join(path))?, *bytes);
        }
        operations.push(json!({"local_selection":selection,"files":report.files.len(),"backup":report.backup,"restored":true}));
    }
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"roundtrips":roundtrips,
        "world_donor":world_path,"sector_donor":sector_path,"layer_donor":layer_path,
        "layer_donor_entities":Lrent::read(&layer_bytes)?.entities().len(),"staged_documents":staged.len(),
        "full_snapshot_creation_plans":full_plans,"operations":operations,"layer_donor_profile_refusals":donor_refusals,
        "source_registry_documents":graph.files().count(),"source_reference_documents":refs.document_count(),
        "existing_reference_coverage_gaps":refs.gaps().len(),"source_baselines_unchanged":true,
        "source_game_files_written":false,"runtime_playability_tested":false,"cached_context_bounds_checked":true}))?
    );
    Ok(())
}
