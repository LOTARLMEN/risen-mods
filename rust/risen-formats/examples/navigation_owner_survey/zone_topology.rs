use super::{Counts, Document, bump};
use risen_formats::{
    lrent::PropertyId,
    property_sets::navigation,
    references::{Index, Key, Namespace, Resolution},
    value::Value,
    xnav::{Geometry, Grid, ZoneLinks, ZoneTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const ZONE: &str = "gCNavZone_PS";

#[derive(Default, Serialize)]
pub(super) struct Report {
    inspected_bytes_after_geometry: usize,
    remaining_graph_bytes: usize,
    zones: usize,
    unique_zone_ids: usize,
    grid_zones_only: usize,
    topology_zones_only: usize,
    owner_resolutions: Counts,
    net_indices: Counts,
    cached_test_results: Counts,
    authored_test_results: Counts,
    authored_test_result_changes: Vec<String>,
    links: BTreeMap<&'static str, Links>,
}

#[derive(Default, Serialize)]
struct Links {
    forward: usize,
    reverse: usize,
    distinct_targets: usize,
    duplicates: usize,
    forward_only: usize,
    reverse_only: usize,
    unbound_zone_links: usize,
    missing_target_owners: Vec<String>,
}

pub(super) fn report(
    topology: &ZoneTopology<'_>,
    geometry: &Geometry<'_>,
    grid: &Grid<'_>,
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    docs: &[(String, Document)],
) -> Result<Report, Box<dyn std::error::Error>> {
    let zones = topology.zones();
    let zone_ids: BTreeSet<_> = zones
        .iter()
        .filter_map(|zone| zone.entity.id.map(|id| id.guid))
        .collect();
    let grid_ids: BTreeSet<_> = grid
        .columns()
        .iter()
        .flatten()
        .flat_map(|cell| &cell.zones)
        .filter_map(|proxy| proxy.id.map(|id| id.guid))
        .collect();
    let mut report = Report {
        inspected_bytes_after_geometry: geometry.remaining_graph().len()
            - topology.remaining_graph().len(),
        remaining_graph_bytes: topology.remaining_graph().len(),
        zones: zones.len(),
        unique_zone_ids: zone_ids.len(),
        grid_zones_only: grid_ids.difference(&zone_ids).count(),
        topology_zones_only: zone_ids.difference(&grid_ids).count(),
        ..Report::default()
    };
    let docs: BTreeMap<_, _> = docs
        .iter()
        .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
        .collect();
    for zone in zones {
        bump(&mut report.net_indices, zone.net_index.to_string());
        bump(
            &mut report.cached_test_results,
            zone.nav_test_result.to_string(),
        );
        let (Some(_), Some(id)) = (zone.class, zone.entity.id) else {
            bump(&mut report.owner_resolutions, "incomplete proxy");
            continue;
        };
        let node = match index.resolve(entity_key(id)) {
            Resolution::Unique(node) if !node.classes.iter().any(|class| class == ZONE) => {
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
        bump(&mut report.owner_resolutions, "selected world zone");
        let doc = docs[&node.document];
        let object = doc.object(node.entity, ZONE);
        let schema = navigation::check_navigation_schema(&object, doc.strings())?;
        let result = object
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .zip(schema.values)
            .find_map(|(prop, value)| match value {
                Value::Enum { value, .. }
                    if doc.strings()[prop.name.0 as usize] == "NavTestResult" =>
                {
                    Some(value)
                }
                _ => None,
            })
            .ok_or("zone has no reviewed NavTestResult")?;
        bump(&mut report.authored_test_results, result.to_string());
        if result != zone.nav_test_result {
            report.authored_test_result_changes.push(format!(
                "{}#{} {}: {result} -> {}",
                node.document, node.entity, node.name, zone.nav_test_result
            ));
        }
    }
    report.links.insert(
        "negative_zones",
        compare_links(
            zones,
            &zone_ids,
            index,
            |z| &z.negative_zones,
            geometry
                .negative_zones()
                .iter()
                .map(|z| (z.entity_id, std::slice::from_ref(&z.zone_id))),
        ),
    );
    report.links.insert(
        "collision_circles",
        compare_links(
            zones,
            &zone_ids,
            index,
            |z| &z.collision_circles,
            geometry
                .collision_circles()
                .iter()
                .map(|c| (c.entity_id, c.zone_ids.as_slice())),
        ),
    );
    report.links.insert(
        "preferred_paths",
        compare_links(
            zones,
            &zone_ids,
            index,
            |z| &z.preferred_paths,
            geometry
                .preferred_paths()
                .iter()
                .map(|p| (p.entity_id, std::slice::from_ref(&p.zone_id))),
        ),
    );
    Ok(report)
}

fn entity_key(id: PropertyId) -> Key {
    Key {
        namespace: Namespace::Entity,
        guid: id.guid,
    }
}

fn compare_links<'a>(
    zones: &[ZoneLinks],
    zone_ids: &BTreeSet<[u8; 16]>,
    index: &Index,
    pick: impl Fn(&ZoneLinks) -> &[u32],
    targets: impl Iterator<Item = (PropertyId, &'a [PropertyId])>,
) -> Links {
    let targets: Vec<_> = targets.collect();
    let mut result = Links::default();
    let mut forward = BTreeMap::<_, usize>::new();
    let mut used = BTreeSet::new();
    for zone in zones {
        let indices = pick(zone);
        result.forward += indices.len();
        let Some(id) = zone.entity.id else {
            result.unbound_zone_links += indices.len();
            continue;
        };
        for &at in indices {
            *forward.entry((id.guid, at)).or_default() += 1;
            used.insert(at);
            let owner = targets[at as usize].0;
            if matches!(index.resolve(entity_key(owner)), Resolution::Missing) {
                let name = match index.resolve(entity_key(id)) {
                    Resolution::Unique(node) => &node.name,
                    _ => "",
                };
                result.missing_target_owners.push(format!(
                    "{name} {} -> #{at} {}",
                    id.text(),
                    owner.text()
                ));
            }
        }
    }
    result.distinct_targets = used.len();
    result.duplicates = result.forward - result.unbound_zone_links - forward.len();
    let mut reverse = BTreeMap::<_, usize>::new();
    for (at, (_, areas)) in targets.iter().enumerate() {
        for area in areas.iter().filter(|area| zone_ids.contains(&area.guid)) {
            *reverse.entry((area.guid, at as u32)).or_default() += 1;
            result.reverse += 1;
        }
    }
    result.forward_only = missing_links(&forward, &reverse);
    result.reverse_only = missing_links(&reverse, &forward);
    result
}

fn missing_links<K: Ord>(source: &BTreeMap<K, usize>, peer: &BTreeMap<K, usize>) -> usize {
    source
        .iter()
        .map(|(key, count)| count.saturating_sub(peer.get(key).copied().unwrap_or(0)))
        .sum()
}
