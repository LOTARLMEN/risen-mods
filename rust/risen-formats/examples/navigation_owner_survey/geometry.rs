use super::{Counts, Document, bump};
use risen_formats::{
    lrent::{Lrent, PropertyId},
    property_sets::navigation,
    references::{Index, Key, Namespace, Node, Resolution},
    value::Value,
    vfs::GameVfs,
    xnav::{Geometry, Grid},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const ZONE: &str = "gCNavZone_PS";
const PATH: &str = "gCNavPath_PS";
const NEGATIVE: &str = "gCNegZone_PS";
const CIRCLE: &str = "gCCollisionCircle_PS";
const PREFERRED: &str = "gCPrefPath_PS";

#[derive(Serialize)]
pub(super) struct Report {
    inspected_bytes_after_grid: usize,
    remaining_graph_bytes: usize,
    negative_zones: usize,
    collision_circles: usize,
    preferred_paths: usize,
    negative_test_results: Counts,
    circle_obstacle_types: Counts,
    preferred_test_results: Counts,
    negative_shapes: Counts,
    circle_shapes: Counts,
    preferred_shapes: Counts,
    references: BTreeMap<&'static str, ReferenceReport>,
    selected_owners_outside_cache: BTreeMap<&'static str, Vec<String>>,
    revealed_layers_checked: usize,
    owners_in_revealed_layers: BTreeMap<String, Vec<String>>,
}

#[derive(Default, Serialize)]
struct ReferenceReport {
    distinct_ids: usize,
    nonzero_metadata: usize,
    resolutions: Counts,
    unresolved_ids: BTreeSet<String>,
}

pub(super) fn report(
    geometry: &Geometry<'_>,
    grid: &Grid<'_>,
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    docs: &[(String, Document)],
    vfs: &GameVfs,
) -> Result<Report, Box<dyn std::error::Error>> {
    let selected = |node: &Node| {
        worlds
            .get(&node.document)
            .is_some_and(|memberships| memberships.contains(world))
    };
    let mut report = Report {
        inspected_bytes_after_grid: grid.remaining_graph().len() - geometry.remaining_graph().len(),
        remaining_graph_bytes: geometry.remaining_graph().len(),
        negative_zones: geometry.negative_zones().len(),
        collision_circles: geometry.collision_circles().len(),
        preferred_paths: geometry.preferred_paths().len(),
        negative_test_results: Counts::new(),
        circle_obstacle_types: Counts::new(),
        preferred_test_results: Counts::new(),
        negative_shapes: Counts::new(),
        circle_shapes: Counts::new(),
        preferred_shapes: Counts::new(),
        references: BTreeMap::new(),
        selected_owners_outside_cache: BTreeMap::new(),
        revealed_layers_checked: 0,
        owners_in_revealed_layers: BTreeMap::new(),
    };
    let zones = geometry.negative_zones();
    let circles = geometry.collision_circles();
    let paths = geometry.preferred_paths();
    for zone in zones {
        bump(
            &mut report.negative_test_results,
            zone.nav_test_result.to_string(),
        );
        bump(
            &mut report.negative_shapes,
            format!(
                "points{}/ccw{}",
                zone.world_points.len(),
                zone.counterclockwise
            ),
        );
    }
    for circle in circles {
        bump(
            &mut report.circle_obstacle_types,
            circle.obstacle_type.to_string(),
        );
        bump(
            &mut report.circle_shapes,
            format!(
                "offsets{}/radii{}/areas{}",
                circle.world_offsets.len(),
                circle.radii.len(),
                circle.zone_ids.len()
            ),
        );
    }
    for path in paths {
        bump(
            &mut report.preferred_test_results,
            path.nav_test_result.to_string(),
        );
        bump(
            &mut report.preferred_shapes,
            format!(
                "points{}/radii{}",
                path.world_points.len(),
                path.point_radii.len()
            ),
        );
    }

    let docs: BTreeMap<_, _> = docs
        .iter()
        .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
        .collect();
    for (class, ids) in [
        (
            NEGATIVE,
            zones.iter().map(|z| z.entity_id).collect::<Vec<_>>(),
        ),
        (CIRCLE, circles.iter().map(|c| c.entity_id).collect()),
        (PREFERRED, paths.iter().map(|p| p.entity_id).collect()),
    ] {
        let (references, cached) = resolve(index, selected, &[class], ids);
        report.references.insert(class, references);
        let mut outside = Vec::new();
        for node in index.nodes().filter(|node| {
            selected(node)
                && node.classes.iter().any(|c| c == class)
                && !cached.contains(&node.key.guid)
        }) {
            if class == CIRCLE {
                let doc = docs[&node.document];
                let schema = navigation::check_navigation_schema(
                    &doc.object(node.entity, class),
                    doc.strings(),
                )?;
                if !matches!(schema.values.first(), Some(Value::Bool(true))) {
                    continue;
                }
            }
            outside.push(format!("{}#{} {}", node.document, node.entity, node.name));
        }
        outside.sort();
        report.selected_owners_outside_cache.insert(class, outside);
    }
    let unresolved_owners: BTreeSet<_> = report
        .references
        .values()
        .flat_map(|r| &r.unresolved_ids)
        .collect();
    if !unresolved_owners.is_empty() {
        for layer in vfs
            .files("data/common/projects", ".lrent")
            .filter_map(|e| vfs.revealed(e))
        {
            let bytes = vfs.read(layer)?;
            let packed = Lrent::read(&bytes)?;
            assert_eq!(packed.write(), bytes);
            report.revealed_layers_checked += 1;
            for (at, entity) in packed.entities().iter().enumerate() {
                let id = entity.id.text();
                if unresolved_owners.contains(&id) {
                    let name = packed.archive.str(entity.name);
                    let classes = entity.set_classes(packed.strings()).join(",");
                    report
                        .owners_in_revealed_layers
                        .entry(id)
                        .or_default()
                        .push(format!("{}#{at} {name} [{classes}]", layer.path));
                }
            }
        }
    }
    report.references.insert(
        "negative-zone area",
        resolve(index, selected, &[ZONE], zones.iter().map(|z| z.zone_id)).0,
    );
    report.references.insert(
        "collision-circle area",
        resolve(
            index,
            selected,
            &[ZONE, PATH],
            circles.iter().flat_map(|c| c.zone_ids.iter().copied()),
        )
        .0,
    );
    report.references.insert(
        "preferred-path area",
        resolve(index, selected, &[ZONE], paths.iter().map(|p| p.zone_id)).0,
    );
    Ok(report)
}

fn resolve(
    index: &Index,
    selected: impl Fn(&Node) -> bool,
    expected_classes: &[&str],
    ids: impl IntoIterator<Item = PropertyId>,
) -> (ReferenceReport, BTreeSet<[u8; 16]>) {
    let mut report = ReferenceReport::default();
    let mut distinct = BTreeSet::new();
    for id in ids {
        distinct.insert(id.guid);
        report.nonzero_metadata += usize::from(id.extra != 0);
        let label = match index.resolve(Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        }) {
            _ if id.guid == [0; 16] => "zero GUID".into(),
            Resolution::Missing => "missing target".into(),
            Resolution::Ambiguous(_) => "ambiguous target".into(),
            Resolution::Unique(node) if !selected(node) => "owner outside selected world".into(),
            Resolution::Unique(node) => {
                if let Some(class) = expected_classes
                    .iter()
                    .find(|&&class| node.classes.iter().any(|c| c == class))
                {
                    bump(&mut report.resolutions, format!("selected world {class}"));
                    continue;
                }
                format!("unexpected selected classes: {}", node.classes.join(","))
            }
        };
        bump(&mut report.resolutions, label);
        report.unresolved_ids.insert(id.text());
    }
    report.distinct_ids = distinct.len();
    (report, distinct)
}
