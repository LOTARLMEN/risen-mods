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
fn string(strings: &mut Vec<String>, text: &str) -> Vec<u8> {
    intern(strings, text).0.to_le_bytes().to_vec()
}
fn proxy(strings: &mut Vec<String>, text: Option<&str>) -> Vec<u8> {
    match text {
        Some(text) => [vec![1, 0, 1], string(strings, text)].concat(),
        None => vec![1, 0, 0],
    }
}
/// `which` != 0 corrupts one reviewed element property for refusal tests.
fn entries(strings: &mut Vec<String>, names: &[Option<&str>], which: usize) -> Vec<u8> {
    let mut w = Writer::default();
    w.u8(1);
    w.u32(names.len() as u32);
    for &name in names {
        let mut list: Vec<Property> = ENTRY_FIELDS
            .iter()
            .map(|&(field, ty)| Property {
                name: intern(strings, field),
                ty: intern(strings, ty),
                version: 30,
                value: match field {
                    "Entity" => proxy(strings, name),
                    _ => string(strings, ""),
                },
            })
            .collect();
        match which {
            1 => list.swap(0, 1),
            2 => list[1].version = 29,
            3 => {
                list.pop();
            }
            _ => {}
        }
        w.u16(if which == 4 { 200 } else { 201 });
        w.sized(|w| {
            Properties {
                version: if which == 5 { 200 } else { 201 },
                list,
            }
            .write(w);
            w.u16(if which == 6 { 200 } else { 201 });
        });
    }
    w.buf
}
fn fixture(class: &str) -> (PropertyObject, Vec<String>) {
    let mut strings = vec![String::new()];
    let (fields, version, data) = if class == INFO_CLASS {
        (INFO_FIELDS, 1, INFO_DATA)
    } else {
        (MAP_FIELDS, 2, MAP_DATA)
    };
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match (name, ty) {
                ("Marker", _) => entries(&mut strings, &[Some("PC_Hero")], 0),
                ("MapImage", _) => string(&mut strings, "map_overlay_target_default"),
                ("Image", _) => string(&mut strings, "map_harbour"),
                ("DefaultMarkerImage", _) => string(&mut strings, "img_map_defaultmarker"),
                ("Title", _) => string(&mut strings, "HUD2_Written_Map_Harbour"),
                ("CanUse", _) => proxy(&mut strings, None),
                (_, "eCLocString") => string(&mut strings, ""),
                (_, "bool") => vec![0],
                ("MapTopLeft", _) => [(-1.5f32).to_le_bytes(), 2.0f32.to_le_bytes()].concat(),
                (_, "bCVector2") => [3.0f32.to_le_bytes(), (-4.0f32).to_le_bytes()].concat(),
                (_, "long") => 30i32.to_le_bytes().to_vec(),
                _ => unreachable!("{name}"),
            };
            Property {
                name: intern(&mut strings, name),
                ty: intern(&mut strings, ty),
                version: 30,
                value,
            }
        })
        .collect();
    let class = intern(&mut strings, class);
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class,
                unknown3: 1,
                unknown4: 0,
                class_version: version,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(data.to_vec()),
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
fn map_info_and_map_observed_lists_decode_without_changing_bytes() {
    assert_eq!(super::super::profile(INFO_CLASS), None);
    assert_eq!(super::super::profile(CLASS), None);

    let (o, strings) = fixture(INFO_CLASS);
    let before = bytes(&o);
    assert_eq!(
        check_map_info_schema(&o, &strings).unwrap(),
        MapInfoData {
            map_image: "map_overlay_target_default".into(),
            tool_tip: String::new(),
            calc_rotation: false,
        }
    );
    assert_eq!(bytes(&o), before);

    let (o, strings) = fixture(CLASS);
    let before = bytes(&o);
    let data = check_map_schema(&o, &strings).unwrap();
    assert_eq!(
        data.markers,
        [MapEntry {
            entity: Some("PC_Hero".into()),
            overlay: String::new(),
        }]
    );
    assert_eq!(data.title, "HUD2_Written_Map_Harbour");
    assert_eq!(data.image, "map_harbour");
    assert_eq!(data.default_marker_image, "img_map_defaultmarker");
    assert_eq!(
        (data.top_left, data.bottom_right),
        ([-1.5, 2.0], [3.0, -4.0])
    );
    assert_eq!((data.can_use, data.priority), (None, 30));
    assert_eq!(bytes(&o), before);
}

#[test]
fn map_marker_lists_of_other_lengths_and_absent_entities_decode() {
    for names in [&[][..], &[Some("PC_Hero"), None][..]] {
        let (mut o, mut strings) = fixture(CLASS);
        let raw = entries(&mut strings, names, 0);
        body(&mut o).props.list[0].value = raw;
        let markers = check_map_schema(&o, &strings).unwrap().markers;
        let entities: Vec<_> = markers.iter().map(|m| m.entity.as_deref()).collect();
        assert_eq!(entities, names);
    }
}

#[test]
fn map_schemas_refuse_unreviewed_headers_lists_and_entries() {
    type Mutate = fn(&mut PropertyObject, &mut Vec<String>);
    let cases: &[(&str, Mutate, &str)] = &[
        (
            INFO_CLASS,
            |o, _| body(o).class_version = 2,
            "class version",
        ),
        (CLASS, |o, _| body(o).class_version = 1, "class version"),
        (
            INFO_CLASS,
            |o, _| body(o).data = ClassData::Raw(vec![2, 0]),
            "class data",
        ),
        (
            CLASS,
            |o, _| body(o).data = ClassData::Raw(vec![1, 0]),
            "class data",
        ),
        (CLASS, |o, _| body(o).unknown5 = 200, "header"),
        (INFO_CLASS, |o, _| o.version = 2, "header"),
        (
            INFO_CLASS,
            |o, _| body(o).props.list.swap(0, 1),
            "property list",
        ),
        (
            CLASS,
            |o, _| body(o).props.list[7].version = 29,
            "property list",
        ),
        (
            CLASS,
            |o, _| {
                body(o).props.list.pop();
            },
            "property list",
        ),
        (
            INFO_CLASS,
            |o, s| body(o).class = intern(s, CLASS),
            "wrong class",
        ),
        (
            CLASS,
            |o, s| body(o).props.list[7].ty = intern(s, "int"),
            "property list",
        ),
        (
            INFO_CLASS,
            |o, _| body(o).props.list[2].value = vec![],
            "invalid CalcRotation",
        ),
    ];
    for (class, mutate, expected) in cases {
        let (mut o, mut strings) = fixture(class);
        mutate(&mut o, &mut strings);
        let error = if *class == INFO_CLASS {
            check_map_info_schema(&o, &strings).map(|_| ()).unwrap_err()
        } else {
            check_map_schema(&o, &strings).map(|_| ()).unwrap_err()
        };
        assert!(error.contains(expected), "{class} {expected}: {error}");
    }
    for which in 1..=6 {
        let (mut o, mut strings) = fixture(CLASS);
        let raw = entries(&mut strings, &[Some("PC_Hero")], which);
        body(&mut o).props.list[0].value = raw;
        assert!(
            check_map_schema(&o, &strings).is_err(),
            "entry case {which}"
        );
    }
}
