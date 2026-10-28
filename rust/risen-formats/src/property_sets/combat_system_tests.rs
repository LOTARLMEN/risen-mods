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
fn fixture() -> (PropertyObject, Vec<String>) {
    let mut strings = vec!["".into()];
    let human = intern(&mut strings, "Human").0;
    let list = FIELDS
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match (name, ty) {
                ("CombatSpecies", _) => human.to_le_bytes().to_vec(),
                (_, "bCString") => vec![0, 0],
                (_, "eCEntityProxy") => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect();
    let class = intern(&mut strings, CLASS);
    let body = ObjectBody {
        unknown1: 1,
        unknown2: 1,
        class,
        unknown3: 1,
        unknown4: 0,
        class_version: 1,
        unknown5: 201,
        props: Properties { version: 201, list },
        data: ClassData::Raw(CLASS_DATA.to_vec()),
    };
    (
        PropertyObject {
            version: 1,
            body: Some(body),
        },
        strings,
    )
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn combat_system_schema_reads_stock_layout_and_typed_noops_keep_bytes() {
    let (mut o, mut strings) = fixture();
    check_combat_system_schema(&o, &strings).unwrap();
    let (before, pool) = (bytes(&o), strings.clone());
    for p in &mut o.body.as_mut().unwrap().props.list {
        let v = p.typed(&strings).unwrap();
        assert!(!p.set_typed(&mut strings, &v, None).unwrap().changed);
    }
    assert_eq!(bytes(&o), before);
    assert_eq!(strings, pool);
}

#[test]
fn combat_system_schema_refuses_unreviewed_wire_lists_and_values() {
    let edits: Vec<(&str, Box<dyn Fn(&mut PropertyObject, &mut Vec<String>)>)> = vec![
        (
            "version/data",
            Box::new(|o, _| o.body.as_mut().unwrap().data = ClassData::Raw(vec![2, 0, 0])),
        ),
        (
            "version/data",
            Box::new(|o, _| o.body.as_mut().unwrap().data = ClassData::Raw(vec![1, 0])),
        ),
        (
            "version/data",
            Box::new(|o, _| o.body.as_mut().unwrap().class_version = 2),
        ),
        (
            "header",
            Box::new(|o, _| o.body.as_mut().unwrap().unknown4 = 1),
        ),
        (
            "header",
            Box::new(|o, _| o.body.as_mut().unwrap().props.version = 200),
        ),
        (
            "property list",
            Box::new(|o, _| o.body.as_mut().unwrap().props.list.swap(1, 2)),
        ),
        (
            "property list",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list.pop();
            }),
        ),
        (
            "property list",
            Box::new(|o, _| {
                let list = &mut o.body.as_mut().unwrap().props.list;
                list.push(list[5].clone());
            }),
        ),
        (
            "property list",
            Box::new(|o, _| o.body.as_mut().unwrap().props.list[0].version = 31),
        ),
        (
            "property list",
            Box::new(|o, s| {
                o.body.as_mut().unwrap().props.list[5].ty =
                    intern(s, "bCImageOrMaterialResourceString");
            }),
        ),
        (
            "invalid",
            Box::new(|o, _| o.body.as_mut().unwrap().props.list[0].value = vec![0xff, 0x7f]),
        ),
        (
            "invalid",
            Box::new(|o, _| o.body.as_mut().unwrap().props.list[3].value = vec![1, 0]),
        ),
        (
            "wrong class",
            Box::new(|o, s| o.body.as_mut().unwrap().class = intern(s, "gCSkills_PS")),
        ),
    ];
    for (expected, edit) in edits {
        let (mut o, mut strings) = fixture();
        edit(&mut o, &mut strings);
        let before = bytes(&o);
        let err = check_combat_system_schema(&o, &strings).unwrap_err();
        assert!(err.contains(expected), "{expected}: {err}");
        assert_eq!(bytes(&o), before, "schema refusal must not rewrite");
    }
}

fn named(strings: &mut Vec<String>, class: &str, name: &str, data: Vec<u8>) -> PropertyObject {
    let list = vec![Property {
        name: intern(strings, "Name"),
        ty: intern(strings, "bCString"),
        version: 30,
        value: intern(strings, name).0.to_le_bytes().to_vec(),
    }];
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: 1,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(data),
        }),
    }
}

/// (title, class, styles, fight AIs) -> compiled_combatspecies.bin-shaped archive.
fn library_bytes(
    docs: &[(&str, &str, &[&str], &[&str])],
    extra_class: &[u8],
    extra_body: &[u8],
) -> Vec<u8> {
    let mut strings = vec![String::new()];
    let mut w = Writer::default();
    w.bytes(b"V001");
    w.u8(1);
    w.u32(docs.len() as u32);
    for (title, ..) in docs {
        w.bytes(&[0; 8]);
        w.u16(intern(&mut strings, title).0);
    }
    for (_, class, styles, ais) in docs {
        let mut c = Writer::default();
        c.u16(1);
        for (list_class, names) in [
            ("gCCombatStyleMelee", *styles),
            ("gCCombatMoveMelee", &["Move"][..]),
            ("gCCombatAIMelee", *ais),
        ] {
            c.u32(names.len() as u32);
            for n in names {
                named(&mut strings, list_class, n, vec![]).write(&mut c);
            }
        }
        c.bytes(extra_class);
        named(&mut strings, class, "Species", c.buf).write(&mut w);
    }
    w.bytes(extra_body);
    crate::archive::Archive {
        version: 1,
        body: w.buf,
        table_version: 1,
        strings,
    }
    .write()
}
fn stock_library() -> Vec<u8> {
    library_bytes(
        &[
            (
                "Human.xcs",
                "gCCombatSpecies",
                &["None_1H_Base"],
                &["Default_Active", "Default_Passive", "Hard_Active"],
            ),
            ("Chicken.xcs", "gCCombatSpecies", &[], &[]),
        ],
        &[],
        &[],
    )
}

#[test]
fn combat_final_policy_retains_planned_frames_peers_owner_ancestors_and_strings() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let (combat, mut strings) = fixture();
    let mut npc = combat.clone();
    let b = npc.body.as_mut().unwrap();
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
                id: 1,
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
        entities: vec![entity(1, vec![]), entity(2, vec![combat, npc])],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let mut changed = original.clone();
    set_string(
        &mut changed.entities[1].sets[0].object,
        &mut changed.archive.strings,
        1,
        "Hard_Active",
    );
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let library = CombatLibrary::parse(&stock_library()).unwrap();
    let mut policy =
        SavePolicy::new(old.first(), &entries, changed.strings(), true, &library).unwrap();
    let index = |t: &Tple| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/combat.tple", t)
            .unwrap();
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: [2; 16],
    };
    policy.bind_owner(&index(&original), key).unwrap();
    policy.validate(&index(&changed), key, &library).unwrap();
    let root = std::env::temp_dir().join(format!(
        "risen-combat-atomic-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    let path = root.join("data/common/templates/combat.tple");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join(LIBRARY_SCOPE)).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/library\n").unwrap();
    std::fs::write(root.join(LIBRARY_SCOPE).join(LIBRARY_FILE), stock_library()).unwrap();
    std::fs::write(&path, original.write()).unwrap();
    let mut vfs = GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = crate::property_sets::Donor::from_template(&changed, 1, CLASS).unwrap();
    let plan = crate::property_sets::plan_template_with_name_dependencies(
        &original,
        &[crate::property_sets::Edit::Replace(donor)],
        &mut vfs,
        &refs,
        "data/common/templates/combat.tple",
    )
    .unwrap();
    for mode in 0..10 {
        let mut late = changed.clone();
        match mode {
            0 => late.entities[1].sets[0].object = original.entities[1].sets[0].object.clone(),
            1 => late.entities[1].sets[1].magic ^= 1,
            2 => late.entities[1].sets[0].magic ^= 1,
            3 => late.entities[1].flags[0] ^= 1,
            4 => late.entities[1].position[1] = 10.,
            5 => late.entities[1].name = intern(&mut late.archive.strings, "Late"),
            6 => late.hierarchy = vec![(-1, -1)],
            7 => late.entities[0].position[1] = 10.,
            8 => late.archive.strings[0] = "DifferentMeaning".into(),
            _ => {
                late.entities[1].sets.pop();
            }
        }
        assert!(
            policy.validate(&index(&late), key, &library).is_err(),
            "late {mode}"
        );
        let mut save =
            crate::document::Plan::write(&root, &path, Some(original.write()), late.write(), false)
                .unwrap();
        save.guard_references(plan.reference_guard.clone().unwrap())
            .unwrap();
        assert!(save.apply().is_err(), "late save {mode}");
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert!(!root.join("risen-mods/backup").exists());
    }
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
            .starts_with("risen-combat-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
fn set_string(o: &mut PropertyObject, strings: &mut Vec<String>, field: usize, text: &str) {
    o.body.as_mut().unwrap().props.list[field].value =
        intern(strings, text).0.to_le_bytes().to_vec();
}

#[test]
fn combat_library_resolves_lower_cased_species_and_fight_ais() {
    let library = CombatLibrary::parse(&stock_library()).unwrap();
    assert_eq!(
        library.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        ["chicken", "human"]
    );
    let human = library.get("HUMAN").unwrap();
    assert_eq!(
        (human.title.as_str(), human.styles.len(), human.moves),
        ("Human.xcs", 1, 1)
    );
    assert!(human.has_fight_ai("hard_ACTIVE") && !human.has_fight_ai("Master_Active"));
    assert!(library.get("").is_none() && library.get("Human.xcs").is_none());

    let (mut o, mut strings) = fixture();
    check_combat_names(&o, &strings, &library).unwrap();
    set_string(&mut o, &mut strings, 1, "default_active");
    set_string(&mut o, &mut strings, 2, "Default_Passive");
    check_combat_names(&o, &strings, &library).unwrap();
    for (field, text, expected) in [
        (1, "Master_Active", "not a FightAI"),
        (0, "Wolf", "does not resolve"),
        (0, "", "does not resolve"),
        (0, "Hüman", "does not resolve"),
    ] {
        let (mut o, mut strings) = fixture();
        set_string(&mut o, &mut strings, field, text);
        let err = check_combat_names(&o, &strings, &library).unwrap_err();
        assert!(err.contains(expected), "{text}: {err}");
    }
    // Chicken has no FightAIs: only empty names (style default) pass.
    let (mut o, mut strings) = fixture();
    set_string(&mut o, &mut strings, 0, "chicken");
    check_combat_names(&o, &strings, &library).unwrap();
    set_string(&mut o, &mut strings, 2, "Default_Passive");
    assert!(check_combat_names(&o, &strings, &library).is_err());
}

#[test]
fn combat_library_refuses_unreviewed_archives() {
    let species = "gCCombatSpecies";
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "duplicate",
            library_bytes(
                &[
                    ("Human.xcs", species, &[], &[]),
                    ("human.xcs", species, &[], &[]),
                ],
                &[],
                &[],
            ),
        ),
        (
            "without .xcs",
            library_bytes(&[("Human", species, &[], &[])], &[], &[]),
        ),
        (
            "not a gCCombatSpecies",
            library_bytes(&[("Human.xcs", "gCCombatStyleMelee", &[], &[])], &[], &[]),
        ),
        (
            "trailing class data",
            library_bytes(&[("Human.xcs", species, &[], &[])], &[0], &[]),
        ),
        (
            "trailing archive body",
            library_bytes(&[("Human.xcs", species, &[], &[])], &[], &[0]),
        ),
        (
            "non-ASCII",
            library_bytes(&[("Hüman.xcs", species, &[], &[])], &[], &[]),
        ),
        (
            "non-ASCII",
            library_bytes(&[("Human.xcs", species, &[], &["Härd"])], &[], &[]),
        ),
        (
            "nonempty bCString",
            library_bytes(&[("Human.xcs", species, &[], &[""])], &[], &[]),
        ),
    ];
    for (expected, bytes) in cases {
        let err = CombatLibrary::parse(&bytes).unwrap_err();
        assert!(err.contains(expected), "{expected}: {err}");
    }
}
