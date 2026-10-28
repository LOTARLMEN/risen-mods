use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
};

fn fixture(version: u16) -> (PropertyObject, Vec<String>, [i32; SKILL_COUNT]) {
    let values = std::array::from_fn(|i| match i {
        0 => i32::MIN,
        1 => i32::MAX,
        2 => -1,
        3 => 0,
        _ => i as i32 * 17 - 200,
    });
    let mut raw = version.to_le_bytes().to_vec();
    for value in values {
        raw.extend(value.to_le_bytes());
    }
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class: StrRef(1),
                unknown3: 1,
                unknown4: 0,
                class_version: version,
                unknown5: 201,
                props: Properties {
                    version: 201,
                    list: vec![],
                },
                data: ClassData::Raw(raw),
            }),
        },
        vec!["".into(), CLASS.into()],
        values,
    )
}
fn bytes(object: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    object.write(&mut w);
    w.buf
}

#[test]
fn skills_observed_versions_decode_all_signed_words_without_changes() {
    for version in [1, 4] {
        let (object, strings, values) = fixture(version);
        let before = bytes(&object);
        let pool = strings.clone();
        let data = check_skills_schema(&object, &strings).unwrap();
        assert_eq!(data.version, version);
        assert_eq!(data.base_values, values);
        assert_eq!(bytes(&object), before);
        assert_eq!(strings, pool);
        // Schema acceptance alone authorizes nothing; edits go through SavePolicy rules.
        assert_eq!(super::super::profile(CLASS), Some(false));
    }
}

#[test]
fn skills_refuse_every_truncated_extended_or_unreviewed_payload_without_rewriting() {
    for version in [1, 4] {
        let (object, strings, _) = fixture(version);
        for length in (0..CLASS_DATA_BYTES).chain(CLASS_DATA_BYTES + 1..=CLASS_DATA_BYTES + 8) {
            let mut bad = object.clone();
            let ClassData::Raw(raw) = &mut bad.body.as_mut().unwrap().data else {
                unreachable!()
            };
            raw.resize(length, 0);
            let before = bytes(&bad);
            assert!(
                check_skills_schema(&bad, &strings).is_err(),
                "v{version}, length {length}"
            );
            assert_eq!(bytes(&bad), before);
        }
        for outer in [0, 1, 2, 3, 4, 5, u16::MAX] {
            for inner in [0, 1, 2, 3, 4, 5, u16::MAX] {
                if outer == version && inner == version {
                    continue;
                }
                let mut bad = object.clone();
                let body = bad.body.as_mut().unwrap();
                body.class_version = outer;
                let ClassData::Raw(raw) = &mut body.data else {
                    unreachable!()
                };
                raw[..2].copy_from_slice(&inner.to_le_bytes());
                if (outer, inner) == (1, 1) || (outer, inner) == (4, 4) {
                    continue;
                }
                let before = bytes(&bad);
                assert!(
                    check_skills_schema(&bad, &strings).is_err(),
                    "versions {outer}/{inner}"
                );
                assert_eq!(bytes(&bad), before);
            }
        }
    }
}

#[test]
fn skills_refuse_missing_bodies_wrong_classes_headers_and_nonempty_properties() {
    let (object, strings, _) = fixture(4);
    let mut empty = object.clone();
    empty.body = None;
    assert!(check_skills_schema(&empty, &strings).is_err());
    for mode in 0..10 {
        let mut bad = object.clone();
        let body = bad.body.as_mut().unwrap();
        match mode {
            0 => bad.version = 2,
            1 => body.class = StrRef(0),
            2 => body.class = StrRef(u16::MAX),
            3 => body.unknown1 = 0,
            4 => body.unknown2 = 0,
            5 => body.unknown3 = 0,
            6 => body.unknown4 = 1,
            7 => body.unknown5 = 200,
            8 => body.props.version = 200,
            _ => body.props.list.push(Property {
                name: StrRef(0),
                ty: StrRef(0),
                version: 30,
                value: vec![],
            }),
        }
        let before = bytes(&bad);
        assert!(check_skills_schema(&bad, &strings).is_err(), "mode {mode}");
        assert_eq!(bytes(&bad), before);
    }
}

#[test]
fn native_domain_table_and_xp_relation() {
    // Pinned against Game.dll/Script_Game.dll by tools/check-gameplay-skills-domain.py.
    assert_eq!(NATIVE_RANGES[STAT_LV], (1, -1));
    assert!(PROTECTIONS.clone().all(|i| NATIVE_RANGES[i] == (-1, -1)));
    assert_eq!(NATIVE_RANGES[7..10], [(0, 200); 3]);
    assert_eq!(NATIVE_RANGES[21], (0, 4));
    assert_eq!(
        [0, 1, 2, 10, 40].map(xp_next),
        [500, 1500, 3000, 33000, 430500]
    );
    assert!(xp_next(2929) <= i64::from(i32::MAX) && xp_next(2930) > i64::from(i32::MAX));
}
