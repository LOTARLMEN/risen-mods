//! Read-only audit of stock zone factors and the reciprocal zone edges they weight.

use super::{Counts, bump, cost_preview, distance, location};
use risen_formats::{
    archive::Archive,
    references::{Index, Key, Namespace, TemplateChainEnd},
    xnav::{AreaGraph, Grid, ZoneTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const FACTORS: [f32; 3] = [1., 10., 100.];
const ORDINARY: [&str; 2] = ["gCAIZone_PS", "gCNavZone_PS"];

pub(crate) struct Context<'a, 'data> {
    pub archive: &'a Archive,
    pub graph_bytes: &'data [u8],
    pub graph: &'a AreaGraph<'data>,
    pub grid: &'a Grid<'data>,
    pub topology: &'a ZoneTopology<'data>,
    pub refs: &'a Index,
    pub world: &'a str,
    pub worlds: &'a BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default, Serialize)]
pub(crate) struct Report {
    scanned_zones: usize,
    factors: Counts,
    signatures: Counts,
    node_counts: Counts,
    zones_without_edges: usize,
    eligible_zones: usize,
    excluded_zones: usize,
    exclusions: Counts,
    samples: BTreeMap<String, String>,
    alternate_factors: usize,
    reciprocal_cost_fields: usize,
    equal_position_cost_fields: usize,
    changed_archive_bytes: [usize; 2],
}

#[derive(Clone, Copy)]
struct Transition {
    in_world: bool,
    endpoint_matches: bool,
    cached_position_matches: bool,
    mounted_position_matches: bool,
}

#[derive(Clone, Copy)]
struct ZoneEdge {
    slot: usize,
    distance: f32,
}

fn zone_edges(
    graph: &AreaGraph<'_>,
    members: &BTreeSet<usize>,
    factor: f32,
) -> Result<BTreeMap<(usize, usize), ZoneEdge>, &'static str> {
    let mut edges = BTreeMap::new();
    for &source in members {
        for (slot, edge) in graph.adjacency()[source].iter().enumerate() {
            if edge.through_path {
                continue;
            }
            let target = edge.target as usize;
            if target == source || !members.contains(&target) {
                return Err("zone edge leaves its incidence set");
            }
            let length = distance(
                graph.nodes()[source].position,
                graph.nodes()[target].position,
            );
            if !length.is_finite() || (length * factor).to_bits() != edge.cost.to_bits() {
                return Err("zone edge differs from its cached-position baseline");
            }
            if edges
                .insert(
                    (source, target),
                    ZoneEdge {
                        slot,
                        distance: length,
                    },
                )
                .is_some()
            {
                return Err("duplicate directed zone edge");
            }
        }
    }
    if edges.len() != members.len() * members.len().saturating_sub(1) {
        return Err("zone edge set does not cover every distinct node pair");
    }
    for (&(a, b), edge) in &edges {
        if edges
            .get(&(b, a))
            .is_none_or(|reverse| reverse.distance.to_bits() != edge.distance.to_bits())
        {
            return Err("zone edge has no exact reverse");
        }
    }
    Ok(edges)
}

fn selected_world(context: &Context<'_, '_>, document: &str) -> bool {
    context.worlds.get(document).is_some_and(|worlds| {
        worlds.contains(context.world)
            && worlds
                .iter()
                .filter(|name| name.ends_with("/selectedtrue"))
                .count()
                == 1
    })
}

pub(crate) fn report(
    context: Context<'_, '_>,
    inputs: &super::Report,
) -> Result<Report, Box<dyn std::error::Error>> {
    let graph = context.graph;
    let mut transitions = vec![None; graph.nodes().len()];
    for path in &inputs.paths {
        for (side, &at) in path.nodes.iter().enumerate() {
            let at = at as usize;
            let id = graph.nodes()[at]
                .path
                .id
                .ok_or("transition is missing its path ID")?;
            let owner = context.refs.require(Key {
                namespace: Namespace::Entity,
                guid: id.guid,
            })?;
            let evidence = Transition {
                in_world: selected_world(&context, &owner.document),
                endpoint_matches: path.endpoint_ids_match[side],
                cached_position_matches: path.cached_projection_bits[side]
                    == path.graph_position_bits[side],
                mounted_position_matches: path.layer_projection_bits[side]
                    == path.graph_position_bits[side],
            };
            if transitions[at].replace(evidence).is_some() {
                return Err("multiple paths describe the same zone transition".into());
            }
        }
    }

    let mut topology_ids = BTreeMap::new();
    for zone in context.topology.zones() {
        if let (Some(_), Some(id)) = (zone.class, zone.entity.id) {
            topology_ids
                .entry(id.guid)
                .or_insert_with(Vec::new)
                .push(id);
        }
    }
    let mut grid_ids = BTreeMap::new();
    for zone in context
        .grid
        .columns()
        .iter()
        .flatten()
        .flat_map(|cell| &cell.zones)
    {
        if let Some(id) = zone.id {
            grid_ids
                .entry(id.guid)
                .or_insert_with(BTreeSet::new)
                .insert(id.extra);
        }
    }
    let mut node_members = BTreeMap::new();
    for (at, node) in graph.nodes().iter().enumerate() {
        let id = node.zone.id.ok_or("transition is missing its zone ID")?;
        node_members
            .entry(id.guid)
            .or_insert_with(BTreeSet::new)
            .insert(at);
    }

    let mut report = Report::default();
    let mut areas = BTreeSet::new();
    let mut batches: [BTreeMap<_, _>; 2] = Default::default();
    for area in graph.areas().iter().filter(|area| !area.is_path) {
        report.scanned_zones += 1;
        let id = area.entity.id.ok_or("zone area has no property ID")?;
        if !areas.insert(id.guid) {
            return Err("duplicated zone area GUID".into());
        }
        let key = Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        };
        let owner = context.refs.require(key)?;
        let mut signature = owner.classes.clone();
        signature.sort();
        bump(&mut report.signatures, signature.join(","));
        let input = inputs
            .zones
            .get(&id.guid)
            .ok_or("zone is missing its mounted factor")?;
        bump(&mut report.factors, input.factor.to_string());
        let members: BTreeSet<_> = area.nodes.iter().map(|&at| at as usize).collect();
        bump(&mut report.node_counts, members.len().to_string());
        let edge_plan = zone_edges(graph, &members, input.factor);
        let empty = matches!(&edge_plan, Ok(edges) if edges.is_empty());
        report.zones_without_edges += usize::from(empty);

        let node_inputs = members
            .iter()
            .map(|&at| transitions[at].ok_or("zone node is missing mounted path inputs"))
            .collect::<Result<Vec<_>, _>>()?;
        let exclusions = [
            (
                !selected_world(&context, &owner.document),
                "owner outside a unique selected world",
            ),
            (
                !matches!(
                    context.refs.authored_template_chain(key)?.end,
                    TemplateChainEnd::Direct(_)
                ),
                "creator chain unresolved",
            ),
            (
                signature.as_slice() != ORDINARY,
                "unreviewed zone owner signature",
            ),
            (
                area.class.is_none() || input.owner != id,
                "zone area property ID differs from the mounted owner",
            ),
            (
                topology_ids.get(&id.guid).map(Vec::as_slice) != Some(&[id]),
                "missing or conflicting zone topology ID",
            ),
            (
                grid_ids
                    .get(&id.guid)
                    .is_none_or(|ids| ids.len() != 1 || !ids.contains(&id.extra)),
                "missing or conflicting zone grid ID",
            ),
            (
                members.len() != area.nodes.len()
                    || node_members
                        .get(&id.guid)
                        .is_some_and(|nodes| nodes != &members)
                    || members.iter().any(|&at| {
                        graph.nodes()[at].zone.id != Some(id)
                            || graph.nodes()[at].zone_class.is_none()
                    }),
                "inconsistent zone incidence",
            ),
            (
                node_inputs.iter().any(|node| !node.in_world),
                "path outside the selected world",
            ),
            (
                node_inputs.iter().any(|node| !node.endpoint_matches),
                "different mounted endpoint zone ID",
            ),
            (
                node_inputs.iter().any(|node| !node.cached_position_matches),
                "different cached transition projection",
            ),
            (
                node_inputs
                    .iter()
                    .any(|node| !node.mounted_position_matches),
                "different mounted transition projection",
            ),
            (!FACTORS.contains(&input.factor), "unreviewed stock factor"),
            (empty, "no zone edges"),
            (
                matches!(&edge_plan, Ok(edges) if !empty && edges.values().all(|edge| edge.distance == 0.)),
                "all transition positions coincide",
            ),
        ];
        let reasons = exclusions
            .into_iter()
            .filter_map(|(exclude, reason)| exclude.then_some(reason))
            .chain(edge_plan.as_ref().err().copied());
        let mut excluded = false;
        for reason in reasons {
            excluded = true;
            bump(&mut report.exclusions, reason);
            report
                .samples
                .entry(reason.into())
                .or_insert_with(|| location(owner));
        }
        if excluded {
            report.excluded_zones += 1;
            continue;
        }
        let edges = edge_plan.expect("zone edge failures are reported above");
        report.eligible_zones += 1;
        report
            .samples
            .entry("eligible".into())
            .or_insert_with(|| location(owner));
        report.reciprocal_cost_fields += edges.len();
        report.equal_position_cost_fields +=
            edges.values().filter(|edge| edge.distance == 0.).count();
        for (factor, batch) in FACTORS
            .into_iter()
            .filter(|&factor| factor != input.factor)
            .zip(&mut batches)
        {
            report.alternate_factors += 1;
            for (&(source, _), edge) in &edges {
                let cost = edge.distance * factor;
                if !cost.is_finite() || batch.insert((source, edge.slot), cost.to_bits()).is_some()
                {
                    return Err("invalid or duplicate zone cost replacement".into());
                }
            }
        }
    }
    for (batch, changed) in batches.iter().zip(&mut report.changed_archive_bytes) {
        *changed = cost_preview::verify(context.archive, context.graph_bytes, graph, batch)?;
    }
    Ok(report)
}
