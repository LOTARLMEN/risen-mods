use super::*;
use risen_formats::{
    property_sets::{clock as cl, system_owner as so},
    references,
};
const CLASS: &str = so::CLOCK;
const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";

fn owner(peers: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let fields = so::CLOCK_FIELDS
        .iter()
        .map(|&(name, ty)| {
            let value = if ty == "float" {
                12f32.to_le_bytes().to_vec()
            } else {
                (if name == "Hour" { 12i32 } else { 0 })
                    .to_le_bytes()
                    .to_vec()
            };
            prop(s, name, ty, value)
        })
        .collect();
    let mut objects = vec![object(s, CLASS, 74, ClassData::Raw(vec![74, 0]), fields)];
    for peer in peers {
        let raw = if *peer == so::PERSISTENCE {
            vec![1, 0, 1, 0, 0, 0, 0]
        } else {
            vec![]
        };
        objects.push(object(s, peer, 1, ClassData::Raw(raw), vec![]));
    }
    let name = intern(s, "World_MCP");
    let e = &mut l.context_mut().unwrap().entities[1];
    e.name = name;
    e.property_sets = objects
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn change(l: &Lrent, field: &str, value: Value) -> Lrent {
    let mut l = l.clone();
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
    l
}
fn project(class: &str, data: &[u8], names: &[&str]) -> Vec<u8> {
    let mut strings = vec![class.into(), "EnabledOnStartup".into(), "bool".into()];
    strings.extend(names.iter().map(|s| s.to_string()));
    let props = if class == "gCSector" {
        vec![Property {
            name: StrRef(1),
            ty: StrRef(2),
            version: 30,
            value: vec![1],
        }]
    } else {
        vec![]
    };
    let root = object(
        &mut strings,
        class,
        200,
        ClassData::Raw(data.to_vec()),
        props,
    );
    let mut w = Writer::default();
    w.u32(0xD0DEFADE);
    root.write(&mut w);
    Archive {
        version: 1,
        body: w.buf,
        table_version: 1,
        strings,
    }
    .write()
}
fn sector(names: &[&str]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(200);
    w.u8(1);
    w.u32(names.len() as u32);
    w.u32(0xDEADBEEF);
    for i in 0..names.len() {
        w.u16(i as u16 + 3);
    }
    project("gCSector", &w.buf, names)
}
fn write(game: &ReferenceGame, path: &str, bytes: &[u8]) -> std::path::PathBuf {
    let p = game.0.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}
fn world(game: &ReferenceGame, name: &str) {
    write(
        game,
        &format!("data/common/projects/{name}/{name}.wrl"),
        &project(
            "gCWorld",
            &[200, 0, 3, 0],
            &[&format!(
                "#G3:/data/common/projects/{name}/{name}.wrldatasc"
            )],
        ),
    );
    write(
        game,
        &format!("data/common/projects/{name}/{name}.wrldatasc"),
        b"[Sector.List]\nSysDyn_Test=true\n",
    );
}
fn setup(l: &Lrent) -> ReferenceGame {
    let game = ReferenceGame::new();
    write(&game, SOURCE, &l.write());
    world(&game, "World");
    write(
        &game,
        "data/common/projects/World/SysDyn_Test.sec",
        &sector(&["SysDyn_Test"]),
    );
    game
}
fn refs(game: &ReferenceGame) -> references::Index {
    references::Index::from_vfs(&GameVfs::open(&game.0).unwrap(), "data/common/projects").unwrap()
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(l, 1, edits, &mut Assets::default(), &refs(game), SOURCE)
}
fn replace(l: &Lrent, donor: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(
        l,
        &[Edit::Replace(Donor::from_layer(donor, 1, CLASS)?)],
        game,
    )
}

#[test]
fn clock_replaces_initial_time_for_each_reviewed_world_owner_signature() {
    for peers in cl::PEER_SIGNATURES {
        let l = owner(peers);
        let game = setup(&l);
        assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
        for (name, v) in [("Hour", 23), ("Minute", 59), ("Second", 59)] {
            let d = change(&l, name, Value::Integer(v));
            let p = replace(&l, &d, &game).unwrap();
            assert_eq!(p.after_bytes(), d.write());
            assert!(p.report().bounds.is_none());
        }
        let d = change(
            &change(
                &change(&l, "Hour", Value::Integer(0)),
                "Minute",
                Value::Integer(30),
            ),
            "Second",
            Value::Integer(15),
        );
        assert_eq!(replace(&l, &d, &game).unwrap().after_bytes(), d.write());
        // Global World_MCP names are ambiguous in stock; uniqueness is scoped to the world.
        let other = owner(peers);
        world(&game, "Other");
        write(
            &game,
            "data/common/projects/Other/Other.wrldatasc",
            b"[Sector.List]\nSysDyn_Other=true\n",
        );
        write(
            &game,
            "data/common/projects/Other/SysDyn_Other.sec",
            &sector(&["SysDyn_Other"]),
        );
        write(
            &game,
            "data/common/projects/Other/SysDyn_Other.lrent",
            &other.write(),
        );
        assert_eq!(replace(&l, &d, &game).unwrap().after_bytes(), d.write());
    }
}
#[test]
fn clock_refuses_values_presence_wrappers_mixed_edits_and_unbound_owners() {
    let l = owner(cl::PEER_SIGNATURES[2]);
    let game = setup(&l);
    for (name, v, expected) in [
        ("Hour", 24, "Hour"),
        ("Minute", -1, "Minute"),
        ("Second", 60, "Second"),
        ("Year", 1, "frozen"),
    ] {
        assert!(
            replace(&l, &change(&l, name, Value::Integer(v)), &game)
                .unwrap_err()
                .contains(expected)
        );
    }
    assert!(
        replace(&l, &change(&l, "Factor", Value::Float(6.)), &game)
            .unwrap_err()
            .contains("frozen")
    );
    let mut d = l.clone();
    d.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(replace(&l, &d, &game).unwrap_err().contains("wrapper"));
    let donor = Donor::from_layer(&l, 1, CLASS).unwrap();
    for e in [Edit::Add(donor.clone()), Edit::Remove(CLASS.into())] {
        assert!(
            plan(&l, &[e], &game)
                .unwrap_err()
                .contains("adding/removing")
        );
    }
    assert!(
        plan(
            &l,
            &[
                Edit::Replace(donor.clone()),
                Edit::Remove("gCDamage_PS".into())
            ],
            &game
        )
        .unwrap_err()
        .contains("mixed")
    );
    assert!(
        ps::plan_layer(
            &l,
            1,
            &[Edit::Replace(donor.clone())],
            &mut Assets::default()
        )
        .unwrap_err()
        .contains("snapshot")
    );
    let t = template(&l);
    let d = Donor::from_template(&t, 1, CLASS).unwrap();
    assert!(
        ps::plan_template(&t, &[Edit::Replace(d)], &mut Assets::default())
            .unwrap_err()
            .contains("template")
    );
    let scoped = game.graph();
    assert!(
        ps::plan_layer_in_project(
            &l,
            1,
            &[Edit::Replace(donor)],
            &mut Assets::default(),
            &scoped,
            SOURCE
        )
        .unwrap_err()
        .contains("full mounted")
    );
    // Wrong name, missing registration, shared world and wrong peer signature each refuse.
    let mut named = l.clone();
    named.context_mut().unwrap().entities[1].name = StrRef(0);
    write(&game, SOURCE, &named.write());
    assert!(
        replace(&named, &named, &game)
            .unwrap_err()
            .contains("World_MCP")
    );
    write(&game, SOURCE, &l.write());
    let mut duplicate = l.clone();
    duplicate.context_mut().unwrap().entities[2].name =
        duplicate.context().unwrap().entities[1].name;
    write(&game, SOURCE, &duplicate.write());
    assert!(
        replace(&duplicate, &duplicate, &game)
            .unwrap_err()
            .contains("unique World_MCP")
    );
    write(&game, SOURCE, &l.write());
    write(
        &game,
        "data/common/projects/World/SysDyn_Test.sec",
        &sector(&[]),
    );
    assert!(
        replace(&l, &l, &game)
            .unwrap_err()
            .contains("not registered")
    );
    write(
        &game,
        "data/common/projects/World/SysDyn_Test.sec",
        &sector(&["SysDyn_Test"]),
    );
    world(&game, "Other");
    assert!(
        replace(&l, &l, &game)
            .unwrap_err()
            .contains("ambiguous/shared")
    );
    let bad = owner(&["gCDamage_PS"]);
    let badgame = setup(&bad);
    assert!(
        replace(&bad, &bad, &badgame)
            .unwrap_err()
            .contains("peer signature")
    );
    for class in [so::GAME_SCRIPT, so::PERSISTENCE] {
        assert!(
            plan(&l, &[Edit::Remove(class.into())], &game)
                .unwrap_err()
                .contains("not reviewed")
        );
    }
}
#[test]
fn clock_layer_saves_read_back_and_restore_with_world_guard() {
    let l = owner(cl::PEER_SIGNATURES[2]);
    let game = setup(&l);
    let d = change(&l, "Hour", Value::Integer(23));
    let p = replace(&l, &d, &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let path = game.0.join(SOURCE);
    for out in [
        Some(game.0.join("risen-mods/build/staged/clock.lrent")),
        None,
    ] {
        let saved = p
            .save_plan(&Target::file(&vfs, &path, &l.write()), out.as_deref())
            .unwrap()
            .apply()
            .unwrap();
        let bytes = std::fs::read(out.as_ref().unwrap_or(&path)).unwrap();
        assert_eq!(Lrent::read(&bytes).unwrap().write(), d.write());
        risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        if let Some(out) = out {
            assert!(!out.exists());
        }
    }
    // A stale registry is re-read, rather than trusted from the plan's cached binding.
    let sector_path = game.0.join("data/common/projects/World/SysDyn_Test.sec");
    std::fs::write(&sector_path, sector(&[])).unwrap();
    for out in [
        Some(game.0.join("risen-mods/build/staged/late-clock.lrent")),
        None,
    ] {
        let error = p
            .save_plan(&Target::file(&vfs, &path, &l.write()), out.as_deref())
            .unwrap()
            .apply()
            .unwrap_err()
            .to_string();
        assert!(error.contains("registry baseline"), "{error}");
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        if let Some(out) = out {
            assert!(!out.exists());
        }
    }
}

#[test]
fn clock_final_save_assesses_composed_registry_edits() {
    let l = owner(cl::PEER_SIGNATURES[2]);
    let game = setup(&l);
    let d = change(&l, "Hour", Value::Integer(23));
    let p = replace(&l, &d, &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let path = game.0.join(SOURCE);
    let list = game.0.join("data/common/projects/World/World.wrldatasc");
    let baseline = std::fs::read(&list).unwrap();
    let mut save = p
        .save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap();
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &list,
            Some(baseline.clone()),
            b"[Sector.List]\n".to_vec(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    let error = save.apply().unwrap_err().to_string();
    assert!(
        error.contains("gCClock_PS") && error.contains("not registered"),
        "{error}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert_eq!(std::fs::read(&list).unwrap(), baseline);
    assert!(!game.0.join("risen-mods/backup").exists());
    // A comment-only registry change keeps the semantic binding and is accepted atomically.
    let mut comments = b"; reviewed comment\n".to_vec();
    comments.extend(&baseline);
    let mut save = p
        .save_plan(&Target::file(&vfs, &path, &l.write()), None)
        .unwrap();
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &list,
            Some(baseline.clone()),
            comments.clone(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    let saved = save.apply().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), d.write());
    assert_eq!(std::fs::read(&list).unwrap(), comments);
    risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert_eq!(std::fs::read(&list).unwrap(), baseline);
}
