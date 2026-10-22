use super::*;
use risen_formats::registry::{
    CompatibilityPolicy::{OfflineAuthoring, PreserveExistingProject},
    WorldDonors,
};
use risen_formats::script_refs::{ScriptNames, SourceKind};
const DONORS: WorldDonors<'static> = WorldDonors {
    world: "w",
    sector: "a",
    layer: "one",
};

fn saved_blocks(world_name: &str, names: &[&str]) -> risen_formats::savegame::SaveGame {
    saved_state(world_name, names, &vec![(0, &[][..]); names.len()], &[])
}
fn saved_state(
    world_name: &str,
    names: &[&str],
    payloads: &[(u32, &[u8])],
    removed: &[u8],
) -> risen_formats::savegame::SaveGame {
    assert_eq!(names.len(), payloads.len());
    let mut w = Writer::default();
    let text = |w: &mut Writer, value: &str| {
        w.u16(value.len() as u16);
        w.bytes(value.as_bytes());
    };
    w.bytes(b"RISNSG01");
    for value in [0, 0, 28, 0, 0] {
        w.u32(value);
    }
    w.u32(1);
    for _ in 0..6 {
        w.u32(0);
    }
    text(&mut w, world_name);
    w.u32(0);
    w.u32(12);
    w.bytes(&[0; 12]);
    let world = w.buf.len();
    w.buf[20..24].copy_from_slice(&(world as u32).to_le_bytes());
    for value in [1, 0, 0, 0] {
        w.u32(value);
    }
    let origin = w.buf.len();
    w.u8(1);
    w.u32(removed.len() as u32);
    for id in removed {
        w.bytes(&[*id; 16]);
        w.u32(99); // Native identity ignores metadata, but diagnostics retain it.
    }
    let mut offsets = Vec::new();
    for (count, payload) in payloads {
        offsets.push((w.buf.len() - origin) as u32);
        w.u32(payload.len() as u32);
        w.u32(*count);
        w.bytes(payload);
    }
    let legacy = (w.buf.len() - origin) as u32;
    w.u32(0);
    let index = (w.buf.len() - origin) as u32;
    w.u8(1);
    w.u32(names.len() as u32);
    for (name, offset) in names.iter().zip(offsets) {
        text(&mut w, name);
        w.u32(offset);
    }
    let modules = w.buf.len() as u32;
    w.buf[24..28].copy_from_slice(&modules.to_le_bytes());
    w.buf[world + 4..world + 8].copy_from_slice(&index.to_le_bytes());
    w.buf[world + 8..world + 12].copy_from_slice(&legacy.to_le_bytes());
    risen_formats::savegame::SaveGame::read(&w.buf).unwrap()
}

#[test]
fn saved_identities_follow_world_guids_across_rename_delete_transfer_and_noop() {
    let t = super::entities::staged();
    let (vfs, graph, refs) = open(&t);
    let mut records = Writer::default();
    for (id, native) in [(12, true), (88, false), (12, true)] {
        records.bytes(&[id; 16]);
        records.u32(77);
        records.bytes(&[0; 40]);
        records.u8(native as u8);
        records.u32(1);
        records.u8(42);
    }
    // An ID may be found globally even when the saved layer has no current binding.
    let save = saved_state("w", &["retained.lrent"], &[(3, &records.buf)], &[13, 89]);
    let mut noop = graph.unregister_layer("a", "one").unwrap();
    noop.then(noop.preview().unwrap().register_layer("a", "one").unwrap())
        .unwrap();
    for (label, plan, expected_path, expected_name, removed_survives) in [
        (
            "rename layer",
            graph.rename_layer("one", "Renamed").unwrap(),
            "renamed.lrent",
            "Moved_é",
            true,
        ),
        (
            "rename entity",
            graph
                .rename_entity(
                    "one",
                    2,
                    "NewName",
                    registry::NameReferencePolicy::RejectIncoming,
                )
                .unwrap(),
            "one.lrent",
            "NewName",
            true,
        ),
        (
            "delete",
            graph.delete_entity("one", 2).unwrap(),
            "",
            "",
            false,
        ),
        (
            "transfer",
            graph.transfer_entity("one", 2, "two", 1).unwrap(),
            "two.lrent",
            "Moved_é",
            true,
        ),
        ("noop", noop, "one.lrent", "Moved_é", true),
    ] {
        let report = plan
            .savegame_impact_with_identities(&vfs, &refs, &save)
            .unwrap();
        assert!(!report.saved_entity_contents_checked && !report.removed_id_targets_checked);
        assert!(report.blocks[0].before.exact_candidates.is_empty());
        let ids = report.identity_diagnostics.unwrap();
        assert!(ids.header_issues.is_empty());
        assert_eq!(ids.records.len(), 3);
        let entity = &ids.records[0].entity;
        assert_eq!(entity.extra, 77);
        assert_eq!(entity.before.len(), 1, "{label}");
        assert_eq!(entity.before[0].name, "Moved_é");
        if expected_path.is_empty() {
            assert!(entity.after.is_empty(), "{label}");
        } else {
            assert_eq!(entity.after.len(), 1, "{label}");
            assert!(entity.after[0].document.ends_with(expected_path), "{label}");
            assert_eq!(entity.after[0].name, expected_name, "{label}");
        }
        assert_eq!(ids.records[2].entity.after, entity.after); // Repeated records retained.
        assert!(!ids.records[1].native_savegame_entity);
        assert!(ids.records[1].entity.before.is_empty() && ids.records[1].entity.after.is_empty());
        assert_eq!(ids.removed_ids[0].extra, 99);
        assert_eq!(ids.removed_ids[0].before.len(), 1);
        assert_eq!(
            !ids.removed_ids[0].after.is_empty(),
            removed_survives,
            "{label}"
        );
        assert!(ids.removed_ids[1].before.is_empty());
    }
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn saved_identity_scope_retains_duplicates_and_exposes_bad_blocks_and_worlds() {
    let t = super::entities::staged();
    t.write(
        &format!("{BASE}/unregistered.lrent"),
        &read(&t, "one.lrent"),
    );
    let (vfs, graph, refs) = open(&t);
    let mut record = Writer::default();
    record.bytes(&[12; 16]);
    record.u32(0);
    record.bytes(&[0; 40]);
    record.u8(1);
    record.u32(0);
    let save = saved_state(
        "w",
        &["one.lrent", "broken.lrent"],
        &[(1, &record.buf), (1, &[42])],
        &[],
    );
    let plan = graph.register_layer("a", "unregistered").unwrap();
    let report = plan
        .savegame_impact_with_identities(&vfs, &refs, &save)
        .unwrap();
    let ids = report.identity_diagnostics.unwrap();
    assert_eq!(ids.records[0].entity.before.len(), 1); // Excludes unregistered duplicate.
    assert_eq!(ids.records[0].entity.after.len(), 2); // Both candidates remain visible.
    assert_eq!(ids.header_issues.len(), 1);
    assert_eq!(ids.header_issues[0].layer, "broken.lrent");
    assert!(ids.records[0].parent.is_null && ids.records[0].creator.is_null);
    assert!(ids.records[0].parent.saved_identity.is_none());
    assert_eq!(ids.saved_identities.len(), 1); // No contribution from the malformed block.
    let absent = saved_state("Absent", &["one.lrent"], &[(1, &record.buf)], &[12]);
    let report = plan
        .savegame_impact_with_identities(&vfs, &refs, &absent)
        .unwrap();
    assert!(!report.world_before.issues.is_empty());
    let ids = report.identity_diagnostics.unwrap();
    assert!(ids.scope_before.is_empty() && ids.scope_after.is_empty());
    assert!(ids.records[0].entity.before.is_empty() && ids.removed_ids[0].after.is_empty());
    let original = read(&t, "one.lrent");
    let mut changed = Lrent::read(&original).unwrap();
    changed.context_mut().unwrap().entities[2].id.guid = [100; 16];
    t.write(&format!("{BASE}/one.lrent"), &changed.write());
    let (_, _, stale_refs) = open(&t);
    t.write(&format!("{BASE}/one.lrent"), &original);
    assert!(
        plan.savegame_impact_with_identities(&vfs, &stale_refs, &save)
            .is_err()
    );
}

#[test]
fn saved_targets_separate_templates_entities_saved_records_and_removed_entries() {
    let t = super::entities::staged();
    t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
    // Same GUID in both namespaces, plus duplicate templates: never choose a winner.
    let template_path = "data/common/templates/first.tple";
    let template = super::names::template(&populated([12; 16], "Creator"));
    t.write(template_path, &template);
    t.write("data/common/templates/second.tple", &template);
    let (vfs, graph, refs) = open(&t);
    let mut records = Writer::default();
    for (id, parent, creator, native) in [
        (88, 12, 12, false), // Project parent is moved/deleted; creator has template candidates.
        (89, 88, 90, false), // Saved-only parent; removed-only creator is not resolved.
        (88, 0, 0, true),    // Duplicate, different branch; null targets stay null.
    ] {
        for id in [id, parent, creator] {
            records.bytes(&[id; 16]);
            records.u32(77);
        }
        records.u8(native as u8);
        records.u32(0);
    }
    let save = saved_state(
        "w",
        &["unbound.lrent", "other.lrent"],
        &[(2, &records.buf[..130]), (1, &records.buf[130..])],
        &[88, 90, 88, 0],
    );
    for (plan, parent_after) in [
        (graph.delete_entity("one", 2).unwrap(), 0),
        (graph.transfer_entity("one", 2, "two", 1).unwrap(), 1),
    ] {
        let report = plan
            .savegame_impact_with_identities(&vfs, &refs, &save)
            .unwrap();
        assert!(!report.runtime_compatibility_checked && !report.removed_id_targets_checked);
        let ids = report.identity_diagnostics.unwrap();
        let parent = &ids.records[0].parent;
        assert_eq!(parent.before.len(), 1);
        assert_eq!(parent.after.len(), parent_after);
        if parent_after == 1 {
            assert!(parent.after[0].document.ends_with("two.lrent"));
        }
        assert!(parent.saved_identity.is_none()); // Target need not have a saved record.
        let creator = &ids.records[0].creator;
        assert_eq!(creator.before.len(), 1);
        assert_eq!(creator.templates_before.len(), 2);
        assert_eq!(creator.templates_before, creator.templates_after);
        assert_eq!(creator.after.len(), parent_after); // Namespace lists stay independent.
        let saved_parent = &ids.records[1].parent;
        assert!(saved_parent.before.is_empty() && saved_parent.after.is_empty());
        let saved = &ids.saved_identities[saved_parent.saved_identity.unwrap()];
        assert_eq!(saved.guid, saved_parent.guid);
        assert_eq!(
            saved.records.iter().map(|r| r.record).collect::<Vec<_>>(),
            [0, 0]
        );
        assert_eq!(saved.records[0].layer, "unbound.lrent");
        assert_eq!(saved.records[1].layer, "other.lrent");
        assert!(
            !saved.records[0].native_savegame_entity && saved.records[1].native_savegame_entity
        );
        assert_eq!(saved.removed_entries, [0, 2]); // Extra 99 in removed, 77 in record.
        assert_eq!(
            ids.records[0].entity.saved_identity,
            saved_parent.saved_identity
        );
        assert_eq!(
            ids.removed_ids[0].saved_identity,
            saved_parent.saved_identity
        );
        let removed_creator = &ids.records[1].creator;
        assert!(removed_creator.before.is_empty() && removed_creator.templates_before.is_empty());
        let removed = &ids.saved_identities[removed_creator.saved_identity.unwrap()];
        assert!(removed.records.is_empty());
        assert_eq!(removed.removed_entries, [1]);
        assert!(ids.records[2].parent.is_null && ids.records[2].creator.is_null);
        assert!(ids.removed_ids[3].is_null && ids.removed_ids[3].saved_identity.is_none());
        assert_eq!(ids.saved_identities.len(), 3); // Null GUID is not a saved target.
    }
    let plan = graph.rename_layer("one", "Renamed").unwrap();
    let changed = populated([92; 16], "ChangedCreator");
    t.write(template_path, &super::names::template(&changed));
    assert!(
        plan.savegame_impact_with_identities(&vfs, &refs, &save)
            .is_err()
    );
    let (_, _, different_refs) = open(&t);
    t.write(template_path, &template);
    assert!(
        plan.savegame_impact_with_identities(&vfs, &different_refs, &save)
            .is_err()
    );
    // No writes/backups were made by diagnostics.
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn saved_blocks_compare_original_and_final_bindings_and_effective_layer_bytes() {
    let t = super::entities::staged();
    let (vfs, graph, _) = open(&t);
    let save = saved_blocks("w", &["one.lrent", "two.lrent", "retained.lrent"]);
    let mut noop = graph.unregister_layer("a", "one").unwrap();
    noop.then(noop.preview().unwrap().register_layer("a", "one").unwrap())
        .unwrap();
    let plans = [
        (
            "rename",
            graph.rename_layer("one", "Renamed").unwrap(),
            true,
            vec!["one.lrent"],
        ),
        (
            "entity name",
            graph
                .rename_entity(
                    "one",
                    2,
                    "Renamed",
                    registry::NameReferencePolicy::RejectIncoming,
                )
                .unwrap(),
            false,
            vec!["one.lrent"],
        ),
        (
            "transfer",
            graph.transfer_entity("one", 2, "two", 1).unwrap(),
            false,
            vec!["one.lrent", "two.lrent"],
        ),
        ("final noop", noop, false, vec![]),
    ];
    let original = [
        read(&t, "one.lrent"),
        read(&t, "two.lrent"),
        read(&t, "a.sec"),
    ];
    for (label, plan, loses_binding, changed_inputs) in plans {
        let report = plan.savegame_impact(&vfs, &save).unwrap();
        let block = &report.blocks[0];
        assert_eq!(block.before.exact_candidates.len(), 1, "{label}");
        assert_eq!(
            block.after.exact_candidates.is_empty(),
            loses_binding,
            "{label}"
        );
        assert_eq!(block.binding_changed, loses_binding, "{label}");
        let changed: Vec<_> = report
            .blocks
            .iter()
            .filter(|b| b.project_input_changed)
            .map(|b| b.filename.as_str())
            .collect();
        assert_eq!(changed, changed_inputs, "{label}");
        assert!(report.blocks[2].before.exact_candidates.is_empty());
        assert!(!report.blocks[2].binding_changed);
        assert!(!report.runtime_compatibility_checked && !report.savegame_migration_performed);
        if label == "final noop" {
            assert!(!report.registration_context_changed);
            assert!(report.changed_documents.is_empty());
        }
    }
    assert_eq!(
        [
            read(&t, "one.lrent"),
            read(&t, "two.lrent"),
            read(&t, "a.sec")
        ],
        original
    );
    assert!(!t.0.join("risen-mods/backup").exists());
}

#[test]
fn saved_blocks_report_registration_capture_selection_and_case_without_folding_keys() {
    let t = fixture(true);
    let (vfs, graph, _) = open(&t);
    let save = saved_blocks("w", &["one.lrent", "two.lrent", "ONE.lrent"]);
    let attach = graph.register_sector("w", "b", true, Some(false)).unwrap();
    let report = attach.savegame_impact(&vfs, &save).unwrap();
    let captured = &report.blocks[1];
    assert!(captured.before.exact_candidates.is_empty());
    assert_eq!(captured.after.exact_candidates.len(), 1);
    assert!(captured.binding_changed && !captured.project_input_changed);
    assert!(report.registration_context_changed);
    let case = &report.blocks[2];
    assert!(case.before.exact_candidates.is_empty());
    assert_eq!(case.before.case_variant_candidates.len(), 1);
    // SEC spelling One vs physical one is reported as uncertain, never erased.
    assert!(case.before.case_variant_candidates[0].filename_uncertain);
    assert_eq!(
        case.before.case_variant_candidates[0].filenames,
        vec!["One.lrent", "one.lrent"]
    );

    let mut selection = graph.unregister_sector("w", "a").unwrap();
    selection
        .then(
            selection
                .preview()
                .unwrap()
                .register_sector("w", "a", false, Some(false))
                .unwrap(),
        )
        .unwrap();
    let report = selection.savegame_impact(&vfs, &save).unwrap();
    assert!(report.registration_context_changed);
    assert!(
        report
            .blocks
            .iter()
            .all(|b| !b.binding_changed && !b.project_input_changed)
    );
    let none = saved_blocks("w", &[]);
    let report = attach.savegame_impact(&vfs, &none).unwrap();
    assert_eq!(report.project_layers_without_exact_block.len(), 2);
}

#[test]
fn saved_block_diagnostics_expose_missing_ambiguous_worlds_and_refuse_stale_baselines() {
    let t = fixture(false);
    t.write(&format!("{BASE}/elsewhere/one.lrent"), &layer());
    let (vfs, graph, _) = open(&t);
    let plan = graph.register_sector("w", "b", true, None).unwrap();
    let report = plan
        .savegame_impact(&vfs, &saved_blocks("w", &["one.lrent"]))
        .unwrap();
    assert!(!report.world_before.issues.is_empty());
    assert_eq!(report.blocks[0].before.exact_candidates.len(), 2);
    assert!(
        report.blocks[0]
            .before
            .exact_candidates
            .iter()
            .all(|c| c.filename_uncertain)
    );
    let report = plan
        .savegame_impact(&vfs, &saved_blocks("Absent", &["one.lrent"]))
        .unwrap();
    assert_eq!(report.world_before.resolution, Resolution::Missing);
    assert!(!report.world_after.issues.is_empty());
    t.write(
        &format!("{BASE}/elsewhere/w.wrl"),
        &world("other.wrldatasc"),
    );
    t.write(
        &format!("{BASE}/elsewhere/other.wrldatasc"),
        b"[Sector.List]\n",
    );
    let (vfs, graph, _) = open(&t);
    let plan = graph
        .register_sector(&format!("{BASE}/w.wrl"), "b", true, None)
        .unwrap();
    let report = plan
        .savegame_impact(&vfs, &saved_blocks("w", &["one.lrent"]))
        .unwrap();
    assert!(
        matches!(&report.world_before.resolution,Resolution::Ambiguous(paths) if paths.len()==2)
    );
    assert!(!report.world_before.issues.is_empty());
    let mut modified = Lrent::read(&read(&t, "one.lrent")).unwrap();
    modified.archive.intern("Changed after planning");
    t.write(&format!("{BASE}/one.lrent"), &modified.write());
    assert!(
        plan.savegame_impact(&vfs, &saved_blocks("w", &[]))
            .unwrap_err()
            .contains("baseline changed")
    );
}
#[test]
fn sector_rename_requires_authoring_scope_and_restores_exactly() {
    let t = fixture(true);
    let original = [
        read(&t, "w.wrldatasc"),
        read(&t, "w_local.wrldatasc"),
        read(&t, "a.sec"),
    ];
    let (vfs, graph, refs) = open(&t);
    let edit = graph.rename_sector("a", "Renamed").unwrap();
    let impact = edit.compatibility(&refs).unwrap();
    assert!(!impact.existing_project_unchanged());
    assert_eq!(
        impact
            .documents
            .iter()
            .filter(|d| d.existed_before && d.effective_changed)
            .count(),
        2
    );
    assert!(impact
        .documents
        .iter()
        .any(|d| d.path.ends_with("/renamed.sec") && !d.existed_before && d.exists_after));
    assert!(impact.identities.is_empty());
    assert!(!impact.removed_registrations.is_empty());
    assert!(!impact.added_registrations.is_empty());
    let error = edit
        .save_with_policy(&vfs, &refs, PreserveExistingProject)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("PreserveExistingProject"), "{error}");
    assert!(!t.0.join("risen-mods/backup").exists());
    let reviewed = edit
        .save_with_policy(&vfs, &refs, OfflineAuthoring)
        .unwrap();
    let saved = reviewed.plan.apply().unwrap();
    transactions::restore_documents(saved.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(
        [
            read(&t, "w.wrldatasc"),
            read(&t, "w_local.wrldatasc"),
            read(&t, "a.sec")
        ],
        original
    );
}

#[test]
fn identity_report_pairs_nested_transfers_and_ignores_index_shifts() {
    let t = super::entities::staged();
    let (vfs, graph, refs) = open(&t);
    let edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
    let report = edit.compatibility(&refs).unwrap();
    assert_eq!(report.identities.len(), 2);
    for change in &report.identities {
        assert!([[12; 16], [13; 16]].contains(&change.target.guid));
        assert_eq!(change.before.len(), 1);
        assert_eq!(change.after.len(), 1);
        assert!(change.before[0].document.ends_with("/one.lrent"));
        assert!(change.after[0].document.ends_with("/two.lrent"));
        assert_eq!(change.before[0].name, change.after[0].name);
    }
    assert!(edit
        .save_with_policy(&vfs, &refs, PreserveExistingProject)
        .is_err());
    let deleted = graph
        .delete_entity("one", 2)
        .unwrap()
        .compatibility(&refs)
        .unwrap();
    assert_eq!(deleted.identities.len(), 2); // Other/Unrelated move indices, keeping identities.
    assert!(deleted.identities.iter().all(|c| c.after.is_empty()));
}

#[test]
fn report_uses_original_baseline_for_sequential_rename_and_delete() {
    let t = super::entities::staged();
    let (_, graph, refs) = open(&t);
    let mut edit = graph.delete_entity("one", 1).unwrap();
    let next = edit
        .preview()
        .unwrap()
        .rename_entity(
            "one",
            1,
            "RenamedOther",
            registry::NameReferencePolicy::RejectIncoming,
        )
        .unwrap();
    edit.then(next).unwrap();
    let report = edit.compatibility(&refs).unwrap();
    assert_eq!(report.identities.len(), 4);
    let renamed = report
        .identities
        .iter()
        .find(|c| c.target.guid == [14; 16])
        .unwrap();
    assert_eq!(renamed.before[0].name, "Other");
    assert_eq!(renamed.after[0].name, "RenamedOther");
    assert!(!report.identities.iter().any(|c| c.target.guid == [15; 16]));
}

#[test]
fn sequential_edits_restoring_original_bytes_have_no_effective_impact() {
    let t = fixture(false);
    let (_, graph, refs) = open(&t);
    let mut edit = graph.unregister_layer("a", "one").unwrap();
    let next = edit.preview().unwrap().register_layer("a", "one").unwrap();
    edit.then(next).unwrap();
    let report = edit.compatibility(&refs).unwrap();
    report.require(PreserveExistingProject).unwrap();
    assert!(report.documents.is_empty());
    assert!(report.identities.is_empty());
    assert!(report.removed_registrations.is_empty());
    assert!(report.added_registrations.is_empty());
}

#[test]
fn new_world_and_sequential_edits_of_its_new_files_preserve_existing_project() {
    let t = super::creation::staged(false);
    let original = read(&t, "one.lrent");
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.create_world("Fresh", DONORS, None).unwrap();
    let next = edit
        .preview()
        .unwrap()
        .rename_sector("Fresh_Main", "Fresh_Renamed")
        .unwrap();
    edit.then(next).unwrap();
    let reviewed = edit
        .save_with_policy(&vfs, &refs, PreserveExistingProject)
        .unwrap();
    assert!(reviewed.report.existing_project_unchanged());
    assert!(reviewed.report.documents.iter().all(|d| !d.existed_before));
    let report = reviewed.plan.apply().unwrap();
    assert_eq!(read(&t, "one.lrent"), original);
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!t.0.join("data/common/projects/fresh").exists());
}

#[test]
fn policy_preserves_final_guard_against_project_edits_merged_in_either_order() {
    for policy_first in [false, true] {
        let t = super::creation::staged(false);
        let original = read(&t, "one.lrent");
        let (vfs, graph, refs) = open(&t);
        let guarded = graph
            .create_world("Fresh", DONORS, None)
            .unwrap()
            .save_with_policy(&vfs, &refs, PreserveExistingProject)
            .unwrap()
            .plan;
        let entry = vfs.find(BASE, "one.lrent").unwrap();
        let mut modified = Lrent::read(&original).unwrap();
        modified.archive.intern("Extra");
        let unreviewed = document::Target::mounted(&vfs, entry, &original)
            .unwrap()
            .plan_from(&original, modified.write(), None)
            .unwrap();
        let (mut combined, other) = if policy_first {
            (guarded, unreviewed)
        } else {
            (unreviewed, guarded)
        };
        combined.merge(other).unwrap();
        let error = combined.apply().err().unwrap().to_string();
        assert!(error.contains("combined registry assessment"), "{error}");
        assert_eq!(read(&t, "one.lrent"), original);
        assert!(!t.0.join("data/common/projects/fresh").exists());
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn removal_compares_revealed_pak_bytes_instead_of_physical_presence() {
    for identical in [false, true] {
        let t = fixture(false);
        let packed = layer();
        let mut loose = Lrent::read(&packed).unwrap();
        if !identical {
            loose.archive.intern("Unused");
        }
        let original = loose.write();
        t.write(&format!("{BASE}/two.lrent"), &original);
        t.write("data/common/projects.pak", &pak("two.lrent", &packed));
        let (vfs, graph, refs) = open(&t);
        let edit = graph.revert_override(&vfs, "two.lrent").unwrap();
        let impact = edit.compatibility(&refs).unwrap();
        assert_eq!(impact.existing_project_unchanged(), identical);
        assert!(impact.documents[0].removes_override);
        assert!(impact.documents[0].exists_after);
        let result = edit.save_with_policy(&vfs, &refs, PreserveExistingProject);
        if identical {
            let report = result.unwrap().plan.apply().unwrap();
            assert!(!t.0.join(format!("{BASE}/two.lrent")).exists());
            transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
            assert_eq!(read(&t, "two.lrent"), original);
        } else {
            assert!(result.is_err());
        }
    }
}

#[test]
fn bound_template_rewrites_are_existing_inputs_and_stale_reference_snapshots_refuse() {
    let t = super::entities::staged();
    t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
    let mut donor = populated([91; 16], "Template");
    super::names::name_ref(&mut donor, 0, "Moved_é");
    let path = "data/common/templates/reference.tple";
    t.write(path, &super::names::template(&donor));
    let (vfs, graph, refs) = open(&t);
    let edit = graph
        .rename_entity_with_templates("one", 2, "Renamed", &refs)
        .unwrap();
    let report = edit.compatibility(&refs).unwrap();
    assert!(report
        .documents
        .iter()
        .any(|d| d.path == path && d.existed_before && d.effective_changed));
    assert!(edit
        .save_with_policy(&vfs, &refs, PreserveExistingProject)
        .is_err());
    let mut changed = super::entities::nested();
    changed.archive.intern("New baseline");
    t.write(&format!("{BASE}/one.lrent"), &changed.write());
    let (_, _, stale) = open(&t);
    assert!(edit.compatibility(&stale).is_err());
}

/// Minimal PE image: one executable and one data section, raw data only.
fn script_module(data: &[&str], code: &[&str]) -> Vec<u8> {
    let blob = |items: &[&str]| -> Vec<u8> {
        let mut b = vec![0x90, 0];
        for s in items {
            b.extend_from_slice(s.as_bytes());
            b.push(0);
        }
        b
    };
    let (code, data) = (blob(code), blob(data));
    let mut pe = vec![0u8; 0x200];
    pe[..2].copy_from_slice(b"MZ");
    pe[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    pe[0x40..0x44].copy_from_slice(b"PE\0\0");
    pe[0x46..0x48].copy_from_slice(&2u16.to_le_bytes());
    pe[0x54..0x56].copy_from_slice(&0xf0u16.to_le_bytes());
    let table = 0x40 + 24 + 0xf0;
    let mut offset = pe.len();
    for (i, (bytes, flags)) in [(&code, 0x6000_0020u32), (&data, 0x4000_0040)].into_iter().enumerate() {
        let h = table + i * 40;
        pe[h + 16..h + 20].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
        pe[h + 20..h + 24].copy_from_slice(&(offset as u32).to_le_bytes());
        pe[h + 36..h + 40].copy_from_slice(&flags.to_le_bytes());
        offset += bytes.len();
    }
    pe.extend(code);
    pe.extend(data);
    pe
}

fn library(strings: &[&str]) -> Vec<u8> {
    risen_formats::archive::Archive {
        version: 1,
        body: vec![1, 2, 3],
        table_version: 1,
        strings: strings.iter().map(|s| s.to_string()).collect(),
    }
    .write()
}

/// Entities fixture with a script module naming "other" and a dialog library naming "Unrelated".
fn scripted() -> Temp {
    let t = super::entities::staged();
    t.write(
        "bin/mountlist_packed.ini",
        b"[Root]\nRootPath=..\nNoPhysical=false\n[Bin]\nscripts\n[Packed]\ndata/common/projects\ndata/compiled/library\n",
    );
    t.write("bin/scripts/Script_Test.dll", &script_module(&["other"], &["Child"]));
    t.write("data/compiled/library/compiled_infos.bin", &library(&["", "Unrelated"]));
    t.write("data/compiled/library/other.bin", b"not a compiled library");
    t
}

#[test]
fn script_literal_index_reads_data_sections_and_library_tables_only() {
    let mut names = ScriptNames::default();
    names
        .add("s.dll", SourceKind::ScriptModule, &script_module(&["Brogar", "Ash"], &["Code"]))
        .unwrap();
    names
        .add("i.bin", SourceKind::CompiledLibrary, &library(&["BROGAR", ""]))
        .unwrap();
    assert_eq!(names.mentions("brogar").len(), 2);
    assert_eq!(names.mentions("Ash")[0].path, "s.dll");
    assert!(names.mentions("Code").is_empty());
    assert!(names.mentions("").is_empty());
    assert!(names.mentions("Bro").is_empty());
    for (kind, bytes) in [
        (SourceKind::ScriptModule, b"MZ broken".to_vec()),
        (SourceKind::CompiledLibrary, b"GENOMFLE".to_vec()),
    ] {
        assert!(ScriptNames::default().add("bad", kind, &bytes).is_err());
    }
    let t = scripted();
    let vfs = GameVfs::open(&t.0).unwrap();
    let mounted = ScriptNames::mounted(&vfs).unwrap();
    assert_eq!(mounted.sources().len(), 2);
    assert_eq!(mounted.mentions("unrelated")[0].kind, SourceKind::CompiledLibrary);
}

#[test]
fn script_names_are_reported_for_rename_and_delete_and_refused_by_strict_policy() {
    let t = scripted();
    // A layer no world registers is not loaded: its "Other" must not mask the removal.
    t.write(&format!("{BASE}/unloaded.lrent"), &populated([40; 16], "Other").write());
    let original = read(&t, "one.lrent");
    let (vfs, graph, refs) = open(&t);
    let scripts = ScriptNames::mounted(&vfs).unwrap();
    let rename = graph
        .rename_entity("one", 4, "Renamed", registry::NameReferencePolicy::RejectIncoming)
        .unwrap();
    assert!(rename.compatibility(&refs).unwrap().script_names.is_empty());
    let mut report = rename.compatibility_with_scripts(&refs, &scripts).unwrap();
    assert_eq!(report.script_literal_sources.len(), 2);
    assert!(!report.script_dependencies_checked);
    assert_eq!(
        report.script_names,
        [registry::ScriptNameImpact {
            scope: format!("{BASE}/w.wrl").to_ascii_lowercase(),
            name: "Other".into(),
            before: 1,
            after: 0,
            sources: vec!["bin/scripts/Script_Test.dll".into()],
        }]
    );
    report.documents.clear(); // The script guard alone, without the document guard.
    let error = report.require(PreserveExistingProject).unwrap_err();
    assert!(error.contains("names used by scripts") && error.contains("Other (1→0)"), "{error}");
    report.require(OfflineAuthoring).unwrap();

    let delete = graph.delete_entity("one", 5).unwrap();
    let reviewed = delete.save_with_policy(&vfs, &refs, OfflineAuthoring).unwrap();
    let impact = &reviewed.report.script_names;
    assert_eq!(impact.len(), 1);
    assert_eq!((impact[0].name.as_str(), impact[0].after), ("Unrelated", 0));
    assert_eq!(impact[0].sources, ["data/compiled/library/compiled_infos.bin"]);
    let saved = reviewed.plan.apply().unwrap();
    transactions::restore_documents(saved.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), original);

    let transfer = graph.transfer_entity("one", 4, "two", 1).unwrap();
    let moved = transfer.compatibility_with_scripts(&refs, &scripts).unwrap();
    assert!(moved.script_names.is_empty()); // Same carrier count: no new resolution.
}

#[test]
fn unreadable_script_source_fails_closed_before_backup() {
    let t = scripted();
    t.write("bin/scripts/Broken.dll", b"MZ");
    let (vfs, graph, refs) = open(&t);
    let error = graph
        .delete_entity("one", 5)
        .unwrap()
        .save_with_policy(&vfs, &refs, OfflineAuthoring)
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("Broken.dll"), "{error}");
    assert!(!t.0.join("risen-mods/backup").exists());
}
