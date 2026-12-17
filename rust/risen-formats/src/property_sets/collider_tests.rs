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
fn object(
    strings: &mut Vec<String>,
    class: &str,
    version: u16,
    fields: &[(&str, &str)],
    raw: Vec<u8>,
    kind: u32,
) -> PropertyObject {
    let class = intern(strings, class);
    let props = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "bool" => vec![0],
                "float" => 0.1f32.to_le_bytes().to_vec(),
                "short" => 74u16.to_le_bytes().to_vec(),
                _ => [
                    vec![1, 0],
                    (if name == "ShapeType" { kind } else { 0 })
                        .to_le_bytes()
                        .to_vec(),
                ]
                .concat(),
            };
            Property {
                name: intern(strings, name),
                ty: intern(strings, ty),
                version: 30,
                value,
            }
        })
        .collect();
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
            props: Properties {
                version: 201,
                list: props,
            },
            data: ClassData::Raw(raw),
        }),
    }
}
fn shape(strings: &mut Vec<String>, kind: u32, legacy: bool) -> PropertyObject {
    let mut raw = Writer::default();
    raw.u16(74);
    match kind {
        1 | 6 => {
            raw.u16(intern(strings, "fixture._xcom").0);
            raw.u16(0);
        }
        3 | 4 | 5 => {
            for _ in 0..match kind {
                3 => 15,
                4 => 14,
                _ => 4,
            } {
                raw.u32(0);
            }
        }
        _ => unreachable!(),
    }
    raw.u16(1);
    for f in [-1f32, -1., -1., 1., 1., 1., 0., 0., 0.] {
        raw.u32(f.to_bits());
    }
    let mut fields = SHAPE_FIELDS.to_vec();
    if legacy {
        fields.insert(12, ("EnabledAsClimbTarget", "bool"));
    }
    object(strings, SHAPE, 74, &fields, raw.buf, kind)
}
fn collider(strings: &mut Vec<String>, shape: &PropertyObject, fields: usize) -> PropertyObject {
    let mut raw = Writer::default();
    raw.u16(63);
    raw.u32(1);
    shape.write(&mut raw);
    object(strings, CLASS, 63, &PS_FIELDS[..fields], raw.buf, 0)
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}
#[test]
fn collider_reads_all_observed_lists_and_payload_kinds_with_separate_edit_policy() {
    for fields in [6, 7, 8] {
        for kind in [1, 3, 4, 5, 6] {
            for legacy in [false, true] {
                let mut s = Vec::new();
                let shape = shape(&mut s, kind, legacy);
                let o = collider(&mut s, &shape, fields);
                let before = bytes(&o);
                let parsed = PropertyObject::read(&mut Reader::new(&before), &s).unwrap();
                let data = check_collider_schema(&parsed, &s).unwrap();
                assert_eq!(data.shapes.len(), 1);
                assert_eq!(data.shapes[0].kind, kind);
                assert_eq!(
                    data.shapes[0].layout,
                    if legacy {
                        ShapeLayout::LegacyClimbTarget
                    } else {
                        ShapeLayout::Current
                    }
                );
                assert!(data.shapes[0].nonfinite.is_empty());
                assert_eq!(bytes(&parsed), before);
            }
        }
    }
    assert_eq!(super::super::profile(CLASS), Some(false));
    assert_eq!(super::super::class_type(CLASS).unwrap().type_id, 14);
}
#[test]
fn collider_read_only_inspection_keeps_raw_nonfinite_and_unknown_enum_bits_exact() {
    let mut s = Vec::new();
    let mut shape = shape(&mut s, 5, false);
    let b = shape.body.as_mut().unwrap();
    b.props.list[2].value[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
    let ClassData::Raw(raw) = &mut b.data else {
        unreachable!()
    };
    raw[44..48].copy_from_slice(&0x7fc0a123u32.to_le_bytes());
    raw[48..52].copy_from_slice(&f32::INFINITY.to_bits().to_le_bytes());
    let before = bytes(&shape);
    let data = check_collision_shape_schema(&shape, &s).unwrap();
    assert_eq!(
        data.nonfinite,
        vec![
            NonfiniteComponent {
                offset: 44,
                bits: 0x7fc0a123,
                region: "last_position"
            },
            NonfiniteComponent {
                offset: 48,
                bits: f32::INFINITY.to_bits(),
                region: "last_position"
            }
        ]
    );
    assert_eq!(bytes(&shape), before);
    let o = collider(&mut s, &shape, 8);
    assert_eq!(
        check_collider_schema(&o, &s).unwrap().shapes[0].nonfinite,
        data.nonfinite
    );
    // Actual mounted anomaly: all three box extents are negative infinity.
    let mut box_shape = self::shape(&mut s, 3, false);
    let ClassData::Raw(raw) = &mut box_shape.body.as_mut().unwrap().data else {
        unreachable!()
    };
    for offset in [14, 18, 22] {
        raw[offset..offset + 4].copy_from_slice(&0xff800000u32.to_le_bytes());
    }
    let before = bytes(&box_shape);
    let data = check_collision_shape_schema(&box_shape, &s).unwrap();
    assert_eq!(data.nonfinite.len(), 3);
    assert!(
        data.nonfinite
            .iter()
            .all(|c| c.region == "box" && c.bits == 0xff800000)
    );
    assert_eq!(bytes(&box_shape), before);
}
#[test]
fn collider_refuses_wrong_nested_classes_metadata_versions_and_wire_lengths() {
    for mode in 0..18 {
        let mut s = Vec::new();
        let mut shape = shape(&mut s, 5, false);
        let b = shape.body.as_mut().unwrap();
        match mode {
            0 => shape.version += 1,
            1 => b.unknown1 += 1,
            2 => b.unknown2 = 0,
            3 => b.unknown3 += 1,
            4 => b.unknown4 = 1,
            5 => b.unknown5 += 1,
            6 => b.class_version += 1,
            7 => b.props.version += 1,
            8 => b.props.list[0].version += 1,
            9 => b.props.list[0].name = b.props.list[1].name,
            10 => b.props.list[0].ty = b.props.list[1].name,
            11 => b.props.list[4].value = vec![2],
            12 => b.props.list[0].value[2..6].copy_from_slice(&0u32.to_le_bytes()),
            13 => b.class = intern(&mut s, "WrongShape"),
            _ => {
                let ClassData::Raw(raw) = &mut b.data else {
                    unreachable!()
                };
                match mode {
                    14 => raw[0] = 73,
                    15 => raw.push(0),
                    16 => {
                        raw.pop();
                    }
                    _ => raw[18] = 2,
                }
            }
        }
        assert!(
            check_collision_shape_schema(&shape, &s).is_err(),
            "shape case {mode}"
        );
        let o = collider(&mut s, &shape, 8);
        assert!(
            check_collider_schema(&o, &s).is_err(),
            "PS nested case {mode}"
        );
    }
    for mode in 0..7 {
        let mut s = Vec::new();
        let shape = shape(&mut s, 1, false);
        let mut o = collider(&mut s, &shape, 8);
        let b = o.body.as_mut().unwrap();
        match mode {
            0 => b.class_version = 62,
            1 => b.props.list.swap(0, 1),
            2 => {
                b.props.list.remove(2);
            }
            _ => {
                let ClassData::Raw(raw) = &mut b.data else {
                    unreachable!()
                };
                match mode {
                    3 => raw[0] = 62,
                    4 => raw[2..6].copy_from_slice(&u32::MAX.to_le_bytes()),
                    5 => {
                        raw.pop();
                    }
                    _ => raw.push(0),
                }
            }
        }
        assert!(check_collider_schema(&o, &s).is_err(), "PS case {mode}");
    }
    let mut s = Vec::new();
    let mut mesh = shape(&mut s, 1, false);
    let ClassData::Raw(raw) = &mut mesh.body.as_mut().unwrap().data else {
        unreachable!()
    };
    raw[2..4].copy_from_slice(&u16::MAX.to_le_bytes());
    assert!(check_collision_shape_schema(&mesh, &s).is_err());
}

#[test]
fn collider_values_change_only_existing_climbable_and_retain_all_shape_bytes() {
    for fields in [7, 8] {
        let mut s = Vec::new();
        let shape = shape(&mut s, 3, false);
        let before = collider(&mut s, &shape, fields);
        assert!(
            check_collider_values(&before, &before, &s)
                .unwrap()
                .is_empty()
        );
        let mut after = before.clone();
        after.body.as_mut().unwrap().props.list[6].value = vec![1];
        assert_eq!(
            check_collider_values(&before, &after, &s).unwrap(),
            vec!["IsClimbable"]
        );
        assert_eq!(
            check_collider_values(&after, &before, &s).unwrap(),
            vec!["IsClimbable"]
        );
        for i in (0..fields).filter(|&i| i != 6) {
            let mut bad = before.clone();
            let p = &mut bad.body.as_mut().unwrap().props.list[i];
            if p.value.len() == 1 {
                p.value[0] ^= 1;
            } else {
                p.value[2] ^= 1;
            }
            assert!(
                check_collider_values(&before, &bad, &s)
                    .unwrap_err()
                    .contains("frozen")
            );
        }
        let mut bad = before.clone();
        bad.body.as_mut().unwrap().data = ClassData::Raw(vec![63, 0, 0, 0, 0, 0]);
        assert!(
            check_collider_values(&before, &bad, &s)
                .unwrap_err()
                .contains("frozen")
        );
        let mut bad = after.clone();
        let alias = intern(&mut s, "duplicate-name-placeholder");
        s[alias.0 as usize] = "IsClimbable".into();
        bad.body.as_mut().unwrap().props.list[6].name = alias;
        assert!(
            check_collider_values(&before, &bad, &s)
                .unwrap_err()
                .contains("metadata")
        );
    }
}

#[test]
fn collider_value_policy_refuses_missing_flag_and_nonfinite_geometry() {
    let mut s = Vec::new();
    let shape = shape(&mut s, 3, false);
    let before = collider(&mut s, &shape, 6);
    assert!(
        check_collider_values(&before, &before, &s)
            .unwrap_err()
            .contains("missing IsClimbable")
    );
    let mut nonfinite = shape.clone();
    let ClassData::Raw(raw) = &mut nonfinite.body.as_mut().unwrap().data else {
        unreachable!()
    };
    raw[14..18].copy_from_slice(&0xff800000u32.to_le_bytes());
    let bad = collider(&mut s, &nonfinite, 8);
    assert!(
        check_collider_values(&bad, &bad, &s)
            .unwrap_err()
            .contains("nonfinite")
    );
    let before = collider(&mut s, &shape, 8);
    let mut bad = before.clone();
    bad.body.as_mut().unwrap().props.list[6].value = vec![2];
    assert!(check_collider_values(&before, &bad, &s).is_err());
}
