//! Compare authored PrefPath point/radius pairs and zone IDs with compiled navigation.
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

const CLASS: &str = "gCPrefPath_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_shapes: BTreeMap<String, Counts>,
    refusals: BTreeMap<String, String>,
    caches: BTreeMap<String, Cached>,
    #[serde(skip)]
    layer_paths: BTreeMap<[u8; 16], Path>,
}

struct Path {
    id: PropertyId,
    points: Vec<[f32; 3]>,
    point_radii: Vec<f32>,
    center: [f32; 3],
    radius: f32,
    area: Option<PropertyId>,
    result: u32,
}

#[derive(Default, Serialize)]
struct Cached {
    rows: usize,
    shapes: Counts,
    shape_differences: usize,
    points: Comparison,
    point_radii: Comparison,
    center: Comparison,
    radius: Comparison,
    areas: Counts,
    results: Counts,
    reciprocal_links: usize,
}

fn shape(points: usize, radii: usize) -> String {
    format!("{points} points/{radii} radii")
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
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
        .ok_or("no mounted NavZone for the PrefPath proxy probe")?;
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == CLASS) {
                continue;
            }
            let schema = check_navigation_schema(&doc.object(at, CLASS), doc.strings())?;
            let [
                Value::Array(stakes),
                Value::Array(radii),
                Value::Float(radius),
                Value::Vector3(center),
                Value::EntityProxy(area),
                Value::Enum {
                    name,
                    value: result,
                },
            ] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{at}: unexpected PrefPath fields").into());
            };
            let points: Vec<_> = stakes
                .iter()
                .map(|stake| match stake.value {
                    Value::Vector3(point) if point.iter().all(|axis| axis.is_finite()) => Ok(point),
                    _ => Err("invalid PrefPath point"),
                })
                .collect::<std::result::Result<_, _>>()?;
            let point_radii: Vec<_> = radii
                .iter()
                .map(|item| match item.value {
                    Value::Float(value) if value.is_finite() => Ok(value),
                    _ => Err("invalid PrefPath point radius"),
                })
                .collect::<std::result::Result<_, _>>()?;
            if !radius.is_finite() || center.iter().any(|value| !value.is_finite()) {
                return Err(format!("{source}#{at}: nonfinite PrefPath extent").into());
            }
            bump(
                report.authored_shapes.entry(doc.kind().into()).or_default(),
                shape(points.len(), point_radii.len()),
            );
            if points.len() != point_radii.len() {
                return Err(format!("{source}#{at}: unpaired PrefPath arrays").into());
            }
            let kind = doc.kind();
            if let (Some(&[x, y, z]), Some(&first_radius)) = (points.first(), point_radii.first())
                && !report.refusals.contains_key(&format!("{kind}/Point"))
            {
                let mut moved = stakes.clone();
                moved[0].value = Value::Vector3([x + 25., y, z]);
                let mut widened = radii.clone();
                widened[0].value = Value::Float(first_radius + 25.);
                let [x, y, z] = *center;
                for (field, value) in [
                    ("Point", Value::Array(moved)),
                    ("PointRadius", Value::Array(widened)),
                    ("Radius", Value::Float(radius + 25.)),
                    ("RadiusOffset", Value::Vector3([x + 25., y, z])),
                    (
                        "ZoneEntityProxy",
                        Value::EntityProxy(if area.is_some() { None } else { Some(zone) }),
                    ),
                    (
                        "NavTestResult",
                        Value::Enum {
                            name: name.clone(),
                            value: if *result == 5 { 0 } else { 5 },
                        },
                    ),
                ] {
                    report.refusals.insert(
                        format!("{kind}/{field}"),
                        probe(source, doc, at, CLASS, &[(field, value)], refs, vfs)?,
                    );
                }
                let shortened = Value::Array(radii[..radii.len() - 1].to_vec());
                let reason = probe(
                    source,
                    doc,
                    at,
                    CLASS,
                    &[("PointRadius", shortened.clone())],
                    refs,
                    vfs,
                )?;
                report
                    .refusals
                    .insert(format!("{kind}/unpaired resize"), reason);
                let paired = [
                    ("Point", Value::Array(stakes[..stakes.len() - 1].to_vec())),
                    ("PointRadius", shortened),
                ];
                let reason = probe(source, doc, at, CLASS, &paired, refs, vfs)?;
                report
                    .refusals
                    .insert(format!("{kind}/paired resize"), reason);
            }
            if let Document::Layer(layer) = doc {
                let entity = &layer.entities()[at];
                let matrix = &entity.world_matrix;
                if matrix.iter().any(|value| !value.is_finite()) {
                    return Err(format!("{source}#{at}: nonfinite PrefPath owner matrix").into());
                }
                let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
                let path = Path {
                    id: entity.id,
                    points: points
                        .into_iter()
                        .map(|point| project_point(point, matrix, affine))
                        .collect(),
                    point_radii,
                    center: project_point(*center, matrix, affine),
                    radius: *radius,
                    area: *area,
                    result: *result,
                };
                if report.layer_paths.insert(entity.id.guid, path).is_some() {
                    return Err(format!("{source}#{at}: duplicate PrefPath owner").into());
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
        let paths = geometry.preferred_paths();
        if geometry.reconstructed_graph() != grid.remaining_graph()
            || topology.reconstructed_graph() != geometry.remaining_graph()
        {
            return Err(format!("{path}: PrefPath geometry or links do not round-trip").into());
        }
        let mut cached = Cached::default();
        let mut linked = BTreeSet::new();
        for zone in topology.zones() {
            for &index in &zone.preferred_paths {
                if zone.entity.id != Some(paths[index as usize].zone_id) || !linked.insert(index) {
                    return Err(
                        format!("{path}: inconsistent PrefPath link at index {index}").into(),
                    );
                }
            }
        }
        let mut seen = BTreeSet::new();
        for compiled in paths {
            let id = compiled.entity_id;
            let owner = self
                .layer_paths
                .get(&id.guid)
                .ok_or("cached PrefPath owner missing")?;
            if owner.id != id || !seen.insert(id.guid) {
                return Err(format!("{path}: mismatched or duplicate PrefPath ID").into());
            }
            cached.rows += 1;
            bump(
                &mut cached.shapes,
                shape(compiled.world_points.len(), compiled.point_radii.len()),
            );
            cached.shape_differences += usize::from(
                owner.points.len() != compiled.world_points.len()
                    || owner.point_radii.len() != compiled.point_radii.len(),
            );
            for (&expected, &stored) in owner
                .points
                .iter()
                .flatten()
                .zip(compiled.world_points.iter().flatten())
            {
                cached.points.add(id, expected, stored);
            }
            for (&expected, &stored) in owner.point_radii.iter().zip(&compiled.point_radii) {
                cached.point_radii.add(id, expected, stored);
            }
            for (expected, stored) in owner.center.into_iter().zip(compiled.world_radius_offset) {
                cached.center.add(id, expected, stored);
            }
            cached.radius.add(id, owner.radius, compiled.radius);
            let area = match owner.area {
                None => "absent authored proxy",
                Some(area) if area == compiled.zone_id => "same full ID",
                Some(area) if area.guid == compiled.zone_id.guid => {
                    "same GUID with different metadata"
                }
                Some(_) => "different GUID",
            };
            bump(&mut cached.areas, area);
            bump(
                &mut cached.results,
                format!("{} -> {}", owner.result, compiled.nav_test_result),
            );
        }
        cached.reciprocal_links = linked.len();
        if cached.reciprocal_links
            != paths
                .iter()
                .filter(|record| record.zone_id.guid != [0; 16])
                .count()
        {
            return Err(format!("{path}: missing reciprocal PrefPath link").into());
        }
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}
