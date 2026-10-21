use super::*;
use risen_formats::script_refs::{ScriptNames, SourceKind};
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
