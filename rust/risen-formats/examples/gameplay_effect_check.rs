//! Full mounted Effect replacement/refusal census and optional isolated save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, effect as e},
    props::PropertyObject,
    references,
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = e::CLASS;
#[derive(Clone, Copy)]
enum Probe {
    Allowed,
    UnknownName,
}

fn object_mut<'a>(d: &'a mut Document, at: usize, strings: &[String]) -> &'a mut PropertyObject {
    match d {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(strings) == CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|s| s.object.class(strings) == CLASS)
                .unwrap()
                .object
        }
    }
}
fn string_ref(strings: &mut Vec<String>, name: &str) -> Vec<u8> {
    let at = match strings.iter().position(|s| s == name) {
        Some(at) => at,
        None => {
            strings.push(name.into());
            strings.len() - 1
        }
    };
    u16::try_from(at)
        .expect("string pool overflow")
        .to_le_bytes()
        .to_vec()
}
fn donor(d: &Document, at: usize, probe: Probe) -> Result<Donor, String> {
    let mut candidate = d.clone();
    let mut strings = d.strings().to_vec();
    let object = object_mut(&mut candidate, at, &strings);
    let current = e::check_effect_schema(object, &strings)?.layout == e::EffectLayout::Current;
    for p in &mut object.body.as_mut().unwrap().props.list {
        let field = strings[p.name.0 as usize].clone();
        match probe {
            Probe::UnknownName if field == "Effect" => {
                p.value = string_ref(&mut strings, "__RISEN_UNRESOLVED_EFFECT__")
            }
            Probe::Allowed => match field.as_str() {
                "Effect" | "EffectMedium" | "EffectHigh" if current => {
                    let Value::String(old) = p.typed(&strings).map_err(|e| e.to_string())? else {
                        unreachable!()
                    };
                    let new = if old.eq_ignore_ascii_case("eff_env_campfire") {
                        "eff_env_forge"
                    } else {
                        "eff_env_campfire"
                    };
                    p.value = string_ref(&mut strings, new);
                }
                "Offset" if current => {
                    let x = f32::from_le_bytes(p.value[..4].try_into().unwrap());
                    p.value[..4].copy_from_slice(&(x + 1.).to_le_bytes());
                }
                "Enabled" => p.value = vec![1 - p.value[0]],
                _ => {}
            },
            _ => {}
        }
    }
    match &mut candidate {
        Document::Layer(l) => l.archive.strings = strings,
        Document::Template(t) => t.archive.strings = strings,
    }
    candidate.donor(at, CLASS)
}
fn is_eligible(d: &Document, at: usize) -> Result<bool, String> {
    let o = d.object(at, CLASS);
    let data = e::check_effect_schema(&o, d.strings())?;
    if data.layout != e::EffectLayout::Current
        || data.target_script.is_some()
        || !d.classes(at).iter().all(|c| e::PEERS.contains(&c.as_str()))
    {
        return Ok(false);
    }
    for name in ["TargetMode", "DecayMode", "StopMode"] {
        if !matches!(o.typed(d.strings(), name), Ok(Value::Enum { value: 0, .. })) {
            return Ok(false);
        }
    }
    Ok(matches!(
        o.typed(d.strings(), "LoopMode"),
        Ok(Value::Enum { value: 0..=2, .. })
    ))
}
fn reparse(bytes: &[u8], layer: bool) -> Result<Document, String> {
    let d = if layer {
        Document::Layer(risen_formats::lrent::Lrent::read(bytes).map_err(|e| e.to_string())?)
    } else {
        Document::Template(risen_formats::tple::Tple::read(bytes).map_err(|e| e.to_string())?)
    };
    assert_eq!(d.bytes(), bytes);
    Ok(d)
}
fn changed_replace(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    at: usize,
    before_bytes: &[u8],
) -> Result<(), String> {
    let p = d.plan(
        at,
        &[Edit::Replace(donor(d, at, Probe::Allowed)?)],
        vfs,
        Some((refs, path)),
    )?;
    assert_ne!(p.after_bytes(), before_bytes);
    assert_eq!(p.report().changes.len(), 1);
    assert!(p.report().bounds.is_none());
    let mut changed = reparse(p.after_bytes(), d.is_layer())?;
    let old = d.object(at, CLASS);
    let new = changed.object(at, CLASS);
    let different: Vec<_> = old
        .body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .zip(&new.body.as_ref().unwrap().props.list)
        .enumerate()
        .filter_map(|(i, (a, b))| (a.value != b.value).then_some(i))
        .collect();
    assert_eq!(different, [0, 1, 2, 3, 5]);
    // Restore only the five allowed value payloads. Comparing the whole document now proves
    // metadata/wrappers/peers/bounds/poses/other entities and original string indices unchanged.
    let strings = changed.strings().to_vec();
    let list = &mut object_mut(&mut changed, at, &strings)
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    for i in different {
        list[i].value = old.body.as_ref().unwrap().props.list[i].value.clone();
    }
    changed.truncate_strings(d.strings().len());
    assert_eq!(changed.bytes(), before_bytes);
    Ok(())
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    // The original bytes are shared by every owner in this document, avoiding repeated baseline writes.
    let before = d.bytes();
    for at in d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
    {
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let sample = format!("{path}#{at}");
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, CLASS)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| assert_eq!(p.after_bytes(), before));
        assert!(result.is_ok(), "{sample}: no-op {result:?}");
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let result = changed_replace(vfs, refs, path, d, at, &before);
        assert_eq!(result.is_ok(), is_eligible(d, at)?, "{sample}: {result:?}");
        check.record(format!("{}/changed_five_fields", d.kind()), result, &sample);
        let result = d
            .plan(
                at,
                &[Edit::Replace(donor(d, at, Probe::UnknownName)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|_| ());
        assert!(result.is_err(), "{sample}: unknown effect name");
        check.record(
            format!("{}/refused_unknown_name", d.kind()),
            result,
            &sample,
        );
        let result = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err(), "{sample}: removal");
        check.record(format!("{}/remove", d.kind()), result, &sample);
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_effect_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let library = e::EffectLibrary::load(&vfs)?;
    assert!(library.contains("eff_env_campfire") && library.contains("eff_env_forge"));
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(
        check.count("layer/changed_five_fields") > 0
            && check.count("template/changed_five_fields") > 0
    );
    let (source, at) = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (d, at))
        })
        .ok_or("no Effect owner")?;
    let d = source.donor(at, CLASS)?;
    let mut additions = 0;
    for (path, doc) in &docs {
        for at in doc
            .owners()
            .filter(|&at| !doc.classes(at).iter().any(|c| c == CLASS))
        {
            let result = doc
                .plan(at, &[Edit::Add(d.clone())], &mut vfs, Some((&refs, path)))
                .map(|_| ());
            assert!(result.is_err());
            check.record(
                format!("{}/add", doc.kind()),
                result,
                &format!("{path}#{at}"),
            );
            additions += 1;
            if additions == 3 {
                break;
            }
        }
        if additions == 3 {
            break;
        }
    }
    assert_eq!(additions, 3);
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
                if !is_eligible(d, at)? {
                    continue;
                }
                let p = d.plan(
                    at,
                    &[Edit::Replace(donor(d, at, Probe::Allowed)?)],
                    &mut vfs,
                    Some((&refs, path)),
                )?;
                let out = stage.join(format!(
                    "effect.{}",
                    if d.is_layer() { "lrent" } else { "tple" }
                ));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let saved = p.save_plan(&target, Some(&out))?.apply()?;
                let after = std::fs::read(&out)?;
                assert_eq!(after, p.after_bytes());
                reparse(&after, d.is_layer())?;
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
