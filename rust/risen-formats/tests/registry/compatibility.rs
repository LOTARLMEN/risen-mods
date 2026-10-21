use super::*;
use risen_formats::registry::{
    CompatibilityPolicy::{OfflineAuthoring, PreserveExistingProject},
    WorldDonors,
};
const DONORS: WorldDonors<'static> = WorldDonors {
    world: "w",
    sector: "a",
    layer: "one",
};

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
