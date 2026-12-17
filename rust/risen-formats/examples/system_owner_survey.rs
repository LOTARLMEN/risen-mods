//! Read-only system-owner layouts and exact typed no-ops; no edit policy is inferred.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::system_owner::{self, CLASSES},
    props::ClassData,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;
#[derive(Serialize)]
struct Owner {
    path: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
    class: String,
    header: Vec<u16>,
    raw_len: usize,
    raw_prefix: String,
    properties: Vec<(String, String, u16, String)>,
    sectors: usize,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    counts: BTreeMap<String, usize>,
    typed_noops: usize,
    owners: Vec<Owner>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("system_owner_survey GAME")?;
    let vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
    let mut report = Report {
        files: docs.len(),
        ..Report::default()
    };
    for (path, d) in docs {
        for at in d.owners() {
            for class in CLASSES {
                if !d.classes(at).iter().any(|c| c == class) {
                    continue;
                }
                let o = d.object(at, class);
                let data = system_owner::check_system_owner_schema(&o, d.strings())?;
                let b = o.body.as_ref().unwrap();
                let ClassData::Raw(raw) = &b.data else {
                    return Err("non-raw system data".into());
                };
                let mut props = Vec::new();
                for p in &b.props.list {
                    let mut strings = d.strings().to_vec();
                    let value = p.typed(&strings)?;
                    let mut copy = p.clone();
                    copy.set_typed(&mut strings, &value, None)?;
                    assert_eq!(copy.value, p.value);
                    assert_eq!(strings, d.strings());
                    props.push((
                        strings[p.name.0 as usize].clone(),
                        strings[p.ty.0 as usize].clone(),
                        p.version,
                        format!("{value:?}"),
                    ));
                    report.typed_noops += 1;
                }
                let name = match &d {
                    census::Document::Layer(l) => l.entities()[at].name,
                    census::Document::Template(t) => t.entities[at].name,
                };
                *report
                    .counts
                    .entry(format!("{}/{class}", d.kind()))
                    .or_default() += 1;
                report.owners.push(Owner {
                    path: path.clone(),
                    entity: at,
                    name: d.strings()[name.0 as usize].clone(),
                    peers: d.classes(at),
                    class: class.into(),
                    header: vec![
                        o.version,
                        b.unknown1,
                        b.unknown2.into(),
                        b.unknown3,
                        b.unknown4.into(),
                        b.class_version,
                        b.unknown5,
                        b.props.version,
                    ],
                    raw_len: raw.len(),
                    raw_prefix: raw.iter().take(32).map(|v| format!("{v:02x}")).collect(),
                    properties: props,
                    sectors: data.sectors.len(),
                });
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
