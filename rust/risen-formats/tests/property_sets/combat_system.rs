use super::*;
use risen_formats::{document, references};
const CLASS: &str = "gCCombatSystem_PS";

fn library(human: bool) -> Vec<u8> {
    let mut strings = vec![String::new()];
    let mut w = Writer::default();
    w.bytes(b"V001");
    w.u8(1);
    w.u32(2);
    for title in [
        if human { "Human.xcs" } else { "Removed.xcs" },
        "Chicken.xcs",
    ] {
        w.bytes(&[0; 8]);
        w.u16(intern(&mut strings, title).0);
    }
    for ais in [&["Hard_Active", "Default_Passive"][..], &[][..]] {
        let mut data = Writer::default();
        data.u16(1);
        data.u32(0); // styles
        data.u32(0); // moves
        data.u32(ais.len() as u32);
        for ai in ais {
            let value = intern(&mut strings, ai).0.to_le_bytes().to_vec();
            let p = prop(&mut strings, "Name", "bCString", value);
            object(
                &mut strings,
                "gCCombatAIMelee",
                1,
                ClassData::Raw(vec![]),
                vec![p],
            )
            .write(&mut data);
        }
        object(
            &mut strings,
            "gCCombatSpecies",
            1,
            ClassData::Raw(data.buf),
            vec![],
        )
        .write(&mut w);
    }
    Archive {
        version: 1,
        body: w.buf,
        table_version: 1,
        strings,
    }
    .write()
}
fn game() -> ReferenceGame {
    let game = ReferenceGame::new();
    std::fs::write(game.0.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/library\n").unwrap();
    let path = game
        .0
        .join("data/compiled/library/compiled_combatspecies.bin");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, library(true)).unwrap();
    game
}
fn owner() -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let human = intern(s, "Human").0.to_le_bytes().to_vec();
    let empty = intern(s, "").0.to_le_bytes().to_vec();
    let list = vec![
        prop(s, "CombatSpecies", "bCString", human),
        prop(s, "ActiveFightAI", "bCString", empty.clone()),
        prop(s, "PassiveFightAI", "bCString", empty.clone()),
        prop(
            s,
            "FightAIMode",
            "bTPropertyContainer<enum gECombatFightAIMode>",
            vec![1, 0, 0, 0, 0, 0],
        ),
        prop(s, "ActiveAttacker", "eCEntityProxy", vec![1, 0, 0]),
        prop(s, "FightVoice", "bCString", empty),
    ];
    let combat = object(s, CLASS, 1, ClassData::Raw(vec![2, 0, 1]), list);
    // This is an opaque-free peer fixture, not an actor construction claim.
    let npc = object(s, "gCNPC_PS", 1, ClassData::Raw(vec![]), vec![]);
    l.context_mut().unwrap().entities[1].property_sets = [combat, npc]
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: 1,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn set(l: &mut Lrent, field: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == field)
        .unwrap()
        .set_typed(&mut strings, &value, None)
        .unwrap();
    l.archive.strings = strings;
}
fn changed(l: &Lrent) -> Lrent {
    let mut l = l.clone();
    set(&mut l, "ActiveFightAI", Value::String("Hard_Active".into()));
    l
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
fn combat_self_derived_donor_preserves_duplicate_prefix_string_indices() {
    let game = game();
    let mut l = owner();
    let duplicate = StrRef(l.archive.strings.len() as u16);
    l.archive.strings.push("FightVoice".into());
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[5]
        .name = duplicate;
    game.write("owner", &l);
    let source = changed(&l);
    let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    assert_eq!(
        l.entities()[1].property_sets[0]
            .object
            .body
            .as_ref()
            .unwrap()
            .props
            .list[5]
            .name,
        duplicate
    );
}

#[test]
fn combat_layer_and_template_changes_save_restore_and_need_a_mounted_snapshot() {
    for is_template in [false, true] {
        let game = game();
        let l = owner();
        let source = changed(&l);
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
            assert_eq!(
                plan(&l, &[Edit::Replace(donor(&l, CLASS))], &game)
                    .unwrap()
                    .after_bytes(),
                l.write()
            );
            assert!(
                ps::plan_layer(
                    &l,
                    1,
                    &[Edit::Replace(donor(&source, CLASS))],
                    &mut Assets::default()
                )
                .unwrap_err()
                .contains("snapshot")
            );
            let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        assert!(p.report().bounds.is_none());
        let vfs = GameVfs::open(&game.0).unwrap();
        for out in [
            Some(game.0.join(if is_template {
                "risen-mods/build/staged/combat.tple"
            } else {
                "risen-mods/build/staged/combat.lrent"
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

#[test]
fn combat_plan_refuses_bad_names_state_wrappers_owners_presence_and_mixed_edits() {
    let game = game();
    let l = owner();
    let path = game.write("owner", &l);
    for (field, value) in [
        ("CombatSpecies", Value::String("".into())),
        ("CombatSpecies", Value::String("Unknown".into())),
        ("ActiveFightAI", Value::String("Unknown".into())),
        ("PassiveFightAI", Value::String("Unknown".into())),
        ("FightVoice", Value::String("Voice".into())),
        (
            "FightAIMode",
            Value::Enum {
                name: "gECombatFightAIMode".into(),
                value: 1,
            },
        ),
        (
            "ActiveAttacker",
            Value::EntityProxy(Some(l.entities()[1].id)),
        ),
    ] {
        let mut source = l.clone();
        set(&mut source, field, value);
        assert!(
            plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).is_err(),
            "{field}"
        );
    }
    let mut wrapped = changed(&l);
    wrapped.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(
        plan(&l, &[Edit::Replace(donor(&wrapped, CLASS))], &game)
            .unwrap_err()
            .contains("wrapper/header")
    );
    let d = donor(&changed(&l), CLASS);
    for edits in [
        vec![Edit::Remove(CLASS.into())],
        vec![Edit::Add(d.clone())],
        vec![Edit::Replace(d.clone()), Edit::Remove("gCNPC_PS".into())],
    ] {
        assert!(plan(&l, &edits, &game).is_err());
    }
    for class in ["gCItem_PS", "Unreviewed_PS"] {
        let mut no_npc = l.clone();
        let class_ref = intern(&mut no_npc.archive.strings, class);
        no_npc.context_mut().unwrap().entities[1].property_sets[1]
            .object
            .body
            .as_mut()
            .unwrap()
            .class = class_ref;
        game.write("owner", &no_npc);
        assert!(plan(&no_npc, &[Edit::Replace(d.clone())], &game).is_err());
    }
    game.write("owner", &l);
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn combat_final_save_rechecks_library_and_document_scope_refuses_library_writes() {
    for composed in [false, true] {
        let game = game();
        let l = owner();
        let path = game.write("owner", &l);
        let p = plan(&l, &[Edit::Replace(donor(&changed(&l), CLASS))], &game).unwrap();
        let vfs = GameVfs::open(&game.0).unwrap();
        let save = p
            .save_plan(&Target::file(&vfs, &path, &l.write()), None)
            .unwrap();
        let lib = game
            .0
            .join("data/compiled/library/compiled_combatspecies.bin");
        if composed {
            assert!(
                document::Plan::write(&game.0, &lib, Some(library(true)), library(false), false)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("unsafe world-edit path")
            );
            assert_eq!(std::fs::read(&path).unwrap(), l.write());
            assert_eq!(std::fs::read(&lib).unwrap(), library(true));
            assert!(!game.0.join("risen-mods/backup").exists());
            continue;
        }
        std::fs::write(&lib, library(false)).unwrap();
        assert!(
            save.apply()
                .unwrap_err()
                .to_string()
                .contains("does not resolve")
        );
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        assert_eq!(std::fs::read(&lib).unwrap(), library(false));
        assert!(!game.0.join("risen-mods/backup").exists());
    }
}
