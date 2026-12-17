//! Replay the endpoint sample positions of NavPath and inspect the compiled area links.
use super::{
    Counts, Document, bump, circle_obstacles::replacement_refusal, circle_shapes::project_point,
};
use risen_formats::{
    archive::Archive, lrent::PropertyId, property_sets::navigation::check_navigation_schema,
    references::Index, value::Value, vfs::GameVfs, xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[path = "nav_path_geometry/height.rs"]
mod height;

const CLASS: &str = "gCNavPath_PS";
const ENDPOINTS: [&str; 2] = ["ZoneAEntityProxy", "ZoneBEntityProxy"];
const INTERSECTIONS: [[&str; 3]; 2] = [
    [
        "ZoneAIntersectionCenter",
        "ZoneAIntersectionMargin1",
        "ZoneAIntersectionMargin2",
    ],
    [
        "ZoneBIntersectionCenter",
        "ZoneBIntersectionMargin1",
        "ZoneBIntersectionMargin2",
    ],
];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_shapes: BTreeMap<String, Counts>,
    authored_height_profiles: BTreeMap<String, Counts>,
    refusals: BTreeMap<String, String>,
    caches: BTreeMap<String, Cached>,
    heights: BTreeMap<String, height::Path>,
    #[serde(skip)]
    paths: BTreeMap<[u8; 16], MountedPath>,
}

struct MountedPath {
    id: PropertyId,
    label: String,
    matrix: [f32; 16],
    samples: [Samples; 2],
    authored_intersections: [[[u32; 3]; 3]; 2],
    zones: [Option<PropertyId>; 2],
    height_key: String,
}

#[derive(Clone, Serialize)]
struct Samples {
    local_pair_bits: [[u32; 3]; 2],
    radius_bits: u32,
    adjacent_radius_bits: u32,
    world_positions_bits: [[u32; 3]; 3],
}

#[derive(Default, Serialize)]
struct Cached {
    authored_bindings: Counts,
    binding_differences: Vec<String>,
    zone_candidate_patterns: Counts,
    endpoints: Vec<Endpoint>,
    grid_paths_without_graph: Vec<String>,
}

#[derive(Serialize)]
struct Endpoint {
    graph_index: u32,
    side: usize,
    height_key: String,
    graph_height_bits: u32,
    graph_height_flags: [bool; 2],
    zone_in_cell: [bool; 3],
    matrix_bits: [u32; 16],
    samples: Samples,
    authored_intersections: [[u32; 3]; 3],
}

fn normalize_safe(vector: [f32; 3]) -> [f32; 3] {
    let dominant = (1..3).fold(0, |i, j| {
        if vector[j].abs() > vector[i].abs() {
            j
        } else {
            i
        }
    });
    let divisor = vector[dominant].abs();
    if divisor == 0. {
        return [1., 0., 0.];
    }
    let a = (dominant + 1) % 3;
    let b = (dominant + 2) % 3;
    let a_ratio = vector[a] / divisor;
    let b_ratio = vector[b] / divisor;
    let inverse = 1. / (a_ratio * a_ratio + b_ratio * b_ratio + 1.).sqrt();
    let mut result = [0.; 3];
    result[dominant] = inverse.copysign(vector[dominant]);
    result[a] = a_ratio * inverse;
    result[b] = b_ratio * inverse;
    result
}

fn samples([a, b]: [([f32; 3], f32); 2], matrix: &[f32; 16]) -> Samples {
    let pair = [a.0, b.0];
    let radius = a.1;
    let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
    let [center, adjacent] = pair.map(|point| project_point(point, matrix, affine));
    let [x, y, z] = normalize_safe(std::array::from_fn(|i| center[i] - adjacent[i]));
    let lateral = normalize_safe([z - 0. * y, 0. * x - 0. * z, 0. * y - x]);
    let offset = lateral.map(|value| value * radius);
    let plus = std::array::from_fn(|i| center[i] + offset[i]);
    let minus = std::array::from_fn(|i| center[i] - offset[i]);
    Samples {
        local_pair_bits: pair.map(|point| point.map(f32::to_bits)),
        radius_bits: radius.to_bits(),
        adjacent_radius_bits: b.1.to_bits(),
        world_positions_bits: [center, plus, minus].map(|point| point.map(f32::to_bits)),
    }
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let alternate_zone = docs
        .iter()
        .find_map(|(_, doc)| {
            let Document::Layer(layer) = doc else {
                return None;
            };
            layer
                .entities()
                .iter()
                .find(|entity| {
                    entity
                        .property_sets
                        .iter()
                        .any(|set| set.object.class(doc.strings()) == "gCNavZone_PS")
                })
                .map(|entity| entity.id)
        })
        .ok_or("no NavZone donor for endpoint probe")?;
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|name| name == CLASS) {
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let fields: BTreeMap<_, _> = object
                .body
                .as_ref()
                .ok_or("missing NavPath body")?
                .props
                .list
                .iter()
                .map(|property| doc.strings()[property.name.0 as usize].as_str())
                .zip(schema.values)
                .collect();
            let (Value::Array(points), Value::Array(radii)) = (&fields["Point"], &fields["Radius"])
            else {
                return Err(format!("{source}#{at}: malformed NavPath geometry").into());
            };
            if points.len() != radii.len() {
                return Err(format!("{source}#{at}: unpaired NavPath geometry").into());
            }
            let zones = ENDPOINTS.map(|name| match fields[name] {
                Value::EntityProxy(id) => Ok(id),
                _ => Err("invalid NavPath zone proxy"),
            });
            let [a, b] = zones;
            let zones = [a?, b?];
            let pairs = points
                .iter()
                .zip(radii)
                .map(|(point, radius)| match (&point.value, &radius.value) {
                    (Value::Vector3(point), Value::Float(radius))
                        if point.iter().all(|value| value.is_finite())
                            && radius.is_finite()
                            && *radius > 0. =>
                    {
                        Ok((*point, *radius))
                    }
                    _ => Err("invalid NavPath point or radius"),
                })
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let profile = format!("{}/v{}", doc.kind(), schema.wire_version);
            let settings = height::Settings::read(&fields)?;
            bump(
                report
                    .authored_height_profiles
                    .entry(profile.clone())
                    .or_default(),
                settings.profile(),
            );
            bump(
                report.authored_shapes.entry(profile.clone()).or_default(),
                points.len().to_string(),
            );
            if let Some(&([x, y, z], radius)) = pairs.first()
                && !report.refusals.contains_key(&format!("{profile}/Point"))
            {
                let mut moved = points.clone();
                moved[0].value = Value::Vector3([x + 25., y, z]);
                let mut widened = radii.clone();
                widened[0].value = Value::Float(radius + 25.);
                let shorten_radii = Value::Array(radii[..radii.len() - 1].to_vec());
                let shorten_points = Value::Array(points[..points.len() - 1].to_vec());
                let mut edits = vec![
                    ("Point", vec![("Point", Value::Array(moved))]),
                    ("Radius", vec![("Radius", Value::Array(widened))]),
                    ("unpaired resize", vec![("Radius", shorten_radii.clone())]),
                    (
                        "paired resize",
                        vec![("Point", shorten_points), ("Radius", shorten_radii)],
                    ),
                ];
                for (field, zone) in ENDPOINTS.into_iter().zip(zones) {
                    let changed = if zone.is_some() {
                        None
                    } else {
                        Some(alternate_zone)
                    };
                    edits.push((field, vec![(field, Value::EntityProxy(changed))]));
                }
                for field in INTERSECTIONS.into_iter().flatten() {
                    let Value::Vector3([x, y, z]) = fields[field] else {
                        return Err(format!("{source}#{at}: invalid {field}").into());
                    };
                    edits.push((field, vec![(field, Value::Vector3([x + 25., y, z]))]));
                }
                for field in height::FIELDS {
                    let changed = match fields[field] {
                        Value::Bool(value) => Value::Bool(!value),
                        Value::Float(value) => Value::Float(value + 25.),
                        _ => return Err(format!("{source}#{at}: invalid {field}").into()),
                    };
                    edits.push((field, vec![(field, changed)]));
                }
                let expected = match (doc.is_layer(), schema.wire_version) {
                    (false, _) => {
                        "NavPath target flag needs an existing mounted layer owner and project snapshot"
                    }
                    (true, 42) => "NavPath target flag requires the existing v43 field",
                    _ => "NavPath replacement may change only OnlyPlayerAsTarget",
                };
                for (label, edits) in edits {
                    let reason = replacement_refusal(source, doc, at, CLASS, &edits, refs, vfs)?;
                    if !reason.ends_with(expected) {
                        return Err(format!(
                            "{source}#{at}: unexpected NavPath {label} refusal: {reason}"
                        )
                        .into());
                    }
                    report.refusals.insert(
                        format!("{profile}/{label}"),
                        format!("{source}#{at}: {reason}"),
                    );
                }
            }
            let Document::Layer(layer) = doc else {
                continue;
            };
            if pairs.len() < 2 {
                return Err(format!("{source}#{at}: fewer than two mounted NavPath points").into());
            }
            let owner = &layer.entities()[at];
            let matrix = owner.world_matrix;
            if matrix.iter().any(|value| !value.is_finite()) {
                return Err(format!("{source}#{at}: nonfinite NavPath matrix").into());
            }
            let last = pairs.len() - 1;
            let mut authored_intersections = [[[0; 3]; 3]; 2];
            for (output, names) in authored_intersections.iter_mut().zip(INTERSECTIONS) {
                for (point, name) in output.iter_mut().zip(names) {
                    let Value::Vector3(value) = fields[name] else {
                        return Err(format!("{source}#{at}: invalid {name}").into());
                    };
                    *point = value.map(f32::to_bits);
                }
            }
            let height_key = format!("{} / {}", owner.id.text(), owner.id.extra);
            let local_points: Vec<_> = pairs.iter().map(|pair| pair.0).collect();
            report.heights.insert(
                height_key.clone(),
                height::Path::new(settings, &local_points, matrix)?,
            );
            let path = MountedPath {
                id: owner.id,
                label: format!("{source}#{at} {}", doc.strings()[owner.name.0 as usize]),
                matrix,
                samples: [
                    samples([pairs[0], pairs[1]], &matrix),
                    samples([pairs[last], pairs[last - 1]], &matrix),
                ],
                authored_intersections,
                zones,
                height_key,
            };
            if report.paths.insert(owner.id.guid, path).is_some() {
                return Err(format!("{source}#{at}: duplicate mounted NavPath ID").into());
            }
        }
    }
    Ok(report)
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let topology = grid
            .geometry()?
            .zone_topology()?
            .circle_clusters()?
            .path_topology()?;
        let interactions = topology.interaction_bindings()?;
        let helpers = interactions.helper_test_results()?;
        let graph = helpers.area_graph()?;
        if !graph.remaining_graph().is_empty()
            || graph.reconstructed_graph() != helpers.remaining_graph()
        {
            return Err(format!("{path}: area graph did not round-trip").into());
        }
        let zones: BTreeMap<_, _> = graph
            .areas()
            .iter()
            .filter(|area| !area.is_path)
            .filter_map(|area| Some((area.entity.id?.guid, area)))
            .collect();
        let mut cached = Cached::default();
        let mut seen = BTreeSet::new();
        for area in graph.areas().iter().filter(|area| area.is_path) {
            let id = area.entity.id.ok_or("compiled NavPath has no ID")?;
            let owner = self
                .paths
                .get(&id.guid)
                .ok_or("compiled NavPath lacks mounted owner")?;
            let &[a, b] = area.nodes.as_slice() else {
                return Err(format!("{path}: NavPath requires two graph nodes").into());
            };
            if owner.id != id || !seen.insert(id.guid) {
                return Err(format!("{path}: duplicate or mismatched NavPath ID").into());
            }
            for (side, at) in [a, b].into_iter().enumerate() {
                let node = &graph.nodes()[at as usize];
                let zone = node.zone.id.ok_or("compiled NavPath node lacks its zone")?;
                let zone_area = zones
                    .get(&zone.guid)
                    .ok_or("compiled NavPath zone lacks an area")?;
                if node.path.id != Some(id)
                    || zone_area.entity.id != Some(zone)
                    || !zone_area.nodes.contains(&at)
                {
                    return Err(
                        format!("{path}: NavPath node {at} has mismatched incidence").into(),
                    );
                }
                let binding = match owner.zones[side] {
                    Some(layer) if layer == zone => "same full ID",
                    Some(layer) if layer.guid == zone.guid => "same GUID with different metadata",
                    Some(_) => "different GUID",
                    None => "absent authored proxy",
                };
                bump(&mut cached.authored_bindings, binding);
                if owner.zones[side] != Some(zone) {
                    cached.binding_differences.push(format!(
                        "{} side {}: {binding}",
                        owner.label,
                        ["A", "B"][side]
                    ));
                }
                let samples = &owner.samples[side];
                let mut zone_in_cell = [false; 3];
                for (present, position) in zone_in_cell.iter_mut().zip(samples.world_positions_bits)
                {
                    let [x, y, z] = position.map(f32::from_bits);
                    if !y.is_finite() {
                        return Err(format!("{path}: nonfinite NavPath sample height").into());
                    }
                    let (_, cell) = grid
                        .cell_at([x, z])
                        .ok_or("NavPath sample cannot query the compiled grid")?;
                    *present = cell.zones.iter().any(|proxy| proxy.id == Some(zone));
                }
                let pattern: String = zone_in_cell
                    .map(|present| if present { '1' } else { '0' })
                    .into_iter()
                    .collect();
                bump(&mut cached.zone_candidate_patterns, pattern);
                cached.endpoints.push(Endpoint {
                    graph_index: at,
                    side,
                    height_key: owner.height_key.clone(),
                    graph_height_bits: node.position[1].to_bits(),
                    graph_height_flags: self.heights[&owner.height_key].classify(node.position[1]),
                    zone_in_cell,
                    matrix_bits: owner.matrix.map(f32::to_bits),
                    samples: samples.clone(),
                    authored_intersections: owner.authored_intersections[side],
                });
            }
        }
        let mut missing = BTreeSet::new();
        for cell in grid.columns().iter().flatten() {
            for id in cell.paths.iter().filter_map(|proxy| proxy.id) {
                if !seen.contains(&id.guid) {
                    let owner = self
                        .paths
                        .get(&id.guid)
                        .ok_or("grid NavPath lacks mounted owner")?;
                    if owner.id != id {
                        return Err(format!("{path}: grid-only NavPath has mismatched ID").into());
                    }
                    missing.insert(owner.label.clone());
                }
            }
        }
        cached.grid_paths_without_graph = missing.into_iter().collect();
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}
