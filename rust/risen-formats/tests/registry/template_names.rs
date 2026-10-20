use super::entities::{nested, staged};
use super::names::{name_ref, template};
use super::*;
use risen_formats::tple::Tple;
const TEMPLATE: &str = "data/common/templates/reference.tple";

fn setup() -> (Temp, Vec<u8>) {
    let t = staged();
    t.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n");
    let mut l = populated([91; 16], "Template");
    name_ref(&mut l, 0, "Moved_é");
    let slot = l.archive.intern("Moved_é");
    dependency(&mut l, "bCString", slot.0.to_le_bytes().to_vec());
    let bytes = template(&l);
    t.write(TEMPLATE, &bytes);
    (t, bytes)
}

#[test]
fn template_rewrite_and_layer_rename_share_transaction_and_exact_restore() {
    for packed in [false, true] {
        let (t, original) = setup();
        let archived = if packed {
            std::fs::remove_file(t.0.join(TEMPLATE)).unwrap();
            let bytes = pak("reference.tple", &original);
            t.write("data/common/templates.pak", &bytes);
            Some(bytes)
        } else {
            None
        };
        let (vfs, graph, refs) = open(&t);
        let edit = graph
            .rename_entity_with_templates("one", 2, "New_é", &refs)
            .unwrap();
        assert_eq!(edit.changes().len(), 2);
        let changed = Tple::read(&edit.changes()[TEMPLATE]).unwrap();
        let old = Tple::read(&original).unwrap();
        assert_eq!(&changed.strings()[..old.strings().len()], old.strings());
        assert_eq!(changed.entities[0].name, old.entities[0].name);
        assert_eq!(changed.entities[0].id, old.entities[0].id);
        assert_eq!(
            changed.entities[0].sets[1]
                .object
                .body
                .as_ref()
                .unwrap()
                .props
                .list[0]
                .value,
            old.entities[0].sets[1]
                .object
                .body
                .as_ref()
                .unwrap()
                .props
                .list[0]
                .value
        );
        let preview = edit.preview_references(&refs).unwrap();
        assert_eq!(preview.name_references()[0].name, "New_é");
        assert!(
            matches!(preview.resolve_name("New_é"), references::Resolution::Unique(n) if n.key.guid == [12;16])
        );
        let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
        let (_, _, final_refs) = open(&t);
        assert_eq!(final_refs.name_references()[0].name, "New_é");
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(read(&t, "one.lrent"), nested().write());
        if let Some(bytes) = archived {
            assert!(!t.0.join(TEMPLATE).exists());
            assert_eq!(
                std::fs::read(t.0.join("data/common/templates.pak")).unwrap(),
                bytes
            );
            let fresh = GameVfs::open(&t.0).unwrap();
            assert_eq!(
                fresh
                    .read(fresh.find("data/common/templates", TEMPLATE).unwrap())
                    .unwrap(),
                original
            );
        } else {
            assert_eq!(std::fs::read(t.0.join(TEMPLATE)).unwrap(), original);
        }
    }
}

#[test]
fn template_rename_chain_transfer_and_merge_preserve_final_targets() {
    let (t, original) = setup();
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph
        .rename_entity_with_templates("one", 2, "First", &refs)
        .unwrap();
    // A registry-only sequential edit keeps the bound template changes.
    edit.then(
        edit.preview()
            .unwrap()
            .reparent_entity("one", 2, 0)
            .unwrap(),
    )
    .unwrap();
    let preview_refs = edit.preview_references(&refs).unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .rename_entity_with_templates("one", 2, "Final", &preview_refs)
            .unwrap(),
    )
    .unwrap();
    edit.then(
        edit.preview()
            .unwrap()
            .transfer_entity("one", 2, "two", 1)
            .unwrap(),
    )
    .unwrap();
    let report = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let (_, _, after) = open(&t);
    assert_eq!(after.name_references()[0].name, "Final");
    assert!(
        matches!(after.resolve_name("Final"), references::Resolution::Unique(n) if n.key.guid == [12;16] && n.document.ends_with("two.lrent"))
    );
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(std::fs::read(t.0.join(TEMPLATE)).unwrap(), original);
    for reverse in [false, true] {
        let rename = graph
            .rename_entity_with_templates("one", 2, "New", &refs)
            .unwrap();
        let other = graph
            .rename_entity(
                "two",
                1,
                "Independent",
                risen_formats::registry::NameReferencePolicy::RewriteLayers,
            )
            .unwrap();
        let (mut combined, remaining) = if reverse {
            (other, rename)
        } else {
            (rename, other)
        };
        combined.merge(remaining).unwrap();
        let report = combined.save(&vfs, &refs).unwrap().apply().unwrap();
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    }
}

#[test]
fn template_snapshot_mismatch_and_composition_fail_atomically() {
    let (t, _) = setup();
    let (_, graph, refs) = open(&t);
    let mut edit = graph
        .rename_entity_with_templates("one", 2, "First", &refs)
        .unwrap();
    let before = edit.changes().clone();
    // Different layer preview but stale template graph cannot be combined.
    let preview = edit.preview().unwrap();
    assert!(
        preview
            .rename_entity_with_templates("one", 2, "Final", &refs)
            .is_err()
    );
    let mut altered = populated([91; 16], "Template");
    name_ref(&mut altered, 0, "First");
    t.write(TEMPLATE, &template(&altered));
    let (_, _, other_refs) = open(&t);
    let next = preview
        .rename_entity_with_templates("one", 2, "Final", &{
            // Construct the correct layer preview with a wrong template baseline.
            let mut builder = references::Builder::new();
            for node in preview.files().filter(|n| n.kind == FileKind::Layer) {
                let bytes = before
                    .get(&node.path)
                    .cloned()
                    .unwrap_or_else(|| read(&t, node.path.rsplit('/').next().unwrap()));
                builder
                    .add_layer(&node.path, &Lrent::read(&bytes).unwrap())
                    .unwrap();
            }
            builder
                .add_template(TEMPLATE, &Tple::read(&template(&altered)).unwrap())
                .unwrap();
            builder.finish()
        })
        .unwrap();
    assert!(edit.then(next).is_err());
    assert_eq!(edit.changes(), &before);
    assert!(edit.preview_references(&other_refs).is_err());
    assert!(edit.save(&GameVfs::open(&t.0).unwrap(), &refs).is_err());
}

#[test]
fn stale_templates_unknown_payloads_overflow_and_unassessed_merge_refuse_before_backup() {
    for mode in 0..5 {
        let (t, original) = setup();
        let (vfs, graph, refs) = open(&t);
        let edit = graph
            .rename_entity_with_templates("one", 2, "New", &refs)
            .unwrap();
        let mut plan = edit.save(&vfs, &refs).unwrap();
        match mode {
            0 => {
                let mut changed = Tple::read(&original).unwrap();
                changed.entities[0].data_changed += 1;
                t.write(TEMPLATE, &changed.write());
            }
            1 => {
                t.write(
                    "data/common/templates/new.tple",
                    &template(&populated([92; 16], "New")),
                );
            }
            2 => {
                let mut changed = Tple::read(&original).unwrap();
                changed.archive.strings.resize(65536, "Padding".into());
                t.write(TEMPLATE, &changed.write());
                let (_, graph, refs) = open(&t);
                assert!(
                    graph
                        .rename_entity_with_templates("one", 2, "New", &refs)
                        .is_err()
                );
            }
            3 => {
                let mut l = populated([93; 16], "Unknown");
                dependency(&mut l, "UnknownLayout", vec![1, 2, 3]);
                t.write("data/common/templates/unknown.tple", &template(&l));
                let (vfs, graph, refs) = open(&t);
                assert!(
                    graph
                        .rename_entity_with_templates("one", 2, "New", &refs)
                        .unwrap()
                        .save(&vfs, &refs)
                        .is_err()
                );
            }
            _ => {
                let extra = document::Plan::write(
                    &t.0,
                    &t.0.join("data/common/templates/extra.tple"),
                    None,
                    template(&populated([94; 16], "Extra")),
                    true,
                )
                .unwrap();
                plan.merge(extra).unwrap();
            }
        }
        assert!(plan.apply().is_err(), "mode {mode}");
        assert!(!t.0.join("risen-mods/backup").exists());
        assert_eq!(read(&t, "one.lrent"), nested().write());
    }
}

#[test]
fn rename_back_retains_append_only_tables_and_conflicting_merges_are_atomic() {
    let (t, original) = setup();
    let (_, graph, refs) = open(&t);
    let mut edit = graph
        .rename_entity_with_templates("one", 2, "First", &refs)
        .unwrap();
    let before = edit.changes().clone();
    assert!(
        edit.merge(
            graph
                .rename_entity_with_templates("one", 2, "Different", &refs)
                .unwrap()
        )
        .is_err()
    );
    assert_eq!(edit.changes(), &before);
    edit.then(
        edit.preview()
            .unwrap()
            .rename_entity_with_templates(
                "one",
                2,
                "Moved_é",
                &edit.preview_references(&refs).unwrap(),
            )
            .unwrap(),
    )
    .unwrap();
    // Unused appended strings remain, while existing string slots are retained.
    let after = edit.preview_references(&refs).unwrap();
    assert_eq!(after.name_references()[0].name, "Moved_é");
    let report = edit
        .save(&GameVfs::open(&t.0).unwrap(), &refs)
        .unwrap()
        .apply()
        .unwrap();
    transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(std::fs::read(t.0.join(TEMPLATE)).unwrap(), original);
}
