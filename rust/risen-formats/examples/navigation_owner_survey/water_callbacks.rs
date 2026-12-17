//! Read the three Navigation water script properties and check the mounted edit guard.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe},
};
use crate::census::Document;
use risen_formats::{
    property_sets::navigation::check_navigation_schema, references::Index, value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CALLBACKS: [(&str, &str); 3] = [
    ("OnEnterWater", "OnEnterWater_Player"),
    ("OnLeaveWater", "OnLeaveWater_Player"),
    ("OnWater", "OnWater_Player"),
];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    frames: Counts,
    fields: BTreeMap<&'static str, Counts>,
    named: BTreeMap<&'static str, BTreeMap<String, Vec<Owner>>>,
    refusals: BTreeMap<String, Refusal>,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
    selected_worlds: Vec<String>,
}

#[derive(Serialize)]
struct Refusal {
    before: Option<String>,
    proposed: Option<String>,
    reason: String,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            let mut peers = doc.classes(at);
            if !peers.iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let object = doc.object(at, NAVIGATION);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let body = object.body.as_ref().ok_or("Navigation body missing")?;
            bump(
                &mut report.frames,
                format!(
                    "{}/{}/{}",
                    doc.kind(),
                    body.class_version,
                    schema.wire_version
                ),
            );
            for (field, expected) in CALLBACKS {
                let counts = report.fields.entry(field).or_default();
                let callback = body
                    .props
                    .list
                    .iter()
                    .zip(&schema.values)
                    .find(|(property, _)| doc.strings()[property.name.0 as usize] == field);
                let Some((_, Value::StringProxy(name))) = callback else {
                    if callback.is_none() && body.class_version == 1 {
                        bump(counts, "field absent");
                        continue;
                    }
                    return Err(format!("{source}#{at}: unexpected {field} frame").into());
                };
                let status = match name.as_deref() {
                    None => "proxy absent",
                    Some("") => "present empty name",
                    Some(_) => "named",
                };
                bump(counts, status);
                if let Some(name) = name.as_ref().filter(|name| !name.is_empty()) {
                    let owner_name = match doc {
                        Document::Layer(layer) => layer.entities()[at].name,
                        Document::Template(template) => template.entities[at].name,
                    };
                    peers.sort();
                    report
                        .named
                        .entry(field)
                        .or_default()
                        .entry(name.clone())
                        .or_default()
                        .push(Owner {
                            source: source.clone(),
                            entity: at,
                            name: doc.strings()[owner_name.0 as usize].clone(),
                            peers: peers.clone(),
                            selected_worlds: worlds
                                .get(&source.to_ascii_lowercase())
                                .into_iter()
                                .flatten()
                                .filter_map(|world| {
                                    world.strip_suffix("/selectedtrue").map(str::to_owned)
                                })
                                .collect(),
                        });
                }
                let Document::Layer(layer) = doc else {
                    continue;
                };
                let (kind, proposed) = match name.as_deref() {
                    None => ("activate", Some(expected.to_owned())),
                    Some(existing) if !existing.is_empty() => ("clear", None),
                    Some(_) => continue,
                };
                let key = format!("{field}/{kind}");
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    report.refusals.entry(key)
                {
                    let reason = probe(
                        source,
                        layer,
                        at,
                        field,
                        &Value::StringProxy(proposed.clone()),
                        refs,
                        vfs,
                    )?;
                    entry.insert(Refusal {
                        before: name.clone(),
                        proposed,
                        reason,
                    });
                }
            }
        }
    }
    for (field, _) in CALLBACKS {
        if !report.refusals.contains_key(&format!("{field}/activate")) {
            return Err(format!("missing mounted activation probe for {field}").into());
        }
    }
    Ok(report)
}
