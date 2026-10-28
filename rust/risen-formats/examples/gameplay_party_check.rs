//! Mounted offline Party operations and optional staged saves; never installs data.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, same_outside};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, party},
    props::{Property, PropertyObject},
    references,
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = party::CLASS;

/// Self-derived donor: the recipient's exact wrapper/state with one property value changed.
fn with_value(
    d: &Document,
    at: usize,
    name: &str,
    value: impl Fn(&[u8]) -> Vec<u8>,
) -> Result<Donor, String> {
    let mut candidate = d.clone();
    let strings = d.strings().to_vec();
    let object = match &mut candidate {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
    };
    let property = object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == name)
        .ok_or_else(|| format!("no {name} property"))?;
    property.value = value(&property.value);
    candidate.donor(at, CLASS)
}
fn property<'a>(object: &'a PropertyObject, strings: &[String], name: &str) -> Option<&'a Property> {
    object
        .body
        .as_ref()?
        .props
        .list
        .iter()
        .find(|p| strings[p.name.0 as usize] == name)
}
fn area(object: &PropertyObject, strings: &[String]) -> Option<String> {
    match property(object, strings, "PartyArea")?.typed(strings) {
        Ok(Value::String(area)) => Some(area),
        _ => None,
    }
}
fn string_ref(strings: &[String], text: &str) -> Vec<u8> {
    let i = strings.iter().position(|s| s == text).unwrap() as u16;
    i.to_le_bytes().to_vec()
}
fn reparsed(changed: &Document) -> Result<(), String> {
    let bytes = changed.bytes();
    let again = if changed.is_layer() {
        Document::Layer(risen_formats::lrent::Lrent::read(&bytes).map_err(|e| e.to_string())?)
    } else {
        Document::Template(risen_formats::tple::Tple::read(&bytes).map_err(|e| e.to_string())?)
    };
    assert_eq!(again.bytes(), bytes);
    Ok(())
}
/// Plans `donor`, expects exactly `field` of the Party set to differ, everything else retained.
fn changed_replace(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    at: usize,
    donor: Donor,
    field: &str,
) -> Result<(), String> {
    let p = d.plan(at, &[Edit::Replace(donor)], vfs, Some((refs, path)))?;
    assert_ne!(p.after_bytes(), d.bytes());
    assert_eq!(p.report().changes.len(), 1);
    assert!(p.report().bounds.is_none());
    let changed = d.applied(p)?;
    assert!(same_outside(d, &changed, at, CLASS));
    let (before, after) = (d.object(at, CLASS), changed.object(at, CLASS));
    let old = party::check_party_schema(&before, d.strings())?;
    let new = party::check_party_schema(&after, changed.strings())?;
    assert_eq!(old, new, "class data and layout are retained");
    let list = |o: &PropertyObject, s: &[String]| -> Vec<(String, Vec<u8>)> {
        let body = o.body.as_ref().unwrap();
        body.props
            .list
            .iter()
            .map(|p| (s[p.name.0 as usize].clone(), p.value.clone()))
            .collect()
    };
    let differing: Vec<_> = list(&before, d.strings())
        .into_iter()
        .zip(list(&after, changed.strings()))
        .filter(|(a, b)| a != b)
        .map(|(a, _)| a.0)
        .collect();
    assert_eq!(differing, [field]);
    reparsed(&changed)
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    any_donor: &Donor,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    // Named PartyArea values already in this document's string table (real area names).
    let named: BTreeSet<String> = d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        .filter_map(|at| area(&d.object(at, CLASS), d.strings()))
        .filter(|a| !a.is_empty())
        .collect();
    for at in d.owners() {
        let classes = d.classes(at);
        let sample = format!("{path}#{at}");
        if !classes.iter().any(|c| c == CLASS) {
            if classes.iter().any(|c| c == "gCNPC_PS") {
                let result = d
                    .plan(at, &[Edit::Add(any_donor.clone())], vfs, Some((refs, path)))
                    .map(|_| ());
                assert!(result.is_err());
                check.record(format!("{}/add", d.kind()), result, &sample);
            }
            continue;
        }
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let object = d.object(at, CLASS);
        let layout = party::check_party_schema(&object, d.strings())?.layout;
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, CLASS)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| assert_eq!(p.after_bytes(), d.bytes()));
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let result = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err());
        check.record(format!("{}/remove", d.kind()), result, &sample);
        let result = d
            .plan(
                at,
                &[Edit::Replace(with_value(d, at, "PartyMemberType", |v| {
                    [&v[..2], &party::MEMBER_TYPES.to_le_bytes()[..]].concat()
                })?)],
                vfs,
                Some((refs, path)),
            )
            .map(|_| ());
        assert!(result.is_err());
        check.record(format!("{}/refused_member_type_7", d.kind()), result, &sample);
        if property(&object, d.strings(), "PartyArea").is_some() {
            // The class name is in every table and is not an area name.
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(with_value(d, at, "PartyArea", |_| {
                        string_ref(d.strings(), CLASS)
                    })?)],
                    vfs,
                    Some((refs, path)),
                )
                .map(|_| ());
            assert!(result.is_err());
            check.record(format!("{}/refused_unknown_area", d.kind()), result, &sample);
        }
        let result = with_value(d, at, "Waiting", |v| vec![1 - v[0].min(1)])
            .and_then(|donor| changed_replace(vfs, refs, path, d, at, donor, "Waiting"));
        if matches!(layout, party::PartyLayout::LegacyV1 | party::PartyLayout::LegacyV2) {
            assert!(result.is_err());
        }
        check.record(format!("{}/changed_waiting", d.kind()), result, &sample);
        let current = area(&object, d.strings()).unwrap_or_default();
        if let Some(name) = named.iter().find(|a| **a != current) {
            let result = with_value(d, at, "PartyArea", |_| string_ref(d.strings(), name))
                .and_then(|donor| changed_replace(vfs, refs, path, d, at, donor, "PartyArea"));
            check.record(format!("{}/changed_area", d.kind()), result, &sample);
        }
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_party_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let (path, d, at) = docs
        .iter()
        .find_map(|(p, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (p, d, at))
        })
        .ok_or("no Party owner")?;
    let any_donor = d
        .donor(at, CLASS)
        .map_err(|e| format!("{path}#{at}: {e}"))?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &any_donor)
    })? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(check.count("layer/changed_waiting") > 0);
    assert!(check.count("template/changed_waiting") > 0);
    if let Some(stage) = stage {
        let mut kinds = BTreeSet::new();
        for (path, d) in &docs {
            if kinds.contains(d.kind()) {
                continue;
            }
            for at in d
                .owners()
                .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
            {
                let Ok(p) = d.plan(
                    at,
                    &[Edit::Replace(with_value(d, at, "Waiting", |v| {
                        vec![1 - v[0].min(1)]
                    })?)],
                    &mut vfs,
                    Some((&refs, path)),
                ) else {
                    continue;
                };
                let out = stage.join(format!(
                    "party.{}",
                    if d.is_layer() { "lrent" } else { "tple" }
                ));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let saved = p.save_plan(&target, Some(&out))?.apply()?;
                assert_eq!(std::fs::read(&out)?, p.after_bytes());
                risen_formats::project::restore_documents(
                    &saved.backup.ok_or("no staged backup")?,
                    false,
                )?;
                assert!(!out.exists());
                check.record(
                    format!("{}/staged_save_restore", d.kind()),
                    Ok(()),
                    &format!("{path}#{at}"),
                );
                kinds.insert(d.kind());
                break;
            }
        }
        assert_eq!(kinds, BTreeSet::from(["layer", "template"]));
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
