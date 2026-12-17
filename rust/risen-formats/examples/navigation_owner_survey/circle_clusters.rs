use risen_formats::{
    references::{Index, Key, Namespace, Resolution},
    xnav::{CircleClusters, Geometry, ZoneTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
pub(super) struct Report {
    inspected_bytes_after_zone_topology: usize,
    remaining_graph_bytes: usize,
    circle_records: usize,
    distinct_circle_indices: usize,
    records_out_of_index_order: usize,
    populated_records: usize,
    groups: usize,
    distinct_areas: usize,
    groups_with_nonzero_area_metadata: usize,
    empty_groups: usize,
    repeated_groups: usize,
    groups_missing_source_area: usize,
    groups_outside_zone_topology: usize,
    groups_missing_source_in_zone: usize,
    groups_with_unresolved_source_owner: usize,
    links: usize,
    links_missing_neighbor_area: usize,
    links_missing_neighbor_in_zone: usize,
    links_with_unresolved_neighbor_owner: usize,
    self_links: usize,
    repeated_links: usize,
    links_without_reciprocal: usize,
}

pub(super) fn report(
    clusters: &CircleClusters<'_>,
    geometry: &Geometry<'_>,
    topology: &ZoneTopology<'_>,
    index: &Index,
) -> Report {
    let mut report = Report {
        inspected_bytes_after_zone_topology: topology.remaining_graph().len()
            - clusters.remaining_graph().len(),
        remaining_graph_bytes: clusters.remaining_graph().len(),
        circle_records: clusters.records().len(),
        ..Report::default()
    };
    let circles = geometry.collision_circles();
    let unresolved: Vec<_> = circles
        .iter()
        .map(|circle| {
            !matches!(
                index.resolve(Key {
                    namespace: Namespace::Entity,
                    guid: circle.entity_id.guid
                }),
                Resolution::Unique(_)
            )
        })
        .collect();
    let mut zone_circles = BTreeMap::<_, BTreeSet<_>>::new();
    for zone in topology.zones() {
        if let Some(id) = zone.entity.id {
            zone_circles
                .entry(id.guid)
                .or_default()
                .extend(zone.collision_circles.iter().copied());
        }
    }
    let mut sources = BTreeSet::new();
    let mut group_keys = BTreeSet::new();
    let mut areas = BTreeSet::new();
    let mut links = BTreeMap::<_, usize>::new();
    for (ordinal, record) in clusters.records().iter().enumerate() {
        let source = record.circle_index;
        let source_pos = source as usize;
        sources.insert(source);
        report.records_out_of_index_order += usize::from(source_pos != ordinal);
        report.populated_records += usize::from(!record.groups.is_empty());
        for group in &record.groups {
            let area = group.area_id.guid;
            areas.insert(area);
            report.groups += 1;
            report.groups_with_nonzero_area_metadata += usize::from(group.area_id.extra != 0);
            report.empty_groups += usize::from(group.neighbor_indices.is_empty());
            report.repeated_groups += usize::from(!group_keys.insert((source, area)));
            report.groups_with_unresolved_source_owner += usize::from(unresolved[source_pos]);
            report.groups_missing_source_area += usize::from(
                !circles[source_pos]
                    .zone_ids
                    .iter()
                    .any(|id| id.guid == area),
            );
            let zone_members = zone_circles.get(&area);
            report.groups_outside_zone_topology += usize::from(zone_members.is_none());
            report.groups_missing_source_in_zone +=
                usize::from(zone_members.is_some_and(|members| !members.contains(&source)));
            for &neighbor in &group.neighbor_indices {
                let neighbor_pos = neighbor as usize;
                *links.entry((area, source, neighbor)).or_default() += 1;
                report.links += 1;
                report.self_links += usize::from(source == neighbor);
                report.links_with_unresolved_neighbor_owner +=
                    usize::from(unresolved[neighbor_pos]);
                report.links_missing_neighbor_area += usize::from(
                    !circles[neighbor_pos]
                        .zone_ids
                        .iter()
                        .any(|id| id.guid == area),
                );
                report.links_missing_neighbor_in_zone +=
                    usize::from(zone_members.is_some_and(|members| !members.contains(&neighbor)));
            }
        }
    }
    report.distinct_circle_indices = sources.len();
    report.distinct_areas = areas.len();
    report.repeated_links = report.links - links.len();
    report.links_without_reciprocal = links
        .iter()
        .map(|(&(area, source, neighbor), &count)| {
            count.saturating_sub(links.get(&(area, neighbor, source)).copied().unwrap_or(0))
        })
        .sum();
    report
}
