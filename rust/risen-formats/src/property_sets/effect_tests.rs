use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}
fn fixture(fields: &[(&str, &str)]) -> (PropertyObject, Vec<String>) {
    let mut strings = vec![String::new(), "eff_env_campfire".into()];
    let list = fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "bCString" => (u16::from(name == "Effect")).to_le_bytes().to_vec(),
                "bool" => vec![u8::from(name == "Enabled")],
                "bCVector" => vec![0; 12],
                "bCRange1" => [40.0f32.to_le_bytes(), 15.0f32.to_le_bytes()].concat(),
                "eCScriptProxyScript" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect();
    let class = intern(&mut strings, CLASS);
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class,
                unknown3: 1,
                unknown4: 0,
                class_version: 1,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(CLASS_DATA.to_vec()),
            }),
        },
        strings,
    )
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}
fn body(o: &mut PropertyObject) -> &mut ObjectBody {
    o.body.as_mut().unwrap()
}

#[test]
fn effect_observed_lists_and_unordered_ranges_preserve_inspection_bytes() {
    assert_eq!(super::super::profile(CLASS), Some(false));
    for (layout, fields) in EffectLayout::ALL {
        let (o, strings) = fixture(fields);
        let before = bytes(&o);
        let data = check_effect_schema(&o, &strings).unwrap();
        assert_eq!(data.layout, layout);
        assert_eq!(data.effect, "eff_env_campfire");
        assert_eq!(
            data.effect_medium.as_deref(),
            (layout == EffectLayout::Current).then_some("")
        );
        assert_eq!(data.effect_high, data.effect_medium);
        assert_eq!(data.target_script, None);
        assert_eq!(bytes(&o), before);
    }
}

#[test]
fn effect_inspection_keeps_unresolved_names_and_raw_enum_values() {
    let (mut o, mut strings) = fixture(CURRENT_FIELDS);
    // Inspection is not a resource/name/domain resolver and does not repair authored state.
    let unknown = intern(&mut strings, "Unresolved_Effect_Or_Script")
        .0
        .to_le_bytes();
    body(&mut o).props.list[0].value = unknown.to_vec();
    body(&mut o).props.list[7].value = [vec![1, 0, 1], unknown.to_vec()].concat();
    body(&mut o).props.list[6].value = [vec![1, 0], 12345u32.to_le_bytes().to_vec()].concat();
    let before = bytes(&o);
    let data = check_effect_schema(&o, &strings).unwrap();
    assert_eq!(data.effect, "Unresolved_Effect_Or_Script");
    assert_eq!(
        data.target_script.as_deref(),
        Some("Unresolved_Effect_Or_Script")
    );
    assert_eq!(bytes(&o), before);
}

#[test]
fn effect_unreviewed_envelopes_lists_and_malformed_values_refuse_unchanged() {
    let refused = |edit: &dyn Fn(&mut PropertyObject, &mut Vec<String>)| {
        let (mut o, mut strings) = fixture(CURRENT_FIELDS);
        edit(&mut o, &mut strings);
        let before = bytes(&o);
        let error = check_effect_schema(&o, &strings).unwrap_err();
        assert_eq!(bytes(&o), before);
        error
    };
    assert!(refused(&|o, _| o.version = 2).contains("header"));
    assert!(refused(&|o, _| body(o).unknown5 = 200).contains("header"));
    assert!(refused(&|o, _| body(o).class_version = 2).contains("class version"));
    assert!(refused(&|o, _| body(o).data = ClassData::Raw(vec![2, 0])).contains("class data"));
    assert!(refused(&|o, _| body(o).data = ClassData::Raw(vec![1, 0, 1])).contains("class data"));
    assert!(refused(&|o, _| body(o).props.list.swap(0, 1)).contains("property list"));
    assert!(refused(&|o, _| body(o).props.list[3].version = 29).contains("property list"));
    assert!(
        refused(&|o, s| body(o).props.list[3].ty = intern(s, "float")).contains("property list")
    );
    assert!(
        refused(&|o, _| {
            body(o).props.list.remove(1);
        })
        .contains("property list")
    );
    assert!(refused(&|o, _| body(o).props.list[5].value = vec![2]).contains("Enabled"));
    assert!(refused(&|o, _| body(o).props.list[3].value = vec![0; 11]).contains("Offset"));
    assert!(
        refused(&|o, _| body(o).props.list[11].value = vec![0; 7])
            .contains("SecondsBetweenRepeats")
    );
    assert!(
        refused(&|o, _| body(o).props.list[7].value = vec![1, 0, 1, 255, 255])
            .contains("TargetScript")
    );
    assert!(refused(&|o, _| body(o).props.list[6].value = vec![1, 0, 0]).contains("TargetMode"));
    assert!(refused(&|o, s| body(o).class = intern(s, "gCMapInfo_PS")).contains("wrong class"));
    assert!(
        check_effect_schema(
            &PropertyObject {
                version: 1,
                body: None
            },
            &[]
        )
        .unwrap_err()
        .contains("empty")
    );
}

pub(in crate::property_sets) fn library_bytes(titles: &[&str]) -> Vec<u8> {
    let (mut object, mut strings) = fixture(CURRENT_FIELDS);
    body(&mut object).class = intern(&mut strings, "gCEffectCommandSequence2");
    body(&mut object).props.list.clear();
    let mut w = Writer::default();
    w.bytes(b"V001\x01");
    w.u32(titles.len() as u32);
    for title in titles {
        w.bytes(&[0; 8]);
        w.u16(intern(&mut strings, title).0);
    }
    for _ in titles {
        object.write(&mut w);
    }
    crate::archive::Archive {
        version: 1,
        body: w.buf,
        table_version: 1,
        strings,
    }
    .write()
}

#[test]
fn effect_library_keys_resolve_without_trimming_and_refuse_unreviewed_archives() {
    let bytes = library_bytes(&["Eff_A.xeff", "eff_b.XEFF"]);
    let library = EffectLibrary::parse(&bytes).unwrap();
    assert_eq!(library.iter().count(), 2);
    assert!(library.contains("eFF_A"));
    for name in ["", " eff_a", "eff_a ", "eff_a.xeff", "missing", "éff_a"] {
        assert!(!library.contains(name), "{name}");
    }
    for titles in [
        vec!["a.xeff", "A.xeff"],
        vec!["éff.xeff"],
        vec!["a.xcs"],
        vec![".xeff"],
        vec!["dir/a.xeff"],
    ] {
        assert!(
            EffectLibrary::parse(&library_bytes(&titles)).is_err(),
            "{titles:?}"
        );
    }
    let archive = crate::archive::Archive::read(&bytes).unwrap();
    for mode in 0..5 {
        let mut bad = archive.clone();
        match mode {
            0 => bad.body[0] ^= 1,
            1 => bad.body[5..9].copy_from_slice(&u32::MAX.to_le_bytes()),
            2 => bad.body[17..19].copy_from_slice(&u16::MAX.to_le_bytes()),
            3 => bad.body.push(0),
            _ => {
                bad.body.pop();
            }
        }
        assert!(EffectLibrary::parse(&bad.write()).is_err(), "mode {mode}");
    }
    let mut wrong = archive.clone();
    let i = wrong
        .strings
        .iter()
        .position(|s| s == "gCEffectCommandSequence2")
        .unwrap();
    wrong.strings[i] = "WrongClass".into();
    assert!(
        EffectLibrary::parse(&wrong.write())
            .unwrap_err()
            .contains("gCEffectCommandSequence2")
    );
}

#[test]
fn effect_value_rules_accept_only_names_offset_and_enabled_with_frozen_metadata() {
    let library =
        EffectLibrary::parse(&library_bytes(&["eff_env_campfire.xeff", "Eff_New.xeff"])).unwrap();
    let (before, mut strings) = fixture(CURRENT_FIELDS);
    for index in [0, 1, 2, 3, 5] {
        let mut after = before.clone();
        body(&mut after).props.list[index].value = match index {
            0..=2 => intern(&mut strings, "EFF_NEW").0.to_le_bytes().to_vec(),
            3 => [
                (-10.0f32).to_le_bytes(),
                25.0f32.to_le_bytes(),
                100.0f32.to_le_bytes(),
            ]
            .concat(),
            _ => vec![0],
        };
        assert!(
            check_effect_values(&before, &after, &strings, &library).is_ok(),
            "index {index}"
        );
    }
    // Empty strings preserve native fallback/no-main semantics, unknown old names may be repaired
    // or retained during an unrelated scalar edit without manufacturing a new allowed name.
    let mut old = before.clone();
    body(&mut old).props.list[0].value = intern(&mut strings, "stock_unknown")
        .0
        .to_le_bytes()
        .to_vec();
    let mut after = old.clone();
    body(&mut after).props.list[5].value = vec![0];
    assert!(check_effect_values(&old, &after, &strings, &library).is_ok());
    body(&mut after).props.list[0].value = intern(&mut strings, "").0.to_le_bytes().to_vec();
    assert!(check_effect_values(&old, &after, &strings, &library).is_ok());
    for name in ["Missing", " EFF_NEW", "EFF_NEW ", "eff_new.xeff"] {
        body(&mut after).props.list[0].value = intern(&mut strings, name).0.to_le_bytes().to_vec();
        assert!(
            check_effect_values(&before, &after, &strings, &library)
                .unwrap_err()
                .contains("effect library")
        );
    }
    for index in [4, 8, 11, 12, 13, 14] {
        let mut after = before.clone();
        body(&mut after).props.list[index].value[0] ^= 1;
        assert!(
            check_effect_values(&before, &after, &strings, &library)
                .unwrap_err()
                .contains("frozen"),
            "index {index}"
        );
    }
    for index in [6, 9, 10] {
        let mut after = before.clone();
        body(&mut after).props.list[index].value[2] = 1;
        assert!(
            check_effect_values(&after, &after, &strings, &library)
                .unwrap_err()
                .contains("requires TargetMode")
        );
    }
    let mut after = before.clone();
    body(&mut after).props.list[7].value = [
        vec![1, 0, 1],
        intern(&mut strings, "SomeScript").0.to_le_bytes().to_vec(),
    ]
    .concat();
    assert!(
        check_effect_values(&after, &after, &strings, &library)
            .unwrap_err()
            .contains("absent proxy")
    );
    let mut after = before.clone();
    let duplicate = StrRef(strings.len() as u16);
    strings.push("Static".into());
    body(&mut after).props.list[4].name = duplicate;
    assert!(
        check_effect_values(&before, &after, &strings, &library)
            .unwrap_err()
            .contains("metadata")
    );
    let mut after = before.clone();
    body(&mut after).props.list[3].value[..4].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(check_effect_values(&before, &after, &strings, &library).is_err());
    for (_, fields) in &EffectLayout::ALL[1..] {
        let (o, s) = fixture(fields);
        assert!(
            check_effect_values(&o, &o, &s, &library)
                .unwrap_err()
                .contains("current property list")
        );
    }
}

#[test]
fn effect_final_save_refuses_late_owner_changes_and_reloads_the_mounted_library() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let (stock, mut strings) = fixture(CURRENT_FIELDS);
    let mut npc = stock.clone();
    let b = body(&mut npc);
    b.class = intern(&mut strings, "gCNPC_PS");
    b.props.list.clear();
    b.data = ClassData::Raw(Vec::new());
    let entity = |id, objects: Vec<PropertyObject>| TemplateEntity {
        version: 217,
        id: PropertyId {
            guid: [id; 16],
            extra: 0,
        },
        flags: vec![1; 8],
        ref_template: None,
        render_alpha: 1.,
        view_range: 1.,
        insert_type: 0,
        name: StrRef(0),
        position: [0.; 3],
        rotation: [0., 0., 0., 1.],
        old_a: vec![],
        data_changed: 0,
        old_b: vec![],
        tail: vec![0, 0, 0, 100],
        sets: objects
            .into_iter()
            .map(|object| TemplateSet {
                id: object.body.as_ref().unwrap().class_version as _,
                class: object.body.as_ref().unwrap().class,
                object,
                magic: 0xDEADC0DE,
            })
            .collect(),
    };
    let original = Tple {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        version: 1,
        entities: vec![entity(1, vec![]), entity(2, vec![stock.clone(), npc])],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let mut changed = original.clone();
    let name = intern(&mut changed.archive.strings, "EFF_NEW");
    body(&mut changed.entities[1].sets[0].object).props.list[0].value =
        name.0.to_le_bytes().to_vec();
    body(&mut changed.entities[1].sets[0].object).props.list[5].value = vec![0];
    let bytes = library_bytes(&["eff_env_campfire.xeff", "Eff_New.xeff"]);
    let library = EffectLibrary::parse(&bytes).unwrap();
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let mut policy =
        SavePolicy::new(old.first(), &entries, changed.strings(), true, &library).unwrap();
    let index = |t: &Tple| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/effect.tple", t)
            .unwrap();
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: [2; 16],
    };
    policy.bind_owner(&index(&original), key).unwrap();
    policy.validate(&index(&changed), key, &library).unwrap();
    let mut unused = changed.clone();
    unused.archive.strings.push("Unused".into());
    policy.validate(&index(&unused), key, &library).unwrap();
    let root = std::env::temp_dir().join(format!(
        "risen-effect-atomic-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    let path = root.join("data/common/templates/effect.tple");
    let lib_path = root.join("data/compiled/library/compiled_effects.bin");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/library\n").unwrap();
    std::fs::write(&path, original.write()).unwrap();
    std::fs::write(&lib_path, &bytes).unwrap();
    let mut vfs = crate::vfs::GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = crate::property_sets::Donor::from_template(&changed, 1, CLASS).unwrap();
    let plan = crate::property_sets::plan_template_with_name_dependencies(
        &original,
        &[crate::property_sets::Edit::Replace(donor)],
        &mut vfs,
        &refs,
        "data/common/templates/effect.tple",
    )
    .unwrap();
    assert!(refs.effect_library().unwrap().contains("EFF_NEW"));
    assert_eq!(plan.after_bytes(), changed.write());
    for mode in 0..25 {
        let mut late = changed.clone();
        match mode {
            0 => late = original.clone(),
            1 => late.entities[1].sets[1].magic ^= 1,
            2 => late.entities[1].sets[0].magic ^= 1,
            3 => late.entities[1].flags[0] ^= 1,
            4 => late.entities[1].position[1] = 10.,
            5 => late.entities[1].name = intern(&mut late.archive.strings, "Late"),
            6 => late.hierarchy = vec![(-1, -1)],
            7 => late.entities[0].position[1] = 10.,
            8 => late.archive.strings[name.0 as usize] = "eff_new".into(), // still resolves
            9 => {
                let name = intern(&mut late.archive.strings, "Missing");
                body(&mut late.entities[1].sets[0].object).props.list[0].value =
                    name.0.to_le_bytes().to_vec();
            }
            10 => body(&mut late.entities[1].sets[0].object).props.list[3].value[..4]
                .copy_from_slice(&70.0f32.to_le_bytes()),
            11 => body(&mut late.entities[1].sets[0].object).props.list[5].value = vec![1],
            12..=15 => {
                let index = match mode {
                    12 => 10,
                    13 => 9,
                    14 => 6,
                    _ => 8,
                };
                body(&mut late.entities[1].sets[0].object).props.list[index].value[2] = 1;
            }
            16 => body(&mut late.entities[1].sets[0].object).props.list[4].value = vec![1],
            17 => body(&mut late.entities[1].sets[0].object).props.list[11].value[..4]
                .copy_from_slice(&20.0f32.to_le_bytes()),
            18 => body(&mut late.entities[1].sets[0].object).data = ClassData::Raw(vec![2, 0]),
            19 => {
                late.entities[1].sets.remove(0);
            }
            20 => {
                late.entities[1].sets.remove(1);
            }
            21 => {
                let class = intern(&mut late.archive.strings, "gCItem_PS");
                late.entities[1].sets[1].class = class;
                body(&mut late.entities[1].sets[1].object).class = class;
            }
            22 => {
                let duplicate = StrRef(late.archive.strings.len() as u16);
                late.archive.strings.push("Static".into());
                body(&mut late.entities[1].sets[0].object).props.list[4].name = duplicate;
            }
            23 => late.entities[1].sets[0].id ^= 1,
            _ => late.entities[0].flags[0] ^= 1,
        }
        let err = policy.validate(&index(&late), key, &library).unwrap_err();
        assert!(err.contains(CLASS), "late {mode}: {err}");
        let mut save =
            crate::document::Plan::write(&root, &path, Some(original.write()), late.write(), false)
                .unwrap();
        save.guard_references(plan.reference_guard.clone().unwrap())
            .unwrap();
        let err = save.apply().unwrap_err().to_string();
        assert!(err.contains(CLASS), "late save {mode}: {err}");
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert!(!root.join("risen-mods/backup").exists());
    }
    // Owner frames remain exactly planned. Only a fresh mounted-library recheck can catch this.
    let removed = library_bytes(&["eff_env_campfire.xeff", "Removed.xeff"]);
    let removed_library = EffectLibrary::parse(&removed).unwrap();
    assert!(
        policy
            .validate(&index(&changed), key, &removed_library)
            .unwrap_err()
            .contains("effect library")
    );
    for missing in [false, true] {
        if missing {
            std::fs::remove_file(&lib_path).unwrap();
        } else {
            std::fs::write(&lib_path, &removed).unwrap();
        }
        // Prove that the plan's cached catalogue would still approve the target.
        assert!(refs.effect_library().unwrap().contains("EFF_NEW"));
        for out in [None, Some(root.join("risen-mods/build/staged/late.tple"))] {
            let save = plan
                .save_plan(
                    &crate::document::Target::file(&vfs, &path, &original.write()),
                    out.as_deref(),
                )
                .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(err.to_ascii_lowercase().contains("effect"), "{err}");
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            if let Some(out) = out {
                assert!(!out.exists());
            }
            assert!(!root.join("risen-mods/backup").exists());
        }
        std::fs::write(&lib_path, &bytes).unwrap();
    }
    assert!(crate::document::Plan::write(&root, &lib_path, Some(bytes), removed, false).is_err());
    let resolved = std::fs::canonicalize(&root).unwrap();
    assert_eq!(
        resolved.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-effect-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
