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
/// `routine` indexes the fixture table (1 = "ContinueRoutine"); `None` writes an absent proxy.
fn fixture(fields: &[(&str, &str)], routine: Option<u16>) -> (PropertyObject, Vec<String>) {
    let mut strings = vec![String::new(), "ContinueRoutine".into()];
    let list = fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "eCScriptProxyScript" => match routine {
                    Some(i) => [vec![1, 0, 1], i.to_le_bytes().to_vec()].concat(),
                    None => vec![1, 0, 0],
                },
                "bCString" => vec![0, 0],
                "bool" => vec![0],
                "float" | "long" => vec![0; 4],
                "eCEntityProxy" | "bTPropertyContainer<bool>" => vec![1, 0, 0],
                _ => vec![1, 0, 2, 0, 0, 0],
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
fn bytes(object: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    object.write(&mut w);
    w.buf
}
fn body(object: &mut PropertyObject) -> &mut ObjectBody {
    object.body.as_mut().unwrap()
}

#[test]
fn script_routine_observed_layouts_decode_without_changes() {
    for (layout, fields) in RoutineLayout::ALL {
        for routine in [Some(1), None] {
            let (object, strings) = fixture(fields, routine);
            let before = bytes(&object);
            let data = check_script_routine_schema(&object, &strings).unwrap();
            assert_eq!(data.layout, layout);
            assert_eq!(data.routine.as_deref(), routine.map(|_| "ContinueRoutine"));
            assert_eq!(bytes(&object), before);
        }
    }
    assert!(RoutineLayout::LegacyAction.is_legacy());
    assert!(!RoutineLayout::RoutineChangedContainer.is_legacy());
}

/// Copy of `object` whose Routine proxy names `name` (`None` = absent proxy).
fn with_routine(
    object: &PropertyObject,
    strings: &mut Vec<String>,
    name: Option<&str>,
) -> PropertyObject {
    let mut edited = object.clone();
    body(&mut edited).props.list[0].value = match name {
        Some(name) => {
            let index = intern(strings, name).0;
            [vec![1, 0, 1], index.to_le_bytes().to_vec()].concat()
        }
        None => vec![1, 0, 0],
    };
    edited
}

#[test]
fn script_routine_values_accept_allowed_routine_replacements() {
    assert_eq!(ALLOWED_ROUTINES[0], "ContinueRoutine");
    assert!(ALLOWED_ROUTINES[1..].iter().all(|n| n.starts_with("Rtn_")));
    assert!(ALLOWED_ROUTINES.windows(2).all(|w| w[0] < w[1]));
    for (layout, fields) in &RoutineLayout::ALL[..4] {
        assert!(!layout.is_legacy());
        let (object, mut strings) = fixture(fields, Some(1));
        assert_eq!(check_routine_values(&object, &object, &strings), Ok(None));
        for name in ALLOWED_ROUTINES {
            let after = with_routine(&object, &mut strings, Some(name));
            let expected = (name != "ContinueRoutine").then(|| name.to_owned());
            assert_eq!(
                check_routine_values(&object, &after, &strings),
                Ok(expected)
            );
        }
        // The stock unregistered value may be replaced, and stays untouched as a no-op.
        let titan = with_routine(&object, &mut strings, Some("Rtn_Titan"));
        let player = with_routine(&object, &mut strings, Some("Rtn_Player"));
        assert_eq!(
            check_routine_values(&titan, &player, &strings),
            Ok(Some("Rtn_Player".into()))
        );
        assert_eq!(check_routine_values(&titan, &titan, &strings), Ok(None));
    }
}

#[test]
fn script_routine_values_refuse_other_names_fields_and_layouts() {
    let (object, mut strings) = fixture(CURRENT_FIELDS, Some(1));
    let refused = |after: &PropertyObject, strings: &[String]| {
        check_routine_values(&object, after, strings).unwrap_err()
    };
    for name in [
        "Rtn_Titan",
        "GetXPNext",
        "rtn_player",
        "RTN_PLAYER",
        " Rtn_Player",
        "Rtn_Player ",
        "continueroutine",
    ] {
        let after = with_routine(&object, &mut strings, Some(name));
        assert!(
            refused(&after, &strings).contains("registered Rtn_*"),
            "{name}"
        );
    }
    let cleared = with_routine(&object, &mut strings, None);
    assert!(refused(&cleared, &strings).contains("neither filled nor cleared"));
    let empty = with_routine(&object, &mut strings, Some(""));
    assert!(refused(&empty, &strings).contains("neither filled nor cleared"));
    let (absent, mut absent_strings) = fixture(CURRENT_FIELDS, None);
    let filled = with_routine(&absent, &mut absent_strings, Some("Rtn_Player"));
    assert!(check_routine_values(&absent, &filled, &absent_strings)
        .unwrap_err()
        .contains("neither filled nor cleared"));
    assert_eq!(
        check_routine_values(&absent, &absent, &absent_strings),
        Ok(None)
    );

    let mut header = with_routine(&object, &mut strings, Some("Rtn_Player"));
    body(&mut header).props.list[0].value[0] = 2;
    assert!(refused(&header, &strings).contains("header"));
    let mut task = with_routine(&object, &mut strings, Some("Rtn_Player"));
    body(&mut task).props.list[2].value = 1.0f32.to_le_bytes().to_vec();
    assert!(refused(&task, &strings).contains("TaskTime is runtime AI state"));
    let mut lock = object.clone();
    body(&mut lock).props.list[8].value = vec![1];
    assert!(refused(&lock, &strings).contains("LockAIResult"));

    let mut shorter = object.clone();
    body(&mut shorter).props.list.remove(20);
    assert!(refused(&shorter, &strings).contains("changes the property list"));
    for fields in [
        LEGACY_ACTION_FIELDS,
        LEGACY_ACTION_DELAY_FIELDS,
        LEGACY_LOCK_DAMAGE_FIELDS,
    ] {
        let (legacy, mut strings) = fixture(fields, Some(1));
        let after = with_routine(&legacy, &mut strings, Some("Rtn_Player"));
        assert!(check_routine_values(&legacy, &after, &strings)
            .unwrap_err()
            .contains("legacy"));
        assert!(check_routine_values(&legacy, &legacy, &strings).is_err());
    }
}

#[test]
fn script_routine_refuses_unobserved_payloads_and_layouts() {
    let refused = |edit: &dyn Fn(&mut PropertyObject, &mut Vec<String>)| {
        let (mut object, mut strings) = fixture(CURRENT_FIELDS, Some(1));
        edit(&mut object, &mut strings);
        check_script_routine_schema(&object, &strings).unwrap_err()
    };
    assert!(refused(&|o, _| body(o).class_version = 2).contains("class version 2"));
    assert!(refused(&|o, _| body(o).data = ClassData::Raw(vec![2, 0])).contains("class data"));
    assert!(refused(&|o, _| body(o).data = ClassData::Raw(vec![1, 0, 0])).contains("class data"));
    assert!(refused(&|o, _| body(o).unknown5 = 200).contains("header"));
    assert!(refused(&|o, _| o.version = 2).contains("header"));
    assert!(refused(&|o, _| body(o).props.list.swap(1, 2)).contains("property list"));
    assert!(refused(&|o, _| {
        body(o).props.list.pop();
    })
    .contains("property list"));
    assert!(refused(&|o, _| body(o).props.list[7].version = 29).contains("property list"));
    assert!(refused(&|o, _| body(o).props.list[7].value = vec![2]).contains("LockAIInterrupt"));
    assert!(
        refused(&|o, _| body(o).props.list[0].value = vec![1, 0, 1, 99, 0]).contains("Routine")
    );
    assert!(refused(&|o, _| body(o).props.list[2].value = vec![0; 3]).contains("TaskTime"));
    // The legacy layouts are accepted only in their exact observed shape.
    let (mut object, strings) = fixture(LEGACY_ACTION_FIELDS, Some(1));
    body(&mut object).props.list.swap(11, 12);
    assert!(check_script_routine_schema(&object, &strings).is_err());
    let (object, mut strings) = fixture(CURRENT_FIELDS, Some(1));
    let class = body(&mut object.clone()).class.0 as usize;
    strings[class] = "gCParty_PS".into();
    assert!(check_script_routine_schema(&object, &strings)
        .unwrap_err()
        .contains("wrong class"));
}
