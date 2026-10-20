//! Corpus donors and composed registry operations, only in a new isolated game-shaped tree.
use risen_formats::{
    lrent::Lrent,
    project,
    props::ClassData,
    references,
    registry::{self, FileKind, Resolution},
    vfs::GameVfs,
    world::ProjectFile,
    wrldatasc::WorldData,
};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf};
const PROJECTS: &str = "data/common/projects";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(
        args.next()
            .ok_or("registry_structural_check GAME NEW_STAGE")?,
    );
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let original_registry = registry::Index::from_vfs(&vfs)?;
    let original_refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut candidates = vec![];
    for file in original_registry
        .files()
        .filter(|f| f.kind == FileKind::Layer)
    {
        if file.path.rsplit('/').next().unwrap().starts_with("sysdyn")
            || original_refs
                .gaps()
                .iter()
                .any(|g| g.source.document == file.path)
            || original_refs
                .name_references()
                .iter()
                .any(|r| r.source.document == file.path)
        {
            continue;
        }
        if !original_refs
            .references()
            .iter()
            .filter(|r| r.source.document == file.path)
            .all(|r| {
                original_refs
                    .require(r.target)
                    .is_ok_and(|n| n.document == file.path || n.document.ends_with(".tple"))
            })
        {
            continue;
        }
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let layer = Lrent::read(&bytes)?;
        if layer.entities().len() < 2 || layer.empty_like().is_err() {
            continue;
        }
        for world in original_registry
            .files()
            .filter(|n| n.kind == FileKind::World)
        {
            if let Ok(view) = original_registry.world_view(&world.path) {
                for member in &view.sectors {
                    if let (Resolution::Unique(sector), [edge]) =
                        (&member.sector, member.layers.as_slice())
                    {
                        if sector.rsplit('/').next().unwrap().starts_with("sysdyn") {
                            continue;
                        }
                        if edge.resolution == Resolution::Unique(file.path.clone()) {
                            candidates.push((
                                layer.entities().len(),
                                view.world.clone(),
                                view.world_data.clone(),
                                sector.clone(),
                                file.path.clone(),
                            ));
                        }
                    }
                }
            }
        }
    }
    candidates.sort();
    let (_, world, data, sector, layer) = candidates
        .into_iter()
        .next()
        .ok_or("no reviewed real nonempty layer donor found")?;
    let source_bytes = vfs.read(vfs.find(PROJECTS, &layer)?)?;
    let source_ids: Vec<_> = Lrent::read(&source_bytes)?
        .entities()
        .iter()
        .map(|e| e.id.guid)
        .collect();
    let sector_bytes = vfs.read(vfs.find(PROJECTS, &sector)?)?;
    let world_bytes = vfs.read(vfs.find(PROJECTS, &world)?)?;
    let sec_dir = sector.rsplit_once('/').unwrap().0;
    let world_dir = world.rsplit_once('/').unwrap().0;
    let data_dir = data.rsplit_once('/').unwrap().0;
    let sector_name = sector
        .rsplit('/')
        .next()
        .unwrap()
        .strip_suffix(".sec")
        .unwrap();
    let dest_sector = format!("{sec_dir}/registry_destination.sec");
    let renamed_sector = format!("{sec_dir}/registry_renamed_sector.sec");
    let renamed_layer = format!(
        "{}/registry_renamed_layer.lrent",
        layer.rsplit_once('/').unwrap().0
    );
    let other_world = format!("{world_dir}/registry_second_world.wrl");
    let other_data = format!("{data_dir}/registry_second_world.wrldatasc");
    let local = format!(
        "{}_local.wrldatasc",
        data.strip_suffix(".wrldatasc").unwrap()
    );
    let other_local = format!(
        "{}_local.wrldatasc",
        other_data.strip_suffix(".wrldatasc").unwrap()
    );
    let mut list = WorldData::read(&vfs.read(vfs.find(PROJECTS, &data)?)?)?;
    for name in list
        .sectors()
        .iter()
        .map(|s| s.name.clone())
        .collect::<Vec<_>>()
    {
        list.remove_sector(&name)?;
    }
    list.set_sector(sector_name, false)?;
    list.set_sector("registry_destination", true)?;
    let mut selected = WorldData::read(b"; isolated selection\r\n[Sector.List]\r\n")?;
    selected.set_sector(sector_name, true)?;
    selected.set_sector("registry_destination", true)?;
    let mut second = ProjectFile::read(&world_bytes)?;
    let reference = second.archive.intern(&format!("#G3:/{other_data}"));
    let ClassData::World(body) = &mut second.root.body.as_mut().unwrap().data else {
        unreachable!()
    };
    body.world_data_file = Some(reference);
    let mut staged = BTreeMap::from([
        (world.clone(), world_bytes),
        (data.clone(), list.write()),
        (local.clone(), selected.write()),
        (sector.clone(), sector_bytes.clone()),
        (layer.clone(), source_bytes.clone()),
        (
            dest_sector.clone(),
            ProjectFile::read(&sector_bytes)?.sector_like(&[])?.write(),
        ),
        (other_world.clone(), second.write()),
        (other_data, b"[Sector.List]\r\n".to_vec()),
        (other_local, b"[Sector.List]\r\n".to_vec()),
    ]);
    for entry in vfs.files("data/common/templates", ".tple") {
        staged.insert(entry.path.to_ascii_lowercase(), vfs.read(entry)?);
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
    let mut backups = vec![];
    let mut operations = vec![];
    for operation in [
        "reparent-layer",
        "rename-layer",
        "rename-sector",
        "transfer-sector",
        "compose-transfer-back",
    ] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let edit = match operation {
            "reparent-layer" => index.reparent_layer(&layer, &sector, &dest_sector)?,
            "rename-layer" => index.rename_layer(&layer, "Registry_Renamed_Layer")?,
            "rename-sector" => index.rename_sector(&dest_sector, "Registry_Renamed_Sector")?,
            "transfer-sector" => {
                index.transfer_sector(&renamed_sector, &world, &other_world, false, Some(true))?
            }
            _ => {
                let mut edit = index.unregister_sector(&other_world, &renamed_sector)?;
                let attach =
                    edit.preview()?
                        .register_sector(&world, &renamed_sector, true, Some(false))?;
                edit.then(attach)?;
                edit
            }
        };
        let report = edit.save(&mounted, &refs)?.apply()?;
        assert!(report.files.iter().all(|f| f.after.is_some()));
        let mounted = GameVfs::open(&stage)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        for &guid in &source_ids {
            refs.require(references::Key {
                namespace: references::Namespace::Entity,
                guid,
            })?;
        }
        assert!(refs.duplicates().next().is_none());
        let current_layer = if operation == "reparent-layer" {
            &layer
        } else {
            &renamed_layer
        };
        assert_eq!(std::fs::read(stage.join(current_layer))?, source_bytes);
        operations
            .push(json!({"operation":operation,"files":report.files.len(),"backup":report.backup}));
        backups.push(report.backup.ok_or("expected backup")?);
    }
    for backup in backups.iter().rev() {
        project::restore_documents(backup, false)?;
    }
    for (path, bytes) in &staged {
        assert_eq!(std::fs::read(stage.join(path))?, *bytes);
    }
    for path in [&renamed_layer, &renamed_sector] {
        assert!(!stage.join(path).exists());
    }
    let fresh = GameVfs::open(&game)?;
    original_registry.verify_vfs(&fresh)?;
    original_refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "source_registry_documents":original_registry.files().count(),
            "source_reference_documents":original_refs.document_count(),
            "world":world,"sector":sector,"nonempty_layer":layer,"preserved_entity_guids":source_ids.len(),
            "staged_documents":staged.len(),"stage":stage,"world_lists_prepared_for_isolated_cycle":true,
            "nonempty_layer_bytes_preserved":true,"operations":operations,"reverse_restores":backups.len(),
            "isolated_baselines_restored":true,"source_registry_and_reference_baselines_unchanged":true,
            "source_game_files_written":false
        }))?
    );
    Ok(())
}
