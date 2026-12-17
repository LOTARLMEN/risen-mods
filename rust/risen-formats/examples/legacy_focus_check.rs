//! Read-only legacy Focus wire/owner census. No native ID or editable enum domain is inferred.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::{Edit, legacy_focus as lf},
    props::ClassData,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;
const CLASS: &str = lf::CLASS;
#[derive(Debug, PartialEq, Serialize)]
struct Schema {
    header: Vec<u16>,
    fields: Vec<(String, String, u16)>,
    raw: Vec<u8>,
}
#[derive(Serialize)]
struct Owner {
    path: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    schema: Option<Schema>,
    typed_noops: usize,
    counts: BTreeMap<String, usize>,
    refused_operations: BTreeMap<String, usize>,
    values: BTreeMap<String, BTreeMap<String, usize>>,
    owners: Vec<Owner>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("legacy_focus_check GAME")?;
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    assert!(risen_formats::property_sets::class_type(CLASS).is_none());
    let mut report = Report {
        files: docs.len(),
        ..Report::default()
    };
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            let o = d.object(at, CLASS);
            let decoded = lf::check_legacy_focus_schema(&o, d.strings())?;
            assert_eq!(decoded.len(), 80);
            let b = o.body.as_ref().unwrap();
            let ClassData::Raw(raw) = &b.data else {
                return Err("non-raw legacy Focus".into());
            };
            let shape = Schema {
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
                fields: b
                    .props
                    .list
                    .iter()
                    .map(|p| {
                        (
                            d.strings()[p.name.0 as usize].clone(),
                            d.strings()[p.ty.0 as usize].clone(),
                            p.version,
                        )
                    })
                    .collect(),
                raw: raw.clone(),
            };
            if let Some(schema) = &report.schema {
                assert_eq!(&shape, schema);
            } else {
                report.schema = Some(shape);
            }
            for p in &b.props.list {
                let mut strings = d.strings().to_vec();
                let value = p.typed(&strings)?;
                let mut copy = p.clone();
                copy.set_typed(&mut strings, &value, None)?;
                assert_eq!(copy.value, p.value);
                assert_eq!(strings, d.strings());
                *report
                    .values
                    .entry(strings[p.name.0 as usize].clone())
                    .or_default()
                    .entry(format!("{value:?}"))
                    .or_default() += 1;
                report.typed_noops += 1;
            }
            assert!(d.donor(at, CLASS).is_ok());
            let donor = d.donor(at, CLASS)?;
            let mut changed = d.clone();
            let census::Document::Layer(layer) = &mut changed else {
                return Err("unexpected Focus template".into());
            };
            let strings = layer.strings().to_vec();
            let object = &mut layer.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == CLASS)
                .unwrap()
                .object;
            let p = &mut object.body.as_mut().unwrap().props.list[2];
            let old = f32::from_le_bytes(p.value[..].try_into().unwrap());
            p.value = (old + 1.).to_le_bytes().to_vec();
            for (label, edit) in [
                ("exact_replace", Edit::Replace(donor)),
                ("changed_replace", Edit::Replace(changed.donor(at, CLASS)?)),
                ("remove", Edit::Remove(CLASS.into())),
            ] {
                let error = d
                    .plan(at, &[edit], &mut vfs, None)
                    .err()
                    .ok_or("legacy Focus edit accepted")?;
                assert!(error.contains(CLASS), "{error}");
                *report.refused_operations.entry(label.into()).or_default() += 1;
            }
            *report.counts.entry(d.kind().into()).or_default() += 1;
            let name = match d {
                census::Document::Layer(l) => l.entities()[at].name,
                census::Document::Template(t) => t.entities[at].name,
            };
            report.owners.push(Owner {
                path: path.clone(),
                entity: at,
                name: d.strings()[name.0 as usize].clone(),
                peers: d.classes(at),
            });
        }
    }
    let (source, at) = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (d, at))
        })
        .ok_or("no Focus owner")?;
    let donor = source.donor(at, CLASS)?;
    for kind in ["layer", "template"] {
        let mut count = 0;
        for (_, d) in &docs {
            if d.kind() != kind {
                continue;
            }
            for at in d
                .owners()
                .filter(|&at| !d.classes(at).iter().any(|c| c == CLASS))
            {
                let error = d
                    .plan(at, &[Edit::Add(donor.clone())], &mut vfs, None)
                    .err()
                    .ok_or("legacy Focus addition accepted")?;
                assert!(error.contains(CLASS), "{error}");
                *report
                    .refused_operations
                    .entry(format!("{kind}/add"))
                    .or_default() += 1;
                count += 1;
                if count == 3 {
                    break;
                }
            }
            if count == 3 {
                break;
            }
        }
        assert_eq!(count, 3);
    }
    assert_eq!(report.counts, BTreeMap::from([("layer".into(), 35)]));
    assert_eq!(report.typed_noops, 2800);
    assert_eq!(report.refused_operations.values().sum::<usize>(), 111);
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
