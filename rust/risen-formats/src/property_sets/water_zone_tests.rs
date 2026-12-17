use super::*;
#[path = "water_zone_save_tests.rs"]
mod save_tests;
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
fn floats(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
/// One sub-zone payload: version, FaceNormal, CoveringPoint, SquareRadius, RadiusOffset, MinX..MaxZ.
fn sub_zone(version: u16, points: &[[f32; 3]], point_header: u8) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(version);
    w.bytes(&floats(&[0.0, 1.0, 0.0]));
    w.u8(point_header);
    w.u32(points.len() as u32);
    for p in points {
        w.bytes(&floats(p));
    }
    w.bytes(&floats(&[2500.0, 1.0, 2.0, 3.0, -50.0, 50.0, -40.0, 40.0]));
    w.buf
}
fn sub_zones(elements: &[Vec<u8>]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u8(1);
    w.u32(elements.len() as u32);
    for e in elements {
        w.bytes(e);
    }
    w.buf
}
fn proxy(id: Option<u8>) -> Vec<u8> {
    match id {
        Some(id) => [vec![1, 0, 1], vec![id; 16], vec![0; 4]].concat(),
        None => vec![1, 0, 0],
    }
}
fn fixture() -> (PropertyObject, Vec<String>) {
    let mut strings = vec![String::new()];
    let points = [[-50.0, 0.0, -40.0], [50.0, 0.0, -40.0], [0.0, 0.0, 40.0]];
    let list = FIELDS
        .iter()
        .map(|&(name, ty)| {
            let value = match name {
                "SubZones" => sub_zones(&[sub_zone(201, &points, 1), sub_zone(201, &[], 1)]),
                "UseWadeMovement" => vec![1],
                "EffectMaterial" => intern(&mut strings, "lava").0.to_le_bytes().to_vec(),
                "DepthRange" => floats(&[200.0]),
                "OnContact" => {
                    let s = intern(&mut strings, "OnTouchLava");
                    [vec![1, 0, 1], s.0.to_le_bytes().to_vec()].concat()
                }
                "EmitterTemplate" => proxy(Some(7)),
                "Emitter" => proxy(None),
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
                class_version: 79,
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
fn water_zone_observed_layout_decodes_with_native_sub_zone_names_without_changing_bytes() {
    assert!(super::super::profile(CLASS).is_some());
    let (o, strings) = fixture();
    let before = bytes(&o);
    let data = check_water_zone_schema(&o, &strings).unwrap();
    assert_eq!(bytes(&o), before);
    assert_eq!(data.sub_zones.len(), 2);
    let first = &data.sub_zones[0];
    assert_eq!(first.face_normal, [0.0, 1.0, 0.0]);
    assert_eq!(first.covering_points.len(), 3);
    assert_eq!(
        (first.square_radius, first.radius_offset),
        (2500.0, [1.0, 2.0, 3.0])
    );
    assert_eq!(
        (first.min_x, first.max_x, first.min_z, first.max_z),
        (-50.0, 50.0, -40.0, 40.0)
    );
    assert!(data.sub_zones[1].covering_points.is_empty());
    assert!(data.use_wade_movement);
    assert_eq!(data.effect_material, "lava");
    assert_eq!(data.depth_range, 200.0);
    assert_eq!(data.on_contact.as_deref(), Some("OnTouchLava"));
    assert_eq!(data.emitter_template.map(|id| id.guid), Some([7; 16]));
    assert_eq!(data.emitter, None);
    // An empty SubZones array keeps its u8 1 + count 0 header.
    let (mut empty, strings) = fixture();
    body(&mut empty).props.list[0].value = sub_zones(&[]);
    assert!(
        check_water_zone_schema(&empty, &strings)
            .unwrap()
            .sub_zones
            .is_empty()
    );
}

#[test]
fn water_zone_schema_refuses_unreviewed_headers_lists_class_data_and_sub_zone_wire() {
    type Mutate = fn(&mut PropertyObject, &mut Vec<String>);
    let cases: &[(Mutate, &str)] = &[
        (|o, _| body(o).class_version = 78, "class version"),
        (|o, _| body(o).data = ClassData::Raw(vec![]), "class data"),
        (
            |o, _| body(o).data = ClassData::Raw(vec![2, 0]),
            "class data",
        ),
        (
            |o, _| body(o).data = ClassData::Raw(vec![1, 0, 0]),
            "class data",
        ),
        (|o, _| body(o).unknown5 = 200, "header"),
        (|o, _| o.version = 2, "header"),
        (|o, s| body(o).class = intern(s, "gCMap_PS"), "wrong class"),
        (|o, _| body(o).props.list.swap(1, 2), "property list"),
        (|o, _| body(o).props.list[6].version = 29, "property list"),
        (
            |o, s| body(o).props.list[5].ty = intern(s, "eCEntityProxy"),
            "property list",
        ),
        (
            |o, _| {
                body(o).props.list.pop();
            },
            "property list",
        ),
        (
            |o, _| body(o).props.list[1].value = vec![],
            "invalid UseWadeMovement",
        ),
        // Empty array forms other than the observed u8 1 + count 0.
        (|o, _| body(o).props.list[0].value = vec![], "SubZones wire"),
        (
            |o, _| body(o).props.list[0].value = vec![0],
            "SubZones wire",
        ),
        (
            |o, _| body(o).props.list[0].value = sub_zones(&[sub_zone(1, &[], 1)]),
            "SubZones",
        ),
        (
            |o, _| body(o).props.list[0].value = sub_zones(&[sub_zone(200, &[], 1)]),
            "sub-zone version",
        ),
        (
            |o, _| body(o).props.list[0].value = sub_zones(&[sub_zone(201, &[], 0)]),
            "SubZones",
        ),
    ];
    for (i, (mutate, expected)) in cases.iter().enumerate() {
        let (mut o, mut strings) = fixture();
        mutate(&mut o, &mut strings);
        let error = check_water_zone_schema(&o, &strings).unwrap_err();
        assert!(error.contains(expected), "case {i} {expected}: {error}");
    }
    // The shortened CoveringPoint form (u8 0 without a count) decodes as an empty point list
    // here but is not native-readable (OnRead reads the u32 unconditionally): refused.
    let (mut o, strings) = fixture();
    let mut short = sub_zone(201, &[], 1);
    short.drain(15..19);
    short[14] = 0;
    body(&mut o).props.list[0].value = sub_zones(&[short]);
    let error = check_water_zone_schema(&o, &strings).unwrap_err();
    assert!(error.contains("CoveringPoint header"), "{error}");
}

fn index(strings: &[String], o: &PropertyObject, name: &str) -> usize {
    o.body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .position(|p| strings[p.name.0 as usize] == name)
        .unwrap()
}
fn set_raw(o: &mut PropertyObject, strings: &[String], name: &str, raw: Vec<u8>) {
    let at = index(strings, o, name);
    body(o).props.list[at].value = raw;
}
fn set_string(o: &mut PropertyObject, strings: &mut Vec<String>, name: &str, text: &str) {
    let s = intern(strings, text).0.to_le_bytes().to_vec();
    set_raw(o, strings, name, s);
}
fn set_script(o: &mut PropertyObject, strings: &mut Vec<String>, text: Option<&str>) {
    let raw = match text {
        Some(text) => [
            vec![1, 0, 1],
            intern(strings, text).0.to_le_bytes().to_vec(),
        ]
        .concat(),
        None => vec![1, 0, 0],
    };
    set_raw(o, strings, "OnContact", raw);
}
fn template(guid: [u8; 16], extra: u32) -> Vec<u8> {
    [vec![1, 0, 1], guid.to_vec(), extra.to_le_bytes().to_vec()].concat()
}
const WATER: [u8; 16] = EMITTER_TEMPLATES[1].1;
const FOG: [u8; 16] = EMITTER_TEMPLATES[0].1;
fn mounted(id: &PropertyId) -> bool {
    id.guid == WATER || id.guid == FOG
}

#[test]
fn water_zone_values_accept_reviewed_replacements_and_retain_unchanged_stock_values() {
    let (before, mut strings) = fixture();
    assert_eq!(
        check_water_zone_values(&before, &before, &strings, &mounted).unwrap(),
        Vec::<&str>::new()
    );
    let mut after = before.clone();
    set_raw(&mut after, &strings, "UseWadeMovement", vec![0]);
    set_raw(&mut after, &strings, "DepthRange", floats(&[3000.0]));
    set_string(&mut after, &mut strings, "EffectMaterial", "water");
    set_script(&mut after, &mut strings, None);
    set_raw(&mut after, &strings, "EmitterTemplate", template(WATER, 0));
    assert_eq!(
        check_water_zone_values(&before, &after, &strings, &mounted).unwrap(),
        [
            "UseWadeMovement",
            "EffectMaterial",
            "DepthRange",
            "OnContact",
            "EmitterTemplate"
        ]
    );
    // Every material, the stock script back, the fog template and clearing the template.
    for material in ALLOWED_MATERIALS {
        let mut m = before.clone();
        set_string(&mut m, &mut strings, "EffectMaterial", material);
        check_water_zone_values(&before, &m, &strings, &mounted).unwrap();
    }
    let mut back = after.clone();
    set_script(&mut back, &mut strings, Some("OnTouchLava"));
    set_raw(&mut back, &strings, "EmitterTemplate", template(FOG, 0));
    assert_eq!(
        check_water_zone_values(&after, &back, &strings, &mounted).unwrap(),
        ["OnContact", "EmitterTemplate"]
    );
    let mut cleared = before.clone();
    set_raw(&mut cleared, &strings, "EmitterTemplate", proxy(None));
    assert_eq!(
        check_water_zone_values(&before, &cleared, &strings, &mounted).unwrap(),
        ["EmitterTemplate"]
    );
    // The fixture's non-stock template [7; 16] and a set (missing) Emitter are retained unchanged.
    let (mut stock, strings) = fixture();
    set_raw(&mut stock, &strings, "Emitter", proxy(Some(9)));
    let mut edited = stock.clone();
    set_raw(&mut edited, &strings, "DepthRange", floats(&[150.0]));
    assert_eq!(
        check_water_zone_values(&stock, &edited, &strings, &|_| false).unwrap(),
        ["DepthRange"]
    );
}

#[test]
fn water_zone_values_refuse_out_of_domain_frozen_and_unresolved_edits() {
    type Mutate = fn(&mut PropertyObject, &mut Vec<String>);
    let cases: &[(Mutate, &str)] = &[
        (
            |o, s| set_raw(o, s, "DepthRange", floats(&[0.0])),
            "DepthRange must be > 0",
        ),
        (
            |o, s| set_raw(o, s, "DepthRange", floats(&[-1.0])),
            "DepthRange must be > 0",
        ),
        (
            |o, s| set_raw(o, s, "DepthRange", floats(&[f32::NAN])),
            "nonfinite",
        ),
        (
            |o, s| set_raw(o, s, "DepthRange", floats(&[f32::INFINITY])),
            "nonfinite",
        ),
        (
            |o, s| set_raw(o, s, "UseWadeMovement", vec![2]),
            "noncanonical",
        ),
        (
            |o, s| set_string(o, s, "EffectMaterial", "Water"),
            "not a stock material",
        ),
        (
            |o, s| set_string(o, s, "EffectMaterial", " water"),
            "not a stock material",
        ),
        (
            |o, s| set_string(o, s, "EffectMaterial", "mud"),
            "not a stock material",
        ),
        (
            |o, s| set_string(o, s, "EffectMaterial", ""),
            "not a stock material",
        ),
        (|o, s| set_script(o, s, Some("ontouchlava")), "OnContact"),
        (
            |o, s| set_script(o, s, Some("OnEnterWater_Player")),
            "OnContact",
        ),
        (|o, s| set_script(o, s, Some("OnTouchLava ")), "OnContact"),
        (
            |o, s| set_raw(o, s, "EmitterTemplate", template([8; 16], 0)),
            "not a stock emitter template",
        ),
        (
            |o, s| set_raw(o, s, "EmitterTemplate", template(WATER, 1)),
            "not a stock emitter template",
        ),
        (
            |o, s| set_raw(o, s, "Emitter", proxy(Some(3))),
            "Emitter is frozen",
        ),
        (
            |o, s| set_raw(o, s, "SubZones", sub_zones(&[sub_zone(201, &[], 1)])),
            "SubZones is frozen",
        ),
        (
            |o, s| {
                let at = index(s, o, "DepthRange");
                s.push("DepthRange".into());
                body(o).props.list[at].name = StrRef((s.len() - 1) as u16);
            },
            "metadata must stay byte-exact",
        ),
        (
            |o, _| {
                body(o).props.list.pop();
            },
            "property list",
        ),
        (
            |o, _| body(o).data = ClassData::Raw(vec![2, 0]),
            "class data",
        ),
    ];
    for (i, (mutate, expected)) in cases.iter().enumerate() {
        let (before, mut strings) = fixture();
        let mut after = before.clone();
        mutate(&mut after, &mut strings);
        let error = check_water_zone_values(&before, &after, &strings, &mounted).unwrap_err();
        assert!(error.contains(expected), "case {i} {expected}: {error}");
    }
    // A stock template GUID that the mounted templates do not resolve.
    let (before, strings) = fixture();
    let mut after = before.clone();
    set_raw(&mut after, &strings, "EmitterTemplate", template(FOG, 0));
    let error =
        check_water_zone_values(&before, &after, &strings, &|id| id.guid == WATER).unwrap_err();
    assert!(error.contains("does not resolve"), "{error}");
}
