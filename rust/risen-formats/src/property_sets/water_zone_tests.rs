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
    // Schema acceptance enables no edit profile.
    assert_eq!(super::super::profile(CLASS), None);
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
