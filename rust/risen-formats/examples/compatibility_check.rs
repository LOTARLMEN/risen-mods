//! Bounded read-only compatibility audit. No plan is applied to GAME.
use risen_formats::{
    lrent::Lrent,
    references,
    script_refs::ScriptNames,
    registry::{
        CompatibilityPolicy::{OfflineAuthoring, PreserveExistingProject},
        FileKind, Index, NameReferencePolicy, WorldDonors,
    },
    tple::Tple,
    vfs::GameVfs,
    world::ProjectFile,
    wrldatasc::WorldData,
};
use serde_json::json;
use std::collections::BTreeMap;
const PROJECTS: &str = "data/common/projects";
const LAYER: &str = "data/common/projects/testlevel/_testkram/testlevel_kurt_01.lrent";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("compatibility_check GAME")?;
    let vfs = GameVfs::open(&game)?;
    let graph = Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut roundtrips = BTreeMap::<String, usize>::new();
    for file in graph.files() {
        let bytes = vfs.read(vfs.find(PROJECTS, &file.path)?)?;
        let encoded = match file.kind {
            FileKind::Layer => Lrent::read(&bytes)?.write(),
            FileKind::World | FileKind::Sector => ProjectFile::read(&bytes)?.write(),
            FileKind::WorldData => WorldData::read(&bytes)?.write(),
        };
        assert_eq!(encoded, bytes);
        *roundtrips.entry(format!("{:?}", file.kind)).or_default() += 1;
    }
    for entry in vfs.files("data/common/templates", ".tple") {
        let bytes = vfs.read(entry)?;
        assert_eq!(Tple::read(&bytes)?.write(), bytes);
        *roundtrips.entry("Template".into()).or_default() += 1;
    }
    eprintln!("round trips complete; assess a real layer filename change");
    let edit = graph.rename_layer(LAYER, "EditorCompatibilityRenamed")?;
    let renamed_layer = edit.compatibility(&refs)?;
    assert!(!renamed_layer.existing_project_unchanged());
    assert!(!renamed_layer.identities.is_empty());
    let filename_refusal = renamed_layer.require(PreserveExistingProject).unwrap_err();
    renamed_layer.require(OfflineAuthoring)?;
    eprintln!("assess a real entity name change");
    let edit = graph.rename_entity(
        LAYER,
        1,
        "EditorCompatibilityEntity",
        NameReferencePolicy::RewriteLayers,
    )?;
    let renamed_entity = edit.compatibility(&refs)?;
    assert_eq!(renamed_entity.identities.len(), 1);
    assert_eq!(
        renamed_entity.identities[0].before[0].document,
        renamed_entity.identities[0].after[0].document
    );
    let name_refusal = renamed_entity.require(PreserveExistingProject).unwrap_err();
    eprintln!("index literal names of mounted scripts and compiled libraries");
    let scripts = ScriptNames::mounted(&vfs)?;
    let mut mentioned = BTreeMap::<String, usize>::new();
    let mut carriers = std::collections::BTreeSet::new();
    for node in refs.nodes() {
        let sources = scripts.mentions(&node.name);
        if !sources.is_empty() && carriers.insert(node.name.to_lowercase()) {
            for s in sources {
                *mentioned.entry(s.path.clone()).or_default() += 1;
            }
        }
    }
    let story = refs
        .nodes()
        .find(|n| n.name == "Brogar" && n.document.starts_with("data/common/projects/world/"))
        .ok_or("no Brogar entity in World")?;
    let deleted_npc = graph
        .delete_entity(&story.document, story.entity)?
        .compatibility_with_scripts(&refs, &scripts)?;
    assert!(
        deleted_npc
            .script_names
            .iter()
            .any(|n| n.name == "Brogar" && n.after == 0 && n.scope.ends_with("/world.wrl")),
        "{:?} {:#?}",
        story.document,
        deleted_npc.script_names
    );
    let unaffected = edit_names_unmentioned(&graph, &refs, &scripts)?;
    eprintln!("review a new world with the full mounted save guards (never apply)");
    let edit = graph.create_world(
        "EditorCompatibilityProbe",
        WorldDonors {
            world: "Testlevel",
            sector: "Testlevel_Events",
            layer: LAYER,
        },
        None,
    )?;
    let reviewed = edit.save_with_policy(&vfs, &refs, PreserveExistingProject)?;
    assert!(reviewed.report.existing_project_unchanged());
    assert!(reviewed.report.documents.iter().all(|d| !d.existed_before));
    assert_eq!(reviewed.plan.files().len(), 4);
    let fresh = GameVfs::open(&game)?;
    graph.verify_vfs(&fresh)?;
    refs.verify_vfs(&fresh)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "roundtrips":roundtrips, "source_registry_documents":graph.files().count(),
            "source_reference_documents":refs.document_count(),
            "renamed_layer":renamed_layer, "layer_preservation_refusal":filename_refusal,
            "renamed_entity":renamed_entity, "entity_preservation_refusal":name_refusal,
            "new_world":reviewed.report, "strict_new_world_full_snapshot_dry_save":true,
            "script_sources":scripts.sources(), "mentioned_entity_names_by_source":mentioned,
            "mentioned_entity_names":carriers.len(), "deleted_story_npc":deleted_npc.script_names,
            "unmentioned_rename_has_no_script_impact":unaffected,
            "source_baselines_unchanged":true, "game_files_written":false,
            "runtime_tested":false, "savegames_migrated":false,
        }))?
    );
    Ok(())
}

/// A rename to a fresh name of an entity no script mentions changes no script resolution.
fn edit_names_unmentioned(
    graph: &Index,
    refs: &references::Index,
    scripts: &ScriptNames,
) -> Result<bool, Box<dyn std::error::Error>> {
    let node = refs
        .nodes()
        .find(|n| n.document == LAYER && n.entity > 0 && scripts.mentions(&n.name).is_empty())
        .ok_or("no unmentioned entity in the probe layer")?;
    let report = graph
        .rename_entity(LAYER, node.entity, "EditorScriptProbe", NameReferencePolicy::RewriteLayers)?
        .compatibility_with_scripts(refs, scripts)?;
    Ok(report.script_names.is_empty())
}
