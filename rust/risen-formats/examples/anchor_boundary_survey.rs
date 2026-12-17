//! Anchor seed diagnostics only; no reconstruction of runtime Interaction links.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds::{self, anchor}, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize, owners: Counts, accepted: usize, errors: Counts,
    seed_bits: [u32; 6], stored_comparison: Counts, peer_signatures: Counts,
    authored_values: Counts, approximate: usize, unknown_visual: usize, scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("anchor_boundary_survey GAME")?;
    let vfs = GameVfs::open(game)?; let docs = census::documents(&vfs)?;
    eprintln!("Anchor boundaries: {} exact mounted documents", docs.len());
    let mut r = Report { files: docs.len(), scope: "Known Anchor +/-300 seed only. Runtime Interaction pointers/world positions and application-dependent IsVisual are not reconstructed from authored frames, fields, absence of links or matching stored boxes. No structural edit or runtime claim.".into(), ..Report::default() };
    for (path, doc) in &docs {
        for at in doc.owners() {
            let count = doc.classes(at).iter().filter(|c| c.as_str() == "gCAnchor_PS").count();
            if count == 0 { continue; }
            assert_eq!(count, 1, "duplicate Anchor at {path}#{at}");
            add(&mut r.owners, doc.kind());
            let mut peers = doc.classes(at); peers.sort(); add(&mut r.peer_signatures, peers.join("+"));
            let o = doc.object(at, "gCAnchor_PS"); let strings = doc.strings();
            match anchor::seed_boundary(&o, strings) {
                Ok(seed) => {
                    r.accepted += 1; r.seed_bits = seed.map(f32::to_bits);
                    let b = bounds::object_bounds(&[&o], strings, |_, _| panic!("Anchor needs no resource"))?;
                    assert!(b.approximate); assert_eq!(b.local_box.map(f32::to_bits), r.seed_bits);
                    r.approximate += 1;
                    assert!(bounds::visual_presence(&[&o], strings).is_none()); r.unknown_visual += 1;
                    for field in &o.body.as_ref().unwrap().props.list {
                        let name = &strings[field.name.0 as usize];
                        let value = o.body.as_ref().unwrap().props.typed(strings, name)?;
                        add(&mut r.authored_values, format!("{name}/{value:?}"));
                    }
                    if let Document::Layer(l) = doc {
                        let mut entity = l.entities()[at].clone();
                        entity.property_sets.retain(|s| s.object.class(strings) == "gCAnchor_PS");
                        let attached = bounds::layer_bounds_with_loader(&entity, strings,
                            &mut |_: &str, _: &str| Ok(None))?;
                        assert!(attached.approximate); assert_eq!(attached.local_box, seed);
                        let stored = entity.local_box;
                        let comparison = if stored.map(f32::to_bits) == r.seed_bits { "same_bits" }
                            else if bounds::valid_box(stored) && (0..3).all(|i| stored[i] <= seed[i] && stored[i+3] >= seed[i+3]) {
                                "contains_seed_with_other_or_runtime_state"
                            } else { "does_not_contain_seed" };
                        add(&mut r.stored_comparison, comparison);
                    }
                }
                Err(error) => add(&mut r.errors, error),
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    println!("{}", serde_json::to_string_pretty(&r)?); Ok(())
}
