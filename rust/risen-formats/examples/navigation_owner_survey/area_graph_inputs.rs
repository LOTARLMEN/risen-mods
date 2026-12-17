use super::{Counts, Document, bump};
use risen_formats::{
    lrent::{PropertyId, transform_vector},
    property_sets::navigation::check_navigation_schema,
    references::{Index, Key, Namespace, Node, Resolution},
    value::Value,
    xnav::{AreaGraph, PathTopology},
};
use serde::Serialize;
use std::collections::BTreeMap;
#[path = "cost_preview.rs"]
mod cost_preview;
#[path = "path_cost_preview.rs"]
pub(super) mod path_cost_preview;
#[path = "zone_cost_preview.rs"]
pub(super) mod zone_cost_preview;

#[derive(Default, Serialize)]
pub(super) struct Report {
    endpoint_ids: Counts,
    endpoint_id_differences: Vec<String>,
    positions_from_cached_centers: Comparison,
    positions_from_layer_centers: Comparison,
    path_costs_from_layer: Comparison,
    zone_costs_from_cached_positions: Comparison,
    zone_costs_from_layer_positions: Comparison,
    paths: Vec<PathProbe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) path_cost_preview: Option<path_cost_preview::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) zone_cost_preview: Option<zone_cost_preview::Report>,
    #[serde(skip)]
    zones: BTreeMap<[u8; 16], ZoneInput>,
    edges: Vec<EdgeProbe>,
}

#[derive(Default, Serialize)]
struct Comparison {
    bit_identical: usize,
    numerically_equal_only: usize,
    different: usize,
    max_absolute_delta: f64,
    largest_difference: Option<String>,
}

impl Comparison {
    fn observe<const N: usize>(
        &mut self,
        stored: [f32; N],
        computed: [f32; N],
        describe: impl FnOnce() -> String,
    ) -> Result<(), String> {
        if stored
            .iter()
            .chain(&computed)
            .any(|value| !value.is_finite())
        {
            return Err(format!("nonfinite graph value at {}", describe()));
        }
        if stored.map(f32::to_bits) == computed.map(f32::to_bits) {
            self.bit_identical += 1;
        } else if stored == computed {
            self.numerically_equal_only += 1;
        } else {
            self.different += 1;
            let delta = stored
                .into_iter()
                .zip(computed)
                .map(|(a, b)| (f64::from(a) - f64::from(b)).abs())
                .fold(0., f64::max);
            if delta > self.max_absolute_delta {
                self.max_absolute_delta = delta;
                self.largest_difference = Some(describe());
            }
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct PathProbe {
    nodes: [u32; 2],
    matrix_bits: [u32; 16],
    cached_center_bits: [[u32; 3]; 2],
    layer_center_bits: [[u32; 3]; 2],
    cached_projection_bits: [[u32; 3]; 2],
    layer_projection_bits: [[u32; 3]; 2],
    graph_position_bits: [[u32; 3]; 2],
    local_point_bits: Vec<[u32; 3]>,
    cost_factor_bits: u32,
    path_cost_bits: u32,
    #[serde(skip)]
    endpoint_ids_match: [bool; 2],
    #[serde(skip)]
    unscaled_length: f32,
}

struct ZoneInput {
    factor: f32,
    owner: PropertyId,
}

#[derive(Serialize)]
struct EdgeProbe {
    source: usize,
    target: u32,
    through_path: bool,
    stored_cost_bits: u32,
    from_cached_positions_bits: u32,
    from_layer_positions_bits: u32,
    // Path factors are in PathProbe. This holds the factor for zone edges.
    zone_factor_bits: Option<u32>,
}

fn location(node: &Node) -> String {
    format!("{}#{} {}", node.document, node.entity, node.name)
}

fn distance(from: [f32; 3], to: [f32; 3]) -> f32 {
    let [x, y, z] = std::array::from_fn(|axis| from[axis] - to[axis]);
    (x * x + y * y + z * z).sqrt()
}

pub(super) fn report(
    graph: &AreaGraph<'_>,
    paths: &PathTopology<'_>,
    index: &Index,
    docs: &[(String, Document)],
) -> Result<Report, String> {
    let mut report = Report::default();
    let docs: BTreeMap<_, _> = docs
        .iter()
        .map(|(name, doc)| (name.to_ascii_lowercase(), doc))
        .collect();
    let cache_paths: BTreeMap<_, _> = paths
        .paths()
        .iter()
        .filter_map(|path| Some((path.entity.id?.guid, path)))
        .collect();
    let mut node_inputs = vec![None; graph.nodes().len()];
    for area in graph.areas() {
        let id = area.entity.id.ok_or("missing graph area ID")?;
        let Resolution::Unique(owner) = index.resolve(Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        }) else {
            return Err(format!(
                "graph area {} does not resolve uniquely",
                id.text()
            ));
        };
        let Some(document @ Document::Layer(layer)) = docs.get(&owner.document).copied() else {
            return Err(format!("graph area lacks a layer at {}", location(owner)));
        };
        let class = if area.is_path {
            "gCNavPath_PS"
        } else {
            "gCNavZone_PS"
        };
        if !owner.classes.iter().any(|value| value == class) {
            return Err(format!("graph area lacks {class} at {}", location(owner)));
        }
        let object = document.object(owner.entity, class);
        let strings = document.strings();
        let data = check_navigation_schema(&object, strings)?;
        let properties: BTreeMap<_, _> = object
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .map(|prop| strings[prop.name.0 as usize].as_str())
            .zip(data.values)
            .collect();
        let Some(Value::Float(factor)) = properties.get("CostFactor") else {
            return Err(format!("missing CostFactor at {}", location(owner)));
        };
        if !area.is_path {
            let zone = ZoneInput {
                factor: *factor,
                owner: layer.entities()[owner.entity].id,
            };
            report.zones.insert(id.guid, zone);
            continue;
        }

        let &[a, b] = area.nodes.as_slice() else {
            return Err(format!("expected two graph nodes for {}", location(owner)));
        };
        let cached = cache_paths
            .get(&id.guid)
            .ok_or_else(|| format!("missing cached path {}", id.text()))?;
        let matrix = &layer.entities()[owner.entity].world_matrix;
        if [matrix[3], matrix[7], matrix[11], matrix[15]] != [0., 0., 0., 1.] {
            return Err(format!("non-affine path transform at {}", location(owner)));
        }
        let project = |position| {
            let linear = transform_vector(position, matrix);
            std::array::from_fn(|axis| linear[axis] + matrix[12 + axis])
        };
        let Some(Value::Array(points)) = properties.get("Point") else {
            return Err(format!("missing path points at {}", location(owner)));
        };
        let points = points
            .iter()
            .map(|element| {
                if let Value::Vector3(point) = element.value {
                    Ok(point)
                } else {
                    Err(format!("invalid path point at {}", location(owner)))
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let total = points
            .windows(2)
            .fold(0., |sum, pair| sum + distance(pair[0], pair[1]));
        let path_cost = total * factor;
        let cached_centers = [cached.zone_a.center, cached.zone_b.center];
        let node_indices = [a, b];
        let mut layer_centers = [[0.; 3]; 2];
        let mut layer_projected = [[0.; 3]; 2];
        let mut cached_projected = [[0.; 3]; 2];
        let mut positions = [[0.; 3]; 2];
        let mut endpoint_ids_match = [true; 2];
        for (side, suffix) in ["A", "B"].into_iter().enumerate() {
            let at = node_indices[side] as usize;
            let node = &graph.nodes()[at];
            let labeled = || format!("{} side {suffix} (node {at})", location(owner));
            if node.path.id != Some(id) {
                return Err(format!("graph path owner mismatch at {}", labeled()));
            }
            let Some(Value::EntityProxy(zone)) =
                properties.get(format!("Zone{suffix}EntityProxy").as_str())
            else {
                return Err(format!("missing zone proxy at {}", labeled()));
            };
            if *zone == node.zone.id {
                bump(&mut report.endpoint_ids, "same property ID");
            } else {
                endpoint_ids_match[side] = false;
                let status = if zone.map(|id| id.guid) == node.zone.id.map(|id| id.guid) {
                    "different ID metadata"
                } else {
                    "different zone"
                };
                let id_text = |id: Option<PropertyId>| {
                    id.map_or_else(
                        || "empty".into(),
                        |id| format!("{}/{}", id.text(), id.extra),
                    )
                };
                bump(&mut report.endpoint_ids, status);
                report.endpoint_id_differences.push(format!(
                    "{}: {} -> {}",
                    labeled(),
                    id_text(*zone),
                    id_text(node.zone.id)
                ));
            }
            let Some(Value::Vector3(center)) =
                properties.get(format!("Zone{suffix}IntersectionCenter").as_str())
            else {
                return Err(format!("missing intersection center at {}", labeled()));
            };
            layer_centers[side] = *center;
            layer_projected[side] = project(*center);
            cached_projected[side] = project(cached_centers[side]);
            positions[side] = node.position;
            report.positions_from_cached_centers.observe(
                node.position,
                cached_projected[side],
                labeled,
            )?;
            report.positions_from_layer_centers.observe(
                node.position,
                layer_projected[side],
                labeled,
            )?;
            if node_inputs[at]
                .replace((layer_projected[side], path_cost))
                .is_some()
            {
                return Err(format!("repeated graph path node at {}", labeled()));
            }
        }
        report.paths.push(PathProbe {
            nodes: node_indices,
            matrix_bits: matrix.map(f32::to_bits),
            cached_center_bits: cached_centers.map(|v| v.map(f32::to_bits)),
            layer_center_bits: layer_centers.map(|v| v.map(f32::to_bits)),
            cached_projection_bits: cached_projected.map(|v| v.map(f32::to_bits)),
            layer_projection_bits: layer_projected.map(|v| v.map(f32::to_bits)),
            graph_position_bits: positions.map(|v| v.map(f32::to_bits)),
            local_point_bits: points.iter().map(|v| v.map(f32::to_bits)).collect(),
            cost_factor_bits: factor.to_bits(),
            path_cost_bits: path_cost.to_bits(),
            endpoint_ids_match,
            unscaled_length: total,
        });
    }
    let nodes = graph.nodes();
    for (source, edges) in graph.adjacency().iter().enumerate() {
        let (from_layer, path_cost) = node_inputs[source].ok_or("missing source path inputs")?;
        for edge in edges {
            let target = edge.target as usize;
            let (to_layer, _) = node_inputs[target].ok_or("missing target path inputs")?;
            let label = || format!("node {source} -> {target}");
            let (from_cached_cost, from_layer_cost, zone_factor) = if edge.through_path {
                report
                    .path_costs_from_layer
                    .observe([edge.cost], [path_cost], label)?;
                (path_cost, path_cost, None)
            } else {
                let zone = nodes[source].zone.id.ok_or("missing zone on graph edge")?;
                let factor = report
                    .zones
                    .get(&zone.guid)
                    .ok_or("missing zone factor on graph edge")?
                    .factor;
                let cached = distance(nodes[source].position, nodes[target].position) * factor;
                let mounted = distance(from_layer, to_layer) * factor;
                report
                    .zone_costs_from_cached_positions
                    .observe([edge.cost], [cached], label)?;
                report
                    .zone_costs_from_layer_positions
                    .observe([edge.cost], [mounted], label)?;
                (cached, mounted, Some(factor.to_bits()))
            };
            report.edges.push(EdgeProbe {
                source,
                target: edge.target,
                through_path: edge.through_path,
                stored_cost_bits: edge.cost.to_bits(),
                from_cached_positions_bits: from_cached_cost.to_bits(),
                from_layer_positions_bits: from_layer_cost.to_bits(),
                zone_factor_bits: zone_factor,
            });
        }
    }
    Ok(report)
}
