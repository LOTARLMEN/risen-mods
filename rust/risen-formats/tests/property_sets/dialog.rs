use super::*;
use risen_formats::{property_sets::dialog, references};

const CLASS: &str = "gCDialog_PS";
fn dialog_set(strings: &mut Vec<String>) -> EntityPropertySet {
    let list = [
        "EndDialogTimestamp",
        "SaleModifier",
        "PurchaseModifier",
        "TradeEnabled",
        "TeachEnabled",
        "TeachSkills",
        "TalkedToPlayer",
        "PartyEnabled",
        "MobEnabled",
        "SlaveryEnabled",
        "PickedPocket",
    ]
    .into_iter()
    .map(|name| {
        let (ty, raw) = match name {
            "EndDialogTimestamp" => ("float", 0f32.to_le_bytes().to_vec()),
            "SaleModifier" | "PurchaseModifier" => ("float", 1f32.to_le_bytes().to_vec()),
            "TeachSkills" => ("bTObjArray<class gCSkillRange>", vec![1, 0, 0, 0, 0]),
            _ => ("bool", vec![0]),
        };
        prop(strings, name, ty, raw)
    })
    .collect();
    EntityPropertySet {
        unknown: 1,
        magic: 0xDEADC0DE,
        object: object(strings, CLASS, 1, ClassData::Raw(vec![1, 0]), list),
    }
}
fn owner(has_dialog: bool, actor: bool) -> Lrent {
    let mut l = gameplay::base_owner(&["gCInteraction_PS"], "");
    let empty = intern(&mut l.archive.strings, "");
    l.context_mut().unwrap().entities[1].name = empty;
    if has_dialog {
        let s = dialog_set(&mut l.archive.strings);
        l.context_mut().unwrap().entities[1].property_sets.push(s);
    }
    if actor {
        let n = object(
            &mut l.archive.strings,
            "gCNPC_PS",
            80,
            ClassData::Raw(vec![80, 0]),
            vec![],
        );
        let i = object(
            &mut l.archive.strings,
            "gCInventory_PS",
            212,
            ClassData::Raw(vec![212, 0, 2, 0, 1, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0]),
            vec![],
        );
        for (version, o) in [(80, n), (212, i)] {
            l.context_mut().unwrap().entities[1]
                .property_sets
                .push(EntityPropertySet {
                    unknown: version,
                    magic: 0xDEADC0DE,
                    object: o,
                });
        }
    }
    l
}
fn set(l: &mut Lrent, class: &str, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let p = l.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == class)
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == name)
        .unwrap();
    p.set_typed(&mut strings, &value, None).unwrap();
    l.archive.strings = strings;
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    let vfs = GameVfs::open(&game.0).unwrap();
    let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    ps::plan_layer_with_name_dependencies(
        l,
        1,
        edits,
        &mut Assets::default(),
        &refs,
        "data/common/projects/World/owner.lrent",
    )
}

#[test]
fn dialog_replacement_preserves_actor_peers_and_rejects_capability_binding_changes() {
    let game = ReferenceGame::new();
    let l = owner(true, true);
    let path = game.write("owner", &l);
    let mut source = owner(true, false);
    set(&mut source, CLASS, "SaleModifier", Value::Float(0.3));
    set(&mut source, CLASS, "TeachEnabled", Value::Bool(true));
    let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert!(p.report().bounds.is_none());
    let vfs = GameVfs::open(&game.0).unwrap();
    p.save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap()
        .apply()
        .unwrap();
    let mut expected = l.clone();
    set(&mut expected, CLASS, "SaleModifier", Value::Float(0.3));
    set(&mut expected, CLASS, "TeachEnabled", Value::Bool(true));
    assert_eq!(std::fs::read(&path).unwrap(), expected.write());
    game.write("owner", &l);
    set(&mut source, CLASS, "PartyEnabled", Value::Bool(true));
    assert!(
        plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game)
            .unwrap_err()
            .contains("bindings")
    );
    assert!(
        plan(&l, &[Edit::Remove(CLASS.into())], &game)
            .unwrap_err()
            .contains("character peer")
    );
    let plain = owner(true, false);
    game.write("owner", &plain);
    set(&mut source, CLASS, "PartyEnabled", Value::Bool(false));
    assert!(
        plan(&plain, &[Edit::Replace(donor(&source, CLASS))], &game)
            .unwrap_err()
            .contains("gCNPC_PS")
    );
}

#[test]
fn dialog_unnamed_scriptless_layer_and_template_save_cycles_preserve_envelopes_and_bounds() {
    for is_template in [false, true] {
        let game = ReferenceGame::new();
        let mut l = owner(false, false);
        l.context_mut().unwrap().entities[1].unknown_b3 = 0;
        let source = donor(&owner(true, false), CLASS);
        if is_template {
            let t = template(&l);
            let path = game.0.join("data/common/templates/dialog.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let mut changed = t.clone();
            for edits in [vec![Edit::Add(source)], vec![Edit::Remove(CLASS.into())]] {
                let vfs = GameVfs::open(&game.0).unwrap();
                let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
                let p = ps::plan_template_with_name_dependencies(
                    &changed,
                    &edits,
                    &mut Assets::default(),
                    &refs,
                    "data/common/templates/dialog.tple",
                )
                .unwrap();
                assert!(p.report().bounds.is_none());
                p.save_plan(&Target::file(&vfs, &path, &changed.write()), None)
                    .unwrap()
                    .apply()
                    .unwrap();
                p.apply_template(&mut changed).unwrap();
            }
            changed.archive.strings.truncate(t.strings().len());
            assert_eq!(changed.write(), t.write());
        } else {
            let path = game.write("owner", &l);
            let mut changed = l.clone();
            for edits in [vec![Edit::Add(source)], vec![Edit::Remove(CLASS.into())]] {
                let p = plan(&changed, &edits, &game).unwrap();
                assert!(p.report().bounds.is_none());
                let vfs = GameVfs::open(&game.0).unwrap();
                p.save_plan(&Target::file(&vfs, &path, &changed.write()), None)
                    .unwrap()
                    .apply()
                    .unwrap();
                p.apply_layer(&mut changed).unwrap();
                assert_eq!(changed.entities()[1].unknown_b3, 0);
            }
            changed.archive.strings.truncate(l.strings().len());
            assert_eq!(changed.write(), l.write());
        }
    }
}

#[test]
fn dialog_presence_refuses_actors_names_scripts_bad_save_flags_and_unmounted_changes() {
    let game = ReferenceGame::new();
    let source = donor(&owner(true, false), CLASS);
    for mode in ["actor", "name", "script", "unsaved", "missing"] {
        let mut l = owner(false, mode == "actor");
        let expected = match mode {
            "actor" => "character peer",
            "name" => {
                let name = intern(&mut l.archive.strings, "QuestOwner");
                l.context_mut().unwrap().entities[1].name = name;
                "named owner"
            }
            "script" => {
                set(
                    &mut l,
                    "gCInteraction_PS",
                    "TouchScript",
                    Value::StringProxy(Some("QuestTouch".into())),
                );
                "scriptless"
            }
            "unsaved" => {
                l.context_mut().unwrap().entities[1].save_game_relevant = Some(0);
                "save-relevant"
            }
            _ => {
                let strings = l.strings().to_vec();
                l.context_mut().unwrap().entities[1]
                    .property_sets
                    .retain(|s| s.object.class(&strings) != "gCInteraction_PS");
                "gCInteraction_PS"
            }
        };
        game.write("owner", &l);
        assert!(
            plan(&l, &[Edit::Add(source.clone())], &game)
                .unwrap_err()
                .contains(expected),
            "{mode}"
        );
    }
    let l = owner(false, false);
    assert!(
        ps::plan_layer(&l, 1, &[Edit::Add(source)], &mut Assets::default())
            .unwrap_err()
            .contains("snapshot")
    );
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn dialog_removal_blocks_a_late_incoming_reference_before_any_write_or_backup() {
    let game = ReferenceGame::new();
    let l = owner(true, false);
    let path = game.write("owner", &l);
    let other = owner(false, false);
    let other_path = game.write("other", &other);
    let p = plan(&l, &[Edit::Remove(CLASS.into())], &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let mut save = p
        .save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap();
    let mut changed = other.clone();
    set(
        &mut changed,
        "gCInteraction_PS",
        "Owner",
        Value::EntityProxy(Some(l.entities()[1].id)),
    );
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &other_path,
            Some(other.write()),
            changed.write(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        save.apply()
            .unwrap_err()
            .to_string()
            .contains("block the class removal")
    );
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert_eq!(std::fs::read(&other_path).unwrap(), other.write());
    assert!(!game.0.join("risen-mods/backup").exists());
    dialog::check_dialog_schema(
        &l.entities()[1]
            .property_sets
            .iter()
            .find(|s| s.object.class(l.strings()) == CLASS)
            .unwrap()
            .object,
        l.strings(),
    )
    .unwrap();
}

#[test]
fn dialog_staged_additions_check_the_output_as_the_virtual_source_without_installing_it() {
    let game = ReferenceGame::new();
    let l = owner(false, false);
    let path = game.write("owner", &l);
    let p = plan(&l, &[Edit::Add(donor(&owner(true, false), CLASS))], &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let out = game.0.join("risen-mods/build/staged/owner.lrent");
    p.save_plan(&Target::file(&vfs, &path, &l.write()), Some(&out))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), p.after_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
    let t = template(&l);
    let path = game.0.join("data/common/templates/owner.tple");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, t.write()).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let p = ps::plan_template_with_name_dependencies(
        &t,
        &[Edit::Add(donor(&owner(true, false), CLASS))],
        &mut Assets::default(),
        &refs,
        "data/common/templates/owner.tple",
    )
    .unwrap();
    let out = game.0.join("risen-mods/build/staged/owner.tple");
    p.save_plan(&Target::file(&vfs, &path, &t.write()), Some(&out))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), p.after_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), t.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}
