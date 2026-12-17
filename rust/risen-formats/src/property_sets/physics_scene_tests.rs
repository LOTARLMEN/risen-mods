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
            let at = strings.len();
            strings.extend([name.to_owned(), ty.to_owned()]);
            Property {
                name: StrRef(at as u16),
                ty: StrRef((at + 1) as u16),
                version: 30,
                value: match ty {
                    "bool" => vec![1],
                    "bCVector" => [0f32, -981., -0.]
                        .into_iter()
                        .flat_map(f32::to_le_bytes)
                        .collect(),
                    _ => (-2f32).to_le_bytes().to_vec(),
                },
            }
        })
        .collect();
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class: StrRef(0),
                unknown3: 1,
                unknown4: 0,
                class_version: 211,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(211u16.to_le_bytes().to_vec()),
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
fn physics_scene_inspection_preserves_signed_values_separately_from_edit_eligibility() {
    let (object, strings) = fixture();
    let before = bytes(&object);
    let parsed = PropertyObject::read(&mut Reader::new(&before), &strings).unwrap();
    let data = check_physics_scene_schema(&parsed, &strings).unwrap();
    assert!(matches!(data.values[0], Value::Bool(true)));
    assert!(matches!(data.values[5], Value::Float(-2.)));
    assert_eq!(bytes(&parsed), before);
    // A class profile is enabled separately; this signed inspection fixture is not an
    // authoring donor because its nine scalar defaults intentionally differ.
    assert!(check_physics_scene_values(&parsed, &parsed, &strings).is_err());
    assert_eq!(super::super::profile(CLASS), Some(false));
    assert_eq!(super::super::class_type(CLASS).unwrap().type_id, 63);
}

#[test]
fn physics_scene_unreviewed_frames_and_bad_values_refuse_without_rewriting() {
    let (object, strings) = fixture();
    for case in 0..24 {
        let mut o = object.clone();
        let b = o.body.as_mut().unwrap();
        match case {
            0 => o.version = 2,
            1 => b.unknown1 = 2,
            2 => b.unknown2 = 0,
            3 => b.unknown3 = 2,
            4 => b.unknown4 = 1,
            5 => b.class_version = 210,
            6 => b.unknown5 = 202,
            7 => b.props.version = 202,
            8 => {
                b.props.list.pop();
            }
            9 => b.props.list.swap(0, 1),
            10 => b.props.list[0].ty = b.props.list[2].ty,
            11 => b.props.list[0].version = 31,
            12 => b.props.list[0].value = vec![2],
            13 => b.props.list[2].value = f32::INFINITY.to_le_bytes().to_vec(),
            14 => b.props.list[1].value[4..8].copy_from_slice(&f32::NAN.to_le_bytes()),
            15 => b.props.list[0].value.push(0),
            16 => {
                b.props.list[1].value.pop();
            }
            17 => b.class = StrRef(u16::MAX),
            18 => o.body = None,
            19 => b.props.list[0].name = StrRef(u16::MAX),
            20 => b.data = ClassData::Raw(vec![210, 0]),
            21 => b.data = ClassData::Raw(vec![211]),
            22 => b.data = ClassData::Raw(vec![211, 0, 0]),
            23 => b.props.list.push(b.props.list[0].clone()),
            _ => unreachable!(),
        }
        let before = bytes(&o);
        assert!(
            check_physics_scene_schema(&o, &strings).is_err(),
            "case {case}"
        );
        assert_eq!(bytes(&o), before, "case {case}");
    }
}

fn authored_fixture() -> (PropertyObject, Vec<String>) {
    let (mut o, s) = fixture();
    let b = o.body.as_mut().unwrap();
    // Keep X/Z canonical stock +0 in this authoring fixture.
    b.props.list[1].value = [0f32, -981., 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    for (p, bits) in b.props.list[2..].iter_mut().zip(DEFAULT_FLOAT_BITS) {
        p.value = bits.to_le_bytes().to_vec();
    }
    (o, s)
}

#[test]
fn physics_scene_value_policy_allows_only_vertical_initial_gravity() {
    let (o, s) = authored_fixture();
    assert!(!check_physics_scene_values(&o, &o, &s).unwrap());
    for y in [-981f32, -980.999, -490.5, -0., 0.] {
        let mut changed = o.clone();
        changed.body.as_mut().unwrap().props.list[1].value[4..8].copy_from_slice(&y.to_le_bytes());
        assert_eq!(
            check_physics_scene_values(&o, &changed, &s).unwrap(),
            y.to_bits() != (-981f32).to_bits()
        );
    }
    for y in [
        -981.001f32,
        0.001,
        f32::MIN,
        f32::MAX,
        f32::NAN,
        f32::INFINITY,
    ] {
        let mut changed = o.clone();
        changed.body.as_mut().unwrap().props.list[1].value[4..8].copy_from_slice(&y.to_le_bytes());
        let bytes_before = bytes(&changed);
        assert!(check_physics_scene_values(&o, &changed, &s).is_err());
        assert!(check_physics_scene_values(&changed, &o, &s).is_err());
        assert_eq!(bytes(&changed), bytes_before);
    }
}

#[test]
fn physics_scene_value_policy_freezes_defaults_and_horizontal_bits() {
    let (o, s) = authored_fixture();
    for i in 0..FIELDS.len() {
        if i == 1 {
            continue;
        }
        let mut changed = o.clone();
        changed.body.as_mut().unwrap().props.list[i].value[0] ^= 1;
        assert!(
            check_physics_scene_values(&o, &changed, &s).is_err(),
            "field {i}"
        );
        assert!(
            check_physics_scene_values(&changed, &o, &s).is_err(),
            "old field {i}"
        );
    }
    for at in [0, 8] {
        let mut changed = o.clone();
        changed.body.as_mut().unwrap().props.list[1].value[at..at + 4]
            .copy_from_slice(&(-0f32).to_le_bytes());
        assert!(check_physics_scene_values(&o, &changed, &s)
            .unwrap_err()
            .contains("bits"));
    }
    let mut other = o.clone();
    let mut strings = s.clone();
    strings.push("GravityVector".into());
    other.body.as_mut().unwrap().props.list[1].name = StrRef((strings.len() - 1) as u16);
    assert!(check_physics_scene_values(&o, &other, &strings)
        .unwrap_err()
        .contains("metadata"));
}
