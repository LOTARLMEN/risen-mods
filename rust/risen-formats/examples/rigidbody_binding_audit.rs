//! Diagnose corpus exclusions independently of the body operation planner.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    lrent::Creator,
    property_sets::{collider as cl, rigid_body as rb},
    vfs::GameVfs,
};
use std::collections::{BTreeMap, BTreeSet};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("rigidbody_binding_audit GAME")?;
    let vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
    let data: serde_json::Value = serde_json::from_str(include_str!(
        "../data/rigidbody-peer-signatures-rev2045.json"
    ))?;
    let allowed: BTreeSet<_> = data["signatures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let blocked: BTreeSet<_> = data["blocked_classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let mut templates: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (path, d) in &docs {
        if let Document::Template(t) = d {
            for at in d.owners() {
                templates
                    .entry(t.entities[at].id.guid)
                    .or_default()
                    .push((path, d, at));
            }
        }
    }
    let mut exclusions = BTreeMap::<String, usize>::new();
    let mut geometry = BTreeMap::<String, usize>::new();
    let mut samples = BTreeMap::<String, String>::new();
    let (mut missing, mut nonordinary_creators) = (0, 0);
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == rb::CLASS))
        {
            let mut source = d.classes(at);
            if !source.iter().any(|s| s == "gCItem_PS") {
                continue;
            }
            let o = d.object(at, rb::CLASS);
            rb::check_rigid_body_values(&o, &o, d.strings())?;
            source.retain(|c| c != rb::CLASS);
            source.sort();
            if !allowed.contains(source.join(",").as_str()) {
                let reasons = source
                    .iter()
                    .filter(|s| blocked.contains(s.as_str()))
                    .cloned()
                    .collect::<Vec<_>>();
                assert!(
                    !reasons.is_empty(),
                    "unexplained source signature {path}#{at}"
                );
                let label = format!("{}/{}", d.kind(), reasons.join(","));
                *exclusions.entry(label.clone()).or_default() += 1;
                samples
                    .entry(label)
                    .or_insert_with(|| format!("{path}#{at}"));
                continue;
            }
            let shapes = cl::check_collider_schema(&d.object(at, cl::CLASS), d.strings())?.shapes;
            if shapes.is_empty() || shapes.iter().any(|s| !s.nonfinite.is_empty()) {
                let label = if shapes.is_empty() {
                    "empty collider"
                } else {
                    "nonfinite collider"
                };
                *geometry.entry(label.into()).or_default() += 1;
                samples
                    .entry(label.into())
                    .or_insert_with(|| format!("{path}#{at}"));
                continue;
            }
            let Document::Layer(l) = d else { continue };
            let creator = match &l.entities()[at].creator {
                Creator::Proxy(p) => p.id,
                Creator::Old { id, .. } => *id,
            };
            let Some(creator) = creator else {
                panic!("unexpected absent ordinary Item creator {path}#{at}")
            };
            let Some([(tp, td, ti)]) = templates.get(&creator.guid).map(Vec::as_slice) else {
                missing += 1;
                continue;
            };
            let mut peers = td.classes(*ti);
            peers.retain(|c| c != rb::CLASS);
            peers.sort();
            if !allowed.contains(peers.join(",").as_str()) {
                nonordinary_creators += 1;
                samples.insert(
                    format!("creator {nonordinary_creators}"),
                    format!("{path}#{at} -> {tp}#{ti}"),
                );
            }
        }
    }
    assert_eq!(exclusions.values().sum::<usize>(), 53);
    assert_eq!(missing, 6);
    assert_eq!(nonordinary_creators, 0);
    assert_eq!(geometry.values().sum::<usize>(), 1);
    println!(
        "{}",
        serde_json::to_string_pretty(
            &serde_json::json!({"files":docs.len(),"source_exclusions":exclusions,"geometry_diagnostics":geometry,
        "missing_creators_after_geometry_checks":missing,"nonordinary_creators":nonordinary_creators,"samples":samples,
        "scope":"Read-only explanation of actual ordinary-Item mass refusals; no normalization or policy change."})
        )?
    );
    Ok(())
}
