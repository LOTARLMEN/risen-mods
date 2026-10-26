use super::*;
use risen_formats::{property_sets::npc, references};

const CLASS: &str = "gCNPC_PS";
const FIELDS: &str = "Voice:bCString RoleDescription:bCString Gender:gEGender BraveryOverride:gEBraveryOverride Species:gESpecies AttitudeLock:gEAttitude LastPlayerCrime:gECrime LastPlayerComment:gEComment Reason:gEReason LastReason:gEReason LastPlayerAR:gEReason LastFightAgainstPlayer:gEFight LastFightTimestamp:float PlayerWeaponTimestamp:float LastDistToTarget:float DefeatedByPlayer:bool Ransacked:bool Discovered:bool CurrentTargetEntity:eCEntityProxy CurrentAttackerEntity:eCEntityProxy LastAttackerEntity:eCEntityProxy GuardPoint:eCEntityProxy GuardStatus:gEGuardStatus LastDistToGuardPoint:float AnimationBearing:bCString SpellTarget:eCEntityProxy DamageCalculationType:gEDamageCalculationType Guild:gEGuild Group:bCString EffectSpecies:bCString EffectMaterial:bCString";

fn npc_set(strings: &mut Vec<String>) -> EntityPropertySet {
    let list = FIELDS
        .split_whitespace()
        .map(|f| {
            let (name, ty) = f.split_once(':').unwrap();
            let raw = match ty {
                "bCString" => intern(strings, "").0.to_le_bytes().to_vec(),
                "float" => vec![0; 4],
                "bool" => vec![0],
                "eCEntityProxy" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            };
            let ty = if ty.starts_with("gE") {
                format!("bTPropertyContainer<enum {ty}>")
            } else {
                ty.into()
            };
            prop(strings, name, &ty, raw)
        })
        .collect();
    EntityPropertySet {
        unknown: 80,
        magic: 0xDEADC0DE,
        object: object(strings, CLASS, 80, ClassData::Raw(vec![80, 0]), list),
    }
}

fn inventory(strings: &mut Vec<String>) -> EntityPropertySet {
    let props = ["GeneratedPlunder", "GeneratedTrade"]
        .into_iter()
        .map(|name| prop(strings, name, "bool", vec![0]))
        .collect();
    EntityPropertySet {
        unknown: 212,
        magic: 0xDEADC0DE,
        object: object(
            strings,
            "gCInventory_PS",
            212,
            ClassData::Raw(vec![212, 0, 2, 0, 1, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0]),
            props,
        ),
    }
}

fn owner(has_npc: bool, actor: bool) -> Lrent {
    let mut l = gameplay::base_owner(&["gCInteraction_PS"], "");
    let empty = intern(&mut l.archive.strings, "");
    l.context_mut().unwrap().entities[1].name = empty;
    let inv = inventory(&mut l.archive.strings);
    l.context_mut().unwrap().entities[1].property_sets.push(inv);
    if has_npc {
        let n = npc_set(&mut l.archive.strings);
        l.context_mut().unwrap().entities[1].property_sets.push(n);
    }
    if actor {
        let o = object(
            &mut l.archive.strings,
            "gCCharacterMovement_PS",
            1,
            ClassData::Raw(vec![1, 0]),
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
    l
}
fn field(l: &mut Lrent, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let p = l.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == CLASS)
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
fn npc_replacement_keeps_actor_peers_appearance_pose_and_unrelated_bytes() {
    let game = ReferenceGame::new();
    let l = owner(true, true);
    game.write("owner", &l);
    let mut source = owner(true, false);
    field(
        &mut source,
        "BraveryOverride",
        Value::Enum {
            name: "gEBraveryOverride".into(),
            value: 1,
        },
    );
    let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert!(p.report().bounds.is_none());
    let mut changed = l.clone();
    p.apply_layer(&mut changed).unwrap();
    assert_ne!(changed.write(), l.write());
    let mut expected = l.clone();
    field(
        &mut expected,
        "BraveryOverride",
        Value::Enum {
            name: "gEBraveryOverride".into(),
            value: 1,
        },
    );
    assert_eq!(changed.write(), expected.write());
    field(&mut source, "Voice", Value::String("OtherVoice".into()));
    let error = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap_err();
    assert!(error.contains("appearance field Voice"), "{error}");
    let error = plan(&l, &[Edit::Remove(CLASS.into())], &game).unwrap_err();
    assert!(error.contains("character peer"), "{error}");
}

#[test]
fn npc_metadata_add_remove_cycles_need_save_envelope_and_mounted_isolated_unnamed_owner() {
    let game = ReferenceGame::new();
    let source = owner(true, false);
    for as_template in [false, true] {
        let l = owner(false, false);
        let source = donor(&source, CLASS);
        if as_template {
            let t = template(&l);
            let dir = game.0.join("data/common/templates");
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("npc.tple");
            std::fs::write(&path, t.write()).unwrap();
            let mut vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let p = ps::plan_template_with_name_dependencies(
                &t,
                &[Edit::Add(source)],
                &mut Assets::default(),
                &refs,
                "data/common/templates/npc.tple",
            )
            .unwrap();
            p.save_plan(&Target::file(&vfs, &path, &t.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            let mut t2 = Tple::read(&std::fs::read(&path).unwrap()).unwrap();
            vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let p = ps::plan_template_with_name_dependencies(
                &t2,
                &[Edit::Remove(CLASS.into())],
                &mut Assets::default(),
                &refs,
                "data/common/templates/npc.tple",
            )
            .unwrap();
            assert!(p.report().removed_npc);
            p.save_plan(&Target::file(&vfs, &path, &t2.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            p.apply_template(&mut t2).unwrap();
            t2.archive.strings.truncate(t.strings().len());
            assert_eq!(t2.write(), t.write());
            let mut bad = t.clone();
            bad.entities[1].flags[3] = 0;
            std::fs::write(&path, bad.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            assert!(
                ps::plan_template_with_name_dependencies(
                    &bad,
                    &[Edit::Add(donor(&owner(true, false), CLASS))],
                    &mut Assets::default(),
                    &refs,
                    "data/common/templates/npc.tple"
                )
                .is_err()
            );
        } else {
            let path = game.write("owner", &l);
            let p = plan(&l, &[Edit::Add(source)], &game).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            p.save_plan(&Target::file(&vfs, &path, &l.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            let mut changed = Lrent::read(&std::fs::read(&path).unwrap()).unwrap();
            let p = plan(&changed, &[Edit::Remove(CLASS.into())], &game).unwrap();
            assert!(p.report().removed_npc);
            let vfs = GameVfs::open(&game.0).unwrap();
            p.save_plan(&Target::file(&vfs, &path, &changed.write()), None)
                .unwrap()
                .apply()
                .unwrap();
            p.apply_layer(&mut changed).unwrap();
            changed.archive.strings.truncate(l.strings().len());
            assert_eq!(changed.write(), l.write());
            let mut bad = l.clone();
            bad.context_mut().unwrap().entities[1].save_game_relevant = Some(0);
            game.write("owner", &bad);
            assert!(
                plan(&bad, &[Edit::Add(donor(&owner(true, false), CLASS))], &game)
                    .unwrap_err()
                    .contains("save-relevant")
            );
        }
    }
}

#[test]
fn npc_removal_rejects_named_owners_and_late_incoming_links_atomically() {
    let game = ReferenceGame::new();
    let mut l = owner(true, false);
    let name = intern(&mut l.archive.strings, "QuestActor");
    l.context_mut().unwrap().entities[1].name = name;
    game.write("owner", &l);
    assert!(
        plan(&l, &[Edit::Remove(CLASS.into())], &game)
            .unwrap_err()
            .contains("named owner")
    );
    l.context_mut().unwrap().entities[1].name = intern(&mut l.archive.strings, "");
    let path = game.write("owner", &l);
    let other = gameplay::base_owner(&["gCInteraction_PS"], "");
    let other_path = game.write("other", &other);
    let p = plan(&l, &[Edit::Remove(CLASS.into())], &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let mut save = p
        .save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap();
    let mut referring = other.clone();
    let strings = referring.strings().to_vec();
    let target = l.entities()[1].id;
    referring.context_mut().unwrap().entities[1]
        .property_sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == "gCInteraction_PS")
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "Owner")
        .unwrap()
        .value = [
        vec![1, 0, 1],
        target.guid.to_vec(),
        target.extra.to_le_bytes().to_vec(),
    ]
    .concat();
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &other_path,
            Some(other.write()),
            referring.write(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    let error = save.apply().unwrap_err();
    assert!(
        error.to_string().contains("block the class removal"),
        "{error}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert_eq!(std::fs::read(&other_path).unwrap(), other.write());
    assert!(!game.0.join("risen-mods/backup").exists());
    // An actor cannot gain NPC around its retained character system, even with a fresh donor.
    let actor = owner(false, true);
    game.write("owner", &actor);
    assert!(
        plan(
            &actor,
            &[Edit::Add(donor(&owner(true, false), CLASS))],
            &game
        )
        .unwrap_err()
        .contains("character peer")
    );
    assert!(npc::validate_npc_donor(&donor_object(&l), l.strings()).is_ok());
}
fn donor_object(l: &Lrent) -> PropertyObject {
    l.entities()[1]
        .property_sets
        .iter()
        .find(|s| s.object.class(l.strings()) == CLASS)
        .unwrap()
        .object
        .clone()
}
