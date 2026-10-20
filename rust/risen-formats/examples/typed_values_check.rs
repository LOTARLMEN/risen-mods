//! Read-only corpus validation of typed property codecs. From rust/:
//! cargo run --release -p risen-formats --example typed_values_check -- ../../data/common/projects.pak ../../data/common/templates.pak
//! All edits are performed in memory; no files in the installation are written.
use risen_formats::{
    bin_io::{Reader, Writer},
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
    array_values: usize,
    array_elements: usize,
    array_structure_probes: usize,
    nested_objects: usize,
    nested_fields: usize,
    nested_opaque_fields: usize,
    nested_mutation_probes: usize,
    embedded_objects: usize,
    reference_arrays: usize,
    reference_objects: usize,
    reference_structure_probes: usize,
    interpolators: usize,
    interpolator_keys: usize,
    interpolator_structure_probes: usize,
    sequence_elements: BTreeMap<String, usize>,
    opaque_samples: BTreeMap<String, String>,
    types: BTreeMap<String, Counts>,
    enum_values: BTreeMap<String, BTreeMap<u32, usize>>,
    enum_unknown_values: BTreeMap<String, BTreeMap<u32, usize>>,
    enum_unresolved_types: BTreeMap<String, BTreeMap<u32, usize>>,
    refused_samples: Vec<String>,
    #[serde(skip)]
    mutated: BTreeSet<String>,
    #[serde(skip)]
    arrays_probed: BTreeSet<String>,
    #[serde(skip)]
    nested_probed: BTreeSet<String>,
    #[serde(skip)]
    sequences_probed: BTreeSet<String>,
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
        Value::EulerAngles(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::EulerAngles(n)
        }
        Value::Range1(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Range1(n)
        }
        Value::Range2(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Range2(n)
        }
        Value::Range3(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Range3(n)
        }
        Value::Range4(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::Range4(n)
        }
        Value::FloatColor(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::FloatColor(n)
        }
        Value::FloatAlphaColor(v) => {
            let mut n = *v;
            n[0] = number(n[0]);
            Value::FloatAlphaColor(n)
        }
        Value::ByteColor(v) => {
            let mut n = *v;
            n[0] ^= 1;
            Value::ByteColor(n)
        }
        Value::ByteAlphaColor(v) => {
            let mut n = *v;
            n[0] ^= 1;
            Value::ByteAlphaColor(n)
        }
        Value::Array(elements) => {
            let mut next = elements.clone();
            let first = next.first_mut()?;
            if let Some(value) = alternative(&first.value) {
                first.value = value;
            } else {
                next.pop();
            }
            Value::Array(next)
        }
        Value::Object(object) => {
            let (name, value) = object
                .fields()
                .iter()
                .find_map(|f| alternative(f.value()).map(|v| (f.name().to_owned(), v)))?;
            let mut next = object.clone();
            *next.get_mut(&name).ok()? = value;
            Value::Object(next)
        }
        Value::Routine(routine) => {
            let mut next = routine.clone();
            next.name = if next.name == "RisenMods_Typed_Check" {
                "RisenMods_Typed_Check_2"
            } else {
                "RisenMods_Typed_Check"
            }
            .into();
            Value::Routine(next)
        }
        Value::VisitedNavCluster(cluster) => {
            let mut next = cluster.clone();
            next.tag ^= 1;
            Value::VisitedNavCluster(next)
        }
        Value::TrailElement(trail) => {
            let mut next = trail.clone();
            next.marker ^= 1;
            Value::TrailElement(next)
        }
        Value::WaterSubZone(fields) => {
            let mut next = fields.clone()?;
            next.vector0[0] = number(next.vector0[0]);
            Value::WaterSubZone(Some(next))
        }
        Value::ReferenceArray(items) => {
            let mut next = items.clone();
            let first = next.first_mut()?;
            if let Some(body) = first.body_mut() {
                if let Some(Value::Object(changed)) = alternative(&Value::Object(body.clone())) {
                    *body = changed;
                    return Some(Value::ReferenceArray(next));
                }
            }
            next.pop();
            Value::ReferenceArray(next)
        }
        Value::LinearVector(keys) => {
            let mut next = keys.clone();
            let first = next.first_mut()?;
            first.value[0] = number(first.value[0]);
            Value::LinearVector(next)
        }
        Value::LinearQuaternion(keys) => {
            let mut next = keys.clone();
            let first = next.first_mut()?;
            first.value[0] = number(first.value[0]);
            Value::LinearQuaternion(next)
        }
        Value::BezierVector(keys) => {
            let mut next = keys.clone();
            let first = next.first_mut()?;
            first.values[0][0] = number(first.values[0][0]);
            Value::BezierVector(next)
        }
        Value::BezierQuaternion(keys) => {
            let mut next = keys.clone();
            let first = next.first_mut()?;
            first.values[0][0] = number(first.values[0][0]);
            Value::BezierQuaternion(next)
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

fn sequence_probe(value: &Value) -> Option<Value> {
    macro_rules! reorder {
        ($items:expr, $variant:ident) => {{
            let mut next = $items.clone();
            let donor = next.first()?.clone();
            next.reverse();
            next.push(donor);
            Value::$variant(next)
        }};
    }
    Some(match value {
        Value::ReferenceArray(items) => reorder!(items, ReferenceArray),
        Value::LinearVector(items) => reorder!(items, LinearVector),
        Value::LinearQuaternion(items) => reorder!(items, LinearQuaternion),
        Value::BezierVector(items) => reorder!(items, BezierVector),
        Value::BezierQuaternion(items) => reorder!(items, BezierQuaternion),
        _ => return None,
    })
}

impl Check {
    // Lift each first-seen nested field mutation into a complete containing property value.
    // A test edit always goes through the same atomic public setter as an editor operation.
    fn nested_probes(&mut self, value: &Value) -> Vec<Value> {
        let mut probes = Vec::new();
        match value {
            Value::ReferenceArray(items) => {
                for (index, item) in items.iter().enumerate() {
                    if let Some(body) = item.body() {
                        for change in self.nested_probes(&Value::Object(body.clone())) {
                            let Value::Object(changed) = change else {
                                unreachable!()
                            };
                            let mut next = items.clone();
                            *next[index].body_mut().unwrap() = changed;
                            probes.push(Value::ReferenceArray(next));
                        }
                    }
                }
            }
            Value::Array(elements) => {
                for (index, item) in elements.iter().enumerate() {
                    for change in self.nested_probes(&item.value) {
                        let mut next = elements.clone();
                        next[index].value = change;
                        probes.push(Value::Array(next));
                    }
                }
            }
            Value::Object(object) => {
                self.nested_objects += 1;
                for field in object.fields() {
                    self.nested_fields += 1;
                    self.nested_opaque_fields +=
                        usize::from(matches!(field.value(), Value::Opaque { .. }));
                    let key = format!(
                        "{}/{}/{}",
                        object.type_name(),
                        field.name(),
                        field.type_name()
                    );
                    if !self.nested_probed.contains(&key) {
                        if let Some(change) = alternative(field.value()) {
                            let mut next = object.clone();
                            *next.get_mut(field.name()).unwrap() = change;
                            probes.push(Value::Object(next));
                            self.nested_probed.insert(key);
                        }
                    }
                    for change in self.nested_probes(field.value()) {
                        let mut next = object.clone();
                        *next.get_mut(field.name()).unwrap() = change;
                        probes.push(Value::Object(next));
                    }
                }
            }
            _ => {}
        }
        probes
    }

    fn enum_value(&mut self, value: &Value) {
        match value {
            Value::ReferenceArray(items) => {
                for item in items {
                    if let Some(body) = item.body() {
                        for field in body.fields() {
                            self.enum_value(field.value());
                        }
                    }
                }
            }
            Value::Array(elements) => {
                for item in elements {
                    self.enum_value(&item.value);
                }
            }
            Value::Object(object) => {
                for field in object.fields() {
                    self.enum_value(field.value());
                }
            }
            Value::Enum { name, value } => {
                *self
                    .enum_values
                    .entry(name.clone())
                    .or_default()
                    .entry(*value)
                    .or_default() += 1;
                let unknown = match risen_formats::enums::schema(name) {
                    Some(schema)
                        if schema.status(*value) != risen_formats::enums::EnumStatus::Known =>
                    {
                        &mut self.enum_unknown_values
                    }
                    Some(_) => return,
                    None => &mut self.enum_unresolved_types,
                };
                *unknown
                    .entry(name.clone())
                    .or_default()
                    .entry(*value)
                    .or_default() += 1;
            }
            _ => {}
        }
    }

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
                    self.opaque_samples.entry(ty.clone()).or_insert_with(|| {
                        format!(
                            "{class}.{}: {} bytes: {:02X?}",
                            strings[p.name.0 as usize],
                            original.len(),
                            &original[..original.len().min(96)]
                        )
                    });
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
                    self.enum_value(&value);
                    if let Value::Enum { name, value } = &value {
                        if risen_formats::enums::schema(name).is_none() {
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
                    for next in self.nested_probes(&value) {
                        let table = strings.clone();
                        let edit = p.set_typed(strings, &next, None).unwrap();
                        assert!(edit.changed);
                        assert_eq!(p.typed(strings).unwrap(), next);
                        assert_eq!(&strings[..table.len()], &table);
                        p.value = edit.before_bytes;
                        strings.truncate(table.len());
                        self.nested_mutation_probes += 1;
                    }
                    let key = format!("{class}/{ty}");
                    let count = match &value {
                        Value::ReferenceArray(items) => {
                            self.reference_arrays += 1;
                            self.reference_objects += items.len();
                            Some(items.len())
                        }
                        Value::LinearVector(items) => Some(items.len()),
                        Value::LinearQuaternion(items) => Some(items.len()),
                        Value::BezierVector(items) => Some(items.len()),
                        Value::BezierQuaternion(items) => Some(items.len()),
                        _ => None,
                    };
                    if let Some(count) = count {
                        *self.sequence_elements.entry(ty.clone()).or_default() += count;
                        let reference = matches!(&value, Value::ReferenceArray(_));
                        if !reference {
                            self.interpolators += 1;
                            self.interpolator_keys += count;
                        }
                        if !self.sequences_probed.contains(&key) {
                            if let Some(next) = sequence_probe(&value) {
                                let edit = p.set_typed(strings, &next, None).unwrap();
                                assert!(edit.changed);
                                assert_eq!(p.typed(strings).unwrap(), next);
                                assert_eq!(strings.len(), table_len);
                                p.value = edit.before_bytes;
                                self.sequences_probed.insert(key.clone());
                                if reference {
                                    self.reference_structure_probes += 1;
                                } else {
                                    self.interpolator_structure_probes += 1;
                                }
                            }
                        }
                    }
                    if let Value::Array(elements) = &value {
                        *self.sequence_elements.entry(ty.clone()).or_default() += elements.len();
                        self.array_values += 1;
                        self.array_elements += elements.len();
                        if !elements.is_empty() && self.arrays_probed.insert(key.clone()) {
                            let mut next = elements.clone();
                            next.reverse();
                            next.push(elements[0].clone());
                            let next = Value::Array(next);
                            let edit = p.set_typed(strings, &next, None).unwrap();
                            assert!(edit.changed);
                            assert_eq!(p.typed(strings).unwrap(), next);
                            assert_eq!(strings.len(), table_len);
                            p.value = edit.before_bytes;
                            assert_eq!(p.value, original);
                            self.array_structure_probes += 1;
                        }
                    }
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
            ClassData::Raw(data) if class == "eCMover_PS" => {
                // Existing strs::class_sites layout: u16 version, u32 count, accessor objects,
                // followed by a matrix/entity-set tail in newer versions. Keep that tail raw.
                let original = data.clone();
                let mut r = Reader::new(&original);
                let version = r.u16().unwrap();
                let count = r.u32().unwrap();
                assert!(count as usize <= r.remaining() / 3);
                let mut out = Writer::default();
                out.u16(version);
                out.u32(count);
                for _ in 0..count {
                    let mut nested = PropertyObject::read(&mut r, strings).unwrap();
                    self.object(&mut nested, strings, path);
                    nested.write(&mut out);
                    self.embedded_objects += 1;
                }
                out.bytes(r.bytes(r.remaining()).unwrap());
                assert_eq!(out.buf, original);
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
