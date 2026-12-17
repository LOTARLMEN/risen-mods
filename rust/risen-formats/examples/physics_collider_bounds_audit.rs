//! Diagnose the conservative invalid-outer-AABB refusals without running donor operations.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{collision, lrent::Creator, property_sets::collider as cl, vfs::GameVfs};
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("physics_collider_bounds_audit GAME")?;
    let vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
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
    let mut counts = BTreeMap::<String, usize>::new();
    let mut samples = BTreeMap::<String, String>::new();
    let mut invalid = 0;
    for (path, d) in &docs {
        let Document::Layer(l) = d else { continue };
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == cl::CLASS))
        {
            let o = d.object(at, cl::CLASS);
            if cl::check_collider_values(&o, &o, d.strings()).is_err() {
                continue;
            }
            let creator = match &l.entities()[at].creator {
                Creator::Proxy(p) => p.id,
                Creator::Old { id, .. } => *id,
            };
            let Some(creator) = creator else { continue };
            let Some([(creator_path, td, ti)]) = templates.get(&creator.guid).map(Vec::as_slice)
            else {
                continue;
            };
            if !td.classes(*ti).iter().any(|c| c == cl::CLASS) {
                continue;
            }
            let owner_bad = collision::shapes(&o, d.strings())?
                .iter()
                .any(|s| s.outer_box.is_none());
            let creator_o = td.object(*ti, cl::CLASS);
            let creator_bad = collision::shapes(&creator_o, td.strings())?
                .iter()
                .any(|s| s.outer_box.is_none());
            if !owner_bad && !creator_bad {
                continue;
            }
            invalid += 1;
            let peers = d.classes(at);
            let key = format!(
                "owner_bad={owner_bad}/creator_bad={creator_bad}/speedtree={}",
                peers.iter().any(|c| c == "eCSpeedTree_PS")
            );
            *counts.entry(key.clone()).or_default() += 1;
            samples
                .entry(key)
                .or_insert_with(|| format!("{path}#{at} -> {creator_path}#{ti}"));
        }
    }
    assert_eq!(invalid, 2683);
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "files": docs.len(), "invalid_outer_aabb_layer_owners": invalid,
            "counts": counts, "samples": samples,
            "scope": "Read-only diagnosis of existing conservative bounds refusals; no normalization or edit-policy change."
        }))?
    );
    Ok(())
}
