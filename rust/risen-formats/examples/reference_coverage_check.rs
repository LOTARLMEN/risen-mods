//! Full mounted snapshot dry saves. Never applies a plan or writes GAME.
use risen_formats::{
    lrent::Lrent,
    references,
    registry::{self, FileKind},
    vfs::GameVfs,
};
use serde_json::json;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("reference_coverage_check GAME")?;
    let vfs = GameVfs::open(&game)?;
    let registry = registry::Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    if !refs.gaps().is_empty() {
        return Err(format!("{} reference coverage gaps remain", refs.gaps().len()).into());
    }
    let mut candidates = vec![];
    for node in registry.files().filter(|f| f.kind == FileKind::Layer) {
        let l = Lrent::read(&vfs.read(vfs.find("data/common/projects", &node.path)?)?)?;
        let nav = l.entities().iter().any(|e| {
            e.property_sets
                .iter()
                .any(|s| s.object.class(l.strings()) == "gCNavigation_PS")
        });
        let Some(entity) = (1..l.entities().len()).find(|&i| {
            let name = &l.strings()[l.entities()[i].name.0 as usize];
            matches!(refs.resolve_name(name), references::Resolution::Unique(_))
        }) else {
            continue;
        };
        candidates.push((nav, l.entities().len(), node.path.clone(), entity));
    }
    candidates.sort();
    let mut outcomes = vec![];
    let mut selected = std::collections::BTreeMap::<bool, usize>::new();
    for (nav, entities, path, entity) in candidates {
        let count = selected.entry(nav).or_default();
        if *count >= 3 {
            continue;
        }
        *count += 1;
        for op in ["rename", "delete"] {
            let edit = if op == "rename" {
                registry.rename_entity_with_templates(
                    &path,
                    entity,
                    "Editor_Coverage_Probe_é",
                    &refs,
                )?
            } else {
                registry.delete_entity(&path, entity)?
            };
            let result = match edit.save(&vfs, &refs) {
                Ok(plan) => json!({"accepted":true,"files":plan.files().len()}),
                Err(e) => json!({"accepted":false,"reason":e.to_string()}),
            };
            outcomes.push(json!({"operation":op,"navigation_layer":nav,"layer":path,"entities":entities,"entity":entity,"result":result,"applied":false}));
        }
    }
    let fresh = GameVfs::open(&game)?;
    registry.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"coverage_gaps":refs.gaps(),"reference_documents":refs.document_count(),
        "references":refs.references().len(),"outcomes":outcomes,"game_files_written":false,"source_baselines_unchanged":true})
        )?
    );
    Ok(())
}
