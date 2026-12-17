//! Read-only authored aggregate extents and empty-set native fallback observations.
#[path = "census/mod.rs"]
mod census;
#[path = "matrix_dependency_survey/mod.rs"]
mod matrix_dependency_survey;
#[path = "parent_boundary_survey/mod.rs"]
mod parent_boundary_survey;
#[path = "world_node_survey/mod.rs"]
mod world_node_survey;
use census::Document;
use risen_formats::{
    bounds::{object_bounds, valid_box, visual_presence},
    lrent::{box_union, transform_box, Creator},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    layers: usize,
    non_root_entities: usize,
    aggregate: Counts,
    aggregate_signatures: Counts,
    flags: Counts,
    world_from_local: Counts,
    empty_sets: Counts,
    native_boundary_classes: Counts,
    visual_owners: Counts,
    changed_visual_predicates: Counts,
    conditional_bounds_owners: Counts,
    circle_geometry: Counts,
    mesh_lod_names: Counts,
    samples: BTreeMap<String, String>,
    scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_boundary: Option<parent_boundary_survey::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    world_node: Option<world_node_survey::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    matrix_dependencies: Option<matrix_dependency_survey::Report>,
}
fn add(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn bits_equal(a: [f32; 6], b: [f32; 6]) -> bool {
    a.map(f32::to_bits) == b.map(f32::to_bits)
}
fn contains(a: [f32; 6], b: [f32; 6]) -> bool {
    (0..3).all(|k| a[k] <= b[k] && a[k + 3] >= b[k + 3])
}
fn inspect_sets(r: &mut Report, objects: &[&risen_formats::props::PropertyObject], strings: &[String],
    profiles: &BTreeMap<String, String>, location: &str) {
    if objects.is_empty() { return; }
    let classes: Vec<_> = objects.iter().map(|o| o.class(strings)).collect();
    for class in &classes {
        add(&mut r.native_boundary_classes, format!("{}/{class}",
            profiles.get(*class).map_or("unknown_class", String::as_str)));
    }
    for mesh in objects.iter().filter(|o| o.class(strings) == "eCMesh_PS") {
        let kind = match risen_formats::bounds::string_value(mesh, strings, "MeshFileName") {
            Some(file) if risen_formats::resource::compiled_name(file, "_xmsh")
                .trim_end_matches("._xmsh").to_ascii_uppercase().ends_with("L01") => "multi_lod_suffix",
            Some(_) => "single_resource_name",
            None => "missing_or_unreadable_name",
        };
        add(&mut r.mesh_lod_names, kind);
    }
    let native = visual_presence(objects, strings);
    let status = match native { Some(true) => "true", Some(false) => "false", None => "unknown_runtime_or_schema" };
    add(&mut r.visual_owners, status);
    let old = classes.iter().any(|c| ["eCMesh_PS", "eCAnimation_PS", "eCSpeedTree_PS", "eCBillboard_PS",
        "eCParticle_PS", "eCDecal_PS", "eCStrip_PS"].contains(c));
    if let Some(native) = native
        && old != native {
            let key = format!("old{old}/native{native}/{}", classes.join(","));
            add(&mut r.changed_visual_predicates, &key);
            r.samples.entry(key).or_insert_with(|| location.into());
    }
    for (class, kind) in [("eCCollisionShape_PS", "collider"), ("gCCollisionCircle_PS", "circle")] {
        if classes.contains(&class) { add(&mut r.conditional_bounds_owners, format!("{kind}/{status}")); }
    }
    for object in objects.iter().filter(|o| o.class(strings) == "gCCollisionCircle_PS") {
        let b = object_bounds(&[object], strings, |_, _| panic!("circle has no resource")).unwrap();
        add(&mut r.circle_geometry, if b.approximate { "unreviewed" } else { "exact_local_callback" });
        if !b.approximate && b.local_box == [0.; 6] { add(&mut r.circle_geometry, "origin_only"); }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("property_set_bounds_audit GAME [--parent-boundary | --world-node | --matrix-dependencies]")?;
    let (parent_boundary, world_node, matrix_dependencies) = match args.next().as_deref() {
        None => (None, None, None),
        Some("--parent-boundary") => (Some(parent_boundary_survey::Report::new()), None, None),
        Some("--world-node") => (None, Some(world_node_survey::Report::new()), None),
        Some("--matrix-dependencies") => (None, None, Some(matrix_dependency_survey::Report::new())),
        Some(_) => return Err("unknown bounds audit option".into()),
    };
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut r = Report {
        files: docs.len(),
        parent_boundary,
        world_node,
        matrix_dependencies,
        scope: "Read-only serialized local/world/aggregate boxes. No resource/PS-boundary completeness, native runtime execution, repairs, exact-narrowing or empty-source operation authorization.".into(),
        ..Report::default()
    };
    let catalogue: serde_json::Value = serde_json::from_str(include_str!("../data/property-set-boundaries-rev2045.json"))?;
    let profiles: BTreeMap<String, String> = catalogue["classes"].as_array().unwrap().iter()
        .map(|c| (c["class_name"].as_str().unwrap().into(), c["classification"].as_str().unwrap().into())).collect();
    for (path, d) in &docs {
        match d {
            Document::Layer(l) => for (at, e) in l.entities().iter().enumerate() {
                inspect_sets(&mut r, &e.property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings(),
                    &profiles, &format!("{path}#{at}"));
            },
            Document::Template(t) => for (at, e) in t.entities.iter().enumerate() {
                inspect_sets(&mut r, &e.sets.iter().map(|s| &s.object).collect::<Vec<_>>(), t.strings(),
                    &profiles, &format!("{path}#{at}"));
            },
        }
    }
    for (path, d) in &docs {
        let Document::Layer(l) = d else { continue };
        let c = l.context().ok_or("missing context")?;
        r.layers += 1;
        let mut children = vec![Vec::new(); c.entities.len()];
        let mut parents = vec![None; c.entities.len()];
        if c.hierarchy.last() != Some(&(-1, -1)) || c.entities.is_empty() {
            return Err("unreviewed hierarchy".into());
        }
        for &(p, child) in &c.hierarchy[..c.hierarchy.len() - 1] {
            if p < 0
                || child <= 0
                || p as usize >= children.len()
                || child as usize >= children.len()
            {
                return Err("hierarchy index outside context".into());
            }
            if parents[child as usize].replace(p as usize).is_some() {
                return Err("multiple hierarchy parents".into());
            }
            children[p as usize].push(child as usize);
        }
        let mut seen = vec![false; children.len()];
        let mut pending = vec![0];
        while let Some(at) = pending.pop() {
            if std::mem::replace(&mut seen[at], true) {
                return Err("hierarchy cycle".into());
            }
            pending.extend(&children[at]);
        }
        if seen.iter().any(|b| !b) {
            return Err("disconnected hierarchy".into());
        }
        if let Some(report) = &mut r.parent_boundary {
            report.inspect_layer(path, c, &parents, &children);
        }
        if let Some(report) = &mut r.matrix_dependencies {
            report.inspect_layer(path, c, &parents, &children)?;
        }
        for (at, e) in c.entities.iter().enumerate().skip(1) {
            r.non_root_entities += 1;
            if let Some(report) = &mut r.world_node {
                report.observe(path, at, e);
            }
            let mut peers = e.set_classes(l.strings());
            peers.sort();
            let signature = peers.join(",");
            let union = children[at]
                .iter()
                .fold(e.world_box, |b, &j| box_union(b, c.entities[j].geo_box));
            let status = if !valid_box(e.geo_box) || !valid_box(union) {
                "invalid_box"
            } else if bits_equal(e.geo_box, union) {
                "bit_exact_union"
            } else if e.geo_box == union {
                "numeric_equal_union_signed_zero_differs"
            } else if contains(e.geo_box, union) {
                "strict_superset_of_union"
            } else {
                "not_superset_of_union"
            };
            add(&mut r.aggregate, status);
            add(
                &mut r.flags,
                format!(
                    "{status}/flags{:?}/geometry{}",
                    e.flags_4000_8000_10000, e.unknown_b3
                ),
            );
            if status != "bit_exact_union" {
                add(&mut r.aggregate_signatures, format!("{status}/{signature}"));
                r.samples
                    .entry(format!("{status}/{signature}"))
                    .or_insert_with(|| format!("{path}#{at}"));
            }
            let transformed = transform_box(e.local_box, &e.world_matrix);
            let world_status =
                if !valid_box(e.local_box) || !valid_box(e.world_box) || !valid_box(transformed) {
                    "invalid"
                } else if bits_equal(transformed, e.world_box) {
                    "bit_exact"
                } else if transformed == e.world_box {
                    "numeric_equal_signed_zero_differs"
                } else {
                    "different"
                };
            add(&mut r.world_from_local, world_status);
            if e.property_sets.is_empty() {
                let center = &e.local_matrix[12..15];
                let fallback =
                    std::array::from_fn(|k| center[k % 3] + if k < 3 { -1.0 } else { 1.0 });
                let creator = match &e.creator {
                    Creator::Proxy(p) => p.id,
                    Creator::Old { id, .. } => *id,
                };
                let key = format!(
                    "creator{}/local_native_fallback{}/world_{world_status}/{status}/geometry{}",
                    creator.is_some(),
                    bits_equal(e.local_box, fallback),
                    e.unknown_b3
                );
                add(&mut r.empty_sets, &key);
                r.samples
                    .entry(key)
                    .or_insert_with(|| format!("{path}#{at}"));
            }
        }
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
