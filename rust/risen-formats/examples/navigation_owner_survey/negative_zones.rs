//! Compare authored negative-zone stakes and area IDs with their compiled geometry.
use super::{
    Counts, Document, bump,
    circle_obstacles::probe,
    circle_shapes::{Comparison, project_point},
};
use risen_formats::{
    archive::Archive, lrent::PropertyId, property_sets::navigation::check_navigation_schema,
    references::Index, value::Value, vfs::GameVfs, xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNegZone_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Authored>,
    refusals: BTreeMap<String, String>,
    caches: BTreeMap<String, Cached>,
    #[serde(skip)]
    mounted: BTreeMap<[u8; 16], Polygon>,
}

#[derive(Default, Serialize)]
struct Authored {
    point_counts: Counts,
    result_codes: Counts,
    center_bit_matches: usize,
    radius_bit_matches: usize,
}

struct Polygon {
    id: PropertyId,
    points: Vec<[f32; 3]>,
    center: [f32; 3],
    radius: f32,
    ccw: bool,
    area: Option<PropertyId>,
    result: u32,
}

#[derive(Default, Serialize)]
struct Cached {
    rows: usize,
    point_counts: Counts,
    point_count_differences: usize,
    winding_differences: usize,
    world_points: Comparison,
    world_center: Comparison,
    radius: Comparison,
    area_changes: Counts,
    result_changes: Counts,
    zone_links: usize,
}

fn local_extent(points: &[[f32; 3]]) -> Option<([f32; 3], f32)> {
    if points.is_empty() {
        return None;
    }
    let mut sum = [0.; 3];
    for point in points {
        for (total, component) in sum.iter_mut().zip(point) {
            *total += component;
        }
    }
    let reciprocal = 1. / points.len() as f32;
    let center = sum.map(|component| component * reciprocal);
    let radius = points
        .iter()
        .map(|point| {
            let [x, y, z] = std::array::from_fn(|i| point[i] - center[i]);
            (x * x + y * y + z * z).sqrt()
        })
        .fold(0., f32::max);
    Some((center, radius))
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    let zone = docs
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
        .ok_or("no mounted NavZone for the NegZone proxy probe")?;
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == CLASS) {
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [
                Value::Array(stakes),
                Value::Float(radius),
                Value::Vector3(center),
                Value::Bool(ccw),
                Value::EntityProxy(area),
                Value::Enum {
                    name,
                    value: result,
                },
            ] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{at}: unexpected NegZone fields").into());
            };
            let points: Vec<_> = stakes
                .iter()
                .map(|stake| match stake.value {
                    Value::Vector3(point) => Ok(point),
                    _ => Err("unexpected NegZone stake type"),
                })
                .collect::<std::result::Result<_, _>>()?;
            let authored = report.authored.entry(doc.kind().into()).or_default();
            bump(&mut authored.point_counts, points.len().to_string());
            bump(&mut authored.result_codes, result.to_string());
            if points
                .iter()
                .flatten()
                .chain(center.iter())
                .chain([radius])
                .any(|v| !v.is_finite())
            {
                return Err(format!("{source}#{at}: nonfinite NegZone geometry").into());
            }
            if let Some((derived_center, derived_radius)) = local_extent(&points) {
                authored.center_bit_matches +=
                    usize::from(derived_center.map(f32::to_bits) == center.map(f32::to_bits));
                authored.radius_bit_matches +=
                    usize::from(derived_radius.to_bits() == radius.to_bits());
            }
            if let Document::Layer(layer) = doc {
                let entity = &layer.entities()[at];
                let matrix = &entity.world_matrix;
                if matrix.iter().any(|value| !value.is_finite()) {
                    return Err(format!("{source}#{at}: nonfinite NegZone owner matrix").into());
                }
                let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
                let polygon = Polygon {
                    id: entity.id,
                    points: points
                        .iter()
                        .map(|&point| project_point(point, matrix, affine))
                        .collect(),
                    center: project_point(*center, matrix, affine),
                    radius: *radius,
                    ccw: *ccw,
                    area: *area,
                    result: *result,
                };
                if report.mounted.insert(entity.id.guid, polygon).is_some() {
                    return Err(format!("{source}#{at}: duplicate NegZone owner").into());
                }
            }
            if !stakes.is_empty()
                && !report
                    .refusals
                    .contains_key(&format!("{}/Point", doc.kind()))
            {
                let mut moved = stakes.clone();
                let [x, y, z] = points[0];
                moved[0].value = Value::Vector3([x + 25., y, z]);
                let [x, y, z] = *center;
                for (field, value) in [
                    ("Point", Value::Array(moved)),
                    ("Radius", Value::Float(radius + 25.)),
                    ("RadiusOffset", Value::Vector3([x + 25., y, z])),
                    ("ZoneIsCCW", Value::Bool(!ccw)),
                    (
                        "ZoneEntityProxy",
                        Value::EntityProxy(if area.is_some() { None } else { Some(zone) }),
                    ),
                    (
                        "NavTestResult",
                        Value::Enum {
                            name: name.clone(),
                            value: if *result == 10 { 0 } else { 10 },
                        },
                    ),
                ] {
                    let reason = probe(source, doc, at, CLASS, &[(field, value)], refs, vfs)?;
                    report
                        .refusals
                        .insert(format!("{}/{field}", doc.kind()), reason);
                }
            }
        }
    }
    Ok(report)
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let geometry = grid.geometry()?;
        let topology = geometry.zone_topology()?;
        if geometry.reconstructed_graph() != grid.remaining_graph()
            || topology.reconstructed_graph() != geometry.remaining_graph()
        {
            return Err(format!("{path}: NegZone geometry or links do not round-trip").into());
        }
        let mut cached = Cached::default();
        let mut linked = BTreeSet::new();
        for zone in topology.zones() {
            for &index in &zone.negative_zones {
                let polygon = &geometry.negative_zones()[index as usize];
                if zone.entity.id != Some(polygon.zone_id) || !linked.insert(index) {
                    return Err(
                        format!("{path}: inconsistent NegZone link at index {index}").into(),
                    );
                }
                cached.zone_links += 1;
            }
        }
        let mut seen = BTreeSet::new();
        for polygon in geometry.negative_zones() {
            let id = polygon.entity_id;
            let owner = self
                .mounted
                .get(&id.guid)
                .ok_or("cached NegZone owner missing")?;
            if owner.id != id || !seen.insert(id.guid) {
                return Err(format!("{path}: mismatched or duplicate NegZone owner ID").into());
            }
            cached.rows += 1;
            bump(
                &mut cached.point_counts,
                polygon.world_points.len().to_string(),
            );
            cached.point_count_differences +=
                usize::from(owner.points.len() != polygon.world_points.len());
            cached.winding_differences += usize::from(owner.ccw != polygon.counterclockwise);
            for (expected, stored) in owner
                .points
                .iter()
                .flatten()
                .zip(polygon.world_points.iter().flatten())
            {
                cached.world_points.add(id, *expected, *stored);
            }
            for (expected, stored) in owner.center.into_iter().zip(polygon.world_radius_offset) {
                cached.world_center.add(id, expected, stored);
            }
            cached.radius.add(id, owner.radius, polygon.radius);
            let area = match owner.area {
                None => "absent authored proxy",
                Some(area) if area == polygon.zone_id => "same full ID",
                Some(area) if area.guid == polygon.zone_id.guid => {
                    "same GUID with different metadata"
                }
                Some(_) => "different GUID",
            };
            bump(&mut cached.area_changes, area);
            bump(
                &mut cached.result_changes,
                format!("{} -> {}", owner.result, polygon.nav_test_result),
            );
        }
        if cached.zone_links
            != geometry
                .negative_zones()
                .iter()
                .filter(|polygon| polygon.zone_id.guid != [0; 16])
                .count()
        {
            return Err(format!("{path}: missing reciprocal NegZone link").into());
        }
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}
