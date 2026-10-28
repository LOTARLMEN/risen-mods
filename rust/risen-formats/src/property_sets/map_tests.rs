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
    assert_eq!(super::super::profile(INFO_CLASS), Some(false));
    assert_eq!(super::super::profile(CLASS), Some(false));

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

fn loc() -> crate::loc::LocCatalogue {
    let tab = crate::tab::Tab {
        version: 1,
        format: 1,
        filetime: 0,
        columns: vec![crate::tab::Column {
            version: 1,
            name: "ID".into(),
            rows: ["HUD2_Written_Map_Default", "HUD2_Written_ToolTip_Player"]
                .map(String::from)
                .into(),
        }],
    };
    crate::loc::LocCatalogue::from_tables([("hud2.tab", &tab)])
}
fn set(o: &mut PropertyObject, strings: &mut Vec<String>, index: usize, value: Vec<u8>) {
    let _ = strings;
    body(o).props.list[index].value = value;
}
fn vector(x: f32, y: f32) -> Vec<u8> {
    [x.to_le_bytes(), y.to_le_bytes()].concat()
}

#[test]
fn map_info_values_allow_stock_images_loc_tooltips_and_rotation() {
    let loc = loc();
    let (before, strings) = fixture(INFO_CLASS);
    let same = check_map_info_values(&before, &before, &strings, &loc).unwrap();
    assert!(same.is_empty());
    type Change = fn(&mut PropertyObject, &mut Vec<String>);
    let accepted: &[(Change, &[&str])] = &[
        (|o, s| { let v = string(s, "map_marker_player"); set(o, s, 0, v) }, &["MapImage"]),
        (|o, s| { let v = string(s, "map_marker_head"); set(o, s, 0, v) }, &["MapImage"]),
        (|o, s| { let v = string(s, "hud2_written_tooltip_player"); set(o, s, 1, v) }, &["ToolTip"]),
        (|o, s| set(o, s, 2, vec![1]), &["CalcRotation"]),
        (
            |o, s| {
                let (a, b) = (string(s, "map_marker_player"), string(s, "HUD2_Written_ToolTip_Player"));
                set(o, s, 0, a);
                set(o, s, 1, b);
                set(o, s, 2, vec![1]);
            },
            &["MapImage", "ToolTip", "CalcRotation"],
        ),
    ];
    for (change, fields) in accepted {
        let (mut after, mut strings) = fixture(INFO_CLASS);
        change(&mut after, &mut strings);
        assert_eq!(check_map_info_values(&before, &after, &strings, &loc).unwrap(), *fields);
    }
    // Clearing a tooltip back to empty is allowed.
    let (mut tip, mut strings) = fixture(INFO_CLASS);
    let v = string(&mut strings, "HUD2_Written_ToolTip_Player");
    set(&mut tip, &mut strings, 1, v);
    let (mut cleared, _) = fixture(INFO_CLASS);
    let v = string(&mut strings, "");
    set(&mut cleared, &mut strings, 1, v);
    assert_eq!(check_map_info_values(&tip, &cleared, &strings, &loc).unwrap(), ["ToolTip"]);

    let refused: &[(Change, &str)] = &[
        (|o, s| { let v = string(s, "map_titan"); set(o, s, 0, v) }, "MapImage"),
        (|o, s| { let v = string(s, "Map_Marker_Player"); set(o, s, 0, v) }, "MapImage"),
        (|o, s| { let v = string(s, ""); set(o, s, 0, v) }, "MapImage"),
        (|o, s| { let v = string(s, "HUD2_Missing"); set(o, s, 1, v) }, "ToolTip"),
        (|o, s| { let v = string(s, " HUD2_Written_ToolTip_Player"); set(o, s, 1, v) }, "ToolTip"),
        (|o, s| { let v = string(s, "hud2:HUD2_Written_ToolTip_Player"); set(o, s, 1, v) }, "ToolTip"),
        (|o, s| set(o, s, 2, vec![2]), "CalcRotation"),
        (|o, _| body(o).props.list[1].version = 29, "property list"),
        (|o, s| body(o).props.list[0].ty = intern(s, "bCString"), "property list"),
        (|o, _| body(o).data = ClassData::Raw(vec![2, 0]), "class data"),
    ];
    for (change, expected) in refused {
        let (mut after, mut strings) = fixture(INFO_CLASS);
        change(&mut after, &mut strings);
        let error = check_map_info_values(&before, &after, &strings, &loc).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn map_values_allow_title_bounds_can_use_and_priority_only() {
    let loc = loc();
    let (before, strings) = fixture(CLASS);
    assert!(check_map_values(&before, &before, &strings, &loc).unwrap().is_empty());
    type Change = fn(&mut PropertyObject, &mut Vec<String>);
    let accepted: &[(Change, &[&str])] = &[
        (|o, s| { let v = string(s, "hud2_written_map_default"); set(o, s, 1, v) }, &["Title"]),
        (|o, s| set(o, s, 4, vector(-100.0, 50.0)), &["MapTopLeft"]),
        (|o, s| set(o, s, 5, vector(1e6, -1e6)), &["MapBottomRight"]),
        (|o, s| { let v = proxy(s, Some("CanUse_Map_Vulcan")); set(o, s, 6, v) }, &["CanUse"]),
        (|o, s| set(o, s, 7, 0i32.to_le_bytes().into()), &["Priority"]),
        (|o, s| set(o, s, 7, i32::MAX.to_le_bytes().into()), &["Priority"]),
        (
            |o, s| {
                let v = string(s, "HUD2_Written_Map_Default");
                set(o, s, 1, v);
                set(o, s, 4, vector(0.0, 0.0));
                set(o, s, 5, vector(1.0, -1.0));
                set(o, s, 7, 10i32.to_le_bytes().into());
            },
            &["Title", "MapTopLeft", "MapBottomRight", "Priority"],
        ),
    ];
    for (change, fields) in accepted {
        let (mut after, mut strings) = fixture(CLASS);
        change(&mut after, &mut strings);
        assert_eq!(check_map_values(&before, &after, &strings, &loc).unwrap(), *fields);
    }
    // A registered script may be cleared back to the absent proxy (CanUse default true).
    let (mut scripted, mut strings) = fixture(CLASS);
    let v = proxy(&mut strings, Some("CanUse_Map_LizardScouts"));
    set(&mut scripted, &mut strings, 6, v);
    let (absent, _) = fixture(CLASS);
    assert_eq!(check_map_values(&scripted, &absent, &strings, &loc).unwrap(), ["CanUse"]);

    let refused: &[(Change, &str)] = &[
        (|o, s| { let v = entries(s, &[Some("PC_Hero"), None], 0); set(o, s, 0, v) }, "Marker is frozen"),
        (|o, s| { let v = entries(s, &[], 0); set(o, s, 0, v) }, "Marker is frozen"),
        (|o, s| { let v = string(s, "map_titan"); set(o, s, 2, v) }, "Image is frozen"),
        (|o, s| { let v = string(s, "x"); set(o, s, 3, v) }, "DefaultMarkerImage is frozen"),
        (|o, s| { let v = string(s, ""); set(o, s, 1, v) }, "Title"),
        (|o, s| { let v = string(s, "HUD2_Missing"); set(o, s, 1, v) }, "Title"),
        (|o, s| { let v = string(s, "HUD2_Written_Map_Default "); set(o, s, 1, v) }, "Title"),
        (|o, s| set(o, s, 4, vector(f32::NAN, 2.0)), "nonfinite"),
        (|o, s| set(o, s, 5, vector(f32::INFINITY, -4.0)), "nonfinite"),
        (|o, s| set(o, s, 5, vector(-1.5, -4.0)), "bounds"),
        (|o, s| set(o, s, 5, vector(3.0, 2.0)), "bounds"),
        (|o, s| set(o, s, 4, vector(3.0, -4.0)), "bounds"),
        (|o, s| set(o, s, 5, vector(3.0, 5.0)), "bounds"),
        (|o, s| { let v = proxy(s, Some("canuse_map_vulcan")); set(o, s, 6, v) }, "CanUse"),
        (|o, s| { let v = proxy(s, Some("Rtn_Titan_01")); set(o, s, 6, v) }, "CanUse"),
        (|o, s| { let v = proxy(s, Some("")); set(o, s, 6, v) }, "CanUse"),
        (|o, s| set(o, s, 7, (-1i32).to_le_bytes().into()), "Priority"),
        (|o, s| set(o, s, 7, i32::MIN.to_le_bytes().into()), "Priority"),
        (|o, s| body(o).props.list[7].ty = intern(s, "int"), "property list"),
        (|o, _| body(o).class_version = 1, "class version"),
    ];
    for (change, expected) in refused {
        let (mut after, mut strings) = fixture(CLASS);
        change(&mut after, &mut strings);
        let error = check_map_values(&before, &after, &strings, &loc).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    // Unchanged stock values are retained without lookups (empty catalogue).
    let empty = crate::loc::LocCatalogue::from_tables([]);
    let (mut stock, mut strings) = fixture(CLASS);
    let v = proxy(&mut strings, Some("CanUse_Unregistered"));
    set(&mut stock, &mut strings, 6, v);
    assert!(check_map_values(&stock, &stock, &strings, &empty).unwrap().is_empty());
}
