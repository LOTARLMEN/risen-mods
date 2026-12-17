use super::{Counts, bump, hex};
use risen_formats::{
    references::{Index, Key, Namespace, Resolution},
    xnav::{AreaGraph, Grid},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
pub(super) struct Report {
    areas: usize,
    nodes: usize,
    area_classes: Counts,
    owners: Counts,
    grid_only_areas: Vec<String>,
    graph_only_areas: usize,
    incidence_counts: Counts,
    matching_incidence: Counts,
    mismatched_incidence: usize,
    edge_counts: Counts,
    edge_padding: Counts,
    edge_cost_bits_sum: u64,
    position_bits_sum: [u64; 3],
    node_incidence_gaps: usize,
    edges_with_other_area: usize,
    edges_without_exact_reverse: usize,
    self_edges: usize,
    duplicate_edges: usize,
    nonfinite_nodes: usize,
    invalid_costs: usize,
    duplicated_zone_path_pairs: usize,
    remaining_graph_bytes: usize,
}

pub(super) fn report(
    graph: &AreaGraph<'_>,
    grid: &Grid<'_>,
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Report {
    let nodes = graph.nodes();
    let mut report = Report {
        areas: graph.areas().len(),
        nodes: nodes.len(),
        remaining_graph_bytes: graph.remaining_graph().len(),
        ..Report::default()
    };
    let kind = |is_path| if is_path { "path" } else { "zone" };
    let mut graph_members = BTreeSet::new();
    let mut incidence = vec![[0, 0]; nodes.len()];
    for area in graph.areas() {
        let label = kind(area.is_path);
        bump(&mut report.area_classes, label);
        bump(
            &mut report.incidence_counts,
            format!("{label}/{}", area.nodes.len()),
        );
        let status = match (area.class, area.entity.id) {
            (Some(_), Some(id)) => {
                graph_members.insert((area.is_path, id.guid));
                let class = if area.is_path {
                    "gCNavPath_PS"
                } else {
                    "gCNavZone_PS"
                };
                match index.resolve(Key {
                    namespace: Namespace::Entity,
                    guid: id.guid,
                }) {
                    Resolution::Missing => "missing target",
                    Resolution::Ambiguous(_) => "ambiguous target",
                    Resolution::Unique(node) if !node.classes.iter().any(|p| p == class) => {
                        "wrong class"
                    }
                    Resolution::Unique(node)
                        if worlds
                            .get(&node.document)
                            .is_some_and(|w| w.contains(world)) =>
                    {
                        "selected world"
                    }
                    Resolution::Unique(_) => "outside selected world",
                }
            }
            _ => "incomplete proxy",
        };
        bump(&mut report.owners, format!("{label}/{status}"));
        for &node_at in &area.nodes {
            let at = node_at as usize;
            let endpoint = if area.is_path {
                &nodes[at].path
            } else {
                &nodes[at].zone
            };
            if area.entity.id.is_some() && endpoint.id == area.entity.id {
                incidence[at][usize::from(area.is_path)] += 1;
                bump(&mut report.matching_incidence, label);
            } else {
                report.mismatched_incidence += 1;
            }
        }
    }
    let mut grid_members = BTreeSet::new();
    for cell in grid.columns().iter().flatten() {
        for (is_path, proxies) in [(false, &cell.zones), (true, &cell.paths)] {
            grid_members.extend(
                proxies
                    .iter()
                    .filter_map(|p| p.id.map(|id| (is_path, id.guid))),
            );
        }
    }
    for &(is_path, guid) in grid_members.difference(&graph_members) {
        let id = Key {
            namespace: Namespace::Entity,
            guid,
        };
        let location = match index.resolve(id) {
            Resolution::Unique(node) => format!("{}#{} {}", node.document, node.entity, node.name),
            _ => hex(&guid),
        };
        report
            .grid_only_areas
            .push(format!("{}: {location}", kind(is_path)));
    }
    report.grid_only_areas.sort();
    report.graph_only_areas = graph_members.difference(&grid_members).count();
    report.node_incidence_gaps = incidence
        .into_iter()
        .filter(|counts| *counts != [1, 1])
        .count();

    let mut pairs = BTreeSet::new();
    for node in nodes {
        let pair = (
            node.zone.id.map(|id| id.guid),
            node.path.id.map(|id| id.guid),
        );
        report.duplicated_zone_path_pairs += usize::from(!pairs.insert(pair));
        report.nonfinite_nodes += usize::from(node.position.iter().any(|value| !value.is_finite()));
        for (sum, bits) in report
            .position_bits_sum
            .iter_mut()
            .zip(node.position.map(f32::to_bits))
        {
            *sum += u64::from(bits);
        }
    }
    let edges: Vec<BTreeMap<_, _>> = graph
        .adjacency()
        .iter()
        .map(|group| {
            group
                .iter()
                .map(|edge| ((edge.through_path, edge.target), edge.cost.to_bits()))
                .collect()
        })
        .collect();
    for (at, group) in graph.adjacency().iter().enumerate() {
        report.duplicate_edges += group.len() - edges[at].len();
        for edge in group {
            let target = edge.target as usize;
            let (from, to) = (&nodes[at], &nodes[target]);
            let endpoints = if edge.through_path {
                (from.path.id, to.path.id)
            } else {
                (from.zone.id, to.zone.id)
            };
            let cost_bits = edge.cost.to_bits();
            bump(&mut report.edge_counts, kind(edge.through_path));
            bump(&mut report.edge_padding, hex(&edge.padding));
            report.edge_cost_bits_sum += u64::from(cost_bits);
            report.invalid_costs += usize::from(!edge.cost.is_finite() || edge.cost < 0.0);
            report.edges_with_other_area +=
                usize::from(endpoints.0.is_none() || endpoints.0 != endpoints.1);
            report.edges_without_exact_reverse +=
                usize::from(edges[target].get(&(edge.through_path, at as u32)) != Some(&cost_bits));
            report.self_edges += usize::from(target == at);
        }
    }
    report
}
