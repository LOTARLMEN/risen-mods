use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
};
fn intern(s: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = s.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    s.push(text.into());
    StrRef((s.len() - 1) as u16)
}
fn fixture(class: &str) -> (PropertyObject, Vec<String>) {
    let mut s = vec![class.into()];
    let version: u16 = if class == CLOCK { 74 } else { 1 };
    let fields = match class {
        CLOCK => CLOCK_FIELDS,
        GAME_SCRIPT => SCRIPT_FIELDS,
        _ => &[],
    };
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match ty {
                "long" => (-1i32).to_le_bytes().to_vec(), // Native u32 bits stay exact, no edit domain implied.
                "float" => 12f32.to_le_bytes().to_vec(),
                _ => [vec![1, 0, 1], intern(&mut s, name).0.to_le_bytes().to_vec()].concat(),
            };
            Property {
                name: intern(&mut s, name),
                ty: intern(&mut s, ty),
                version: 30,
                value,
            }
        })
        .collect();
    let data = if class == PERSISTENCE {
        let name = intern(&mut s, "Sector_A");
        [
            vec![1, 0, 1, 1, 0, 0, 0, 1, 0],
            name.0.to_le_bytes().to_vec(),
            vec![1],
        ]
        .concat()
    } else {
        version.to_le_bytes().to_vec()
    };
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class: StrRef(0),
                unknown3: 1,
                unknown4: 0,
                class_version: version,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(data),
            }),
        },
        s,
    )
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn system_owner_inspection_preserves_payloads_and_retains_disabled_system_profiles() {
    for class in CLASSES {
        assert_eq!(super::super::profile(class).is_some(), class == CLOCK);
        let (o, s) = fixture(class);
        let before = bytes(&o);
        let data = check_system_owner_schema(&o, &s).unwrap();
        assert_eq!(bytes(&o), before);
        if class == CLOCK {
            assert!(matches!(data.values[0], Value::Integer(-1)));
        }
        if class == GAME_SCRIPT {
            assert_eq!(data.values.len(), 7);
        }
        if class == PERSISTENCE {
            assert_eq!(data.sectors, vec![("Sector_A".into(), true)]);
        }
    }
}
#[test]
fn system_owner_inspection_refuses_unreviewed_headers_fields_and_values() {
    for class in CLASSES {
        for mode in 0..13 {
            let (mut o, mut s) = fixture(class);
            let b = o.body.as_mut().unwrap();
            match mode {
                0 => o.version += 1,
                1 => b.unknown1 += 1,
                2 => b.unknown2 = 0,
                3 => b.unknown3 += 1,
                4 => b.unknown4 = 1,
                5 => b.unknown5 += 1,
                6 => b.props.version += 1,
                7 => b.class_version += 1,
                8 => b.data = ClassData::Raw(vec![]),
                9 => b.data = ClassData::Raw(vec![1, 0, 0]),
                10 => b.class = intern(&mut s, "Unreviewed_PS"),
                11 => {
                    if let Some(p) = b.props.list.first_mut() {
                        p.version += 1;
                    } else {
                        b.props.list.push(Property {
                            name: StrRef(0),
                            ty: StrRef(0),
                            version: 30,
                            value: vec![],
                        });
                    }
                }
                _ => {
                    if let Some(p) = b.props.list.first_mut() {
                        p.name = intern(&mut s, "UnknownField");
                    } else if let ClassData::Raw(raw) = &mut b.data {
                        *raw.last_mut().unwrap() = 2;
                    }
                }
            }
            assert!(
                check_system_owner_schema(&o, &s).is_err(),
                "{class} case {mode}"
            );
        }
    }
    let (mut o, s) = fixture(CLOCK);
    o.body.as_mut().unwrap().props.list[7].value = f32::NAN.to_le_bytes().to_vec();
    assert!(
        check_system_owner_schema(&o, &s)
            .unwrap_err()
            .contains("nonfinite")
    );
}
#[test]
fn system_owner_persistence_reuses_registry_duplicate_and_wire_guards() {
    let (o, mut s) = fixture(PERSISTENCE);
    for mode in 0..5 {
        let mut o = o.clone();
        let ClassData::Raw(raw) = &mut o.body.as_mut().unwrap().data else {
            unreachable!()
        };
        match mode {
            0 => raw[2] = 0,
            1 => raw[7] = 2,
            2 => raw[9..11].copy_from_slice(&u16::MAX.to_le_bytes()),
            3 => {
                raw.push(0);
            }
            _ => {
                let entry = raw[7..].to_vec();
                raw[3..7].copy_from_slice(&2u32.to_le_bytes());
                raw.extend(entry);
                let lower = intern(&mut s, "sector_a");
                raw[14..16].copy_from_slice(&lower.0.to_le_bytes());
            }
        }
        assert!(
            check_system_owner_schema(&o, &s).is_err(),
            "persistence {mode}"
        );
    }
}

fn clock_fixture() -> (PropertyObject, Vec<String>) {
    let (mut o, s) = fixture(CLOCK);
    for p in &mut o.body.as_mut().unwrap().props.list[4..7] {
        p.value = 0i32.to_le_bytes().to_vec();
    }
    (o, s)
}
#[test]
fn clock_values_accept_initial_time_and_preserve_other_signed_bits_and_factor() {
    let (before, s) = clock_fixture();
    assert!(check_clock_values(&before, &before, &s).unwrap().is_empty());
    for time in [[0i32, 0, 0], [23, 59, 59], [12, 30, 15]] {
        let mut after = before.clone();
        for (p, v) in after.body.as_mut().unwrap().props.list[4..7]
            .iter_mut()
            .zip(time)
        {
            p.value = v.to_le_bytes().to_vec();
        }
        let changes = check_clock_values(&before, &after, &s).unwrap();
        assert_eq!(changes.len(), if time == [0, 0, 0] { 0 } else { 3 });
    }
    // Unchanged non-stock counters/year/day bits and finite Factor are not normalized or
    // restricted to the stock census values by a time-only edit.
    let mut before = before.clone();
    before.body.as_mut().unwrap().props.list[7].value = 3f32.to_le_bytes().to_vec();
    let mut after = before.clone();
    after.body.as_mut().unwrap().props.list[4].value = 10i32.to_le_bytes().to_vec();
    assert_eq!(check_clock_values(&before, &after, &s).unwrap(), ["Hour"]);
    assert!(super::super::profile(CLOCK).is_some());
}
#[test]
fn clock_values_refuse_time_bounds_frozen_values_and_rebound_metadata() {
    let (before, s) = clock_fixture();
    for (index, values) in [(4, [-1i32, 24]), (5, [-1, 60]), (6, [-1, 60])] {
        for v in values {
            let mut after = before.clone();
            after.body.as_mut().unwrap().props.list[index].value = v.to_le_bytes().to_vec();
            let err = check_clock_values(&before, &after, &s).unwrap_err();
            assert!(err.contains(CLOCK_FIELDS[index].0), "{err}");
        }
    }
    for index in [0, 1, 2, 3, 7] {
        let mut after = before.clone();
        after.body.as_mut().unwrap().props.list[index].value = if index == 7 {
            6f32.to_le_bytes().to_vec()
        } else {
            1i32.to_le_bytes().to_vec()
        };
        assert!(
            check_clock_values(&before, &after, &s)
                .unwrap_err()
                .contains("frozen")
        );
    }
    let mut after = before.clone();
    let mut strings = s.clone();
    let duplicate = StrRef(strings.len() as u16);
    strings.push("Hour".into());
    after.body.as_mut().unwrap().props.list[4].name = duplicate;
    assert!(
        check_clock_values(&before, &after, &strings)
            .unwrap_err()
            .contains("metadata")
    );
    let (script, script_strings) = fixture(GAME_SCRIPT);
    assert!(
        check_clock_values(&script, &script, &script_strings)
            .unwrap_err()
            .contains("wrong class")
    );
}
