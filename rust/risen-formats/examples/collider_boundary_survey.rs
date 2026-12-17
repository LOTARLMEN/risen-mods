//! Read-only attached collider callback model and remaining native custom-handler census.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds::{self, collider::{local_boundary, owner_scale}}, lrent::{EMPTY_BOX, box_union},
    vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Serialize)]
struct Arithmetic { axis_bits: [u32; 3], scale_bits: u32, box_bits: [u32; 6] }
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: Counts,
    callbacks: Counts,
    scales: Counts,
    scaled_changes: usize,
    stored_local_comparison: Counts,
    template_context: Counts,
    custom_callbacks: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
    cases: Vec<Arithmetic>,
    scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn bits_equal(a: [f32; 6], b: [f32; 6]) -> bool { a.map(f32::to_bits) == b.map(f32::to_bits) }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args().nth(1).ok_or("collider_boundary_survey GAME")?;
    let vfs = GameVfs::open(&root)?;
    let docs = census::documents(&vfs)?; // Every original file reconstructs byte-identically.
    eprintln!("Collider context: {} exact mounted documents", docs.len());
    let mut r = Report { files: docs.len(), scope: "Read-only attached collider raw-box callback model on serialized layer world matrices. Template context is not inferred. Other contributions and authored aggregate differences are not normalized, structural eligibility is unchanged; no native Engine callback, cooking, live game or save compatibility claim.".into(), ..Report::default() };
    let catalogue: serde_json::Value = serde_json::from_str(include_str!("../data/property-set-boundaries-rev2045.json"))?;
    let custom: Vec<_> = catalogue["classes"].as_array().unwrap().iter()
        .filter(|c| c["classification"] == "unreviewed_boundary_implementation")
        .map(|c| c["class_name"].as_str().unwrap()).collect();
    for (path, doc) in &docs {
        for at in doc.owners() {
            let classes = doc.classes(at);
            for class in &classes {
                if custom.contains(&class.as_str()) { add(&mut r.custom_callbacks, class); }
            }
            if !classes.iter().any(|c| c == "eCCollisionShape_PS") { continue; }
            let location = format!("{path}#{at}");
            match doc {
                Document::Template(t) => {
                    add(&mut r.owners, "template");
                    let objects: Vec<_> = t.entities[at].sets.iter().map(|s| &s.object).collect();
                    let visual = bounds::visual_presence(&objects, t.strings());
                    add(&mut r.template_context, format!("visual={visual:?}"));
                }
                Document::Layer(l) => {
                    add(&mut r.owners, "layer");
                    let e = &l.entities()[at];
                    let objects: Vec<_> = e.property_sets.iter().map(|s| &s.object).collect();
                    let collision = objects.iter().find(|o| o.class(l.strings()) == "eCCollisionShape_PS").unwrap();
                    let visual = bounds::visual_presence(&objects, l.strings());
                    let Some(visual) = visual else { add(&mut r.callbacks, "unknown_visual"); continue; };
                    let key = if visual { "visual" } else { "nonvisual" };
                    if !visual {
                        match owner_scale(&e.world_matrix) {
                            Ok(f) => add(&mut r.scales, format!("{:08x}", f.to_bits())),
                            Err(error) => { add(&mut r.errors, error); continue; }
                        }
                    }
                    match local_boundary(collision, l.strings(), &e.world_matrix, visual) {
                        Ok(Some(b)) => {
                            add(&mut r.callbacks, format!("{key}/valid"));
                            if !visual {
                                let mut raw = EMPTY_BOX;
                                for shape in risen_formats::collision::shapes(collision, l.strings())? {
                                    raw = box_union(raw, shape.outer_box.unwrap());
                                }
                                if !bits_equal(raw, b) {
                                    r.scaled_changes += 1;
                                    r.samples.entry("scaled_collider".into()).or_insert(location.clone());
                                }
                                // This compares only a PS contribution, not an exact total boundary.
                                add(&mut r.stored_local_comparison, if bits_equal(e.local_box, b) { "same_bits" }
                                    else if e.local_box == b { "same_values" } else { "different_other_sources_or_authored_state" });
                            }
                        }
                        Ok(None) => add(&mut r.callbacks, format!("{key}/no_contribution")),
                        Err(error) => {
                            r.samples.entry(error.clone()).or_insert(location);
                            add(&mut r.errors, error);
                        }
                    }
                }
            }
        }
        let entry = vfs.find("data/common", path)?;
        assert_eq!(vfs.read(entry)?, doc.bytes(), "source changed: {path}");
    }
    let mut axes = vec![[1., 0., 0.], [3., 4., 0.], [-3., -4., 0.], [0.5, 0., 0.],
        [0., 0., 0.], [0., 1., 0.], [1., 1., 1.], [1e-20, 0., 0.]];
    axes.extend([0x3f800029, 0x3f80002a, 0x3f7fffad, 0x3f7fffac].map(|bits| [f32::from_bits(bits), 0., 0.]));
    for axis in axes {
        let mut matrix = [0.; 16]; matrix[..3].copy_from_slice(&axis);
        let scale = owner_scale(&matrix)?;
        r.cases.push(Arithmetic { axis_bits: axis.map(f32::to_bits), scale_bits: scale.to_bits(),
            box_bits: [-9., -8., -7., 5., 6., 7.].map(|v| (v * scale).to_bits()) });
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
