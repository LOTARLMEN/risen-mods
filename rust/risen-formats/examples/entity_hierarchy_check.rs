//! Real-layer hierarchy probes and isolated transaction/restore cycles. Never installs in GAME.
use risen_formats::{
    lrent::Lrent,
    project,
    props::ClassData,
    references,
    registry::{self, FileKind},
    strs,
    vfs::GameVfs,
    world::ProjectFile,
};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf};
const PROJECTS: &str = "data/common/projects";

fn verify_entities(before: &Lrent, after: &[&Lrent]) {
    for old in before.entities() {
        let (layer, new) = after
            .iter()
            .find_map(|l| {
                l.entities()
                    .iter()
                    .find(|e| e.id.guid == old.id.guid)
                    .map(|e| (*l, e))
            })
            .expect("entity identity lost");
        assert_eq!(old.world_matrix, new.world_matrix);
        assert_eq!(old.local_box, new.local_box);
        assert_eq!(old.world_box, new.world_box);
        assert_eq!(old.world_sphere, new.world_sphere);
        let mut expected = old.clone();
        expected.local_matrix = new.local_matrix;
        expected.geo_box = new.geo_box;
        expected.geo_sphere = new.geo_sphere;
        assert_eq!(
            strs::resolved_entity(before.strings(), &expected),
            strs::resolved_entity(layer.strings(), new)
        );
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(args.next().ok_or("entity_hierarchy_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut roundtrips = 0;
    let mut transfers = 0;
    let mut reparents = 0;
    let mut nested_transfers = 0;
    let mut refused = BTreeMap::<String, usize>::new();
    let mut candidates = vec![];
    for file in graph.files().filter(|f| f.kind == FileKind::Layer) {
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let layer = Lrent::read(&bytes)?;
        assert_eq!(layer.write(), bytes);
        roundtrips += 1;
        let Ok(empty) = layer.empty_like() else {
            continue;
        };
        let c = layer.context().unwrap();
        let Some(&first) = c.children(0).first() else {
            continue;
        };
        let mut probes = vec![first];
        if let Some(nested) = (1..c.entities.len()).find(|&i| c.parent(i).is_some_and(|p| p != 0)) {
            probes.push(nested);
        }
        for i in probes {
            let mut from = layer.clone();
            let mut to = empty.clone();
            match from.transfer_subtree(i, &mut to, 0) {
                Ok(_) => {
                    verify_entities(&layer, &[&from, &to]);
                    assert_eq!(Lrent::read(&from.write())?.write(), from.write());
                    assert_eq!(Lrent::read(&to.write())?.write(), to.write());
                    transfers += 1;
                    nested_transfers += usize::from(c.parent(i) != Some(0));
                }
                Err(error) => {
                    assert_eq!(from.write(), bytes);
                    assert_eq!(to.write(), empty.write());
                    *refused.entry(error).or_default() += 1;
                }
            }
        }
        let roots = c.children(0);
        if roots.len() < 2 {
            continue;
        }
        let (i, p) = (roots[0], roots[1]);
        let mut copy = layer.clone();
        if copy.reparent(i, p).is_err() {
            continue;
        }
        verify_entities(&layer, &[&copy]);
        reparents += 1;
        if refs.gaps().iter().any(|g| g.source.document == file.path)
            || refs
                .name_references()
                .iter()
                .any(|r| r.source.document == file.path)
            || !refs
                .references()
                .iter()
                .filter(|r| r.source.document == file.path)
                .all(|r| {
                    refs.require(r.target)
                        .is_ok_and(|n| n.document == file.path || n.document.ends_with(".tple"))
                })
            || !refs
                .nodes()
                .filter(|n| n.document == file.path)
                .all(|n| refs.require(n.key).is_ok())
        {
            continue;
        }
        let mut trial = layer.clone();
        if trial.transfer_subtree(i, &mut empty.clone(), 0).is_ok() {
            candidates.push((layer.entities().len(), file.path.clone(), i, p, bytes));
        }
    }
    candidates.sort_by_key(|c| c.0);
    let (_, donor, i, p, bytes) = candidates
        .into_iter()
        .next()
        .ok_or("no reviewed multi-entity donor")?;
    let original = Lrent::read(&bytes)?;
    let moved_guid = original.entities()[i].id.guid;
    let parent_guid = original.entities()[p].id.guid;
    let mut staged = BTreeMap::from([
        (format!("{PROJECTS}/entity_source.lrent"), bytes),
        (
            format!("{PROJECTS}/entity_target.lrent"),
            original.empty_like()?.write(),
        ),
        (
            format!("{PROJECTS}/entity_world.wrldatasc"),
            b"[Sector.List]\nentity_sector=true\n".to_vec(),
        ),
    ]);
    for kind in [FileKind::World, FileKind::Sector] {
        let file = graph
            .files()
            .find(|f| f.kind == kind)
            .ok_or("missing donor")?;
        let mut file = ProjectFile::read(&vfs.read(vfs.find(PROJECTS, &file.path)?)?)?;
        if kind == FileKind::World {
            let reference = file
                .archive
                .intern(&format!("#G3:/{PROJECTS}/entity_world.wrldatasc"));
            let ClassData::World(world) = &mut file.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            world.world_data_file = Some(reference);
            staged.insert(format!("{PROJECTS}/entity_world.wrl"), file.write());
        } else {
            staged.insert(
                format!("{PROJECTS}/entity_sector.sec"),
                file.sector_like(&["entity_source", "entity_target"])?
                    .write(),
            );
        }
    }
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
    let mut operations = vec![];
    let mut backups = vec![];
    for op in ["reparent", "transfer-nested", "transfer-back"] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let source = Lrent::read(&std::fs::read(
            stage.join(format!("{PROJECTS}/entity_source.lrent")),
        )?)?;
        let target = Lrent::read(&std::fs::read(
            stage.join(format!("{PROJECTS}/entity_target.lrent")),
        )?)?;
        let locate = |l: &Lrent, guid| l.entities().iter().position(|e| e.id.guid == guid).unwrap();
        let edit = match op {
            "reparent" => index.reparent_entity(
                "entity_source",
                locate(&source, moved_guid),
                locate(&source, parent_guid),
            )?,
            "transfer-nested" => index.transfer_entity(
                "entity_source",
                locate(&source, moved_guid),
                "entity_target",
                0,
            )?,
            _ => index.transfer_entity(
                "entity_target",
                locate(&target, moved_guid),
                "entity_source",
                locate(&source, parent_guid),
            )?,
        };
        let report = edit.save(&mounted, &refs)?.apply()?;
        let source = Lrent::read(&std::fs::read(
            stage.join(format!("{PROJECTS}/entity_source.lrent")),
        )?)?;
        let target = Lrent::read(&std::fs::read(
            stage.join(format!("{PROJECTS}/entity_target.lrent")),
        )?)?;
        verify_entities(&original, &[&source, &target]);
        operations.push(json!({"operation":op,"files":report.files.len(),"backup":report.backup}));
        backups.push(report.backup.ok_or("expected backup")?);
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
            "layer_roundtrips":roundtrips,"in_memory_transfers":transfers,"nested_transfers":nested_transfers,
            "in_memory_reparents":reparents,"transfer_refusals":refused,"donor":donor,
            "donor_entities":original.entities().len(),"staged_documents":staged.len(),"operations":operations,
            "reverse_restores":backups.len(),"all_isolated_baselines_restored":true,
            "source_registry_documents":graph.files().count(),"source_reference_documents":refs.document_count(),
            "source_baselines_unchanged":true,"source_game_files_written":false
        }))?
    );
    Ok(())
}
