//! Hypothetical live AABB setter arguments plus authored modes; never a physics-state replay.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{bounds::collider::adaptation::{self, Parameters}, collision,
    property_sets::collider, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Serialize)]
struct Arithmetic {
    box_bits: [u32; 6], kind: u32, readback_bits: Option<u32>,
    center_bits: Option<[u32; 3]>, parameter_bits: Option<Vec<u32>>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: Counts,
    shapes: Counts,
    modes: Counts,
    runtime_fields: Counts,
    previews: Counts,
    layer_mode1_local_box_previews: Counts,
    mode2_world_tree_dependencies: usize,
    cases: Vec<Arithmetic>,
    scope: String,
}
fn add(c: &mut Counts, key: impl Into<String>) { *c.entry(key.into()).or_default() += 1; }
fn arguments(p: Parameters) -> Vec<u32> {
    match p {
        Parameters::PositionOnly => vec![],
        Parameters::Box { dimensions_metres } => dimensions_metres.map(f32::to_bits).to_vec(),
        Parameters::Sphere { radius_metres } => vec![radius_metres.to_bits()],
        Parameters::Capsule { radius_metres, height_metres } => {
            let mut v = vec![radius_metres.to_bits()];
            if let Some(h) = height_metres { v.push(h.to_bits()); } v
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("collider_adaptation_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut r = Report { files: docs.len(), scope: "Read-only authored adaptation modes and hypothetical native setter arguments from explicitly supplied stored outer boxes, matching live primitive type assumed. Capsule height remains unknown without live radius readback. Mode1 separately previews serialized local-node boxes; mode2 needs native inverse-world/tree state and is not reconstructed. AdaptScale and AdaptToAABB are not synthesized from absent serialized fields. No native setter execution, cache/geometry repair, resource/cooking proof or structural-policy change.".into(), ..Report::default() };
    for (path, d) in &docs {
        for at in d.owners() {
            for class in d.classes(at).iter().filter(|c| c.as_str() == collider::CLASS) {
                let object = d.object(at, class);
                collider::check_collider_schema(&object, d.strings())?;
                add(&mut r.owners, d.kind());
                for shape in collision::shapes(&object, d.strings())? {
                    add(&mut r.shapes, shape.kind.to_string());
                    add(&mut r.modes, format!("{}/mode{:?}/disabled{:?}", d.kind(), shape.adapt_mode, shape.disabled));
                    add(&mut r.runtime_fields, format!("AdaptToAABB={:?}", shape.adapt_to_aabb));
                    if shape.adapt_mode == Some(2) { r.mode2_world_tree_dependencies += 1; }
                    if !matches!(shape.kind, 3..=5) { continue; }
                    let result = shape.outer_box.ok_or("invalid stored outer box".to_owned())
                        .and_then(|b| adaptation::preview(b, shape.kind, None));
                    add(&mut r.previews, format!("{}/{}", shape.kind,
                        match result { Ok(_) if shape.kind == 4 => "partial_capsule_no_readback", Ok(_) => "parameters_only", Err(_) => "refused" }));
                    if shape.adapt_mode == Some(1) && let census::Document::Layer(l) = d {
                        let result = adaptation::preview(l.entities()[at].local_box, shape.kind, None);
                        add(&mut r.layer_mode1_local_box_previews, format!("{}/{}", shape.kind,
                            if result.is_ok() { "parameters_only_no_runtime_scale_or_shape" } else { "refused" }));
                    }
                }
            }
        }
        let entry = vfs.find("data/common", path)?;
        assert_eq!(vfs.read(entry)?, d.bytes(), "source changed: {path}");
    }
    let boxes = [[10.,20.,30.,110.,420.,230.], [0.;6], [-0.;6],
        [-17.25,-250.125,0.125,23.75,1000.875,0.5],
        [-1e-20,-2e-20,-3e-20,1e-20,2e-20,3e-20],
        [1e10,2e10,-3e10,1e10+4096.,2e10+8192.,-3e10+16384.]];
    for b in boxes {
        for (kind, readback) in [(3,None),(5,None),(4,None),(4,Some(0.)),(4,Some(0.1)),(4,Some(0.5))] {
            let result = adaptation::preview(b, kind, readback)?;
            r.cases.push(Arithmetic { box_bits: b.map(f32::to_bits), kind,
                readback_bits: readback.map(f32::to_bits), center_bits: Some(result.center_metres.map(f32::to_bits)),
                parameter_bits: Some(arguments(result.parameters)) });
        }
    }
    for b in [[f32::MAX;6], [-f32::MAX,0.,0.,f32::MAX,1.,1.]] {
        assert!(adaptation::preview(b, 3, None).is_err());
        r.cases.push(Arithmetic { box_bits: b.map(f32::to_bits),kind:3,readback_bits:None,center_bits:None,parameter_bits:None });
    }
    eprintln!("Collider adaptation: {} exact mounted documents", r.files);
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
