//! Read-only corpus validation of typed property codecs. From rust/:
//! cargo run --release -p risen-formats --example typed_values_check -- ../../data/common/projects.pak ../../data/common/templates.pak
//! All edits are performed in memory; no files in the installation are written.
use risen_formats::{
    lrent::{Lrent, PropertyId},
    pak::Pak,
    props::{ClassData, PropertyObject},
    tple::Tple,
    value::Value,
    world::ProjectFile,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
struct Counts {
    decoded: usize,
    opaque: usize,
    refused: usize,
    mutations: usize,
}
#[derive(Default, Serialize)]
struct Check {
    files: usize,
    values: usize,
    types: BTreeMap<String, Counts>,
    enum_values: BTreeMap<String, BTreeMap<u32, usize>>,
    enum_unknown_values: BTreeMap<String, BTreeMap<u32, usize>>,
    enum_unresolved_types: BTreeMap<String, BTreeMap<u32, usize>>,
    refused_samples: Vec<String>,
    #[serde(skip)]
    mutated: BTreeSet<String>,
}

fn alternative(value: &Value) -> Option<Value> {
    fn number(v: f32) -> f32 {
        if v == 0. { 1. } else { 0. }
    }
    Some(match value {
        Value::Bool(v) => Value::Bool(!v),
        Value::Integer(v) => Value::Integer(if *v == 0 { 1 } else { 0 }),
        Value::Float(v) => Value::Float(number(*v)),
        Value::Vector2(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Vector2(n)
        }
        Value::Vector3(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Vector3(n)
        }
        Value::Vector4(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Vector4(n)
        }
        Value::Quaternion(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Quaternion(n)
        }
        Value::Box(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Box(n)
        }
        Value::Matrix(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Matrix(n)
        }
        Value::Motion { position, rotation } => {
            let mut p = *position;
            p[0] = number(p[0]);
            Value::Motion {
                position: p,
                rotation: *rotation,
            }
        }
        Value::String(v) => Value::String(
            if v == "RisenMods_Typed_Check" {
                "RisenMods_Typed_Check_2"
            } else {
                "RisenMods_Typed_Check"
            }
            .into(),
        ),
        Value::StringProxy(v) => Value::StringProxy(if v.is_some() {
            None
        } else {
            Some("RisenMods_Typed_Check".into())
        }),
        Value::Guid { guid, valid } => Value::Guid {
            guid: *guid,
            valid: !valid,
        },
        Value::EntityProxy(v) => Value::EntityProxy(if v.is_some() {
            None
        } else {
            Some(PropertyId {
                guid: [0x12; 16],
                extra: 0,
            })
        }),
        Value::Enum { name, value } => {
            let schema = risen_formats::enums::schema(name)?;
            let new = if let Some(mask) = schema.mask() {
                *value ^ (1 << mask.trailing_zeros())
            } else {
                schema
                    .members()
                    .iter()
                    .find(|m| m.selectable && m.value != *value)?
                    .value
            };
            assert!(schema.permits(*value, new));
            Value::Enum {
                name: name.clone(),
                value: new,
            }
        }
        Value::Opaque { .. } => return None,
    })
}

impl Check {
    fn object(&mut self, object: &mut PropertyObject, strings: &mut Vec<String>, path: &str) {
        let Some(body) = &mut object.body else { return };
        let class = strings[body.class.0 as usize].clone();
        for p in &mut body.props.list {
            let ty = strings[p.ty.0 as usize].clone();
            let original = p.value.clone();
            let table_len = strings.len();
            let metadata = (p.name, p.ty, p.version);
            self.values += 1;
            match p.typed(strings) {
                Ok(Value::Opaque { .. }) => {
                    self.types.entry(ty.clone()).or_default().opaque += 1;
                    let value = p.typed(strings).unwrap();
                    assert!(p.set_typed(strings, &value, None).is_err());
                }
                Err(error) => {
                    self.types.entry(ty.clone()).or_default().refused += 1;
                    if self.refused_samples.len() < 12 {
                        self.refused_samples.push(format!(
                            "{path}: {class}.{}: {error}",
                            strings[p.name.0 as usize]
                        ));
                    }
                    assert!(p.set_typed(strings, &Value::Bool(false), None).is_err());
                }
                Ok(value) => {
                    if let Value::Enum { name, value } = &value {
                        *self
                            .enum_values
                            .entry(name.clone())
                            .or_default()
                            .entry(*value)
                            .or_default() += 1;
                        if let Some(schema) = risen_formats::enums::schema(name) {
                            if schema.status(*value) != risen_formats::enums::EnumStatus::Known {
                                *self
                                    .enum_unknown_values
                                    .entry(name.clone())
                                    .or_default()
                                    .entry(*value)
                                    .or_default() += 1;
                            }
                        } else {
                            *self
                                .enum_unresolved_types
                                .entry(name.clone())
                                .or_default()
                                .entry(*value)
                                .or_default() += 1;
                            let invalid = Value::Enum {
                                name: name.clone(),
                                value: *value ^ 1,
                            };
                            assert!(p.set_typed(strings, &invalid, None).is_err());
                        }
                    }
                    self.types.entry(ty.clone()).or_default().decoded += 1;
                    let edit = p.set_typed(strings, &value, None).unwrap();
                    assert!(!edit.changed);
                    assert_eq!(edit.before_bytes, original);
                    assert_eq!(edit.after_bytes, original);
                    let key = format!("{class}/{ty}");
                    if !self.mutated.contains(&key) {
                        if let Some(next) = alternative(&value) {
                            let table = strings.clone();
                            let edit = p.set_typed(strings, &next, None).unwrap();
                            assert!(edit.changed);
                            assert_eq!(p.typed(strings).unwrap(), next);
                            assert_eq!(edit.before_bytes, original);
                            assert_eq!(edit.after_bytes, p.value);
                            assert_eq!(&strings[..table.len()], &table);
                            assert_eq!(
                                strings.len(),
                                table.len() + usize::from(strings.len() > table.len())
                            );
                            p.value = edit.before_bytes;
                            strings.truncate(table.len());
                            assert_eq!(*strings, table);
                            self.mutated.insert(key);
                            self.types.entry(ty.clone()).or_default().mutations += 1;
                        }
                    }
                }
            }
            assert_eq!(p.value, original);
            assert_eq!((p.name, p.ty, p.version), metadata);
            assert_eq!(strings.len(), table_len);
        }
        match &mut body.data {
            ClassData::DynamicLayer(l) => self.object(&mut l.context, strings, path),
            ClassData::DynamicContext(c) => {
                for e in &mut c.entities {
                    for s in &mut e.property_sets {
                        self.object(&mut s.object, strings, path)
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let mut check = Check::default();
    for path in std::env::args().skip(1) {
        let pak = Pak::open(path).unwrap();
        for entry in &pak.entries {
            let name = entry.path.to_ascii_lowercase();
            if ![".lrent", ".tple", ".sec", ".wrl"]
                .iter()
                .any(|ext| name.ends_with(ext))
            {
                continue;
            }
            let original = pak.read(entry).unwrap();
            let written = if name.ends_with(".lrent") {
                let mut l = Lrent::read(&original).unwrap();
                check.object(&mut l.root, &mut l.archive.strings, &entry.path);
                l.write()
            } else if name.ends_with(".tple") {
                let mut t = Tple::read(&original).unwrap();
                for e in &mut t.entities {
                    for s in &mut e.sets {
                        check.object(&mut s.object, &mut t.archive.strings, &entry.path)
                    }
                }
                t.write()
            } else {
                let mut p = ProjectFile::read(&original).unwrap();
                check.object(&mut p.root, &mut p.archive.strings, &entry.path);
                p.write()
            };
            assert_eq!(written, original, "{}", entry.path);
            check.files += 1;
        }
    }
    assert!(check.files > 0);
    println!("{}", serde_json::to_string_pretty(&check).unwrap());
}
