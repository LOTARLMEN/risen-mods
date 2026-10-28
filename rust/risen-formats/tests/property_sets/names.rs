//! Included by property_sets.rs to reuse its independent format fixtures.
use super::*;

fn named(mut target: Lrent, name: &str) -> Lrent {
    let slot = intern(&mut target.archive.strings, name);
    target.context_mut().unwrap().entities[1].name = slot;
    target
}

fn source(form: &str, name: &str) -> Lrent {
    let mut source = layer(&["eCIlluminated_PS"]);
    let slot = intern(&mut source.archive.strings, name);
    let bytes = [vec![1, 0, 1], slot.0.to_le_bytes().to_vec()].concat();
    match form {
        "plain" => add_reference(&mut source, "Target", "eCEntityStringProxy", bytes),
        "array" => add_reference(
            &mut source,
            "Targets",
            "bTObjArray<class eCEntityStringProxy>",
            [vec![1], 1u32.to_le_bytes().to_vec(), bytes].concat(),
        ),
        "object" => {
            let p = prop(
                &mut source.archive.strings,
                "Target",
                "eCEntityStringProxy",
                bytes,
            );
            let mut payload = Writer::default();
            Properties {
                version: 201,
                list: vec![p],
            }
            .write(&mut payload);
            payload.u16(1);
            let mut wrapper = Writer::default();
            wrapper.u16(1);
            wrapper.u32(payload.buf.len() as u32);
            wrapper.bytes(&payload.buf);
            add_reference(&mut source, "Slot", "gCInteractionSlot", wrapper.buf);
        }
        "raw" => {
            let p = prop(
                &mut source.archive.strings,
                "Target",
                "eCEntityStringProxy",
                bytes,
            );
            let mut payload = Writer::default();
            Properties {
                version: 201,
                list: vec![p],
            }
            .write(&mut payload);
            payload.u16(1);
            let mut raw = Writer::default();
            raw.bytes(&[1, 0, 0, 0, 0]);
            raw.u32(1);
            raw.u16(1);
            raw.u32(payload.buf.len() as u32);
            raw.bytes(&payload.buf);
            raw.u16(2);
            raw.u8(0);
            let nested = object(
                &mut source.archive.strings,
                "gCInventory_PS",
                1,
                ClassData::Raw(raw.buf),
                vec![],
            );
            let mut array = Writer::default();
            array.u32(1);
            nested.write(&mut array);
            add_reference(
                &mut source,
                "Filters",
                "bTRefPropertyArray<class gCStateGraphEventFilter *>",
                array.buf,
            );
        }
        _ => unreachable!(),
    }
    source
}

#[test]
fn explicit_donor_names_cover_typed_array_object_and_nested_raw_sites_then_restore() {
    for form in ["plain", "array", "object", "raw"] {
        let game = ReferenceGame::new();
        let a = layer(&[]);
        let b = named(layer(&[]), "Named_é");
        let path = game.write("a", &a);
        game.write("b", &b);
        let source = source(form, "Named_é");
        let original = source.write();
        let edits = [Edit::Add(donor(&source, "eCIlluminated_PS"))];
        let graph = game.graph();
        assert!(
            ps::plan_layer_in_project(
                &a,
                1,
                &edits,
                &mut Assets::default(),
                &graph,
                "data/common/projects/World/a.lrent"
            )
            .is_err()
        );
        let plan = ps::plan_layer_with_name_dependencies(
            &a,
            1,
            &edits,
            &mut Assets::default(),
            &graph,
            "data/common/projects/World/a.lrent",
        )
        .unwrap();
        assert_eq!(
            plan.report().validated_name_references.get("Named_é"),
            Some(&entity_key(b.entities()[1].id))
        );
        assert_eq!(source.write(), original);
        assert_eq!(std::fs::read(&path).unwrap(), a.write());
        let vfs = GameVfs::open(&game.0).unwrap();
        let result = plan
            .save_plan(&Target::file(&vfs, &path, &a.write()), None)
            .unwrap()
            .apply()
            .unwrap();
        let final_refs = game.graph();
        assert_eq!(final_refs.name_references().len(), 1);
        assert_eq!(final_refs.name_references()[0].name, "Named_é");
        risen_formats::project::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), a.write());
    }
}

#[test]
fn donor_name_guards_assess_final_merged_transactions_in_both_orders() {
    for mode in [
        "rename",
        "replace_guid",
        "same_name",
        "duplicate_guid",
        "template_name",
        "stale",
        "unrelated",
    ] {
        for reverse in [false, true] {
            let game = ReferenceGame::new();
            let a = layer(&[]);
            let b = named(layer(&[]), "Target");
            let path = game.write("a", &a);
            let bpath = game.write("b", &b);
            let source = source("raw", "Target");
            let graph = game.graph();
            let plan = ps::plan_layer_with_name_dependencies(
                &a,
                1,
                &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
                &mut Assets::default(),
                &graph,
                "data/common/projects/World/a.lrent",
            )
            .unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let save = plan
                .save_plan(&Target::file(&vfs, &path, &a.write()), None)
                .unwrap();
            let other = match mode {
                "rename" | "replace_guid" | "unrelated" => {
                    let mut changed = b.clone();
                    match mode {
                        "rename" => {
                            changed = named(changed, "Different");
                        }
                        "replace_guid" => {
                            changed.context_mut().unwrap().entities[1].id.guid = new_guid();
                        }
                        _ => {
                            changed.context_mut().unwrap().entities[1].enabled ^= 1;
                        }
                    }
                    risen_formats::document::Plan::write(
                        &game.0,
                        &bpath,
                        Some(b.write()),
                        changed.write(),
                        false,
                    )
                    .unwrap()
                }
                "same_name" | "duplicate_guid" => {
                    let mut duplicate = named(
                        layer(&[]),
                        if mode == "same_name" {
                            "Target"
                        } else {
                            "Other"
                        },
                    );
                    if mode == "duplicate_guid" {
                        duplicate.context_mut().unwrap().entities[1].id = b.entities()[1].id;
                    }
                    risen_formats::document::Plan::write(
                        &game.0,
                        &game.0.join("data/common/projects/World/c.lrent"),
                        None,
                        duplicate.write(),
                        true,
                    )
                    .unwrap()
                }
                "template_name" => risen_formats::document::Plan::write(
                    &game.0,
                    &game.0.join("data/common/templates/c.tple"),
                    None,
                    template(&named(layer(&[]), "Target")).write(),
                    true,
                )
                .unwrap(),
                "stale" => {
                    game.write("b", &named(b.clone(), "Changed"));
                    risen_formats::document::Plan::write(
                        &game.0,
                        &game.0.join("data/common/projects/World/c.lrent"),
                        None,
                        layer(&[]).write(),
                        true,
                    )
                    .unwrap()
                }
                _ => unreachable!(),
            };
            let (mut combined, remaining) = if reverse {
                (other, save)
            } else {
                (save, other)
            };
            combined.merge(remaining).unwrap();
            let result = combined.apply();
            if mode == "unrelated" {
                let report = result.unwrap();
                risen_formats::project::restore_documents(report.backup.as_ref().unwrap(), false)
                    .unwrap();
            } else {
                assert!(result.is_err(), "{mode} reverse={reverse}");
                assert!(!game.0.join("risen-mods/backup").exists());
            }
            assert_eq!(std::fs::read(&path).unwrap(), a.write());
        }
    }
}

#[test]
fn missing_ambiguous_duplicate_identity_and_stale_owner_names_refuse_planning() {
    for mode in ["missing", "case", "ambiguous", "duplicate", "stale_owner"] {
        let game = ReferenceGame::new();
        let a = layer(&[]);
        let b = named(layer(&[]), "Target");
        game.write("a", &a);
        if mode != "missing" {
            game.write("b", &b);
        }
        if mode == "ambiguous" || mode == "duplicate" {
            let mut c = named(
                layer(&[]),
                if mode == "ambiguous" {
                    "Target"
                } else {
                    "Different"
                },
            );
            if mode == "duplicate" {
                c.context_mut().unwrap().entities[1].id = b.entities()[1].id;
            }
            game.write("c", &c);
        }
        let graph = game.graph();
        let source = source("plain", if mode == "case" { "target" } else { "Target" });
        let mut owner = a.clone();
        if mode == "stale_owner" {
            owner.context_mut().unwrap().entities[1].enabled ^= 1;
        }
        assert!(
            ps::plan_layer_with_name_dependencies(
                &owner,
                1,
                &[Edit::Add(donor(&source, "eCIlluminated_PS"))],
                &mut Assets::default(),
                &graph,
                "data/common/projects/World/a.lrent"
            )
            .is_err(),
            "{mode}"
        );
    }
}

#[test]
fn template_donor_names_preserve_target_namespace_and_guard_template_renames() {
    for change_target in [false, true] {
        let game = ReferenceGame::new();
        let a = template(&layer(&[]));
        let b = template(&named(layer(&[]), "TemplateTarget"));
        std::fs::create_dir_all(game.0.join("data/common/templates")).unwrap();
        let path = game.0.join("data/common/templates/a.tple");
        let bpath = game.0.join("data/common/templates/b.tple");
        std::fs::write(&path, a.write()).unwrap();
        std::fs::write(&bpath, b.write()).unwrap();
        let graph = game.graph();
        let source = source("object", "TemplateTarget");
        let edits = [Edit::Add(donor(&source, "eCIlluminated_PS"))];
        assert!(ps::plan_template(&a, &edits, &mut Assets::default()).is_err());
        let plan = ps::plan_template_with_name_dependencies(
            &a,
            &edits,
            &mut Assets::default(),
            &graph,
            "data/common/templates/a.tple",
        )
        .unwrap();
        assert_eq!(
            plan.report().validated_name_references["TemplateTarget"].namespace,
            risen_formats::references::Namespace::Template
        );
        let vfs = GameVfs::open(&game.0).unwrap();
        let mut save = plan
            .save_plan(&Target::file(&vfs, &path, &a.write()), None)
            .unwrap();
        if change_target {
            let mut changed = b.clone();
            changed.entities[1].name = changed.archive.intern("Different");
            save.merge(
                risen_formats::document::Plan::write(
                    &game.0,
                    &bpath,
                    Some(b.write()),
                    changed.write(),
                    false,
                )
                .unwrap(),
            )
            .unwrap();
            assert!(save.apply().is_err());
            assert_eq!(std::fs::read(path).unwrap(), a.write());
        } else {
            let report = save.apply().unwrap();
            risen_formats::project::restore_documents(report.backup.as_ref().unwrap(), false)
                .unwrap();
            assert_eq!(std::fs::read(path).unwrap(), a.write());
        }
    }
}

#[test]
fn empty_names_do_not_bind_and_donor_self_name_is_preserved_explicitly() {
    let game = ReferenceGame::new();
    let a = layer(&[]);
    let donor_source = named(source("plain", "Donor"), "Donor");
    game.write("a", &a);
    game.write("donor", &donor_source);
    let graph = game.graph();
    let plan = ps::plan_layer_with_name_dependencies(
        &a,
        1,
        &[Edit::Add(donor(&donor_source, "eCIlluminated_PS"))],
        &mut Assets::default(),
        &graph,
        "data/common/projects/World/a.lrent",
    )
    .unwrap();
    assert_eq!(
        plan.report().validated_name_references["Donor"],
        entity_key(donor_source.entities()[1].id)
    );
    assert_ne!(
        plan.report().validated_name_references["Donor"],
        entity_key(a.entities()[1].id)
    );
    let empty = source("raw", "");
    let plan = ps::plan_layer(
        &a,
        1,
        &[Edit::Add(donor(&empty, "eCIlluminated_PS"))],
        &mut Assets::default(),
    )
    .unwrap();
    assert!(plan.report().validated_name_references.is_empty());
}

#[test]
fn explicit_name_policy_cannot_bypass_nested_raw_guid_rebinding() {
    let game = ReferenceGame::new();
    let a = layer(&[]);
    let mut source = layer(&["eCIlluminated_PS"]);
    let party = intern(&mut source.archive.strings, "party");
    let raw = [
        3u16.to_le_bytes().to_vec(),
        party.0.to_le_bytes().to_vec(),
        vec![0],
        proxy_bytes(source.entities()[1].id),
    ]
    .concat();
    let nested = object(
        &mut source.archive.strings,
        "gCParty_PS",
        1,
        ClassData::Raw(raw),
        vec![],
    );
    let mut bytes = Writer::default();
    bytes.u32(1);
    nested.write(&mut bytes);
    add_reference(
        &mut source,
        "Nested",
        "bTRefPropertyArray<class gCStateGraphEventFilter *>",
        bytes.buf,
    );
    game.write("a", &a);
    game.write("donor", &source);
    let graph = game.graph();
    let before = source.write();
    let edits = [Edit::Add(donor(&source, "eCIlluminated_PS"))];
    let error = ps::plan_layer_with_name_dependencies(
        &a,
        1,
        &edits,
        &mut Assets::default(),
        &graph,
        "data/common/projects/World/a.lrent",
    )
    .unwrap_err();
    assert!(error.contains("raw donor GUID dependencies"), "{error}");
    assert_eq!(source.write(), before);
    assert_eq!(
        std::fs::read(game.0.join("data/common/projects/World/a.lrent")).unwrap(),
        a.write()
    );
}
