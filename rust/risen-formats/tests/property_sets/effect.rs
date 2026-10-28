use super::*;
use risen_formats::{property_sets::effect as e, references};
const CLASS: &str = e::CLASS;

fn library(titles: &[&str]) -> Vec<u8> {
    let mut strings = Vec::new();
    let mut w = Writer::default();
    w.bytes(b"V001\x01");
    w.u32(titles.len() as u32);
    for title in titles {
        w.bytes(&[0; 8]);
        w.u16(intern(&mut strings, title).0);
    }
    for _ in titles {
        object(
            &mut strings,
            "gCEffectCommandSequence2",
            1,
            ClassData::Raw(vec![1, 0]),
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
    let path = game.0.join("data/compiled/library/compiled_effects.bin");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, library(&["eff_old.xeff", "Eff_New.xeff"])).unwrap();
    game
}
fn owner_with(fields: &[(&str, &str)]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "bCString" => intern(s, if name == "Effect" { "eff_old" } else { "" })
                    .0
                    .to_le_bytes()
                    .to_vec(),
                "bool" => vec![u8::from(name == "Enabled")],
                "bCVector" => vec![0; 12],
                "bCRange1" => [40.0f32.to_le_bytes(), 15.0f32.to_le_bytes()].concat(),
                "eCScriptProxyScript" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            };
            prop(s, name, ty, value)
        })
        .collect();
    let o = object(s, CLASS, 1, ClassData::Raw(e::CLASS_DATA.to_vec()), list);
    let npc = object(s, "gCNPC_PS", 1, ClassData::Raw(vec![]), vec![]);
    l.context_mut().unwrap().entities[1].property_sets = [o, npc]
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: 1,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn owner() -> Lrent {
    owner_with(e::CURRENT_FIELDS)
}
fn set(l: &mut Lrent, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let p = l.context_mut().unwrap().entities[1].property_sets[0]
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
fn changed(l: &Lrent) -> Lrent {
    let mut source = l.clone();
    set(&mut source, "Effect", Value::String("EFF_NEW".into()));
    set(&mut source, "Offset", Value::Vector3([-5., 30., 2.]));
    set(&mut source, "Enabled", Value::Bool(false));
    source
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
fn replace(l: &Lrent, source: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(
        l,
        &[Edit::Replace(Donor::from_layer(source, 1, CLASS)?)],
        game,
    )
}

#[test]
fn effect_planners_apply_names_offset_enabled_and_preserve_frozen_bytes() {
    let game = game();
    let l = owner();
    let path = game.write("owner", &l);
    assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
    for field in ["Effect", "EffectMedium", "EffectHigh"] {
        for name in ["EFF_NEW", ""] {
            let mut source = l.clone();
            set(&mut source, field, Value::String(name.into()));
            assert_eq!(
                replace(&l, &source, &game).unwrap().after_bytes(),
                source.write()
            );
        }
    }
    let source = changed(&l);
    let p = replace(&l, &source, &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    assert!(p.report().bounds.is_none());
    // Metadata owners need not be NPCs; Item/Projectile are explicitly excluded.
    let mut metadata = l.clone();
    metadata.context_mut().unwrap().entities[1]
        .property_sets
        .pop();
    game.write("owner", &metadata);
    let source = changed(&metadata);
    assert_eq!(
        replace(&metadata, &source, &game).unwrap().after_bytes(),
        source.write()
    );
    // The two stock unresolved names may stay unchanged or be replaced, not become a new target.
    let mut unknown = l.clone();
    set(&mut unknown, "Effect", Value::String("eff_evn_fire".into()));
    game.write("owner", &unknown);
    let mut source = unknown.clone();
    set(&mut source, "Enabled", Value::Bool(false));
    assert_eq!(
        replace(&unknown, &source, &game).unwrap().after_bytes(),
        source.write()
    );
    assert!(replace(&unknown, &changed(&unknown), &game).is_ok());
    game.write("owner", &l);
    assert_eq!(std::fs::read(path).unwrap(), l.write());
}

#[test]
fn effect_plans_refuse_modes_ranges_legacy_names_owners_wrappers_and_presence() {
    let game = game();
    let l = owner();
    let path = game.write("owner", &l);
    for name in ["missing", " EFF_NEW", "eff_new ", "eff_new.xeff"] {
        let mut source = l.clone();
        set(&mut source, "EffectHigh", Value::String(name.into()));
        assert!(
            replace(&l, &source, &game)
                .unwrap_err()
                .contains("effect library")
        );
    }
    for (field, value, expected) in [
        ("Static", Value::Bool(true), "frozen"),
        (
            "LoopMode",
            Value::Enum {
                name: "gEEffectLoopMode".into(),
                value: 1,
            },
            "frozen",
        ),
        ("SecondsBetweenRepeats", Value::Range1([1., 5.]), "frozen"),
        ("RepeatProbability", Value::Range1([1., 1.]), "frozen"),
        ("MaxNumRepeats", Value::Range1([0., 5.]), "frozen"),
        ("UseMaxRepeats", Value::Bool(true), "frozen"),
        (
            "TargetMode",
            Value::Enum {
                name: "gEEffectTargetMode".into(),
                value: 1,
            },
            "requires TargetMode",
        ),
        (
            "DecayMode",
            Value::Enum {
                name: "gEEffectDecayMode".into(),
                value: 1,
            },
            "requires TargetMode",
        ),
        (
            "StopMode",
            Value::Enum {
                name: "gEEffectStopMode".into(),
                value: 2,
            },
            "requires TargetMode",
        ),
        (
            "TargetScript",
            Value::StringProxy(Some("SomeScript".into())),
            "absent proxy",
        ),
    ] {
        let mut source = changed(&l);
        set(&mut source, field, value);
        assert!(
            replace(&l, &source, &game).unwrap_err().contains(expected),
            "{field}"
        );
    }
    for fields in [
        e::FIELDS_NO_QUALITY,
        e::FIELDS_NO_QUALITY_DECAY,
        e::LEGACY_FIELDS,
    ] {
        let older = owner_with(fields);
        game.write("owner", &older);
        assert_eq!(
            replace(&older, &older, &game).unwrap().after_bytes(),
            older.write()
        );
        let mut source = older.clone();
        set(&mut source, "Enabled", Value::Bool(false));
        assert!(
            replace(&older, &source, &game)
                .unwrap_err()
                .contains("current property list")
        );
    }
    for class in ["gCItem_PS", "gCProjectile2_PS", "Unreviewed_PS"] {
        let mut l = l.clone();
        let class_ref = intern(&mut l.archive.strings, class);
        l.context_mut().unwrap().entities[1].property_sets[1]
            .object
            .body
            .as_mut()
            .unwrap()
            .class = class_ref;
        game.write("owner", &l);
        assert!(replace(&l, &changed(&l), &game).is_err(), "{class}");
    }
    game.write("owner", &l);
    let mut wrapped = changed(&l);
    wrapped.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(
        replace(&l, &wrapped, &game)
            .unwrap_err()
            .contains("wrapper/header")
    );
    let d = donor(&changed(&l), CLASS);
    assert!(
        ps::plan_layer(&l, 1, &[Edit::Replace(d.clone())], &mut Assets::default())
            .unwrap_err()
            .contains("snapshot")
    );
    for edit in [Edit::Add(d.clone()), Edit::Remove(CLASS.into())] {
        assert!(
            plan(&l, &[edit], &game)
                .unwrap_err()
                .contains("adding/removing")
        );
    }
    assert!(
        plan(
            &l,
            &[Edit::Replace(d), Edit::Remove("gCNPC_PS".into())],
            &game
        )
        .unwrap_err()
        .contains("mixed")
    );
    assert_eq!(std::fs::read(path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn effect_self_derived_donors_keep_duplicate_metadata_and_value_indices() {
    let game = game();
    let mut l = owner();
    let name = StrRef(l.archive.strings.len() as u16);
    l.archive.strings.push("Static".into());
    let empty = StrRef(l.archive.strings.len() as u16);
    l.archive.strings.push(String::new());
    let list = &mut l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    list[4].name = name;
    list[1].value = empty.0.to_le_bytes().to_vec();
    game.write("owner", &l);
    let source = changed(&l);
    assert_eq!(
        replace(&l, &source, &game).unwrap().after_bytes(),
        source.write()
    );
}

#[test]
fn effect_layer_and_template_plans_save_read_back_and_restore() {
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
            let p = replace(&l, &source, &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        let vfs = GameVfs::open(&game.0).unwrap();
        for out in [
            Some(game.0.join(if is_template {
                "risen-mods/build/staged/effect.tple"
            } else {
                "risen-mods/build/staged/effect.lrent"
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
