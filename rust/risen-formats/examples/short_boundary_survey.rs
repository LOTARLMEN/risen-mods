//! Read-only short authored callbacks, attached RigidBody rules and billboard f32 census.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds::{self, simple}, props::ClassData, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Serialize)]
struct BillboardCase { size_bits: [u32; 2], radius_bits: Option<u32> }
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    short_callbacks: Counts,
    exact_short_callbacks: Counts,
    layouts: Counts,
    stored_comparison: Counts,
    rigid_body: Counts,
    billboards: Counts,
    strip_project_payloads: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
    cases: Vec<BillboardCase>,
    scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("short_boundary_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    eprintln!("Short boundaries: {} exact mounted documents", docs.len());
    let mut r = Report { files: docs.len(), scope: "Read-only authored fields and initial native constants, attached layer RigidBody suppression/origin and native billboard arithmetic. Stored comparisons are observations of individual contributions, not total bounds repair. Strip evidence concerns fresh project OnRead only. Structural policies, runtime histories, other custom handlers and old saves are not proven.".into(), ..Report::default() };
    for (path, doc) in &docs {
        for at in doc.owners() {
            let (objects, strings) = match doc {
                Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings()),
                Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(), t.strings()),
            };
            for object in &objects {
                let class = object.class(strings);
                let location = format!("{path}#{at}/{class}");
                if simple::CLASSES.contains(&class) {
                    add(&mut r.short_callbacks, class);
                    let b = object.body.as_ref().unwrap();
                    add(&mut r.layouts, format!("{class}/v{}/{}", b.class_version,
                        b.props.list.iter().map(|p| format!("{}:{}", strings[p.name.0 as usize], strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                    match simple::local_boundary(object, strings) {
                        Ok(box_) => {
                            add(&mut r.exact_short_callbacks, class);
                            if let Document::Layer(l) = doc {
                                let authored = l.entities()[at].local_box;
                                add(&mut r.stored_comparison, format!("{class}/{}",
                                    if authored.map(f32::to_bits) == box_.map(f32::to_bits) { "same_bits" }
                                    else { "different_other_sources_or_authored_state" }));
                            }
                        }
                        Err(error) => {
                            let key = format!("{class}/{error}");
                            r.samples.entry(key.clone()).or_insert(location.clone());
                            add(&mut r.errors, key);
                        }
                    }
                }
                if class == "eCRigidBody_PS" {
                    if doc.is_layer() {
                        let visual = bounds::visual_presence(&objects, strings);
                        let collider = objects.iter().any(|o| o.class(strings) == "eCCollisionShape_PS");
                        match simple::attached_rigid_body_boundary(object, strings, visual, collider) {
                            Ok(Some(_)) => add(&mut r.rigid_body, "layer/origin"),
                            Ok(None) => add(&mut r.rigid_body, format!("layer/suppressed/visual={visual:?}/collider={collider}")),
                            Err(error) => { add(&mut r.errors, format!("{class}/{error}")); }
                        }
                    } else { add(&mut r.rigid_body, "template/context_unproven"); }
                }
                if class == "eCBillboard_PS" {
                    let size = bounds::floats::<2>(object, strings, "Size").ok_or("billboard size")?;
                    let radius = simple::billboard_radius(size)?;
                    let old = size[0].hypot(size[1]) / 2.;
                    add(&mut r.billboards, "inspected");
                    if radius.to_bits() != old.to_bits() {
                        add(&mut r.billboards, "hypot_differs");
                        r.samples.entry("hypot_differs".into()).or_insert(location);
                    }
                }
                if class == "eCStrip_PS" {
                    let ClassData::Raw(raw) = &object.body.as_ref().unwrap().data else { return Err("strip data".into()); };
                    add(&mut r.strip_project_payloads, raw.iter().map(|b| format!("{b:02x}")).collect::<String>());
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    // Same finite/overflow/rounding probes as the native SharedBase runner.
    for size in [[6., 8.], [1., 1.], [0., 0.], [-6., 8.], [1e20, 1e20],
        [f32::MAX, 0.], [f32::from_bits(0x3f800001), 1.], [1e-20, 1e-20]] {
        r.cases.push(BillboardCase { size_bits: size.map(f32::to_bits),
            radius_bits: simple::billboard_radius(size).ok().map(f32::to_bits) });
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
