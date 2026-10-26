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
