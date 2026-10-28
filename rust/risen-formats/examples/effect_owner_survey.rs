//! Read-only owner/name/quality census. Effect command payloads remain opaque; no edit policy.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    archive::Archive,
    bin_io::{Reader, Writer},
    property_sets::effect as e,
    props::PropertyObject,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
type Counts = BTreeMap<String, usize>;
fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: usize,
    library_documents: usize,
    library_classes: Counts,
    library_titles: BTreeSet<String>,
    layouts: Counts,
    signatures: Counts,
    names: Counts,
    unresolved_names: Counts,
    effective_quality: Counts,
    modes: Counts,
    special_owners: BTreeMap<String, Vec<String>>,
    npcs_without_effect: Vec<String>,
}

/// Existing eCDocArchive envelope (also inspected by CombatLibrary), used only to inspect document
/// names/classes. Nested command properties and class data are never interpreted or edited.
fn library(
    vfs: &GameVfs,
    report: &mut Survey,
) -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let bytes = vfs.read(vfs.find("data/compiled/library", "compiled_effects.bin")?)?;
    let archive = Archive::read(&bytes)?;
    let mut r = Reader::new(&archive.body);
    let mut w = Writer::default();
    let header = r.bytes(5)?;
    assert_eq!(header, b"V001\x01");
    w.bytes(header);
    let count = r.u32()?;
    assert!(count as usize <= r.remaining() / 10);
    w.u32(count);
    let mut titles = Vec::new();
    for _ in 0..count {
        w.bytes(r.bytes(8)?);
        let index = r.u16()?;
        w.u16(index);
        titles.push(
            archive
                .strings
                .get(index as usize)
                .ok_or("invalid title index")?
                .clone(),
        );
    }
    let mut keys = BTreeSet::new();
    for title in titles {
        let object = PropertyObject::read(&mut r, &archive.strings)?;
        bump(&mut report.library_classes, object.class(&archive.strings));
        assert_eq!(object.class(&archive.strings), "gCEffectCommandSequence2");
        object.write(&mut w);
        assert!(title.is_ascii(), "non-ASCII title: {title}");
        let lower = title.to_ascii_lowercase();
        let key = lower
            .strip_suffix(".xeff")
            .ok_or("title without .xeff")?
            .to_owned();
        assert!(!key.is_empty() && !key.contains(['/', '\\']));
        assert!(keys.insert(key), "duplicate effect title: {title}");
        report.library_titles.insert(title);
    }
    assert_eq!(r.remaining(), 0);
    assert_eq!(w.buf, archive.body);
    assert_eq!(archive.write(), bytes);
    assert_eq!(
        vfs.read(vfs.find("data/compiled/library", "compiled_effects.bin")?)?,
        bytes
    );
    report.library_documents = count as usize;
    // Independent framing/re-encoding above verifies preservation; the production resolver
    // must expose exactly the same title/key catalogue used by the original diagnostic.
    let library = e::EffectLibrary::load(vfs)?;
    assert_eq!(library.iter().count(), keys.len());
    for (key, title) in library.iter() {
        assert!(keys.contains(key));
        assert!(report.library_titles.contains(title));
    }
    Ok(keys)
}
fn property(o: &PropertyObject, s: &[String], name: &str) -> Option<Value> {
    o.body
        .as_ref()?
        .props
        .get(s, name)
        .map(|p| p.typed(s).unwrap())
}
fn number(o: &PropertyObject, s: &[String], name: &str) -> Option<u32> {
    match property(o, s, name)? {
        Value::Enum { value, .. } => Some(value),
        _ => None,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("effect_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut report = Survey::default();
    let keys = library(&vfs, &mut report)?;
    for (path, d) in census::documents(&vfs)? {
        report.files += 1;
        let strings = d.strings();
        for at in d.owners() {
            let mut classes = d.classes(at);
            let (name, guid) = match &d {
                census::Document::Layer(l) => (
                    strings[l.entities()[at].name.0 as usize].clone(),
                    l.entities()[at].id.text(),
                ),
                census::Document::Template(t) => (
                    strings[t.entities[at].name.0 as usize].clone(),
                    t.entities[at].id.text(),
                ),
            };
            let sample = format!("{path}#{at} {guid} {name}");
            if !classes.iter().any(|c| c == e::CLASS) {
                if classes.iter().any(|c| c == "gCNPC_PS") {
                    report.npcs_without_effect.push(sample);
                }
                continue;
            }
            report.owners += 1;
            classes.sort();
            bump(&mut report.signatures, classes.join(" + "));
            let o = d.object(at, e::CLASS);
            let data = e::check_effect_schema(&o, strings)?;
            bump(&mut report.layouts, format!("{:?}", data.layout));
            for (field, name) in [
                ("Effect", Some(&data.effect)),
                ("EffectMedium", data.effect_medium.as_ref()),
                ("EffectHigh", data.effect_high.as_ref()),
            ] {
                if let Some(name) = name {
                    bump(&mut report.names, format!("{field}={name}"));
                    if !name.is_empty() && !keys.contains(&name.to_ascii_lowercase()) {
                        bump(&mut report.unresolved_names, format!("{field}={name}"));
                    }
                }
            }
            for quality in 0..3 {
                let candidates = [
                    Some(&data.effect),
                    data.effect_medium.as_ref(),
                    data.effect_high.as_ref(),
                ];
                let effective = candidates[..=quality]
                    .iter()
                    .rev()
                    .flatten()
                    .find(|s| !s.is_empty());
                let name = effective.map_or("", |s| s.as_str());
                bump(
                    &mut report.effective_quality,
                    format!("quality{quality}={name}"),
                );
            }
            for field in ["TargetMode", "LoopMode", "DecayMode", "StopMode"] {
                let n = number(&o, strings, field);
                bump(&mut report.modes, format!("{field}={n:?}"));
                if matches!(
                    (field, n),
                    ("TargetMode", Some(1 | 2))
                        | ("DecayMode", Some(1))
                        | ("StopMode", Some(1 | 2))
                ) {
                    report
                        .special_owners
                        .entry(format!("{field}={n:?}"))
                        .or_default()
                        .push(sample.clone());
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", &path)?)?, d.bytes());
    }
    assert_eq!(report.owners, report.layouts.values().sum::<usize>());
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
