use super::*;
use risen_formats::{property_sets::character_movement as movement, references};
const CLASS: &str = "gCCharacterMovement_PS";
const REQUIRED: &[&str] = &[
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCRigidBody_PS",
    "gCNPC_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCInventory_PS",
    "gCInteraction_PS",
    "gCDamage_PS",
    "gCEffect_PS",
];
fn catalogue() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../data/character-movement-profiles-rev2045.json"
    ))
    .unwrap()
}
fn pair() -> (usize, usize) {
    let c = catalogue();
    let fields = c["fields"].as_array().unwrap();
    let profiles = c["profiles"].as_array().unwrap();
    for (a, x) in profiles.iter().enumerate() {
        for (b, y) in profiles.iter().enumerate().skip(a + 1) {
            if fields
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    !["ForwardSpeedMax", "StrafeSpeedMax", "BackwardSpeedMax"]
                        .contains(&n.as_str().unwrap())
                })
                .all(|(i, _)| x["values"][i] == y["values"][i])
            {
                return (a, b);
            }
        }
    }
    panic!("no distinct stock tuning pair")
}
fn movement_set(strings: &mut Vec<String>, profile: usize) -> EntityPropertySet {
    let c = catalogue();
    let list = c["fields"]
        .as_array()
        .unwrap()
        .iter()
        .zip(c["profiles"][profile]["values"].as_array().unwrap())
        .map(|(name, value)| {
            let hex = value.as_str().unwrap();
            let raw = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                .collect::<Vec<_>>();
            prop(
                strings,
                name.as_str().unwrap(),
                if raw.len() == 1 { "bool" } else { "float" },
                raw,
            )
        })
        .collect();
    EntityPropertySet {
        unknown: 79,
        magic: 0xDEADC0DE,
        object: object(strings, CLASS, 79, ClassData::Raw(vec![79, 0]), list),
    }
}
fn owner(profile: usize) -> Lrent {
    let mut l = layer(&[]);
    for &class in REQUIRED {
        // Minimal opaque-free serialized peers, not a loadable actor construction test.
        let o = object(
            &mut l.archive.strings,
            class,
            1,
            ClassData::Raw(vec![]),
            vec![],
        );
        l.context_mut().unwrap().entities[1]
            .property_sets
            .push(EntityPropertySet {
                unknown: 1,
                magic: 0xDEADC0DE,
                object: o,
            });
    }
    let m = movement_set(&mut l.archive.strings, profile);
    l.context_mut().unwrap().entities[1].property_sets.push(m);
    l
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
fn set(l: &mut Lrent, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let o = &mut l.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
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

#[test]
fn movement_complete_profiles_do_not_authorize_marginal_values_or_experimental_factors() {
    for i in 0..22 {
        let l = owner(i);
        movement::validate_character_movement_donor(
            l.entities()[1].property_set(l.strings(), CLASS).unwrap(),
            l.strings(),
        )
        .unwrap();
    }
    let (a, _) = pair();
    let mut l = owner(a);
    let before = l.write();
    let Value::Float(f) = l.entities()[1]
        .property_set(l.strings(), CLASS)
        .unwrap()
        .typed(l.strings(), "ForwardSpeedMax")
        .unwrap()
    else {
        panic!()
    };
    set(&mut l, "ForwardSpeedMax", Value::Float(f * 0.75));
    assert!(
        movement::validate_character_movement_donor(
            l.entities()[1].property_set(l.strings(), CLASS).unwrap(),
            l.strings()
        )
        .unwrap_err()
        .contains("complete authored")
    );
    assert_ne!(l.write(), before);
    // Readable signed zero also remains outside the exact fresh-state profiles.
    let mut l = owner(a);
    set(&mut l, "FallVelocity", Value::Float(-0.0));
    assert!(
        movement::validate_character_movement_donor(
            l.entities()[1].property_set(l.strings(), CLASS).unwrap(),
            l.strings()
        )
        .is_err()
    );
}

#[test]
fn movement_layer_and_template_replacement_saves_restore_exactly_and_require_snapshot() {
    let (a, b) = pair();
    for is_template in [false, true] {
        let game = ReferenceGame::new();
        let l = owner(a);
        let source = owner(b);
        // Give the donor the recipient identities/pool so only the selected set differs.
        let mut source = source;
        source.context_mut().unwrap().entities = l.context().unwrap().entities.clone();
        let m = movement_set(&mut source.archive.strings, b);
        let strings = source.strings().to_vec();
        *source.context_mut().unwrap().entities[1]
            .property_sets
            .iter_mut()
            .find(|s| s.object.class(&strings) == CLASS)
            .unwrap() = m;
        if !is_template {
            let path = game.write("owner", &l);
            assert_eq!(
                plan(&l, &[Edit::Replace(donor(&l, CLASS))], &game)
                    .unwrap()
                    .after_bytes(),
                l.write()
            );
            let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            assert!(p.report().bounds.is_none());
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
            let vfs = GameVfs::open(&game.0).unwrap();
            let saved = p
                .save_plan(&Target::file(&vfs, &path, &l.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), p.after_bytes());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), l.write());
        } else {
            let t = template(&l);
            let d = Donor::from_template(&template(&source), 1, CLASS).unwrap();
            let path = game.0.join("data/common/templates/owner.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let p = ps::plan_template_with_name_dependencies(
                &t,
                &[Edit::Replace(d.clone())],
                &mut Assets::default(),
                &refs,
                "data/common/templates/owner.tple",
            )
            .unwrap();
            assert_eq!(p.after_bytes(), template(&source).write());
            assert!(
                ps::plan_template(&t, &[Edit::Replace(d)], &mut Assets::default())
                    .unwrap_err()
                    .contains("snapshot")
            );
            let saved = p
                .save_plan(&Target::file(&vfs, &path, &t.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), p.after_bytes());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), t.write());
        }
    }
}

#[test]
fn movement_presence_changed_legacy_missing_peer_and_mixed_edits_refuse_without_writes() {
    let (a, b) = pair();
    let game = ReferenceGame::new();
    let l = owner(a);
    let path = game.write("owner", &l);
    let d = donor(&owner(b), CLASS);
    let mut wrapped = owner(b);
    let strings = wrapped.strings().to_vec();
    wrapped.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
        .unwrap()
        .magic ^= 1;
    assert!(
        plan(&l, &[Edit::Replace(donor(&wrapped, CLASS))], &game)
            .unwrap_err()
            .contains("wrapper/header")
    );
    assert!(
        plan(&l, &[Edit::Remove(CLASS.into())], &game)
            .unwrap_err()
            .contains("removing movement is refused")
    );
    assert!(
        plan(
            &l,
            &[Edit::Replace(d.clone()), Edit::Remove("gCDamage_PS".into())],
            &game
        )
        .unwrap_err()
        .contains("mixed")
    );
    for missing in [CLASS, "eCRigidBody_PS", "eCAnimation_PS"] {
        let mut stripped = l.clone();
        let strings = stripped.strings().to_vec();
        stripped.context_mut().unwrap().entities[1]
            .property_sets
            .retain(|s| s.object.class(&strings) != missing);
        game.write("owner", &stripped);
        let edit = if missing == CLASS {
            Edit::Add(d.clone())
        } else {
            Edit::Replace(d.clone())
        };
        let err = plan(&stripped, &[edit], &game).unwrap_err();
        // Every other actor peer is present, so the refusal is the presence policy itself.
        assert!(
            missing != CLASS || err.contains("adding movement is refused"),
            "{err}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), stripped.write());
    }
    let mut legacy = l.clone();
    let strings = legacy.strings().to_vec();
    let m = legacy.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
        .unwrap();
    m.object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .retain(|p| strings[p.name.0 as usize] != "LevitationModifier");
    game.write("owner", &legacy);
    assert!(
        plan(&legacy, &[Edit::Replace(d)], &game)
            .unwrap_err()
            .contains("missing-field upgrade")
    );
    assert_eq!(std::fs::read(&path).unwrap(), legacy.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn movement_legacy_upgrades_keep_existing_bytes_and_save_restore_both_formats() {
    let (a, b) = pair();
    for variant in ["levitation", "damping", "inertia"] {
        let missing_damping = variant != "levitation";
        for is_template in [false, true] {
            let game = ReferenceGame::new();
            let mut complete = owner(a);
            // Interned up front so both documents share one string table.
            let inertia = prop(
                &mut complete.archive.strings,
                "AniVelocityInertia",
                "float",
                5f32.to_le_bytes().to_vec(),
            );
            let mut legacy = complete.clone();
            let strings = legacy.strings().to_vec();
            let list = &mut legacy.context_mut().unwrap().entities[1]
                .property_sets
                .last_mut()
                .unwrap()
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list;
            list.retain(|p| {
                let name = strings[p.name.0 as usize].as_str();
                name != "LevitationModifier"
                    && !(missing_damping
                        && matches!(
                            name,
                            "FallXZDecceleration" | "FallXZDeccelerationWarmUpTime"
                        ))
            });
            if variant == "inertia" {
                let at = list
                    .iter()
                    .position(|p| strings[p.name.0 as usize] == "GroundSlopeTransInertia")
                    .unwrap();
                list.insert(at + 1, inertia);
                assert_eq!(
                    movement::check_character_movement_schema(
                        legacy.entities()[1]
                            .property_set(legacy.strings(), CLASS)
                            .unwrap(),
                        legacy.strings()
                    )
                    .unwrap(),
                    movement::MovementLayout::LegacyAnimationInertia
                );
            }
            let legacy_bytes = legacy.write();
            assert!(
                movement::validate_character_movement_donor(
                    legacy.entities()[1]
                        .property_set(legacy.strings(), CLASS)
                        .unwrap(),
                    legacy.strings()
                )
                .is_err()
            );
            if !is_template {
                let path = game.write("owner", &legacy);
                let p = plan(&legacy, &[Edit::Replace(donor(&complete, CLASS))], &game).unwrap();
                assert_eq!(p.after_bytes(), complete.write());
                assert!(p.report().bounds.is_none());
                // No simultaneous tuning edit, even to another complete approved profile.
                assert!(
                    plan(&legacy, &[Edit::Replace(donor(&owner(b), CLASS))], &game)
                        .unwrap_err()
                        .contains("existing fields")
                );
                let vfs = GameVfs::open(&game.0).unwrap();
                let saved = p
                    .save_plan(&Target::file(&vfs, &path, &legacy_bytes), None)
                    .unwrap()
                    .apply()
                    .unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), complete.write());
                risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), legacy_bytes);
            } else {
                let t = template(&legacy);
                let current = template(&complete);
                let path = game.0.join("data/common/templates/owner.tple");
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, t.write()).unwrap();
                let vfs = GameVfs::open(&game.0).unwrap();
                let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
                let p = ps::plan_template_with_name_dependencies(
                    &t,
                    &[Edit::Replace(
                        Donor::from_template(&current, 1, CLASS).unwrap(),
                    )],
                    &mut Assets::default(),
                    &refs,
                    "data/common/templates/owner.tple",
                )
                .unwrap();
                assert_eq!(p.after_bytes(), current.write());
                let saved = p
                    .save_plan(&Target::file(&vfs, &path, &t.write()), None)
                    .unwrap()
                    .apply()
                    .unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), current.write());
                risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
                assert_eq!(std::fs::read(&path).unwrap(), t.write());
            }
            assert_eq!(legacy.write(), legacy_bytes);
        }
    }
}

#[test]
fn movement_final_save_rejects_merged_creator_changes_atomically() {
    let (a, b) = pair();
    for mode in [
        "tuning",
        "peer-wrapper",
        "pose",
        "name",
        "hierarchy",
        "string",
    ] {
        let game = ReferenceGame::new();
        let mut l = owner(a);
        let mut creator = template(&l);
        for e in &mut creator.entities {
            e.id.guid = new_guid();
        }
        l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
            version: 1,
            id: Some(creator.entities[1].id),
        });
        let path = game.write("owner", &l);
        let creator_path = game.0.join("data/common/templates/creator.tple");
        std::fs::create_dir_all(creator_path.parent().unwrap()).unwrap();
        std::fs::write(&creator_path, creator.write()).unwrap();
        let p = plan(&l, &[Edit::Replace(donor(&owner(b), CLASS))], &game).unwrap();
        let vfs = GameVfs::open(&game.0).unwrap();
        let mut save = p
            .save_plan(&Target::file(&vfs, &path, &l.write()), None)
            .unwrap();
        let mut late = creator.clone();
        match mode {
            "tuning" => {
                late.entities[1]
                    .sets
                    .last_mut()
                    .unwrap()
                    .object
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[0]
                    .value = vec![0]
            }
            "peer-wrapper" => late.entities[1].sets[0].magic ^= 1,
            "pose" => late.entities[1].position[1] += 1.0,
            "name" => late.entities[1].name = intern(&mut late.archive.strings, "RenamedCreator"),
            "hierarchy" => late.hierarchy = vec![(-1, -1)],
            _ => late.archive.strings[0] = "ChangedStringMeaning".into(),
        }
        save.merge(
            risen_formats::document::Plan::write(
                &game.0,
                &creator_path,
                Some(creator.write()),
                late.write(),
                false,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(save.apply().is_err(), "{mode}");
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        assert_eq!(std::fs::read(&creator_path).unwrap(), creator.write());
        assert!(!game.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn movement_standalone_output_uses_guarded_virtual_source() {
    let (a, b) = pair();
    let game = ReferenceGame::new();
    let l = owner(a);
    let path = game.write("owner", &l);
    let p = plan(&l, &[Edit::Replace(donor(&owner(b), CLASS))], &game).unwrap();
    let out = game.0.join("risen-mods/build/staged/movement.lrent");
    let vfs = GameVfs::open(&game.0).unwrap();
    p.save_plan(&Target::file(&vfs, &path, &l.write()), Some(&out))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(std::fs::read(&out).unwrap(), p.after_bytes());
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
}
