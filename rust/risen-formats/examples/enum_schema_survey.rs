//! Read-only provenance of unresolved enum fields in the packed corpus.
//! Run with projects.pak and templates.pak, like typed_values_check.
use risen_formats::{
    enums,
    lrent::Lrent,
    pak::Pak,
    props::{ClassData, PropertyObject},
    tple::Tple,
    value::Value,
    world::ProjectFile,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
struct Field {
    enum_type: String,
    class: String,
    property: String,
    class_versions: BTreeSet<u16>,
    properties_versions: BTreeSet<u16>,
    values: BTreeMap<u32, usize>,
    documents: BTreeSet<String>,
    /// Other serialized types of this exact class/property; these are not aliases.
    other_types: BTreeMap<String, usize>,
}

#[derive(Default)]
struct Survey {
    fields: BTreeMap<(String, String, String), Field>,
    types: BTreeMap<(String, String), BTreeMap<String, usize>>,
    files: usize,
}

impl Survey {
    fn object(&mut self, object: &PropertyObject, strings: &[String], path: &str) {
        let Some(body) = &object.body else { return };
        let class = &strings[body.class.0 as usize];
        for p in &body.props.list {
            let property = &strings[p.name.0 as usize];
            let ty = &strings[p.ty.0 as usize];
            *self
                .types
                .entry((class.clone(), property.clone()))
                .or_default()
                .entry(ty.clone())
                .or_default() += 1;
            if let Ok(Value::Enum { name, value }) = p.typed(strings) {
                if !enums::unresolved().iter().any(|e| e.name == name) {
                    continue;
                }
                let field = self
                    .fields
                    .entry((name.clone(), class.clone(), property.clone()))
                    .or_insert_with(|| Field {
                        enum_type: name,
                        class: class.clone(),
                        property: property.clone(),
                        ..Default::default()
                    });
                field.class_versions.insert(body.class_version);
                field.properties_versions.insert(body.props.version);
                *field.values.entry(value).or_default() += 1;
                field.documents.insert(path.into());
            }
        }
        match &body.data {
            ClassData::DynamicLayer(l) => self.object(&l.context, strings, path),
            ClassData::DynamicContext(c) => {
                for e in &c.entities {
                    for s in &e.property_sets {
                        self.object(&s.object, strings, path);
                    }
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut survey = Survey::default();
    for path in std::env::args().skip(1) {
        let pak = Pak::open(path)?;
        for entry in &pak.entries {
            let name = entry.path.to_ascii_lowercase();
            if ![".lrent", ".tple", ".sec", ".wrl"]
                .iter()
                .any(|e| name.ends_with(e))
            {
                continue;
            }
            let bytes = pak.read(entry)?;
            let written = if name.ends_with(".lrent") {
                let l = Lrent::read(&bytes)?;
                survey.object(&l.root, &l.archive.strings, &entry.path);
                l.write()
            } else if name.ends_with(".tple") {
                let t = Tple::read(&bytes)?;
                for e in &t.entities {
                    for s in &e.sets {
                        survey.object(&s.object, &t.archive.strings, &entry.path);
                    }
                }
                t.write()
            } else {
                let p = ProjectFile::read(&bytes)?;
                survey.object(&p.root, &p.archive.strings, &entry.path);
                p.write()
            };
            assert_eq!(written, bytes, "{}", entry.path);
            survey.files += 1;
        }
    }
    assert!(survey.files > 0, "need packed corpus inputs");
    let mut counts: BTreeMap<String, BTreeMap<u32, usize>> = BTreeMap::new();
    for field in survey.fields.values_mut() {
        field.other_types = survey.types[&(field.class.clone(), field.property.clone())].clone();
        field
            .other_types
            .remove(&format!("bTPropertyContainer<enum {}>", field.enum_type));
        for (&value, &count) in &field.values {
            *counts
                .entry(field.enum_type.clone())
                .or_default()
                .entry(value)
                .or_default() += count;
        }
    }
    // Prove this direct-field census covers every unresolved occurrence in the reviewed snapshot.
    for unresolved in enums::unresolved() {
        let expected = unresolved
            .observed
            .iter()
            .map(|v| (v.value, v.count as usize))
            .collect();
        assert_eq!(
            counts.get(&unresolved.name),
            Some(&expected),
            "{} coverage",
            unresolved.name
        );
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "files": survey.files,
            "unresolved_values": counts,
            "fields": survey.fields.values().collect::<Vec<_>>()
        }))?
    );
    Ok(())
}
