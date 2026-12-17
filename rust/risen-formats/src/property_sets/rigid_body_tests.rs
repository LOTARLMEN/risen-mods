use super::*;
use crate::{
    archive::StrRef,
    bin_io::{Reader, Writer},
    props::{ObjectBody, Properties, Property},
};
fn fixture() -> (PropertyObject, Vec<String>) {
    let mut strings = vec![CLASS.to_owned()];
    let list = FIELDS
        .iter()
        .map(|&(name, ty)| {
            let name_index = strings.len();
            strings.extend([name.to_owned(), ty.to_owned()]);
            Property {
                name: StrRef(name_index as u16),
                ty: StrRef((name_index + 1) as u16),
                version: 30,
                value: match ty {
                    "float" => (-1.25f32).to_le_bytes().to_vec(),
                    "bCVector" => [0u8; 12].to_vec(),
                    "bool" => vec![1],
                    _ => [vec![1, 0], u32::MAX.to_le_bytes().to_vec()].concat(),
                },
            }
        })
        .collect();
    let mut raw = vec![0; 86];
    raw[..2].copy_from_slice(&65u16.to_le_bytes());
    raw[2] = 1;
    raw[4] = 1;
    raw[85] = 1;
    raw[5..9].copy_from_slice(&0x7fc0a123u32.to_le_bytes());
    raw[17..21].copy_from_slice(&f32::NEG_INFINITY.to_bits().to_le_bytes());
    for (i, byte) in raw[29..85].iter_mut().enumerate() {
        *byte = i as u8;
    }
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class: StrRef(0),
                unknown3: 1,
                unknown4: 0,
                class_version: 65,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(raw),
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
#[test]
fn rigid_body_inspection_preserves_unreviewed_values_and_raw_state() {
    let (object, strings) = fixture();
    let before = bytes(&object);
    let parsed = PropertyObject::read(&mut Reader::new(&before), &strings).unwrap();
    let data = check_rigid_body_schema(&parsed, &strings).unwrap();
    assert_eq!(data.state_flags, [true, false, true, true]);
    assert_eq!(data.vector_bits[0][0], 0x7fc0a123);
    assert_eq!(data.vector_bits[1][0], f32::NEG_INFINITY.to_bits());
    assert_eq!(data.opaque_blocks[0], std::array::from_fn(|i| i as u8));
    assert_eq!(
        data.opaque_blocks[1],
        std::array::from_fn(|i| (i + 28) as u8)
    );
    assert_eq!(bytes(&parsed), before);
    // Schema success must never opt this class into structural donor operations.
    assert_eq!(super::super::profile(CLASS), Some(false));
    assert_eq!(super::super::class_type(CLASS).unwrap().type_id, 13);
}
#[test]
fn rigid_body_unknown_framing_and_invalid_encodings_refuse_without_rewriting() {
    let (object, strings) = fixture();
    for case in 0..19 {
        let mut changed = object.clone();
        let b = changed.body.as_mut().unwrap();
        match case {
            0 => changed.version = 2,
            1 => b.unknown1 = 2,
            2 => b.unknown2 = 0,
            3 => b.unknown3 = 2,
            4 => b.unknown4 = 1,
            5 => b.class_version = 64,
            6 => b.unknown5 = 202,
            7 => b.props.version = 202,
            8 => {
                b.props.list.pop();
            }
            9 => b.props.list.swap(0, 1),
            10 => b.props.list[0].ty = b.props.list[1].ty,
            11 => b.props.list[0].version = 31,
            12 => b.props.list[13].value[0] = 2,
            13 => b.props.list[0].value = f32::INFINITY.to_le_bytes().to_vec(),
            _ => {
                let ClassData::Raw(raw) = &mut b.data else {
                    unreachable!()
                };
                match case {
                    14 => {
                        raw.pop();
                    }
                    15 => raw.push(0),
                    16 => raw[0] = 64,
                    17 => raw[3] = 2,
                    18 => raw[85] = 2,
                    _ => unreachable!(),
                }
            }
        }
        let before = bytes(&changed);
        assert!(
            check_rigid_body_schema(&changed, &strings).is_err(),
            "case {case}"
        );
        assert_eq!(bytes(&changed), before, "case {case}");
    }
}

fn mass_fixture() -> (PropertyObject, Vec<String>) {
    let (mut o, s) = fixture();
    let b = o.body.as_mut().unwrap();
    b.props.list[0].value = 10f32.to_le_bytes().to_vec();
    b.props.list[12].value[2..6].copy_from_slice(&126u32.to_le_bytes());
    let ClassData::Raw(raw) = &mut b.data else {
        unreachable!()
    };
    for at in [2, 3, 4, 85] {
        raw[at] = 0;
    }
    (o, s)
}
#[test]
fn rigid_body_mass_policy_keeps_raw_state_and_only_accepts_bounded_mass() {
    let (o, s) = mass_fixture();
    let original = bytes(&o);
    assert!(check_rigid_body_values(&o, &o, &s).unwrap().is_empty());
    for mass in [0.2f32, 1., 10., 80., 150., 300.] {
        let mut after = o.clone();
        after.body.as_mut().unwrap().props.list[0].value = mass.to_le_bytes().to_vec();
        let result = check_rigid_body_values(&o, &after, &s).unwrap();
        assert_eq!(
            result,
            if mass == 10. {
                vec![]
            } else {
                vec!["TotalMass"]
            }
        );
        after.body.as_mut().unwrap().props.list[0].value = 10f32.to_le_bytes().to_vec();
        assert_eq!(bytes(&after), original);
    }
    for mass in [
        f32::from_bits(0.2f32.to_bits() - 1),
        0.,
        -1.,
        f32::from_bits(300f32.to_bits() + 1),
        f32::INFINITY,
        f32::NAN,
    ] {
        let mut after = o.clone();
        after.body.as_mut().unwrap().props.list[0].value = mass.to_le_bytes().to_vec();
        assert!(check_rigid_body_values(&o, &after, &s).is_err());
        assert!(check_rigid_body_values(&after, &o, &s).is_err());
    }
    assert_eq!(bytes(&o), original);
}
#[test]
fn rigid_body_mass_policy_refuses_frozen_fields_indices_and_special_state() {
    let (o, mut s) = mass_fixture();
    for i in 1..FIELDS.len() {
        let mut after = o.clone();
        after.body.as_mut().unwrap().props.list[i].value[0] ^= 1;
        assert!(
            check_rigid_body_values(&o, &after, &s).is_err(),
            "field {i}"
        );
    }
    for at in [2, 3, 4, 85, 29, 57] {
        let mut after = o.clone();
        let ClassData::Raw(raw) = &mut after.body.as_mut().unwrap().data else {
            unreachable!()
        };
        raw[at] ^= 1;
        assert!(check_rigid_body_values(&o, &after, &s).is_err(), "raw {at}");
    }
    let mut after = o.clone();
    let name = after.body.as_ref().unwrap().props.list[0].name;
    s.push(s[name.0 as usize].clone());
    after.body.as_mut().unwrap().props.list[0].name = StrRef((s.len() - 1) as u16);
    assert!(check_rigid_body_values(&o, &after, &s).is_err());
    for flag in [1u32, 128, u32::MAX] {
        let mut after = o.clone();
        after.body.as_mut().unwrap().props.list[12].value[2..6]
            .copy_from_slice(&flag.to_le_bytes());
        assert!(check_rigid_body_values(&after, &after, &s).is_err());
    }
}
