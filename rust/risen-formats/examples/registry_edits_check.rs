//! Real mounted donors, isolated transaction cycles. Never installs into the source game.
use risen_formats::{
    lrent::Lrent,
    project, references,
    registry::{self, EdgeKind, FileKind, Resolution},
    vfs::GameVfs,
    wrldatasc::WorldData,
};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(args.next().ok_or("registry_edits_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut originals = BTreeMap::new();
    let mut empty = None;
    for file in graph.files() {
        let bytes = vfs.read(vfs.find("data/common/projects", &file.path)?)?;
        if file.kind == FileKind::Layer
            && empty.is_none()
            && Lrent::read(&bytes)?.entities().is_empty()
            && !refs.gaps().iter().any(|g| g.source.document == file.path)
        {
            for edge in graph.incoming(&file.path)? {
                if edge.kind != EdgeKind::Layer {
                    continue;
                }
                for world in graph.files().filter(|n| n.kind == FileKind::World) {
                    if let Ok(view) = graph.world_view(&world.path) {
                        if view.sectors.iter().any(|s| {
                            s.sector == Resolution::Unique(edge.source.clone())
                                && s.layers.len() == 1
                        }) {
                            empty = Some((
                                view.world,
                                view.world_data,
                                view.local_world_data,
                                edge.source.clone(),
                                file.path.clone(),
                            ));
                            break;
                        }
                    }
                }
            }
        }
        originals.insert(file.path.clone(), bytes);
    }
    let derived_empty = empty.is_none();
    if empty.is_none() {
        // Current stock layers need not contain an empty member. Preserve a real WRL/SEC
        // donor and derive the staged empty LRENT via the existing checked empty_like API.
        'worlds: for world in graph.files().filter(|f| f.kind == FileKind::World) {
            if let Ok(view) = graph.world_view(&world.path) {
                for member in &view.sectors {
                    if let (Resolution::Unique(sector), [edge]) =
                        (&member.sector, member.layers.as_slice())
                    {
                        if let Resolution::Unique(layer) = &edge.resolution {
                            empty = Some((
                                view.world.clone(),
                                view.world_data.clone(),
                                view.local_world_data.clone(),
                                sector.clone(),
                                layer.clone(),
                            ));
                            break 'worlds;
                        }
                    }
                }
            }
        }
    }
    let (world, data, local, sector, layer) =
        empty.ok_or("no uniquely registered single-layer sector found")?;
    std::fs::create_dir_all(stage.join("bin"))?;
    std::fs::write(
        stage.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n",
    )?;
    let mut staged = BTreeMap::new();
    for path in [&world, &data, &sector, &layer]
        .into_iter()
        .chain(local.iter())
    {
        let mut bytes = originals[path].clone();
        if path == &layer && derived_empty {
            bytes = Lrent::read(&bytes)?.empty_like()?.write();
        }
        if path == &data || local.as_ref() == Some(path) {
            let mut list = WorldData::read(&bytes)?;
            let names: Vec<_> = list.sectors().iter().map(|s| s.name.clone()).collect();
            for name in names {
                list.remove_sector(&name)?;
            }
            bytes = list.write();
        }
        let dest = stage.join(path);
        std::fs::create_dir_all(dest.parent().unwrap())?;
        std::fs::write(dest, &bytes)?;
        staged.insert(path.clone(), bytes);
    }
    let mut backups = vec![];
    let mut operations = vec![];
    for operation in [
        "register-sector",
        "unregister-layer",
        "register-layer",
        "unregister-sector",
    ] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let references = references::Index::from_vfs(&mounted, "data/common/projects")?;
        let edit = match operation {
            "register-sector" => {
                index.register_sector(&world, &sector, false, local.as_ref().map(|_| true))?
            }
            "unregister-layer" => index.unregister_layer(&sector, &layer)?,
            "register-layer" => index.register_layer(&sector, &layer)?,
            _ => index.unregister_sector(&world, &sector)?,
        };
        let plan = edit.save(&mounted, &references)?;
        assert!(plan.files().iter().all(|f| f.after.is_some()));
        let result = plan.apply()?;
        assert_eq!(std::fs::read(stage.join(&layer))?, staged[&layer]);
        operations
            .push(json!({"operation":operation,"files":result.files.len(),"backup":result.backup}));
        backups.push(result.backup.ok_or("expected backup")?);
        let mounted = GameVfs::open(&stage)?;
        registry::Index::from_vfs(&mounted)?.verify_vfs(&mounted)?;
    }
    for backup in backups.iter().rev() {
        project::restore_documents(backup, false)?;
    }
    for (path, bytes) in &staged {
        assert_eq!(std::fs::read(stage.join(path))?, *bytes);
    }
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "source_registry_documents":graph.files().count(),"source_reference_documents":refs.document_count(),
            "world":world,"sector":sector,"empty_layer":layer,"local_list":local,
        "staged_layer_derived_with_empty_like":derived_empty,
            "operations":operations,"reverse_restores":backups.len(),"isolated_baselines_restored":true,
            "source_registry_and_reference_baselines_unchanged":true,"source_game_files_written":false,
            "stage":stage
        }))?
    );
    Ok(())
}
