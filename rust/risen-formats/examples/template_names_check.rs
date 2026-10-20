//! Mounted corpus checks plus isolated real-donor transactions. Never writes to GAME.
use risen_formats::{
    lrent::Lrent,
    project,
    property_sets::{self, Donor, Edit},
    props::{ClassData, Property},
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
const TEMPLATES: &str = "data/common/templates";

fn closure(refs: &references::Index, layer: &str) -> Result<BTreeSet<String>, String> {
    let mut included = BTreeSet::from([layer.to_owned()]);
    let mut pending = vec![layer.to_owned()];
    while let Some(path) = pending.pop() {
        if refs.gaps().iter().any(|g| g.source.document == path)
            || refs
                .name_references()
                .iter()
                .any(|r| r.source.document == path)
        {
            return Err("unreviewed dependencies".into());
        }
        for r in refs
            .references()
            .iter()
            .filter(|r| r.source.document == path)
        {
            let node = refs.require(r.target)?;
            if node.document != layer && !node.document.ends_with(".tple") {
                return Err("cross-layer dependency".into());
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
    let game = PathBuf::from(args.next().ok_or("template_names_check GAME NEW_STAGE")?);
    let stage = std::path::absolute(args.next().ok_or("missing stage")?)?;
    if stage.exists() {
        return Err("stage must not exist".into());
    }
    let vfs = GameVfs::open(&game)?;
    let graph = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut roundtrips = BTreeMap::<&str, usize>::new();
    for entry in vfs
        .files(PROJECTS, ".lrent")
        .chain(vfs.files(TEMPLATES, ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let output = if entry.path.ends_with(".lrent") {
            Lrent::read(&bytes)?.write()
        } else {
            Tple::read(&bytes)?.write()
        };
        assert_eq!(output, bytes);
        *roundtrips
            .entry(if entry.path.ends_with(".lrent") {
                "lrent"
            } else {
                "tple"
            })
            .or_default() += 1;
    }
    let mut probes = vec![];
    for name in refs
        .name_references()
        .iter()
        .map(|r| r.name.as_str())
        .collect::<BTreeSet<_>>()
    {
        let Some(owner) = refs
            .nodes()
            .find(|n| n.name == name && n.entity != 0 && n.document.ends_with(".lrent"))
        else {
            continue;
        };
        let edit = graph.rename_entity_with_templates(
            &owner.document,
            owner.entity,
            "Editor_Template_Probe_é",
            &refs,
        )?;
        let after = edit.preview_references(&refs)?;
        let expected = refs
            .name_references()
            .iter()
            .filter(|r| r.name == name)
            .count();
        assert_eq!(after.name_references().len(), refs.name_references().len());
        let mut counts = BTreeMap::<&str, usize>::new();
        for (old, new) in refs.name_references().iter().zip(after.name_references()) {
            assert_eq!(old.source, new.source);
            assert_eq!(
                new.name,
                if old.name == name {
                    "Editor_Template_Probe_é"
                } else {
                    &old.name
                }
            );
            if old.name == name {
                *counts
                    .entry(if old.source.document.ends_with(".tple") {
                        "tple"
                    } else {
                        "lrent"
                    })
                    .or_default() += 1;
            }
        }
        assert_eq!(counts.values().sum::<usize>(), expected);
        for (path, bytes) in edit.changes() {
            if path.ends_with(".tple") {
                let before = Tple::read(&vfs.read(vfs.find(TEMPLATES, path)?)?)?;
                let next = Tple::read(bytes)?;
                assert_eq!(before.entities.len(), next.entities.len());
                assert_eq!(&next.strings()[..before.strings().len()], before.strings());
                for (a, b) in before.entities.iter().zip(&next.entities) {
                    assert_eq!(a.id, b.id);
                    assert_eq!(a.name, b.name);
                }
                assert_eq!(next.write(), *bytes);
            }
        }
        let assessment = match edit.save(&vfs, &refs) {
            Ok(_) => "accepted (not applied)".to_owned(),
            Err(e) => e.to_string(),
        };
        probes.push(json!({"name":name,"rewritten_references":counts,"changed_documents":edit.changes().len(),"save_assessment":assessment,"applied":false}));
    }
    let mut candidates = vec![];
    let mut resources = GameVfs::open(&game)?;
    for file in graph.files().filter(|f| f.kind == FileKind::Layer) {
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let l = Lrent::read(&bytes)?;
        let Some(entity) = (1..l.entities().len()).find(|&i| {
            l.entities()[i]
                .property_sets
                .iter()
                .any(|s| s.object.class(l.strings()) == "eCIlluminated_PS")
        }) else {
            continue;
        };
        if l.entities().len() < 3 {
            continue;
        }
        // The expanded audit now admits more gameplay donors. This fixture also exercises
        // the intentionally narrower visual property-set API, so check its capability.
        let mut probe = l.clone();
        let property = Property {
            name: probe.archive.intern("EditorCapabilityProbe"),
            ty: probe.archive.intern("float"),
            version: 30,
            value: 0f32.to_le_bytes().to_vec(),
        };
        let strings = probe.strings().to_vec();
        probe.context_mut().unwrap().entities[entity]
            .property_sets
            .iter_mut()
            .find(|s| s.object.class(&strings) == "eCIlluminated_PS")
            .unwrap()
            .object
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .push(property);
        let d = Donor::from_layer(&probe, entity, "eCIlluminated_PS")?;
        if property_sets::plan_layer(&l, entity, &[Edit::Replace(d)], &mut resources).is_err() {
            continue;
        }
        if let Ok(paths) = closure(&refs, &file.path)
            && paths.iter().any(|p| p.ends_with(".tple"))
        {
            candidates.push((l.entities().len(), file.path.clone(), entity, bytes, paths));
        }
    }
    candidates.sort_by_key(|c| c.0);
    let (_, donor, entity, bytes, paths) = candidates
        .into_iter()
        .next()
        .ok_or("no closed visual donor")?;
    let mut original = Lrent::read(&bytes)?;
    // Explicitly prepared baseline: a unique target name and one injected TPLE reference.
    // Content/headers/raw data come from real donors; this is not a runtime fixture.
    original.set_entity_name(entity, "Editor_Incoming_Target_é")?;
    let source = format!("{PROJECTS}/name_source.lrent");
    let mut staged = BTreeMap::from([
        (source.clone(), original.write()),
        (
            format!("{PROJECTS}/name_world.wrldatasc"),
            b"[Sector.List]\nname_sector=true\n".to_vec(),
        ),
    ]);
    for path in paths.iter().filter(|p| p.ends_with(".tple")) {
        staged.insert(path.clone(), vfs.read(vfs.find(TEMPLATES, path)?)?);
    }
    let incoming = staged
        .keys()
        .find(|p| {
            p.ends_with(".tple")
                && Tple::read(&staged[*p])
                    .unwrap()
                    .entities
                    .iter()
                    .any(|e| !e.sets.is_empty())
        })
        .ok_or("no template set donor")?
        .clone();
    let mut template = Tple::read(&staged[&incoming])?;
    let slot = template.archive.intern("Editor_Incoming_Target_é");
    let prop = Property {
        name: template.archive.intern("EditorNameProbe"),
        ty: template.archive.intern("eCEntityStringProxy"),
        version: 30,
        value: [vec![1, 0, 1], slot.0.to_le_bytes().to_vec()].concat(),
    };
    template
        .entities
        .iter_mut()
        .find_map(|e| e.sets.first_mut())
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .push(prop);
    staged.insert(incoming.clone(), template.write());
    for kind in [FileKind::World, FileKind::Sector] {
        let f = graph
            .files()
            .find(|f| f.kind == kind)
            .ok_or("no registry donor")?;
        let mut f = ProjectFile::read(&vfs.read(vfs.find(PROJECTS, &f.path)?)?)?;
        if kind == FileKind::World {
            let reference = f
                .archive
                .intern(&format!("#G3:/{PROJECTS}/name_world.wrldatasc"));
            let ClassData::World(w) = &mut f.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            w.world_data_file = Some(reference);
            staged.insert(format!("{PROJECTS}/name_world.wrl"), f.write());
        } else {
            staged.insert(
                format!("{PROJECTS}/name_sector.sec"),
                f.sector_like(&["name_source"])?.write(),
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
    for op in ["rename-templates", "rename-chain", "donor-names"] {
        let mounted = GameVfs::open(&stage)?;
        let index = registry::Index::from_vfs(&mounted)?;
        let refs = references::Index::from_vfs(&mounted, PROJECTS)?;
        let plan = if op == "donor-names" {
            let mut donor_layer = original.clone();
            let slot = donor_layer.archive.intern("Editor_Incoming_Target_é");
            let prop = Property {
                name: donor_layer.archive.intern("EditorNameProbe"),
                ty: donor_layer.archive.intern("eCEntityStringProxy"),
                version: 30,
                value: [vec![1, 0, 1], slot.0.to_le_bytes().to_vec()].concat(),
            };
            let strings = donor_layer.strings().to_vec();
            donor_layer.context_mut().unwrap().entities[entity]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == "eCIlluminated_PS")
                .unwrap()
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .push(prop);
            let d = Donor::from_layer(&donor_layer, entity, "eCIlluminated_PS")?;
            let mut resources = GameVfs::open(&stage)?;
            let ps = property_sets::plan_layer_with_name_dependencies(
                &original,
                entity,
                &[Edit::Replace(d)],
                &mut resources,
                &refs,
                &source,
            )?;
            assert_eq!(ps.report().validated_name_references.len(), 1);
            let target = risen_formats::document::Target::mounted(
                &mounted,
                mounted.find(PROJECTS, &source)?,
                &original.write(),
            )?;
            ps.save_plan(&target, None)?
        } else {
            let mut edit = index.rename_entity_with_templates(
                "name_source",
                entity,
                "Editor_First_é",
                &refs,
            )?;
            if op == "rename-chain" {
                edit.then(edit.preview()?.rename_entity_with_templates(
                    "name_source",
                    entity,
                    "Editor_Final_é",
                    &edit.preview_references(&refs)?,
                )?)?;
            }
            edit.save(&mounted, &refs)?
        };
        let report = plan.apply()?;
        let fresh = GameVfs::open(&stage)?;
        let final_refs = references::Index::from_vfs(&fresh, PROJECTS)?;
        let expected = match op {
            "rename-templates" => "Editor_First_é",
            "rename-chain" => "Editor_Final_é",
            _ => "Editor_Incoming_Target_é",
        };
        assert!(
            final_refs
                .name_references()
                .iter()
                .all(|r| r.name == expected)
        );
        assert!(
            matches!(final_refs.resolve_name(expected),references::Resolution::Unique(n) if n.key.guid==original.entities()[entity].id.guid)
        );
        project::restore_documents(report.backup.as_ref().ok_or("no backup")?, false)?;
        for (path, bytes) in &staged {
            assert_eq!(std::fs::read(stage.join(path))?, *bytes);
        }
        operations.push(json!({"operation":op,"files":report.files.len(),"backup":report.backup,"restored":true}));
    }
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"roundtrips":roundtrips,"mounted_probes":probes,"retained_gaps":refs.gaps().len(),
        "donor":donor,"incoming_template":incoming,"prepared_name_dependency":true,"operations":operations,"staged_documents":staged.len(),
        "source_baselines_unchanged":true,"source_game_files_written":false})
        )?
    );
    Ok(())
}
