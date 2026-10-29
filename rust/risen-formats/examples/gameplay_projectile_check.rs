//! Full mounted Projectile2 replacement/refusal census and optional isolated save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    property_sets::{
        Donor, Edit,
        effect::EffectLibrary,
        projectile::{self as pr, ProjectileLayout},
    },
    props::PropertyObject,
    references,
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = pr::CLASS;
const EFFECTS: [&str; 2] = [
    "eff_projectile_Release_Arrow_01",
    "eff_projectile_Release_Crossbow_01",
];
#[derive(Clone, Copy)]
enum Probe {
    Allowed,
    UnknownEffect,
    UnregisteredScript,
    FlightPathType,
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
/// Allowed probe: 7 changed fields (6 without the sweep pair's EnableSweepTest).
fn allowed_fields(layout: ProjectileLayout) -> BTreeSet<&'static str> {
    let mut fields = BTreeSet::from([
        "StartVelocity",
        "PivotOffset",
        "PivotStuckOffset",
        "FlightPathBallistic",
        "ShootEffect",
        "OnHitScript",
    ]);
    if layout != ProjectileLayout::WithoutSweepTest {
        fields.insert("EnableSweepTest");
    }
    fields
}
fn donor(d: &Document, at: usize, probe: Probe) -> Result<Donor, String> {
    let mut candidate = d.clone();
    let mut strings = d.strings().to_vec();
    let object = object_mut(&mut candidate, at, &strings);
    pr::check_projectile_schema(object, &strings)?;
    for p in &mut object.body.as_mut().unwrap().props.list {
        let field = strings[p.name.0 as usize].clone();
        let old = p.typed(&strings).map_err(|e| e.to_string())?;
        let new = match (probe, field.as_str(), old) {
            (Probe::Allowed, "StartVelocity" | "PivotOffset" | "PivotStuckOffset", Value::Float(v)) => {
                Value::Float(v + 1.)
            }
            (Probe::Allowed, "EnableSweepTest", Value::Bool(v)) => Value::Bool(!v),
            (Probe::Allowed, "FlightPathBallistic", Value::Object(mut o)) => {
                let Value::Float(g) = o.get("Gravity").map_err(|e| e.to_string())?.clone() else {
                    unreachable!()
                };
                *o.get_mut("Gravity").map_err(|e| e.to_string())? = Value::Float(g - 1.);
                Value::Object(o)
            }
            (Probe::Allowed, "ShootEffect", Value::String(v)) => {
                let new = if v.eq_ignore_ascii_case(EFFECTS[0]) { EFFECTS[1] } else { EFFECTS[0] };
                Value::String(new.into())
            }
            (Probe::Allowed, "OnHitScript", Value::StringProxy(v)) => {
                let name = pr::ALLOWED_HIT_SCRIPTS
                    .iter()
                    .find(|n| v.as_deref() != Some(**n))
                    .unwrap();
                Value::StringProxy(Some((*name).into()))
            }
            (Probe::UnknownEffect, "ShootEffect", _) => {
                Value::String("__RISEN_UNRESOLVED_EFFECT__".into())
            }
            (Probe::UnregisteredScript, "OnHitScript", _) => {
                Value::StringProxy(Some("__RISEN_UNREGISTERED_SCRIPT__".into()))
            }
            (Probe::FlightPathType, "FlightPathType", _) => {
                // Flip Ballistic 0 <-> Seeking 1 in the container's u32 value.
                p.value[2] ^= 1;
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
fn is_eligible(d: &Document, at: usize) -> Result<bool, String> {
    let data = pr::check_projectile_schema(&d.object(at, CLASS), d.strings())?;
    let mut peers: Vec<_> = d.classes(at).into_iter().filter(|c| c.as_str() != CLASS).collect();
    peers.sort();
    Ok(data.layout != ProjectileLayout::WithoutSweepTest
        && pr::PEER_SIGNATURES.iter().any(|s| s.iter().copied().eq(peers.iter().map(String::as_str))))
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
    let layout = pr::check_projectile_schema(&old, d.strings())?.layout;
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
    assert_eq!(names, allowed_fields(layout));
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
        assert_eq!(result.is_ok(), is_eligible(d, at)?, "{sample}: {result:?}");
        check.record(format!("{}/changed_fields", d.kind()), result, &sample);
        for (probe, label) in [
            (Probe::UnknownEffect, "refused_unknown_effect"),
            (Probe::UnregisteredScript, "refused_unregistered_script"),
            (Probe::FlightPathType, "refused_flight_path_type"),
        ] {
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(donor(d, at, probe)?)],
                    vfs,
                    Some((refs, path)),
                )
                .map(|_| ());
            assert!(result.is_err(), "{sample}: {label}");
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
        .ok_or("gameplay_projectile_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let library = EffectLibrary::load(&vfs)?;
    assert!(EFFECTS.iter().all(|e| library.contains(e)));
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(
        check.count("layer/changed_fields") > 0 && check.count("template/changed_fields") > 0
    );
    let (source, at) = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (d, at))
        })
        .ok_or("no Projectile2 owner")?;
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
                    "projectile.{}",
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
