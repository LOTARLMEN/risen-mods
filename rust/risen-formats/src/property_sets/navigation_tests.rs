use super::*;
use crate::{
    archive::StrRef,
    bin_io::{Reader, Writer},
    props::{ObjectBody, Properties, Property},
};

fn intern(s: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = s.iter().position(|v| v == text) {
        return StrRef(i as u16);
    }
    s.push(text.into());
    StrRef((s.len() - 1) as u16)
}
fn fixture(class: &str, schema: &Schema, raw_len: usize) -> (PropertyObject, Vec<String>) {
    let mut strings = Vec::new();
    let object = fixture_in(&mut strings, class, schema, raw_len);
    (object, strings)
}

pub(crate) fn stock_fixture(strings: &mut Vec<String>, class: &str) -> PropertyObject {
    let catalogue = &CATALOGUE.classes[class];
    fixture_in(strings, class, &catalogue.schemas[0], catalogue.raw_len)
}

pub(crate) fn stock_fixture_version(
    strings: &mut Vec<String>,
    class: &str,
    version: u16,
) -> PropertyObject {
    let catalogue = &CATALOGUE.classes[class];
    let schema = catalogue
        .schemas
        .iter()
        .find(|schema| schema.wire_version == version)
        .unwrap();
    fixture_in(strings, class, schema, catalogue.raw_len)
}

fn fixture_in(
    strings: &mut Vec<String>,
    class: &str,
    schema: &Schema,
    raw_len: usize,
) -> PropertyObject {
    let class = intern(strings, class);
    let fields = schema
        .fields
        .iter()
        .map(|(name, ty)| {
            let value = match ty.as_str() {
                "bool" => vec![1],
                "long" => (-1i32).to_le_bytes().to_vec(),
                "float" => (-1.25f32).to_le_bytes().to_vec(),
                "bCVector" => [0f32, -1.25, -0.]
                    .into_iter()
                    .flat_map(f32::to_le_bytes)
                    .collect(),
                "bCString" => intern(strings, "Observed group").0.to_le_bytes().to_vec(),
                "eCEntityProxy" | "eCScriptProxyScript" => vec![1, 0, 0],
                ty if ty.starts_with("bTPropertyContainer<") => {
                    [vec![1, 0], u32::MAX.to_le_bytes().to_vec()].concat()
                }
                ty if ty.starts_with("bT") => vec![1, 0, 0, 0, 0],
                _ => panic!("unhandled test type {ty}"),
            };
            Property {
                name: intern(strings, name),
                ty: intern(strings, ty),
                version: 30,
                value,
            }
        })
        .collect();
    let mut raw = schema.wire_version.to_le_bytes().to_vec();
    if raw_len == 10 {
        raw.extend([0xff, 0x80, 0, 0x7f, 0, 1, 2, 3]);
    }
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class,
            unknown3: 1,
            unknown4: 0,
            class_version: schema.class_version,
            unknown5: 201,
            props: Properties {
                version: 201,
                list: fields,
            },
            data: ClassData::Raw(raw),
        }),
    }
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn navigation_all_observed_frames_preserve_dates_legacy_fields_and_raw_enums() {
    assert_eq!(CATALOGUE.classes.len(), CLASSES.len());
    let mut count = 0;
    for (class, c) in &CATALOGUE.classes {
        for s in &c.schemas {
            let (o, strings) = fixture(class, s, c.raw_len);
            let before = bytes(&o);
            let parsed = PropertyObject::read(&mut Reader::new(&before), &strings).unwrap();
            let data = check_navigation_schema(&parsed, &strings).unwrap();
            assert_eq!(
                data.type_id,
                super::super::class_type(class).unwrap().type_id
            );
            assert_eq!(data.wire_version, s.wire_version);
            assert_eq!(
                data.timestamp_bytes,
                c.raw_len
                    .eq(&10)
                    .then_some([0xff, 0x80, 0, 0x7f, 0, 1, 2, 3])
            );
            assert_eq!(data.values.len(), s.fields.len());
            assert_eq!(bytes(&parsed), before);
            assert_eq!(super::super::profile(class), None);
            count += 1;
        }
    }
    assert_eq!(count, 18);
}

#[test]
fn navigation_malformed_headers_payloads_and_fields_refuse_without_rewriting() {
    let mut refusals = 0;
    for (class, c) in &CATALOGUE.classes {
        for s in &c.schemas {
            for mode in 0..18 {
                let (mut o, strings) = fixture(class, s, c.raw_len);
                let b = o.body.as_mut().unwrap();
                match mode {
                    0 => o.version = 2,
                    1 => b.unknown1 = 2,
                    2 => b.unknown2 = 0,
                    3 => b.unknown3 = 2,
                    4 => b.unknown4 = 1,
                    5 => b.class_version = u16::MAX,
                    6 => b.unknown5 = 202,
                    7 => b.props.version = 202,
                    8..=10 => {
                        let ClassData::Raw(raw) = &mut b.data else {
                            unreachable!()
                        };
                        match mode {
                            8 => {
                                raw.pop();
                            }
                            9 => raw.push(0),
                            _ => raw[..2].copy_from_slice(&u16::MAX.to_le_bytes()),
                        }
                    }
                    11 => b.class = StrRef(u16::MAX),
                    12 => o.body = None,
                    13..=17 if b.props.list.is_empty() => continue,
                    13 => {
                        b.props.list.pop();
                    }
                    14 => b.props.list[0].version = 31,
                    15 if b.props.list.len() < 2 => continue,
                    15 => b.props.list.swap(0, 1),
                    16 => b.props.list[0].ty = StrRef(u16::MAX),
                    17 => b.props.list[0].value = vec![255],
                    _ => unreachable!(),
                }
                let before = bytes(&o);
                assert!(
                    check_navigation_schema(&o, &strings).is_err(),
                    "{class} mode {mode}"
                );
                assert_eq!(bytes(&o), before);
                refusals += 1;
            }
        }
    }
    assert!(refusals >= 300);
    println!("Navigation malformed frame refusals: {refusals}");
}
