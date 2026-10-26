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
