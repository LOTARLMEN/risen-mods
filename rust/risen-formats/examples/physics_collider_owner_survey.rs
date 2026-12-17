//! Collider ownership, authored flags, resource/index and layer-pose evidence; no edit eligibility.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    bounds::enum_value,
    collision,
    property_sets::collider as schema,
    resource::compiled_name,
    vfs::GameVfs,
    xcom::{CollisionMesh, Kind},
};
use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: usize,
    peers: Counts,
    signatures: Counts,
    root_combinations: Counts,
    layer_envelopes: Counts,
    layer_basis: Counts,
    pose_samples: BTreeMap<String, String>,
    creator_bindings: Counts,
    shape_combinations: Counts,
    triangle_layer_scale: Counts,
    resources: BTreeMap<String, Counts>,
    resource_status: Counts,
    resource_samples: BTreeMap<String, String>,
    nonfinite_owners: Vec<String>,
    serialized_adapt_to_aabb_fields: usize,
    rigid_body_triangle_shapes: usize,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn basis(m: &[f32; 16]) -> &'static str {
    if !m.iter().all(|v| v.is_finite()) {
        return "nonfinite";
    }
    let rows: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|j| m[i * 4 + j] as f64));
    let dot = |a: usize, b: usize| (0..3).map(|j| rows[a][j] * rows[b][j]).sum::<f64>();
    let lengths = [dot(0, 0).sqrt(), dot(1, 1).sqrt(), dot(2, 2).sqrt()];
    let det = rows[0][0] * (rows[1][1] * rows[2][2] - rows[1][2] * rows[2][1])
        - rows[0][1] * (rows[1][0] * rows[2][2] - rows[1][2] * rows[2][0])
        + rows[0][2] * (rows[1][0] * rows[2][1] - rows[1][1] * rows[2][0]);
    if lengths[0] < 1e-8 || det <= 0. {
        return "degenerate_or_reflected";
    }
    if lengths
        .iter()
        .any(|n| (n - lengths[0]).abs() > lengths[0] * 1e-4)
    {
        return "nonuniform";
    }
    if [(0, 1), (0, 2), (1, 2)]
        .into_iter()
        .any(|(a, b)| dot(a, b).abs() > lengths[0] * lengths[0] * 1e-4)
    {
        return "sheared";
    }
    if (lengths[0] - 1.).abs() > 1e-4 {
        "positive_uniform_scaled"
    } else {
        "unit_rigid"
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("physics_collider_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut report = Report {
        files: docs.len(),
        ..Report::default()
    };
    let mut templates: BTreeMap<[u8; 16], Vec<Vec<String>>> = BTreeMap::new();
    for (_, d) in &docs {
        if let Document::Template(t) = d {
            for at in d.owners() {
                templates
                    .entry(t.entities[at].id.guid)
                    .or_default()
                    .push(d.classes(at));
            }
        }
    }
    let mut meshes: BTreeMap<String, Result<Arc<CollisionMesh>, String>> = BTreeMap::new();
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == schema::CLASS))
        {
            let sample = format!("{path}#{at}");
            let object = d.object(at, schema::CLASS);
            let data = schema::check_collider_schema(&object, d.strings())?;
            report.owners += 1;
            let mut peers = d.classes(at);
            peers.retain(|c| c != schema::CLASS);
            peers.sort();
            for peer in &peers {
                bump(&mut report.peers, peer);
            }
            bump(
                &mut report.signatures,
                if peers.is_empty() {
                    "<none>".into()
                } else {
                    peers.join(",")
                },
            );
            bump(
                &mut report.root_combinations,
                format!(
                    "{}/{:?}/Group{:?}/Range{:?}/D{:?}/R{:?}/T{:?}/U{:?}/C{:?}/P{:?}",
                    d.kind(),
                    data.layout,
                    enum_value(&object, d.strings(), "Group"),
                    enum_value(&object, d.strings(), "Range"),
                    collision::checked_boolean(&object, d.strings(), "DisableCollision")?,
                    collision::checked_boolean(&object, d.strings(), "DisableResponse")?,
                    collision::checked_boolean(&object, d.strings(), "IgnoredByTraceRay")?,
                    collision::checked_boolean(&object, d.strings(), "IsUnique")?,
                    collision::checked_boolean(&object, d.strings(), "IsClimbable")?,
                    collision::checked_boolean(&object, d.strings(), "HitByProjectile")?
                ),
            );
            let matrix = if let Document::Layer(l) = d {
                let e = &l.entities()[at];
                let creator = match &e.creator {
                    risen_formats::lrent::Creator::Proxy(p) => p.id,
                    risen_formats::lrent::Creator::Old { id, .. } => *id,
                };
                let binding = match creator {
                    None => "no_creator".to_owned(),
                    Some(id) => match templates.get(&id.guid).map(Vec::as_slice) {
                        Some([classes]) => format!(
                            "unique_template/collider{}",
                            classes.iter().any(|c| c == schema::CLASS)
                        ),
                        Some(_) => "ambiguous_template".into(),
                        None => "missing_template".into(),
                    },
                };
                bump(
                    &mut report.creator_bindings,
                    format!(
                        "{binding}/climb{:?}/unique{:?}",
                        collision::checked_boolean(&object, d.strings(), "IsClimbable")?,
                        collision::checked_boolean(&object, d.strings(), "IsUnique")?
                    ),
                );
                bump(
                    &mut report.layer_envelopes,
                    format!(
                        "enabled{}/collision{}/geometry{}/save{:?}/body{}",
                        e.enabled,
                        e.collision_enabled,
                        e.unknown_b3,
                        e.save_game_relevant,
                        peers.iter().any(|p| p == "eCRigidBody_PS")
                    ),
                );
                bump(&mut report.layer_basis, basis(&e.world_matrix));
                report
                    .pose_samples
                    .entry(basis(&e.world_matrix).into())
                    .or_insert(sample.clone());
                Some(e.world_matrix)
            } else {
                None
            };
            if data.shapes.iter().any(|s| !s.nonfinite.is_empty()) {
                report.nonfinite_owners.push(sample.clone());
            }
            let shapes = collision::shapes(&object, d.strings())?;
            assert_eq!(shapes.len(), data.shapes.len());
            for shape in shapes {
                if shape.kind == 1 && peers.iter().any(|p| p == "eCRigidBody_PS") {
                    report.rigid_body_triangle_shapes += 1;
                }
                report.serialized_adapt_to_aabb_fields +=
                    usize::from(shape.adapt_to_aabb.is_some());
                bump(
                    &mut report.shape_combinations,
                    format!(
                        "type{}/group{:?}/adapt{:?}/override{:?}/disabled{:?}/response{:?}/ray{:?}",
                        shape.kind,
                        shape.group,
                        shape.adapt_mode,
                        shape.override_entity_aabb,
                        shape.disabled,
                        shape.response_disabled,
                        shape.ignored_by_ray
                    ),
                );
                if shape.kind == 1
                    && let Some(m) = matrix
                {
                    let x = m[0].hypot(m[1]).hypot(m[2]);
                    bump(
                        &mut report.triangle_layer_scale,
                        if (x - 1.).abs() > 0.0001 {
                            "x_basis_scaled"
                        } else {
                            "x_basis_unit"
                        },
                    );
                    if (x - 1.).abs() > 0.0001 {
                        report
                            .pose_samples
                            .entry("scaled_triangle".into())
                            .or_insert(sample.clone());
                    }
                }
                if let Some(name) = shape.mesh {
                    let compiled = compiled_name(&name, "_xcom");
                    let key = compiled.to_ascii_lowercase();
                    let loaded = meshes.entry(key.clone()).or_insert_with(|| {
                        let entry = vfs
                            .find("data/common/physics", &compiled)
                            .map_err(|e| e.to_string())?;
                        let bytes = vfs.read(entry).map_err(|e| e.to_string())?;
                        CollisionMesh::read(&bytes)
                            .map(Arc::new)
                            .map_err(|e| e.to_string())
                    });
                    let kind = if shape.kind == 1 {
                        Kind::Triangle
                    } else {
                        Kind::Convex
                    };
                    let index = shape.resource_index.unwrap_or(0) as usize;
                    let status = match loaded {
                        Ok(mesh) if mesh.get(kind, index).is_some() => "resolved_kind_index".into(),
                        Ok(_) => "resource_kind_index_missing".into(),
                        Err(e) => format!("resource_error: {e}"),
                    };
                    bump(
                        report.resources.entry(key).or_default(),
                        format!("type{}/index{index}", shape.kind),
                    );
                    bump(&mut report.resource_status, &status);
                    report
                        .resource_samples
                        .entry(status)
                        .or_insert(sample.clone());
                }
            }
        }
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
