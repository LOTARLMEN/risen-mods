use super::*;
use risen_formats::references;

const DAMAGE: &str = "gCDamage_PS";
const DOOR: &str = "gCDoor_PS";
fn owner(class: Option<&str>) -> Lrent {
    let mut l = gameplay::base_owner(&["gCInteraction_PS"], "");
    let empty = intern(&mut l.archive.strings, "");
    l.context_mut().unwrap().entities[1].name = empty;
    l.context_mut().unwrap().hierarchy = vec![(0, 1), (0, 2), (0, 3), (-1, -1)];
    if let Some(class) = class {
        let fields: &[(&str, &str, Vec<u8>)] = if class == DAMAGE {
            &[
                (
                    "DamageType",
                    "bTPropertyContainer<enum gEDamageType>",
                    vec![1, 0, 0, 0, 0, 0],
                ),
                ("Agressor", "eCEntityProxy", vec![1, 0, 0]),
                ("DamageBonus", "long", vec![0; 4]),
                ("DamageAmount", "long", vec![0; 4]),
                ("DamageMultiplier", "float", 1f32.to_le_bytes().to_vec()),
                ("DamageScript", "eCScriptProxyScript", vec![1, 0, 0]),
            ]
        } else {
            &[(
                "Status",
                "bTPropertyContainer<enum gEDoorStatus>",
                vec![1, 0, 1, 0, 0, 0],
            )]
        };
        let props = fields
            .iter()
            .map(|(n, t, v)| prop(&mut l.archive.strings, n, t, v.clone()))
            .collect();
        let version = if class == DAMAGE { 78 } else { 1 };
        let object = object(
            &mut l.archive.strings,
            class,
            version,
            ClassData::Raw(version.to_le_bytes().to_vec()),
            props,
        );
        l.context_mut().unwrap().entities[1]
            .property_sets
            .push(EntityPropertySet {
                unknown: version,
                magic: 0xDEADC0DE,
                object,
            });
    }
    l
}
fn set(l: &mut Lrent, class: &str, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let o = &mut l.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == class)
        .unwrap()
        .object;
    o.body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == name)
        .unwrap()
        .set_typed(&mut strings, &value, None)
        .unwrap();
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
fn damage_replacement_preserves_bindings_peers_and_legacy_input_without_mutating_on_refusal() {
    let game = ReferenceGame::new();
    let l = owner(Some(DAMAGE));
    let path = game.write("owner", &l);
    let mut source = l.clone();
    set(&mut source, DAMAGE, "DamageAmount", Value::Integer(200));
    let p = plan(&l, &[Edit::Replace(donor(&source, DAMAGE))], &game).unwrap();
    assert!(p.report().bounds.is_none());
    assert_eq!(p.after_bytes(), source.write());
    let vfs = GameVfs::open(&game.0).unwrap();
    p.save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), source.write());
    game.write("owner", &l);
    for (field, value) in [
        (
            "DamageType",
            Value::Enum {
                name: "gEDamageType".into(),
                value: 1,
            },
        ),
        (
            "DamageScript",
            Value::StringProxy(Some("DoSwordDamage".into())),
        ),
        ("DamageAmount", Value::Integer(201)),
        ("DamageBonus", Value::Integer(1)),
        ("DamageMultiplier", Value::Float(2.0)),
        ("Agressor", Value::EntityProxy(Some(l.entities()[1].id))),
    ] {
        let mut bad = l.clone();
        set(&mut bad, DAMAGE, field, value);
        assert!(
            plan(&l, &[Edit::Replace(donor(&bad, DAMAGE))], &game).is_err(),
            "{field}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
    }
    let mut legacy = l.clone();
    let strings = legacy.strings().to_vec();
    let s = legacy.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == DAMAGE)
        .unwrap();
    s.unknown = 77;
    let b = s.object.body.as_mut().unwrap();
    b.class_version = 77;
    b.data = ClassData::Raw(vec![77, 0]);
    b.props
        .list
        .retain(|p| strings[p.name.0 as usize] != "DamageMultiplier");
    game.write("owner", &legacy);
    assert!(
        plan(&legacy, &[Edit::Replace(donor(&legacy, DAMAGE))], &game)
            .unwrap_err()
            .contains("current property list")
    );
    let p = plan(&legacy, &[Edit::Replace(donor(&source, DAMAGE))], &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    assert!(
        ps::plan_layer(
            &l,
            1,
            &[Edit::Replace(donor(&source, DAMAGE))],
            &mut Assets::default()
        )
        .unwrap_err()
        .contains("snapshot")
    );
}

#[test]
fn damage_door_neutral_layer_and_template_add_remove_saves_preserve_all_unrelated_bytes() {
    for class in [DAMAGE, DOOR] {
        for is_template in [false, true] {
            let game = ReferenceGame::new();
            let mut l = owner(None);
            // Neither profile manufactures geometry; relevance0 Damage needs no save flag.
            l.context_mut().unwrap().entities[1].unknown_b3 = 0;
            if class == DAMAGE {
                l.context_mut().unwrap().entities[1].save_game_relevant = Some(0);
            }
            let source = donor(&owner(Some(class)), class);
            if is_template {
                let mut t = template(&l);
                if class == DAMAGE {
                    t.entities[1].flags[4] = 0;
                }
                let original = t.clone();
                let path = game.0.join("data/common/templates/owner.tple");
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, t.write()).unwrap();
                for edits in [vec![Edit::Add(source)], vec![Edit::Remove(class.into())]] {
                    let vfs = GameVfs::open(&game.0).unwrap();
                    let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
                    let p = ps::plan_template_with_name_dependencies(
                        &t,
                        &edits,
                        &mut Assets::default(),
                        &refs,
                        "data/common/templates/owner.tple",
                    )
                    .unwrap();
                    assert!(p.report().bounds.is_none());
                    p.save_plan(&Target::file(&vfs, &path, &t.write()), None)
                        .unwrap()
                        .apply()
                        .unwrap();
                    p.apply_template(&mut t).unwrap();
                    assert_eq!(std::fs::read(&path).unwrap(), t.write());
                }
                t.archive.strings.truncate(original.strings().len());
                assert_eq!(t.write(), original.write());
            } else {
                let original = l.clone();
                let path = game.write("owner", &l);
                for edits in [vec![Edit::Add(source)], vec![Edit::Remove(class.into())]] {
                    let p = plan(&l, &edits, &game).unwrap();
                    assert!(p.report().bounds.is_none());
                    let vfs = GameVfs::open(&game.0).unwrap();
                    p.save_plan(&Target::file(&vfs, &path, &l.write()), None)
                        .unwrap()
                        .apply()
                        .unwrap();
                    p.apply_layer(&mut l).unwrap();
                    assert_eq!(std::fs::read(&path).unwrap(), l.write());
                }
                l.archive.strings.truncate(original.strings().len());
                assert_eq!(l.write(), original.write());
            }
        }
    }
}

#[test]
fn door_status_change_is_confined_to_unnamed_scriptless_metadata_and_relevance2_additions() {
    let game = ReferenceGame::new();
    let l = owner(Some(DOOR));
    let mut source = l.clone();
    set(
        &mut source,
        DOOR,
        "Status",
        Value::Enum {
            name: "gEDoorStatus".into(),
            value: 0,
        },
    );
    game.write("owner", &l);
    assert_eq!(
        plan(&l, &[Edit::Replace(donor(&source, DOOR))], &game)
            .unwrap()
            .after_bytes(),
        source.write()
    );
    for mode in ["named", "script", "physics", "unsaved", "hierarchy"] {
        let mut target = if mode == "unsaved" {
            owner(None)
        } else {
            l.clone()
        };
        match mode {
            "named" => {
                let name = intern(&mut target.archive.strings, "QuestDoor");
                target.context_mut().unwrap().entities[1].name = name;
            }
            "script" => set(
                &mut target,
                "gCInteraction_PS",
                "TouchScript",
                Value::StringProxy(Some("QuestTouch".into())),
            ),
            "physics" => {
                let o = object(
                    &mut target.archive.strings,
                    "eCRigidBody_PS",
                    1,
                    ClassData::Raw(vec![1, 0]),
                    vec![],
                );
                target.context_mut().unwrap().entities[1]
                    .property_sets
                    .push(EntityPropertySet {
                        unknown: 1,
                        magic: 0xDEADC0DE,
                        object: o,
                    });
            }
            "hierarchy" => {
                target.context_mut().unwrap().hierarchy = vec![(0, 3), (3, 1), (0, 2), (-1, -1)]
            }
            _ => target.context_mut().unwrap().entities[1].save_game_relevant = Some(0),
        }
        game.write("owner", &target);
        let edit = if mode == "unsaved" {
            Edit::Add(donor(&l, DOOR))
        } else {
            Edit::Replace(donor(&source, DOOR))
        };
        assert!(plan(&target, &[edit], &game).is_err(), "{mode}");
    }
    // Physical status changes are refused even if the donor enum is valid.
    // A neutral no-op stays exact; removal of an open runtime-like value refuses.
    game.write("owner", &source);
    assert!(
        plan(&source, &[Edit::Remove(DOOR.into())], &game)
            .unwrap_err()
            .contains("neutral authored")
    );
    assert_eq!(
        plan(&source, &[Edit::Replace(donor(&source, DOOR))], &game)
            .unwrap()
            .after_bytes(),
        source.write()
    );
}

#[test]
fn damage_door_staged_saves_and_merged_incoming_links_use_final_graph_and_refuse_atomically() {
    for class in [DAMAGE, DOOR] {
        let game = ReferenceGame::new();
        let l = owner(None);
        let path = game.write("owner", &l);
        let p = plan(&l, &[Edit::Add(donor(&owner(Some(class)), class))], &game).unwrap();
        let vfs = GameVfs::open(&game.0).unwrap();
        let out = game.0.join("risen-mods/build/staged/owner.lrent");
        p.save_plan(&Target::file(&vfs, &path, &l.write()), Some(&out))
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), p.after_bytes());
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        let l = owner(Some(class));
        game.write("owner", &l);
        let other = owner(None);
        let other_path = game.write("other", &other);
        let p = plan(&l, &[Edit::Remove(class.into())], &game).unwrap();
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
    }
}
