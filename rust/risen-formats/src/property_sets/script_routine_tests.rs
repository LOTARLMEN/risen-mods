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
    assert!(
        refused(&|o, _| {
            body(o).props.list.pop();
        })
        .contains("property list")
    );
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
    assert!(
        check_script_routine_schema(&object, &strings)
            .unwrap_err()
            .contains("wrong class")
    );
}
