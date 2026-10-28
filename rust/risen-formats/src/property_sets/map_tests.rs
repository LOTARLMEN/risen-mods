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

fn hud2(keys: &[&str]) -> crate::tab::Tab {
    crate::tab::Tab {
        version: 1,
        format: 1,
        filetime: 0,
        columns: vec![crate::tab::Column {
            version: 1,
            name: "ID".into(),
            rows: keys.iter().map(|&k| k.to_owned()).collect(),
        }],
    }
}

#[test]
fn map_final_save_refuses_late_owner_changes_and_reloads_the_mounted_catalogue() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let keys = ["HUD2_Written_Map_Default", "HUD2_Written_ToolTip_Player"];
    for class in [INFO_CLASS, CLASS] {
        let info = class == INFO_CLASS;
        let (mut stock, mut strings) = fixture(class);
        if !info {
            // A PC_Hero marker is a donor name dependency that this minimal tree cannot resolve.
            body(&mut stock).props.list[0].value = entries(&mut strings, &[], 0);
        }
        let mut peer = stock.clone();
        let b = body(&mut peer);
        b.class = intern(&mut strings, if info { "gCNPC_PS" } else { "gCItem_PS" });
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
            entities: vec![entity(1, vec![]), entity(2, vec![stock.clone(), peer])],
            hierarchy: vec![(0, 1), (-1, -1)],
        };
        // The planned loc key (ToolTip / Title) is the value a fresh catalogue must still hold.
        let mut changed = original.clone();
        let s = &mut changed.archive.strings;
        let key_name = if info { keys[1] } else { keys[0] };
        let planned = if info {
            vec![(1, string(s, key_name)), (2, vec![1])]
        } else {
            vec![
                (1, string(s, key_name)),
                (6, proxy(s, Some("CanUse_Map_Vulcan"))),
                (7, 0i32.to_le_bytes().into()),
            ]
        };
        let key_string = intern(s, key_name).0 as usize;
        for (index, value) in planned {
            body(&mut changed.entities[1].sets[0].object).props.list[index].value = value;
        }
        let loc = crate::loc::LocCatalogue::from_tables([("hud2.tab", &hud2(&keys))]);
        let old = crate::property_sets::template_entries(&original.entities[1].sets);
        let planned_sets = crate::property_sets::template_entries(&changed.entities[1].sets);
        let mut policy =
            SavePolicy::new(class, old.first(), &planned_sets, changed.strings(), true, &loc).unwrap();
        let document = "data/common/templates/map.tple";
        let index = |t: &Tple| {
            let mut b = Builder::new();
            b.add_template(document, t).unwrap();
            b.finish()
        };
        let key = Key {
            namespace: Namespace::Template,
            guid: [2; 16],
        };
        policy.bind_owner(&index(&original), key).unwrap();
        policy.validate(&index(&changed), key, &loc).unwrap();
        let mut unused = changed.clone();
        unused.archive.strings.push("Unused".into());
        policy.validate(&index(&unused), key, &loc).unwrap();

        let root = std::env::temp_dir().join(format!(
            "risen-map-atomic-{}",
            crate::props::format_guid(&crate::lrent::new_guid(), true)
        ));
        let path = root.join(document);
        let ini = root.join("data/ini/loc.ini");
        let tab_path = root.join("data/compiled/strings/hud2.tab");
        for dir in [path.parent().unwrap(), ini.parent().unwrap(), tab_path.parent().unwrap()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin/mountlist_packed.ini"),
            "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/strings\n").unwrap();
        let loc_ini = "[hud2]\nprefix=hud2\ncsv=#G3:/Data/Raw/Strings/hud2.csv\n\
                       bin=#G3:/Data/Compiled/Strings/hud2.tab\n";
        std::fs::write(&ini, loc_ini).unwrap();
        let tab = hud2(&keys).write();
        std::fs::write(&tab_path, &tab).unwrap();
        std::fs::write(&path, original.write()).unwrap();
        let mut vfs = crate::vfs::GameVfs::open(&root).unwrap();
        let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
        let donor = crate::property_sets::Donor::from_template(&changed, 1, class).unwrap();
        let plan = crate::property_sets::plan_template_with_name_dependencies(
            &original,
            &[crate::property_sets::Edit::Replace(donor)],
            &mut vfs,
            &refs,
            document,
        )
        .unwrap();
        assert_eq!(plan.after_bytes(), changed.write());

        // Late values that differ from the plan; some are allowed by R2–R4 on their own.
        type LateValue = fn(&mut Vec<String>) -> Vec<u8>;
        let values: &[(usize, LateValue)] = if info {
            &[
                (0, |s| string(s, "map_titan")),
                (0, |s| string(s, "map_marker_head")),
                (1, |s| string(s, "HUD2_Missing")),
                (1, |s| string(s, "")),
                (2, |_| vec![2]),
                (2, |_| vec![0]),
            ]
        } else {
            &[
                (0, |s| entries(s, &[None], 0)),
                (1, |s| string(s, "HUD2_Missing")),
                (2, |s| string(s, "map_titan")),
                (3, |s| string(s, "x")),
                (4, |_| vector(3.0, -4.0)),
                (5, |_| vector(f32::NAN, -4.0)),
                (6, |s| proxy(s, Some("canuse_map_vulcan"))),
                (6, |s| proxy(s, None)),
                (7, |_| (-1i32).to_le_bytes().into()),
                (7, |_| 1i32.to_le_bytes().into()),
            ]
        };
        let (wrong_peer, unreviewed) = if info {
            ("gCItem_PS", "eCMesh_PS")
        } else {
            ("gCNPC_PS", "gCNavigation_PS")
        };
        fn own(t: &mut Tple) -> &mut ObjectBody {
            body(&mut t.entities[1].sets[0].object)
        }
        let fields = if info { INFO_FIELDS } else { MAP_FIELDS };
        let generic = 17;
        for mode in 0..generic + values.len() {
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
                // Still a loc key, but the planned string binding changed meaning.
                8 => late.archive.strings[key_string] = key_name.to_ascii_lowercase(),
                9 => own(&mut late).data = ClassData::Raw(vec![3, 0]),
                10 => {
                    late.entities[1].sets.remove(0);
                }
                11 => {
                    late.entities[1].sets.remove(1);
                }
                12 | 13 => {
                    let name = if mode == 12 { wrong_peer } else { unreviewed };
                    let peer_class = intern(&mut late.archive.strings, name);
                    late.entities[1].sets[1].class = peer_class;
                    body(&mut late.entities[1].sets[1].object).class = peer_class;
                }
                14 => {
                    let duplicate = StrRef(late.archive.strings.len() as u16);
                    late.archive.strings.push(fields[1].0.into());
                    own(&mut late).props.list[1].name = duplicate;
                }
                15 => late.entities[1].sets[0].id ^= 1,
                16 => late.entities[0].flags[0] ^= 1,
                _ => {
                    let (field, value) = values[mode - generic];
                    let bytes = value(&mut late.archive.strings);
                    own(&mut late).props.list[field].value = bytes;
                }
            }
            let err = policy.validate(&index(&late), key, &loc).unwrap_err();
            assert!(err.contains(class), "{class} late {mode}: {err}");
            let mut save =
                crate::document::Plan::write(&root, &path, Some(original.write()), late.write(), false)
                    .unwrap();
            save.guard_references(plan.reference_guard.clone().unwrap())
                .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(err.contains(class), "{class} late save {mode}: {err}");
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            assert!(!root.join("risen-mods/backup").exists());
        }

        // Owner frames remain exactly planned. Only a fresh catalogue recheck can catch these.
        let other_key = if info { keys[0] } else { keys[1] };
        let removed = crate::loc::LocCatalogue::from_tables([("hud2.tab", &hud2(&[other_key]))]);
        assert!(
            policy
                .validate(&index(&changed), key, &removed)
                .unwrap_err()
                .contains("not a")
        );
        let removed_tab = hud2(&[other_key]).write();
        for case in ["key", "loc.ini", "table"] {
            match case {
                "key" => std::fs::write(&tab_path, &removed_tab).unwrap(),
                "loc.ini" => std::fs::remove_file(&ini).unwrap(),
                _ => std::fs::remove_file(&tab_path).unwrap(),
            }
            // Prove that the plan's cached catalogue would still approve the target.
            assert!(refs.loc_catalogue().unwrap().contains(key_name));
            for out in [None, Some(root.join("risen-mods/build/staged/late.tple"))] {
                let save = plan
                    .save_plan(
                        &crate::document::Target::file(&vfs, &path, &original.write()),
                        out.as_deref(),
                    )
                    .unwrap();
                let err = save.apply().unwrap_err().to_string();
                let expected = if case == "key" { class } else { "MapInfo/Map final save" };
                assert!(err.contains(expected), "{class} {case}: {err}");
                assert_eq!(std::fs::read(&path).unwrap(), original.write());
                if let Some(out) = out {
                    assert!(!out.exists());
                }
                assert!(!root.join("risen-mods/backup").exists());
            }
            std::fs::write(&ini, loc_ini).unwrap();
            std::fs::write(&tab_path, &tab).unwrap();
        }

        // A string table written in the same transaction is refused, even an unchanged one.
        for table in [tab.clone(), removed_tab.clone()] {
            let mut save = plan
                .save_plan(&crate::document::Target::file(&vfs, &path, &original.write()), None)
                .unwrap();
            save.merge(
                crate::document::Plan::write(&root, &tab_path, Some(tab.clone()), table, false)
                    .unwrap(),
            )
            .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(err.contains("string-table"), "{class}: {err}");
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            assert_eq!(std::fs::read(&tab_path).unwrap(), tab);
            assert!(!root.join("risen-mods/backup").exists());
        }

        // The restored mounted state saves and restores atomically.
        let saved = plan
            .save_plan(&crate::document::Target::file(&vfs, &path, &original.write()), None)
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), changed.write());
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original.write());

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
                .starts_with("risen-map-atomic-")
        );
        std::fs::remove_dir_all(resolved).unwrap();
    }
}
