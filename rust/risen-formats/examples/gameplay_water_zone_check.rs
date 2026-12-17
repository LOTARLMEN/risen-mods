//! Full mounted WaterZone replacement/refusal census and optional isolated save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, water_zone as wz},
    props::PropertyObject,
    references,
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = wz::CLASS;
#[derive(Clone, Copy)]
enum Probe {
    Allowed,
    UnknownMaterial,
    UnregisteredScript,
    UnknownTemplate,
    FrozenEmitter,
    FrozenSubZones,
    ZeroDepth,
    NoncanonicalBool,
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
fn allowed_fields() -> BTreeSet<&'static str> {
    BTreeSet::from([
        "UseWadeMovement",
        "EffectMaterial",
        "DepthRange",
        "OnContact",
        "EmitterTemplate",
    ])
}
fn donor(d: &Document, at: usize, probe: Probe) -> Result<Donor, String> {
    let mut candidate = d.clone();
    let mut strings = d.strings().to_vec();
    let object = object_mut(&mut candidate, at, &strings);
    wz::check_water_zone_schema(object, &strings)?;
    for p in &mut object.body.as_mut().unwrap().props.list {
        let field = strings[p.name.0 as usize].clone();
        let old = p.typed(&strings).map_err(|e| e.to_string())?;
        let new = match (probe, field.as_str(), old) {
            (Probe::Allowed, "UseWadeMovement", Value::Bool(v)) => Value::Bool(!v),
            (Probe::Allowed, "EffectMaterial", Value::String(v)) => {
                Value::String(if v == "water" { "lava" } else { "water" }.into())
            }
            (Probe::Allowed, "DepthRange", Value::Float(v)) => Value::Float(v + 1.),
            (Probe::Allowed, "OnContact", Value::StringProxy(v)) => {
                Value::StringProxy(if v.is_some() {
                    None
                } else {
                    Some("OnTouchLava".into())
                })
            }
            (Probe::Allowed, "EmitterTemplate", Value::EntityProxy(v)) => {
                let guid = if v.is_some_and(|v| v.guid == wz::EMITTER_TEMPLATES[0].1) {
                    wz::EMITTER_TEMPLATES[1].1
                } else {
                    wz::EMITTER_TEMPLATES[0].1
                };
                Value::EntityProxy(Some(risen_formats::lrent::PropertyId { guid, extra: 0 }))
            }
            (Probe::UnknownMaterial, "EffectMaterial", _) => {
                Value::String("__UNKNOWN_MATERIAL__".into())
            }
            (Probe::UnregisteredScript, "OnContact", _) => {
                Value::StringProxy(Some("__UNREGISTERED_SCRIPT__".into()))
            }
            (Probe::UnknownTemplate, "EmitterTemplate", _) => {
                Value::EntityProxy(Some(risen_formats::lrent::PropertyId {
                    guid: [42; 16],
                    extra: 0,
                }))
            }
            (Probe::FrozenEmitter, "Emitter", Value::EntityProxy(v)) => {
                Value::EntityProxy(if v.is_some() {
                    None
                } else {
                    Some(risen_formats::lrent::PropertyId {
                        guid: [42; 16],
                        extra: 0,
                    })
                })
            }
            (Probe::FrozenSubZones, "SubZones", _) => {
                if p.value.len() == 5 {
                    p.value[1..5].copy_from_slice(&1u32.to_le_bytes());
                    p.value.extend_from_slice(&201u16.to_le_bytes());
                    p.value.extend_from_slice(&[0; 12]); // FaceNormal
                    p.value.extend_from_slice(&[1, 0, 0, 0, 0]); // no covering points
                    p.value.extend_from_slice(&[0; 32]); // remaining eight floats
                } else {
                    let x = f32::from_le_bytes(p.value[7..11].try_into().unwrap());
                    p.value[7..11].copy_from_slice(&(x + 1.).to_le_bytes());
                }
                continue;
            }
            (Probe::ZeroDepth, "DepthRange", _) => Value::Float(0.),
            (Probe::NoncanonicalBool, "UseWadeMovement", _) => {
                p.value = vec![2];
                continue;
            }
            _ => continue,
        };
        p.set_typed(&mut strings, &new, None)
            .map_err(|e| format!("{field}: {e}"))?;
    }
    match &mut candidate {
        Document::Layer(l) => l.archive.strings = strings,
        Document::Template(t) => t.archive.strings = strings,
    }
    candidate.donor(at, CLASS)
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
    let old_list = &old.body.as_ref().unwrap().props.list;
    let different: Vec<_> = old_list
        .iter()
        .zip(&new.body.as_ref().unwrap().props.list)
        .enumerate()
        .filter_map(|(i, (a, b))| (a.value != b.value).then_some(i))
        .collect();
    let names: BTreeSet<_> = different
        .iter()
        .map(|&i| d.strings()[old_list[i].name.0 as usize].as_str())
        .collect();
    assert_eq!(names, allowed_fields());
    // Restore only the changed value payloads. Comparing the whole document now proves
    // metadata/wrappers/peers/bounds/poses/other entities and original string indices unchanged.
    let strings = changed.strings().to_vec();
    let list = &mut object_mut(&mut changed, at, &strings)
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    for i in different {
        list[i].value = old_list[i].value.clone();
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
        assert!(result.is_ok(), "{sample}: {result:?}");
        check.record(format!("{}/changed_fields", d.kind()), result, &sample);
        for (probe, label, expected) in [
            (
                Probe::UnknownMaterial,
                "refused_unknown_material",
                "stock material",
            ),
            (
                Probe::UnregisteredScript,
                "refused_unregistered_script",
                "OnContact",
            ),
            (
                Probe::UnknownTemplate,
                "refused_unknown_template",
                "stock emitter template",
            ),
            (
                Probe::FrozenEmitter,
                "refused_frozen_emitter",
                "Emitter is frozen",
            ),
            (
                Probe::FrozenSubZones,
                "refused_frozen_sub_zones",
                "SubZones is frozen",
            ),
            (
                Probe::ZeroDepth,
                "refused_zero_depth",
                "DepthRange must be > 0",
            ),
            (
                Probe::NoncanonicalBool,
                "refused_noncanonical_bool",
                "noncanonical",
            ),
        ] {
            let result = donor(d, at, probe).and_then(|donor| {
                d.plan(at, &[Edit::Replace(donor)], vfs, Some((refs, path)))
                    .map(|_| ())
            });
            assert!(
                result.as_ref().is_err_and(|e| e.contains(expected)),
                "{sample}: {label}: {result:?}"
            );
            check.record(format!("{}/{label}", d.kind()), result, &sample);
        }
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
        .ok_or("gameplay_water_zone_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    for (_, guid) in wz::EMITTER_TEMPLATES {
        refs.require(references::Key {
            namespace: references::Namespace::Template,
            guid,
        })?;
    }
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(
        check.count("layer/changed_fields") == check.owners.get("layer").copied().unwrap_or(0)
            && check.count("layer/changed_fields") > 0
            && !check.owners.contains_key("template")
    );
    let (source, at) = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (d, at))
        })
        .ok_or("no WaterZone owner")?;
    let d = source.donor(at, CLASS)?;
    for kind in ["layer", "template"] {
        let mut additions = 0;
        for (path, doc) in &docs {
            if doc.kind() != kind {
                continue;
            }
            for at in doc
                .owners()
                .filter(|&at| !doc.classes(at).iter().any(|c| c == CLASS))
            {
                let result = doc
                    .plan(at, &[Edit::Add(d.clone())], &mut vfs, Some((&refs, path)))
                    .map(|_| ());
                assert!(result.is_err());
                check.record(format!("{kind}/add"), result, &format!("{path}#{at}"));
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
    }
    if let Some(stage) = stage {
        let mut kinds = BTreeSet::new();
        for (path, d) in &docs {
            if kinds.contains(d.kind()) {
                continue;
            }
            if let Some(at) = d
                .owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
            {
                let p = d.plan(
                    at,
                    &[Edit::Replace(donor(d, at, Probe::Allowed)?)],
                    &mut vfs,
                    Some((&refs, path)),
                )?;
                let out = stage.join(format!(
                    "water-zone.{}",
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
            }
        }
        assert_eq!(kinds, BTreeSet::from(["layer"]));
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
