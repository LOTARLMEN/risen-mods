use super::*;
use risen_formats::{property_sets::script_routine as sr, references};
const CLASS: &str = "gCScriptRoutine_PS";

/// Stock-shaped values for `fields`; `routine` = None writes an absent proxy.
fn routine_set(l: &mut Lrent, fields: &[(&str, &str)], routine: Option<&str>) -> PropertyObject {
    let s = &mut l.archive.strings;
    let empty = intern(s, "").0.to_le_bytes().to_vec();
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "eCScriptProxyScript" => match routine {
                    Some(r) => [vec![1, 0, 1], intern(s, r).0.to_le_bytes().to_vec()].concat(),
                    None => vec![1, 0, 0],
                },
                "bCString" => empty.clone(),
                "bool" => vec![0],
                "float" | "long" => vec![0; 4],
                "eCEntityProxy" | "bTPropertyContainer<bool>" => vec![1, 0, 0],
                _ => vec![1, 0, 2, 0, 0, 0],
            };
            prop(s, name, ty, value)
        })
        .collect();
    object(s, CLASS, 1, ClassData::Raw(sr::CLASS_DATA.to_vec()), list)
}
fn sets(objects: Vec<PropertyObject>) -> Vec<EntityPropertySet> {
    objects
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version as _,
            object,
            magic: 0xDEADC0DE,
        })
        .collect()
}
fn owner_with(fields: &[(&str, &str)], routine: Option<&str>) -> Lrent {
    let mut l = layer(&[]);
    let set = routine_set(&mut l, fields, routine);
    // This is an opaque-free peer fixture, not an actor construction claim.
    let npc = object(
        &mut l.archive.strings,
        "gCNPC_PS",
        1,
        ClassData::Raw(vec![]),
        vec![],
    );
    l.context_mut().unwrap().entities[1].property_sets = sets(vec![set, npc]);
    l
}
fn owner() -> Lrent {
    owner_with(sr::CURRENT_FIELDS, Some("ContinueRoutine"))
}
/// Copy of `l` whose Routine names `routine`, all other values stock.
fn with(l: &Lrent, routine: Option<&str>) -> Lrent {
    let mut l = l.clone();
    let fields = sr::CURRENT_FIELDS;
    let set = routine_set(&mut l, fields, routine);
    l.context_mut().unwrap().entities[1].property_sets[0].object = set;
    l
}
fn list_mut(l: &mut Lrent) -> &mut Vec<Property> {
    &mut l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        l,
        1,
        edits,
        &mut Assets::default(),
        &game.graph(),
        "data/common/projects/World/owner.lrent",
    )
}

#[test]
fn script_routine_plan_applies_the_narrow_rule_table() {
    let game = ReferenceGame::new();
    let l = owner();
    let path = game.write("owner", &l);
    let replace = |source: &Lrent| plan(&l, &[Edit::Replace(donor(source, CLASS))], &game);
    assert_eq!(replace(&l).unwrap().after_bytes(), l.write());
    for name in sr::ALLOWED_ROUTINES {
        let source = with(&l, Some(name));
        let p = replace(&source).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(p.after_bytes(), source.write());
        assert!(p.report().bounds.is_none());
    }
    // Other layouts are edited in place: same list, only Routine differs.
    for fields in [
        sr::FIELDS_NO_END_ATTACK,
        sr::FIELDS_NO_ROUTINE_CHANGED,
        sr::FIELDS_ROUTINE_CHANGED_CONTAINER,
    ] {
        let older = owner_with(fields, Some("ContinueRoutine"));
        game.write("owner", &older);
        let mut source = older.clone();
        let set = routine_set(&mut source, fields, Some("Rtn_Sara"));
        source.context_mut().unwrap().entities[1].property_sets[0].object = set;
        let p = plan(&older, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
        assert_eq!(p.after_bytes(), source.write());
    }
    // The stock unregistered Rtn_Titan may be replaced by an allowed name.
    let titan = with(&l, Some("Rtn_Titan"));
    game.write("owner", &titan);
    let source = with(&titan, Some("Rtn_Titan_01"));
    let p = plan(&titan, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    game.write("owner", &l);

    for (routine, expected) in [
        (Some("Rtn_Titan"), "registered Rtn_*"),
        (Some("GetXPNext"), "registered Rtn_*"),
        (Some("rtn_player"), "registered Rtn_*"),
        (Some(" Rtn_Player"), "registered Rtn_*"),
        (Some(""), "neither filled nor cleared"),
        (None, "neither filled nor cleared"),
    ] {
        let err = replace(&with(&l, routine)).unwrap_err();
        assert!(err.contains(expected), "{routine:?}: {err}");
    }
    let absent = owner_with(sr::CURRENT_FIELDS, None);
    game.write("owner", &absent);
    let err = plan(
        &absent,
        &[Edit::Replace(donor(
            &with(&absent, Some("Rtn_Player")),
            CLASS,
        ))],
        &game,
    )
    .unwrap_err();
    assert!(err.contains("neither filled nor cleared"), "{err}");
    game.write("owner", &l);
    // Runtime AI state stays byte-exact, also next to an allowed Routine change.
    for (index, value, expected) in [
        (2, 1.0f32.to_le_bytes().to_vec(), "TaskTime"),
        (8, vec![1], "LockAIResult"),
        (13, vec![1, 0, 0, 0, 0, 0], "AniState"),
    ] {
        let mut source = with(&l, Some("Rtn_Player"));
        list_mut(&mut source)[index].value = value;
        let err = replace(&source).unwrap_err();
        assert!(
            err.contains(expected) && err.contains("runtime AI state"),
            "{err}"
        );
    }
    let mut shorter = with(&l, Some("Rtn_Player"));
    list_mut(&mut shorter).remove(20);
    assert!(replace(&shorter).unwrap_err().contains("property list"));
    // Legacy layouts stay as they are.
    let legacy = owner_with(sr::LEGACY_ACTION_FIELDS, Some("ContinueRoutine"));
    game.write("owner", &legacy);
    let mut source = legacy.clone();
    let set = routine_set(&mut source, sr::LEGACY_ACTION_FIELDS, Some("Rtn_Player"));
    source.context_mut().unwrap().entities[1].property_sets[0].object = set;
    let err = plan(&legacy, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap_err();
    assert!(err.contains("legacy"), "{err}");
    game.write("owner", &l);
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn script_routine_plan_refuses_wrappers_owners_presence_mixed_edits_and_missing_snapshot() {
    let game = ReferenceGame::new();
    let l = owner();
    let path = game.write("owner", &l);
    let d = donor(&with(&l, Some("Rtn_Player")), CLASS);
    assert!(
        ps::plan_layer(&l, 1, &[Edit::Replace(d.clone())], &mut Assets::default())
            .unwrap_err()
            .contains("snapshot")
    );
    let mut wrapped = with(&l, Some("Rtn_Player"));
    wrapped.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(plan(&l, &[Edit::Replace(donor(&wrapped, CLASS))], &game)
        .unwrap_err()
        .contains("wrapper/header"));
    for (edits, expected) in [
        (
            vec![Edit::Remove(CLASS.into())],
            "adding/removing ScriptRoutine",
        ),
        (vec![Edit::Add(d.clone())], "adding/removing ScriptRoutine"),
        (
            vec![Edit::Replace(d.clone()), Edit::Remove("gCNPC_PS".into())],
            "cannot be mixed",
        ),
    ] {
        let err = plan(&l, &edits, &game).unwrap_err();
        assert!(err.contains(expected), "{err}");
    }
    // R1: the owner must be an NPC; Item owners and unreviewed peers are refused.
    for (class, expected) in [
        ("gCItem_PS", "NPC owner without Item"),
        ("Unreviewed_PS", "not reviewed"),
        ("gCNavigation_PS", "NPC owner"),
    ] {
        let mut no_npc = l.clone();
        let class_ref = intern(&mut no_npc.archive.strings, class);
        no_npc.context_mut().unwrap().entities[1].property_sets[1]
            .object
            .body
            .as_mut()
            .unwrap()
            .class = class_ref;
        game.write("owner", &no_npc);
        let err = plan(&no_npc, &[Edit::Replace(d.clone())], &game).unwrap_err();
        assert!(err.contains(expected), "{class}: {err}");
    }
    game.write("owner", &l);
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn script_routine_self_derived_donor_keeps_duplicate_string_indices() {
    let game = ReferenceGame::new();
    let mut l = owner();
    // Duplicate names and string values are legal; only the Routine proxy may change.
    let name = StrRef(l.archive.strings.len() as u16);
    l.archive.strings.push("TaskTime".into());
    let empty = StrRef(l.archive.strings.len() as u16);
    l.archive.strings.push(String::new());
    list_mut(&mut l)[2].name = name;
    list_mut(&mut l)[15].value = empty.0.to_le_bytes().to_vec();
    game.write("owner", &l);
    let mut source = l.clone();
    let target = intern(&mut source.archive.strings, "Rtn_Player");
    list_mut(&mut source)[0].value = [vec![1, 0, 1], target.0.to_le_bytes().to_vec()].concat();
    let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
}

#[test]
fn script_routine_layer_and_template_changes_save_and_restore() {
    for is_template in [false, true] {
        let game = ReferenceGame::new();
        let l = owner();
        let source = with(&l, Some("Rtn_Player"));
        let (p, before, path) = if is_template {
            let t = template(&l);
            let path = game.0.join("data/common/templates/owner.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let d = Donor::from_template(&template(&source), 1, CLASS).unwrap();
            assert!(
                ps::plan_template(&t, &[Edit::Replace(d.clone())], &mut Assets::default())
                    .unwrap_err()
                    .contains("snapshot")
            );
            let p = ps::plan_template_with_name_dependencies(
                &t,
                &[Edit::Replace(d)],
                &mut Assets::default(),
                &refs,
                "data/common/templates/owner.tple",
            )
            .unwrap();
            assert_eq!(p.after_bytes(), template(&source).write());
            (p, t.write(), path)
        } else {
            let path = game.write("owner", &l);
            let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        let vfs = GameVfs::open(&game.0).unwrap();
        for out in [
            Some(game.0.join(if is_template {
                "risen-mods/build/staged/routine.tple"
            } else {
                "risen-mods/build/staged/routine.lrent"
            })),
            None,
        ] {
            let saved = p
                .save_plan(&Target::file(&vfs, &path, &before), out.as_deref())
                .unwrap()
                .apply()
                .unwrap();
            assert_eq!(
                std::fs::read(out.as_ref().unwrap_or(&path)).unwrap(),
                p.after_bytes()
            );
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before);
            if let Some(out) = out {
                assert!(!out.exists());
            }
        }
    }
}
