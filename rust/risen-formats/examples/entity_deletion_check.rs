//! Corpus deletion probes plus real-donor transactions in a new isolated game tree.
//! Never writes to GAME; unknown dependencies in the full corpus remain explicit refusals.
use risen_formats::{
    lrent::{Lrent, box_union},
    project,
    props::ClassData,
    references,
    registry::{self, FileKind},
    tple::Tple,
    vfs::GameVfs,
    world::ProjectFile,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
const PROJECTS: &str = "data/common/projects";

fn verify(before: &Lrent, after: &Lrent, index: usize) {
    let source = before.context().unwrap();
    let removed: BTreeSet<_> = source.checked_subtree(index).unwrap().into_iter().collect();
    let kept: Vec<_> = (0..source.entities.len())
        .filter(|i| !removed.contains(i))
        .collect();
    assert_eq!(after.entities().len(), kept.len());
    let map: BTreeMap<_, _> = kept
        .iter()
        .enumerate()
        .map(|(new, &old)| (old, new))
        .collect();
    let mut ancestors = BTreeSet::new();
    let mut p = source.parent(index).unwrap();
    loop {
        ancestors.insert(p);
        if p == 0 {
            break;
        }
        p = source.parent(p).unwrap();
    }
    // Compare the complete serialized document after allowing only ancestor aggregate bounds
    // and hierarchy/index removal. This includes unknown payloads and all string slots.
    let mut expected = before.clone();
    let c = expected.context_mut().unwrap();
    c.entities = kept.iter().map(|&i| source.entities[i].clone()).collect();
    c.hierarchy = source
        .hierarchy
        .iter()
        .filter_map(|&(p, ch)| {
            if (p, ch) == (-1, -1) {
                Some((p, ch))
            } else {
                Some((
                    *map.get(&(p as usize))? as i32,
                    *map.get(&(ch as usize))? as i32,
                ))
            }
        })
        .collect();
    c.context_box = after.context().unwrap().context_box;
    for old in ancestors {
        let new = map[&old];
        c.entities[new].geo_box = after.entities()[new].geo_box;
        c.entities[new].geo_sphere = after.entities()[new].geo_sphere;
        if new != 0 {
            let final_context = after.context().unwrap();
            let bounds = final_context
                .children(new)
                .into_iter()
                .fold(c.entities[new].world_box, |b, ch| {
                    box_union(b, final_context.entities[ch].geo_box)
                });
            assert_eq!(
                box_union(bounds, c.entities[new].geo_box),
                c.entities[new].geo_box
            );
        }
    }
    assert_eq!(expected.write(), after.write());
    assert_eq!(
        after.context().unwrap().computed_root_bounds().0,
        after.entities()[0].geo_box
    );
    assert_eq!(Lrent::read(&after.write()).unwrap().write(), after.write());
}

fn dependencies(refs: &references::Index, layer: &str) -> Result<BTreeSet<String>, String> {
    let mut included = BTreeSet::from([layer.to_owned()]);
    let mut pending = vec![layer.to_owned()];
    while let Some(path) = pending.pop() {
        if refs.gaps().iter().any(|g| g.source.document == path)
            || refs
                .name_references()
                .iter()
                .any(|r| r.source.document == path)
        {
            return Err("donor closure has unknown/name dependencies".into());
        }
        for reference in refs
            .references()
            .iter()
            .filter(|r| r.source.document == path)
        {
            let target = refs.require(reference.target)?;
            if target.document != layer && !target.document.ends_with(".tple") {
                return Err("donor depends on another layer".into());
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
    let game = PathBuf::from(args.next().ok_or("entity_deletion_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut roundtrips = 0;
    let mut deletions = 0;
    let mut nested = 0;
    let mut refused = BTreeMap::<String, usize>::new();
    let mut candidates = vec![];
    for file in graph.files().filter(|f| f.kind == FileKind::Layer) {
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let layer = Lrent::read(&bytes)?;
        assert_eq!(layer.write(), bytes);
        roundtrips += 1;
        let Some(c) = layer.context() else {
            continue;
        };
        let Some(&first) = c.children(0).first() else {
            continue;
        };
        let mut probes = vec![first];
        if let Some(i) = (1..c.entities.len()).find(|&i| c.parent(i).is_some_and(|p| p != 0)) {
            probes.push(i);
        }
        for i in probes {
            let mut trial = layer.clone();
            match trial.remove_subtree(i) {
                Ok(group) => {
                    assert_eq!(group.len(), c.checked_subtree(i)?.len());
                    verify(&layer, &trial, i);
                    deletions += 1;
                    nested += usize::from(c.parent(i) != Some(0));
                }
                Err(error) => {
                    assert_eq!(trial.write(), bytes);
                    *refused.entry(error).or_default() += 1;
                }
            }
        }
        if layer.entities().len() < 3 || layer.empty_like().is_err() {
            continue;
        }
        if let Ok(closure) = dependencies(&refs, &file.path) {
            let i = *c.children(0).last().unwrap();
            let mut trial = layer.clone();
            if trial.remove_subtree(i).is_ok() {
                let mut before = references::Builder::new();
                let mut after = references::Builder::new();
                for path in &closure {
                    if path == &file.path {
                        before.add_layer(path, &layer)?;
                        after.add_layer(path, &trial)?;
                    } else {
                        let tple =
                            Tple::read(&vfs.read(vfs.find("data/common/templates", path)?)?)?;
                        before.add_template(path, &tple)?;
                        after.add_template(path, &tple)?;
                    }
                }
                let targets = c
                    .checked_subtree(i)?
                    .iter()
                    .map(|&i| references::Key {
                        namespace: references::Namespace::Entity,
                        guid: c.entities[i].id.guid,
                    })
                    .collect();
                if before
                    .finish()
                    .assess_deleted(&targets, &after.finish())
                    .require_clear_guid_graph()
                    .is_ok()
                {
                    candidates.push((layer.entities().len(), file.path.clone(), i, bytes, closure));
                }
            }
        }
    }
    candidates.sort_by_key(|c| c.0);
    let (_, donor, entity, bytes, closure) =
        candidates.into_iter().next().ok_or("no closed donor")?;
    let full_snapshot_assessment = match graph.delete_entity(&donor, entity)?.save(&vfs, &refs) {
        Ok(_) => "accepted (not applied)".to_owned(),
        Err(error) => error.to_string(),
    };
    if !refs.gaps().is_empty() {
        assert!(full_snapshot_assessment.contains("reference removal blocked"));
    }
    let source_path = format!("{PROJECTS}/deletion_source.lrent");
    let original = Lrent::read(&bytes)?;
    let target_path = format!("{PROJECTS}/deletion_target.lrent");
    let mut staged = BTreeMap::from([
        (source_path.clone(), bytes),
        (target_path.clone(), original.empty_like()?.write()),
        (
            format!("{PROJECTS}/deletion_world.wrldatasc"),
            b"[Sector.List]\ndeletion_sector=true\n".to_vec(),
        ),
    ]);
    for path in closure.iter().filter(|p| p.ends_with(".tple")) {
        staged.insert(
            path.clone(),
            vfs.read(vfs.find("data/common/templates", path)?)?,
        );
    }
    for kind in [FileKind::World, FileKind::Sector] {
        let file = graph
            .files()
            .find(|f| f.kind == kind)
            .ok_or("no project donor")?;
        let mut file = ProjectFile::read(&vfs.read(vfs.find(PROJECTS, &file.path)?)?)?;
        if kind == FileKind::World {
            let reference = file
                .archive
                .intern(&format!("#G3:/{PROJECTS}/deletion_world.wrldatasc"));
            let ClassData::World(world) = &mut file.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            world.world_data_file = Some(reference);
            staged.insert(format!("{PROJECTS}/deletion_world.wrl"), file.write());
        } else {
            staged.insert(
                format!("{PROJECTS}/deletion_sector.sec"),
                file.sector_like(&["deletion_source", "deletion_target"])?
                    .write(),
            );
        }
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
    for op in ["delete", "reparent-then-delete", "transfer-then-delete"] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let edit = match op {
            "delete" => index.delete_entity("deletion_source", entity)?,
            "reparent-then-delete" => {
                let parent = (1..original.entities().len())
                    .find(|&i| {
                        i != entity && !original.context().unwrap().subtree(entity).contains(&i)
                    })
                    .ok_or("no parent")?;
                let mut plan = index.reparent_entity("deletion_source", entity, parent)?;
                plan.then(plan.preview()?.delete_entity("deletion_source", entity)?)?;
                plan
            }
            _ => {
                let mut plan =
                    index.transfer_entity("deletion_source", entity, "deletion_target", 0)?;
                plan.then(plan.preview()?.delete_entity("deletion_target", 1)?)?;
                plan
            }
        };
        let report = edit.save(&mounted, &refs)?.apply()?;
        let out = Lrent::read(&std::fs::read(stage.join(&source_path))?)?;
        if op != "reparent-then-delete" {
            verify(&original, &out, entity);
        }
        let fresh = GameVfs::open(&stage)?;
        let final_refs = references::Index::from_vfs(&fresh, PROJECTS)?;
        for i in original.context().unwrap().checked_subtree(entity)? {
            assert!(matches!(
                final_refs.resolve(references::Key {
                    namespace: references::Namespace::Entity,
                    guid: original.entities()[i].id.guid
                }),
                references::Resolution::Missing
            ));
        }
        project::restore_documents(report.backup.as_ref().ok_or("no backup")?, false)?;
        for (path, bytes) in &staged {
            assert_eq!(std::fs::read(stage.join(path))?, *bytes);
        }
        operations.push(json!({"operation":op,"files":report.files.len(),"restored":true,"backup":report.backup}));
    }
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "layer_roundtrips":roundtrips,"in_memory_deletions":deletions,"nested_deletions":nested,
            "refusals":refused,"donor":donor,"donor_entities":original.entities().len(),
            "donor_dependency_documents":closure.len(),"staged_documents":staged.len(),"operations":operations,
            "full_snapshot_assessment":full_snapshot_assessment,
            "source_registry_documents":graph.files().count(),"source_reference_documents":refs.document_count(),
            "source_baselines_unchanged":true,"source_game_files_written":false
        }))?
    );
    Ok(())
}
