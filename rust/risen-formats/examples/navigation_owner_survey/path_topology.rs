use super::{Counts, Document, bump};
use risen_formats::{
    property_sets::navigation,
    references::{Index, Key, Namespace, Resolution},
    value::Value,
    xnav::{CircleClusters, Grid, PathTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const PATH: &str = "gCNavPath_PS";
const INTERSECTIONS: [&str; 6] = [
    "ZoneAIntersectionCenter",
    "ZoneAIntersectionMargin1",
    "ZoneAIntersectionMargin2",
    "ZoneBIntersectionCenter",
    "ZoneBIntersectionMargin1",
    "ZoneBIntersectionMargin2",
];

#[derive(Default, Serialize)]
pub(super) struct Report {
    inspected_bytes_after_circle_clusters: usize,
    remaining_graph_bytes: usize,
    paths: usize,
    unique_path_ids: usize,
    grid_paths_only: usize,
    topology_paths_only: usize,
    owner_resolutions: Counts,
    net_indices: Counts,
    cached_test_results: Counts,
    authored_test_results: Counts,
    authored_test_result_changes: Vec<String>,
    cached_vector_bits: BTreeMap<&'static str, [u64; 3]>,
    intersections: BTreeMap<&'static str, Comparison>,
    paths_with_intersection_changes: usize,
}

#[derive(Default, Serialize)]
struct Comparison {
    bit_identical: usize,
    numerically_equal_only: usize,
    different_values: usize,
    max_component_delta_cm: f64,
    sample: Option<String>,
}

pub(super) fn report(
    topology: &PathTopology<'_>,
    clusters: &CircleClusters<'_>,
    grid: &Grid<'_>,
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    docs: &[(String, Document)],
) -> Result<Report, Box<dyn std::error::Error>> {
    let paths = topology.paths();
    let path_ids: BTreeSet<_> = paths
        .iter()
        .filter_map(|path| path.entity.id.map(|id| id.guid))
        .collect();
    let grid_ids: BTreeSet<_> = grid
        .columns()
        .iter()
        .flatten()
        .flat_map(|cell| &cell.paths)
        .filter_map(|proxy| proxy.id.map(|id| id.guid))
        .collect();
    let mut report = Report {
        inspected_bytes_after_circle_clusters: clusters.remaining_graph().len()
            - topology.remaining_graph().len(),
        remaining_graph_bytes: topology.remaining_graph().len(),
        paths: paths.len(),
        unique_path_ids: path_ids.len(),
        grid_paths_only: grid_ids.difference(&path_ids).count(),
        topology_paths_only: path_ids.difference(&grid_ids).count(),
        ..Report::default()
    };
    let docs: BTreeMap<_, _> = docs
        .iter()
        .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
        .collect();
    for path in paths {
        bump(&mut report.net_indices, path.net_index.to_string());
        bump(
            &mut report.cached_test_results,
            path.nav_test_result.to_string(),
        );
        let vectors = [
            path.zone_a.center,
            path.zone_a.margin1,
            path.zone_a.margin2,
            path.zone_b.center,
            path.zone_b.margin1,
            path.zone_b.margin2,
        ];
        for (field, vector) in INTERSECTIONS.into_iter().zip(vectors) {
            let sum = report.cached_vector_bits.entry(field).or_default();
            for (sum, component) in sum.iter_mut().zip(vector) {
                *sum += u64::from(component.to_bits());
            }
        }
        let (Some(_), Some(id)) = (path.class, path.entity.id) else {
            bump(&mut report.owner_resolutions, "incomplete proxy");
            continue;
        };
        let node = match index.resolve(Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        }) {
            Resolution::Unique(node) if !node.classes.iter().any(|class| class == PATH) => {
                bump(&mut report.owner_resolutions, "wrong class");
                continue;
            }
            Resolution::Unique(node)
                if worlds
                    .get(&node.document)
                    .is_some_and(|w| w.contains(world)) =>
            {
                node
            }
            resolution => {
                let status = match resolution {
                    Resolution::Missing => "missing target",
                    Resolution::Ambiguous(_) => "ambiguous target",
                    Resolution::Unique(_) => "owner outside selected world",
                };
                bump(&mut report.owner_resolutions, status);
                continue;
            }
        };
        bump(&mut report.owner_resolutions, "selected world path");
        let doc = docs[&node.document];
        let object = doc.object(node.entity, PATH);
        let schema = navigation::check_navigation_schema(&object, doc.strings())?;
        let properties: BTreeMap<_, _> = object
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .map(|prop| doc.strings()[prop.name.0 as usize].as_str())
            .zip(schema.values)
            .collect();
        let Some(Value::Enum { value: result, .. }) = properties.get("NavTestResult") else {
            return Err("path has no reviewed NavTestResult".into());
        };
        let location = format!("{}#{} {}", node.document, node.entity, node.name);
        bump(&mut report.authored_test_results, result.to_string());
        if *result != path.nav_test_result {
            report
                .authored_test_result_changes
                .push(format!("{location}: {result} -> {}", path.nav_test_result));
        }
        let mut changed = false;
        for (field, cached) in INTERSECTIONS.into_iter().zip(vectors) {
            let Some(Value::Vector3(authored)) = properties.get(field) else {
                return Err(format!("path has no reviewed {field}").into());
            };
            let counts = report.intersections.entry(field).or_default();
            if authored.map(f32::to_bits) == cached.map(f32::to_bits) {
                counts.bit_identical += 1;
            } else if *authored == cached {
                counts.numerically_equal_only += 1;
            } else {
                counts.different_values += 1;
                changed = true;
                let delta = authored
                    .iter()
                    .zip(cached)
                    .map(|(&a, b)| (f64::from(a) - f64::from(b)).abs())
                    .filter(|difference| difference.is_finite())
                    .fold(0.0, f64::max);
                if counts.sample.is_none() || delta > counts.max_component_delta_cm {
                    counts.sample = Some(format!("{location}: {authored:?} -> {cached:?}"));
                    counts.max_component_delta_cm = delta;
                }
            }
        }
        report.paths_with_intersection_changes += usize::from(changed);
    }
    Ok(report)
}
