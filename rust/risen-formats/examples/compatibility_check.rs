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
    if game == "--savegames" || game == "--savegame-payloads" {
        let source = std::env::args().nth(2).ok_or("--savegames SAVE_DIRECTORY NEW_OUTPUT_DIRECTORY")?;
        let output = std::env::args().nth(3).ok_or("--savegames SAVE_DIRECTORY NEW_OUTPUT_DIRECTORY")?;
        return audit_savegames(std::path::Path::new(&source), std::path::Path::new(&output), game == "--savegame-payloads");
    }
    if game == "--savegame-impacts" {
        let game = std::env::args().nth(2).ok_or("--savegame-impacts GAME SAVE_DIRECTORY")?;
        let saves = std::env::args().nth(3).ok_or("--savegame-impacts GAME SAVE_DIRECTORY")?;
        return audit_savegame_impacts(&game, std::path::Path::new(&saves));
    }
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

/// Read real saves; write only logical-byte evidence into a new staging directory.
/// Kept in the existing compatibility runner rather than adding another example binary.
fn audit_savegames(
    source: &std::path::Path,
    output: &std::path::Path,
    inspect_payloads: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use risen_formats::savegame::SaveGame;
    use std::{fs, io::Write};
    let mut paths: Vec<_> = fs::read_dir(source)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| {
        p.is_file()
            && p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("save"))
    });
    paths.sort();
    if paths.is_empty() {
        return Err("no .save files in source directory".into());
    }
    fs::create_dir(output)?; // Refuse an existing directory before creating any artifacts.
    let mut rows = Vec::new();
    for path in paths {
        let stored = fs::read(&path)?;
        let save = SaveGame::read(&stored)?;
        let mut entity_headers = Vec::new();
        for layer in save.layers() {
            assert_eq!(
                save.layer_bytes(&layer.filename).unwrap(),
                &save.logical_bytes()[layer.range()]
            );
            let records = save.entity_records(&layer.filename)?.unwrap();
            let mut headers = Vec::new();
            for r in records {
                assert_eq!(
                    r.payload,
                    &save.logical_bytes()[r.range().start + 65..r.range().end]
                );
                let payload = if inspect_payloads {
                    r.decode_payload()?.map(|p| -> Result<_, Box<dyn std::error::Error>> {
                        let mut sets = Vec::new();
                        for set in &p.sets {
                            let object = set.object()?.map(|a| json!({"version":a.version,"present":a.present,
                                "object":a.object.map(|o|json!({"version":o.version,
                                    "class_name":o.class_name,"class_version":o.class_version,
                                    "header_fields":[o.descriptor_flag as u16, o.unknown3, o.unknown4 as u16, o.unknown5],
                                    "properties_version":o.properties_version,
                                    "properties":o.properties.iter().map(|p|json!({"name":p.name,"type":p.ty,
                                        "version":p.version,"range":p.range,"size":p.value.len()})).collect::<Vec<_>>(),
                                    "class_data_range":o.class_data_range}))}));
                            sets.push(json!({"version":set.version,"type_id":set.type_id,
                                "range":set.range(),"payload_size":set.payload.len(),
                                "profile_class":set.profile().map(|p|p.class_name.as_str()),
                                "encoding":set.profile().map(|p|p.encoding),"object":object,
                                "sector_persistence":set.sector_persistence()?}));
                        }
                        Ok(json!({"version":p.version,"range":p.range(),
                            "geometry_range":p.geometry.map(|g| p.range().start+3..p.range().start+3+g.len()),
                            "sets":sets}))
                    }).transpose()?
                } else {
                    None
                };
                headers.push(json!({"id":r.id.text(),"extra":r.id.extra,
                    "parent_id":r.parent_id.text(),"parent_extra":r.parent_id.extra,
                    "creator_id":r.creator_id.text(),"creator_extra":r.creator_id.extra,
                    "native_savegame_entity":r.native_savegame_entity,
                    "payload_size":r.payload.len(),"range":r.range(),"payload":payload}));
            }
            entity_headers.push(json!({"filename":layer.filename,"records":headers}));
        }
        let logical_path = output
            .join(path.file_name().unwrap())
            .with_extension("logical.bin");
        fs::File::create_new(&logical_path)?.write_all(save.logical_bytes())?;
        assert_eq!(
            stored,
            fs::read(&path)?,
            "source save changed while reading"
        );
        rows.push(json!({"file":path.file_name().unwrap().to_string_lossy(), "stored_size":stored.len(),
            "logical_size":save.logical_bytes().len(), "header":save.header(), "metadata":save.metadata(),
            "layers":save.layers(), "entity_headers":entity_headers, "removed_entities":save.removed_entities().iter()
                .map(|id| json!({"guid":id.text(),"extra":id.extra})).collect::<Vec<_>>(),
            "thumbnail_size":save.thumbnail_bytes().len(), "preload_size":save.preload_bytes().len(),
            "module_size":save.module_bytes().len(),"unindexed_world_ranges":save.unindexed_world_ranges(),
            "logical_file":logical_path,
        }));
    }
    let report = json!({"savegames":rows,
        "source_savegames_written":false,"savegames_migrated":false,"runtime_tested":false});
    println!(
        "{}",
        if inspect_payloads {
            serde_json::to_string(&report)?
        } else {
            serde_json::to_string_pretty(&report)?
        }
    );
    Ok(())
}

fn audit_savegame_impacts(
    game: &str,
    source: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    use risen_formats::savegame::SaveGame;
    use std::fs;
    let vfs = GameVfs::open(game)?;
    let graph = Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    let mut paths: Vec<_> = fs::read_dir(source)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    paths.retain(|p| {
        p.is_file()
            && p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("save"))
    });
    paths.sort();
    let mut saves = Vec::new();
    for path in paths {
        let bytes = fs::read(&path)?;
        let parsed = SaveGame::read(&bytes)?;
        saves.push((path, bytes, parsed));
    }
    let first = &saves.first().ok_or("no savegames")?.2;
    let (key, rename, entity) = first
        .layers()
        .iter()
        .filter(|l| !l.filename.to_ascii_lowercase().starts_with("sysdyn"))
        .filter(|l| {
            saves
                .iter()
                .all(|(_, _, s)| s.layer_bytes(&l.filename).is_some())
        })
        .find_map(|l| {
            let path = graph
                .resolve(FileKind::Layer, &l.filename)
                .require()
                .ok()?
                .to_owned();
            let original = Lrent::read(&vfs.read(vfs.find(PROJECTS, &path).ok()?).ok()?).ok()?;
            let entity = (1..original.entities().len())
                .filter(|&i| {
                    saves.iter().all(|(_, _, save)| {
                        save.entity_records(&l.filename)
                            .ok()
                            .flatten()
                            .is_some_and(|records| {
                                records
                                    .iter()
                                    .any(|r| r.id.guid == original.entities()[i].id.guid)
                            })
                    })
                })
                .find_map(|i| graph.delete_entity(&path, i).ok())?;
            let rename = graph.rename_layer(&path, "EditorSavedStateRenamed").ok()?;
            Some((l.filename.clone(), rename, entity))
        })
        .ok_or("no shared nonempty saved layer accepting diagnostic plans")?;
    let path = graph.resolve(FileKind::Layer, &key).require()?.to_owned();
    let sector = graph
        .incoming(&path)?
        .into_iter()
        .find(|e| e.kind == risen_formats::registry::EdgeKind::Layer)
        .ok_or("saved layer has no sector")?
        .source
        .clone();
    let rename_sector = graph.rename_sector(&sector, "EditorSavedSectorRenamed")?;
    let mut noop = graph.unregister_layer(&sector, &path)?;
    noop.then(noop.preview()?.register_layer(&sector, &path)?)?;
    let plans = [
        ("rename layer", rename),
        ("edit layer entities", entity),
        ("rename sector", rename_sector),
        ("final noop", noop),
    ];
    let mut rows = Vec::new();
    for (label, plan) in plans {
        eprintln!("savegame impact: {label}, {} saves", saves.len());
        for (file, _, save) in &saves {
            let report = plan.savegame_impact_with_identities(&vfs, &refs, save)?;
            let ids = report.identity_diagnostics.as_ref().unwrap();
            assert!(ids.header_issues.is_empty(), "{:?}", ids.header_issues);
            assert_eq!(
                ids.records.len(),
                save.layers()
                    .iter()
                    .map(|l| l.record_count as usize)
                    .sum::<usize>()
            );
            // Check every reported header and shared match against the immutable save.
            // The container/header reader itself has a separate Python/native oracle.
            let mut checked_targets = 0;
            for layer in save.layers() {
                let raw = save.entity_records(&layer.filename)?.unwrap();
                for (record, raw) in raw.iter().enumerate() {
                    let actual = &ids.records[checked_targets];
                    assert_eq!(
                        (actual.layer.as_str(), actual.record),
                        (layer.filename.as_str(), record)
                    );
                    for (expected, actual) in [
                        (raw.id, &actual.entity),
                        (raw.parent_id, &actual.parent),
                        (raw.creator_id, &actual.creator),
                    ] {
                        assert_eq!(actual.guid, expected.text());
                        assert_eq!(actual.extra, expected.extra);
                        assert_eq!(actual.is_null, expected.guid == [0; 16]);
                        if let Some(index) = actual.saved_identity {
                            assert!(!actual.is_null);
                            assert_eq!(ids.saved_identities[index].guid, actual.guid);
                        }
                    }
                    checked_targets += 1;
                }
            }
            assert_eq!(checked_targets, ids.records.len());
            assert_eq!(
                ids.saved_identities
                    .iter()
                    .map(|s| s.records.len())
                    .sum::<usize>(),
                ids.records.iter().filter(|r| !r.entity.is_null).count()
            );
            assert_eq!(
                ids.saved_identities
                    .iter()
                    .map(|s| s.removed_entries.len())
                    .sum::<usize>(),
                ids.removed_ids.iter().filter(|r| !r.is_null).count()
            );
            if label == "final noop" {
                assert!(
                    ids.records
                        .iter()
                        .flat_map(|r| [&r.entity, &r.parent, &r.creator])
                        .all(|r| r.before == r.after && r.templates_before == r.templates_after)
                );
                assert!(ids.removed_ids.iter().all(|r| r.before == r.after));
            }
            if label == "edit layer entities" {
                assert!(
                    ids.records
                        .iter()
                        .any(|r| !r.entity.before.is_empty() && r.entity.after.is_empty())
                );
            }
            let target = report.blocks.iter().find(|b| b.filename == key).unwrap();
            assert!(!target.before.exact_candidates.is_empty());
            match label {
                "rename layer" => {
                    assert!(target.binding_changed && target.after.exact_candidates.is_empty())
                }
                "edit layer entities" => {
                    assert!(!target.binding_changed && target.project_input_changed)
                }
                "rename sector" => assert!(
                    report.registration_context_changed
                        && !target.binding_changed
                        && !target.project_input_changed
                ),
                _ => assert!(
                    !report.registration_context_changed && report.changed_documents.is_empty()
                ),
            }
            let affected: Vec<_> = report
                .blocks
                .iter()
                .filter(|b| b.binding_changed || b.project_input_changed)
                .collect();
            rows.push(json!({"save":file.file_name().unwrap().to_string_lossy(),"plan":label,
                "blocks":report.blocks.len(),"registration_context_changed":report.registration_context_changed,
                "world_before_issues":report.world_before.issues,"world_after_issues":report.world_after.issues,
                "affected_blocks":affected,"target_block":target,
                "project_layers_without_exact_block":report.project_layers_without_exact_block.len(),
                "case_variant_bindings":report.blocks.iter().filter(|b|!b.before.case_variant_candidates.is_empty()).count(),
                "uncertain_filenames":report.blocks.iter().filter(|b|b.before.exact_candidates.iter().any(|c|c.filename_uncertain)).count(),
                "identity_records":ids.records.len(),"removed_ids":ids.removed_ids.len(),
                "parent_targets_checked":checked_targets,"creator_targets_checked":checked_targets,
                "saved_identity_count":ids.saved_identities.len(),
                "saved_record_links":ids.saved_identities.iter().map(|s|s.records.len()).sum::<usize>(),
                "removed_entry_links":ids.saved_identities.iter().map(|s|s.removed_entries.len()).sum::<usize>(),
                "parent_saved_matches":ids.records.iter().filter(|r|r.parent.saved_identity.is_some()).count(),
                "creator_saved_matches":ids.records.iter().filter(|r|r.creator.saved_identity.is_some()).count(),
                "parent_nonnull":ids.records.iter().filter(|r|!r.parent.is_null).count(),
                "creator_nonnull":ids.records.iter().filter(|r|!r.creator.is_null).count(),
                "parent_project_before":ids.records.iter().filter(|r|!r.parent.before.is_empty()).count(),
                "parent_project_after":ids.records.iter().filter(|r|!r.parent.after.is_empty()).count(),
                "creator_templates_before":ids.records.iter().filter(|r|!r.creator.templates_before.is_empty()).count(),
                "creator_templates_after":ids.records.iter().filter(|r|!r.creator.templates_after.is_empty()).count(),
                "spawn_target_diagnostics":ids.records.iter().filter(|r|!r.native_savegame_entity).collect::<Vec<_>>(),
                "spawn_records":ids.records.iter().filter(|r|!r.native_savegame_entity).count(),
                "unmatched_saved_ids_before":ids.records.iter().filter(|r|r.entity.before.is_empty()).count(),
                "changed_saved_ids":ids.records.iter().filter(|r|r.entity.before != r.entity.after).collect::<Vec<_>>(),
                "changed_removed_ids":ids.removed_ids.iter().filter(|r|r.before != r.after).collect::<Vec<_>>(),
                "header_issues":ids.header_issues,
            }));
        }
    }
    for (path, bytes, _) in &saves {
        assert_eq!(fs::read(path)?, *bytes, "source save changed");
    }
    let fresh_vfs = GameVfs::open(game)?;
    graph.verify_vfs(&fresh_vfs)?;
    refs.verify_vfs(&fresh_vfs)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"target_layer":key,"save_count":saves.len(),"diagnoses":rows,
        "project_baseline_unchanged":true,"source_saves_unchanged":true,
        "runtime_compatibility_checked":false,"savegames_migrated":false})
        )?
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
