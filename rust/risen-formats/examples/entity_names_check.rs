//! Byte-preserving name probes and real-donor save/restore in a new isolated tree.
use risen_formats::{
    lrent::Lrent,
    project,
    props::ClassData,
    references,
    registry::{
        self, FileKind,
        NameReferencePolicy::{RejectIncoming, RewriteLayers},
    },
    vfs::GameVfs,
    world::ProjectFile,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};
const PROJECTS: &str = "data/common/projects";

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
            return Err("unreviewed donor dependencies".into());
        }
        for r in refs
            .references()
            .iter()
            .filter(|r| r.source.document == path)
        {
            let node = refs.require(r.target)?;
            if node.document != layer && !node.document.ends_with(".tple") {
                return Err("cross-layer donor dependency".into());
            }
            if included.insert(node.document.clone()) {
                pending.push(node.document.clone());
            }
        }
    }
    Ok(included)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(args.next().ok_or("entity_names_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    // Exercise actual mounted name sites even when the full corpus must refuse saving.
    // Repeated hero names are deliberately not resolved by selecting a runtime candidate.
    let mut mounted_rewrite_probes = vec![];
    let names: BTreeSet<_> = refs
        .name_references()
        .iter()
        .map(|r| r.name.as_str())
        .collect();
    for name in names {
        let Some(owner) = refs
            .nodes()
            .find(|n| n.name == name && n.entity != 0 && n.document.ends_with(".lrent"))
        else {
            continue;
        };
        let edit = graph.rename_entity(
            &owner.document,
            owner.entity,
            "Editor_Reference_Probe_é",
            RewriteLayers,
        )?;
        let mut rewrites = 0;
        for (path, bytes) in edit.changes() {
            let before = Lrent::read(&vfs.read(vfs.find(PROJECTS, path)?)?)?;
            let after = Lrent::read(bytes)?;
            assert_eq!(&after.strings()[..before.strings().len()], before.strings());
            let mut a = references::Builder::new();
            a.add_layer(path, &before)?;
            let mut b = references::Builder::new();
            b.add_layer(path, &after)?;
            let a = a.finish();
            let b = b.finish();
            assert_eq!(a.name_references().len(), b.name_references().len());
            for (old, new) in a.name_references().iter().zip(b.name_references()) {
                assert_eq!(old.source, new.source);
                assert_eq!(
                    new.name,
                    if old.name == name {
                        "Editor_Reference_Probe_é"
                    } else {
                        &old.name
                    }
                );
                rewrites += usize::from(old.name == name);
            }
        }
        let assessment = match edit.save(&vfs, &refs) {
            Ok(_) => "accepted (not applied)".to_owned(),
            Err(e) => e.to_string(),
        };
        mounted_rewrite_probes.push(json!({"name":name,"rewritten_layer_references":rewrites,"changed_layers":edit.changes().len(),"save_assessment":assessment,"applied":false}));
    }
    let mut roundtrips = 0;
    let mut probes = 0;
    let mut nested = 0;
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
        let mut indices = vec![first];
        if let Some(i) = (1..c.entities.len()).find(|&i| c.parent(i).is_some_and(|p| p != 0)) {
            indices.push(i);
        }
        for i in indices {
            let name = format!("Editor_Name_Probe_é_{probes}");
            let mut expected = layer.clone();
            let slot = expected.archive.intern(&name);
            expected.context_mut().unwrap().entities[i].name = slot;
            let mut edited = layer.clone();
            edited.set_entity_name(i, &name)?;
            assert_eq!(edited.write(), expected.write());
            assert_eq!(Lrent::read(&edited.write())?.write(), edited.write());
            probes += 1;
            nested += usize::from(c.parent(i) != Some(0));
        }
        if layer.entities().len() >= 3
            && layer.empty_like().is_ok()
            && let Ok(closure) = dependencies(&refs, &file.path)
        {
            candidates.push((
                layer.entities().len(),
                file.path.clone(),
                first,
                bytes,
                closure,
            ));
        }
    }
    candidates.sort_by_key(|c| c.0);
    let (_, donor, entity, bytes, closure) =
        candidates.into_iter().next().ok_or("no closed donor")?;
    let full_snapshot_assessment = match graph
        .rename_entity(&donor, entity, "Editor_Name_Probe_é", RewriteLayers)?
        .save(&vfs, &refs)
    {
        Ok(_) => "accepted (not applied)".to_owned(),
        Err(error) => error.to_string(),
    };
    let original = Lrent::read(&bytes)?;
    let source = format!("{PROJECTS}/name_source.lrent");
    let target = format!("{PROJECTS}/name_target.lrent");
    let mut staged = BTreeMap::from([
        (source.clone(), bytes),
        (target.clone(), original.empty_like()?.write()),
        (
            format!("{PROJECTS}/name_world.wrldatasc"),
            b"[Sector.List]\nname_sector=true\n".to_vec(),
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
                .intern(&format!("#G3:/{PROJECTS}/name_world.wrldatasc"));
            let ClassData::World(world) = &mut file.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            world.world_data_file = Some(reference);
            staged.insert(format!("{PROJECTS}/name_world.wrl"), file.write());
        } else {
            staged.insert(
                format!("{PROJECTS}/name_sector.sec"),
                file.sector_like(&["name_source", "name_target"])?.write(),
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
    for op in ["rename", "rename-chain", "rename-transfer"] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let mut edit =
            index.rename_entity("name_source", entity, "Editor_Name_Probe_é", RejectIncoming)?;
        if op == "rename-chain" {
            edit.then(edit.preview()?.rename_entity(
                "name_source",
                entity,
                "Editor_Final_é",
                RewriteLayers,
            )?)?;
        } else if op == "rename-transfer" {
            edit.then(
                edit.preview()?
                    .transfer_entity("name_source", entity, "name_target", 0)?,
            )?;
        }
        let plan = edit.save(&mounted, &refs)?;
        let report = plan.apply()?;
        let fresh = GameVfs::open(&stage)?;
        let final_refs = references::Index::from_vfs(&fresh, PROJECTS)?;
        let name = if op == "rename-chain" {
            "Editor_Final_é"
        } else {
            "Editor_Name_Probe_é"
        };
        assert!(
            matches!(final_refs.resolve_name(name),references::Resolution::Unique(n)if n.key.guid==original.entities()[entity].id.guid)
        );
        let out = Lrent::read(&std::fs::read(stage.join(if op == "rename-transfer" {
            &target
        } else {
            &source
        }))?)?;
        let new = out
            .entities()
            .iter()
            .find(|e| e.id.guid == original.entities()[entity].id.guid)
            .unwrap();
        assert_eq!(new.world_matrix, original.entities()[entity].world_matrix);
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
        serde_json::to_string_pretty(
            &json!({"layer_roundtrips":roundtrips,"in_memory_renames":probes,
        "nested_renames":nested,"donor":donor,"donor_entities":original.entities().len(),"staged_documents":staged.len(),
            "full_snapshot_assessment":full_snapshot_assessment,"operations":operations,
            "mounted_reference_rewrite_probes":mounted_rewrite_probes,
        "source_registry_documents":graph.files().count(),"source_reference_documents":refs.document_count(),
        "source_baselines_unchanged":true,"source_game_files_written":false})
        )?
    );
    Ok(())
}
