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
const OWNER: PropertyId = PropertyId {
    guid: [7; 16],
    extra: 0,
};
/// `name` indexes the fixture table: 0 = "", 1 = "Bandits".
fn current(name: u16, is_leader: u8, owner: &PropertyId) -> Vec<u8> {
    let mut raw = 3u16.to_le_bytes().to_vec();
    raw.extend(name.to_le_bytes());
    raw.extend([is_leader, 1, 0, 1]);
    raw.extend(owner.guid);
    raw.extend(owner.extra.to_le_bytes());
    raw
}
fn fixture(version: u16, fields: &[(&str, &str)], data: Vec<u8>) -> (PropertyObject, Vec<String>) {
    // Index 1 is reserved for the party name of `current` fixtures.
    let mut strings = vec![String::new(), "Bandits".into()];
    let list = fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "bCString" => vec![0, 0],
                "bool" => vec![0],
                "eCEntityProxy" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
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
                class_version: version,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(data),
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
fn raw_mut(object: &mut PropertyObject) -> &mut Vec<u8> {
    match &mut object.body.as_mut().unwrap().data {
        ClassData::Raw(raw) => raw,
        _ => unreachable!(),
    }
}

#[test]
fn party_observed_layouts_decode_without_changes() {
    let named = current(1, 1, &OWNER);
    for (version, fields, data, layout, member) in [
        (
            3,
            CURRENT_FIELDS,
            current(0, 0, &OWNER),
            PartyLayout::Current,
            Some(("", false)),
        ),
        (
            3,
            CURRENT_FIELDS,
            named,
            PartyLayout::Current,
            Some(("Bandits", true)),
        ),
        (
            3,
            CURRENT_FIELDS_NO_REJOIN,
            current(0, 0, &OWNER),
            PartyLayout::CurrentWithoutAutoRejoin,
            Some(("", false)),
        ),
        (
            1,
            LEGACY_V1_FIELDS,
            LEGACY_V1_DATA.to_vec(),
            PartyLayout::LegacyV1,
            None,
        ),
        (
            2,
            LEGACY_V2_FIELDS,
            LEGACY_V2_DATA.to_vec(),
            PartyLayout::LegacyV2,
            None,
        ),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let before = bytes(&object);
        let data = check_party_schema(&object, &strings).unwrap();
        assert_eq!((data.version, data.layout), (version, layout));
        assert_eq!(
            data.member.as_ref().map(|m| (m.name.as_str(), m.is_leader)),
            member
        );
        if let Some(m) = &data.member {
            assert_eq!(m.owner, OWNER);
        }
        assert_eq!(check_owner_proxy(&data, &OWNER), Ok(()));
        assert_eq!(bytes(&object), before);
    }
    // Schema acceptance alone authorizes nothing; edits go through SavePolicy rules.
    assert_eq!(super::super::profile(CLASS), Some(false));
}

#[test]
fn party_refuses_unobserved_payloads_and_layouts() {
    let cases: Vec<(&str, Box<dyn Fn(&mut PropertyObject, &mut Vec<String>)>)> = vec![
        (
            "unreviewed class version 0",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().class_version = 0;
                *raw_mut(o) = vec![0, 0];
            }),
        ),
        (
            "unreviewed class version 4",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().class_version = 4;
                raw_mut(o)[0] = 4;
            }),
        ),
        (
            "unreviewed v3 class data",
            Box::new(|o, _| raw_mut(o)[0] = 4),
        ),
        (
            "unreviewed v3 class data",
            Box::new(|o, _| raw_mut(o).push(0)),
        ),
        (
            "party name index out of range",
            Box::new(|o, _| raw_mut(o)[2] = 0xff),
        ),
        ("IsLeader is not 0/1", Box::new(|o, _| raw_mut(o)[4] = 2)),
        (
            "unreviewed owner proxy header",
            Box::new(|o, _| raw_mut(o)[5] = 2),
        ),
        (
            "unreviewed owner proxy header",
            Box::new(|o, _| raw_mut(o)[7] = 0),
        ),
        // An absent proxy as native would write it (3 bytes) changes the payload length.
        (
            "unreviewed v3 class data",
            Box::new(|o, _| {
                let raw = raw_mut(o);
                raw[7] = 0;
                raw.truncate(8);
            }),
        ),
        (
            "unreviewed property list/type/version",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list.pop();
            }),
        ),
        (
            "unreviewed property list/type/version",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list[0].version = 31;
            }),
        ),
        (
            "invalid Waiting",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list[1].value = vec![0, 0];
            }),
        ),
        (
            "unreviewed object/property header",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().unknown5 = 200;
            }),
        ),
        (
            "wrong class",
            Box::new(|o, s| {
                let class = intern(s, "gCSkills_PS");
                o.body.as_mut().unwrap().class = class;
            }),
        ),
    ];
    for (reason, change) in cases {
        let (mut object, mut strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
        change(&mut object, &mut strings);
        let before = bytes(&object);
        let error = check_party_schema(&object, &strings).unwrap_err();
        assert!(error.contains(reason), "{reason}: {error}");
        assert_eq!(bytes(&object), before);
    }
    // Legacy versions only with their exact observed payload and list.
    for (version, fields, data) in [
        (1, LEGACY_V1_FIELDS, vec![1, 0, 1, 1, 0, 0, 0]),
        (1, LEGACY_V1_FIELDS, vec![1, 0, 0, 0, 0, 0, 0]),
        (1, CURRENT_FIELDS, LEGACY_V1_DATA.to_vec()),
        (2, LEGACY_V2_FIELDS, vec![2, 0, 0]),
        (2, CURRENT_FIELDS, LEGACY_V2_DATA.to_vec()),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let error = check_party_schema(&object, &strings).unwrap_err();
        assert!(error.contains("legacy layout"), "{error}");
    }
}

#[test]
fn party_owner_proxy_must_be_the_owning_entity() {
    let (object, strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
    let data = check_party_schema(&object, &strings).unwrap();
    for other in [
        PropertyId {
            guid: [8; 16],
            extra: 0,
        },
        PropertyId {
            guid: OWNER.guid,
            extra: 1,
        },
    ] {
        assert!(check_owner_proxy(&data, &other)
            .unwrap_err()
            .contains("owner proxy is not the owning entity"));
    }
    // v1/v2 carry no owner proxy.
    let (object, strings) = fixture(1, LEGACY_V1_FIELDS, LEGACY_V1_DATA.to_vec());
    let data = check_party_schema(&object, &strings).unwrap();
    assert_eq!(
        check_owner_proxy(
            &data,
            &PropertyId {
                guid: [8; 16],
                extra: 0
            }
        ),
        Ok(())
    );
}

#[test]
fn party_values_refuse_legacy_layouts_and_property_list_changes() {
    for (version, fields, data) in [
        (1, LEGACY_V1_FIELDS, LEGACY_V1_DATA.to_vec()),
        (2, LEGACY_V2_FIELDS, LEGACY_V2_DATA.to_vec()),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let err = check_party_values(&object, &object, &strings).unwrap_err();
        assert!(err.contains("legacy layouts"), "{err}");
    }
    let (full, strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
    assert_eq!(check_party_values(&full, &full, &strings), Ok(None));
    // Same string table: drop AutoRejoin to get the CurrentWithoutAutoRejoin list.
    let mut short = full.clone();
    short.body.as_mut().unwrap().props.list.remove(2);
    let err = check_party_values(&full, &short, &strings).unwrap_err();
    assert!(err.contains("property list"), "{err}");
}
