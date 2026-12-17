//! In-memory proof of the XNAV cost fields a proposed path-factor profile would consume.

use super::{Counts, bump, location};
use risen_formats::{
    archive::Archive,
    references::{Index, Key, Namespace, TemplateChainEnd},
    xnav::{AreaGraph, PathTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const FACTORS: [f32; 4] = [1., 3., 3.5, 10.];

#[derive(Default, Serialize)]
pub(crate) struct Report {
    scanned_paths: usize,
    factors: Counts,
    owner_signatures: Counts,
    creator_chain: Counts,
    exclusions: Counts,
    samples: BTreeMap<String, String>,
    eligible_paths: usize,
    alternate_factors: usize,
    reciprocal_cost_fields: usize,
    changed_archive_bytes: usize,
}

pub(crate) fn report(
    archive: &Archive,
    graph_bytes: &[u8],
    graph: &AreaGraph<'_>,
    topology: &PathTopology<'_>,
    inputs: &super::Report,
    refs: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Report, Box<dyn std::error::Error>> {
    let mut topology_ids = BTreeMap::new();
    for id in topology.paths().iter().filter_map(|path| path.entity.id) {
        *topology_ids.entry((id.guid, id.extra)).or_insert(0) += 1;
    }
    let mut report = Report::default();
    let mut changes = BTreeMap::new();
    let paths = graph.areas().iter().filter(|area| area.is_path);
    if paths.clone().count() != inputs.paths.len() {
        return Err("path graph and input tables disagree".into());
    }
    for (area, probe) in paths.zip(&inputs.paths) {
        report.scanned_paths += 1;
        let id = area.entity.id.ok_or("missing path area ID")?;
        let key = Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        };
        let owner = refs.require(key)?;
        let mut signature = owner.classes.clone();
        signature.sort();
        bump(&mut report.owner_signatures, signature.join(","));
        let old_factor = f32::from_bits(probe.cost_factor_bits);
        bump(&mut report.factors, old_factor.to_string());
        let creator = match refs.authored_template_chain(key)?.end {
            TemplateChainEnd::Direct(_) => "resolved",
            TemplateChainEnd::NoCreator => "absent",
            TemplateChainEnd::Missing(_) => "missing",
            TemplateChainEnd::Ambiguous { .. } => "ambiguous",
            TemplateChainEnd::Cycle(_) => "cycle",
        };
        bump(&mut report.creator_chain, creator);
        let uniquely_selected = worlds.get(&owner.document).is_some_and(|members| {
            members.contains(world)
                && members
                    .iter()
                    .filter(|name| name.ends_with("/selectedtrue"))
                    .count()
                    == 1
        });
        let [a, b] = probe.nodes.map(|node| node as usize);
        let edge = |from: usize, to: usize| {
            let mut path_edges = graph.adjacency()[from]
                .iter()
                .enumerate()
                .filter(|(_, edge)| edge.through_path);
            let (i, edge) = path_edges.next()?;
            (path_edges.next().is_none()
                && edge.target as usize == to
                && edge.cost.to_bits() == probe.path_cost_bits)
                .then_some(i)
        };
        let reciprocal = edge(a, b).zip(edge(b, a));
        let exclusions = [
            (!uniquely_selected, "owner outside a unique selected world"),
            (creator != "resolved", "creator chain unresolved"),
            (
                signature.as_slice() != ["gCNavPath_PS"],
                "additional property sets",
            ),
            (
                topology_ids.get(&(id.guid, id.extra)) != Some(&1),
                "missing or duplicated topology property ID",
            ),
            (
                !probe.endpoint_ids_match.into_iter().all(|same| same),
                "different endpoint zone property ID",
            ),
            (
                probe.cached_projection_bits != probe.graph_position_bits,
                "different cached projection",
            ),
            (
                probe.layer_projection_bits != probe.graph_position_bits,
                "different mounted projection",
            ),
            (
                reciprocal.is_none() || a == b,
                "different reciprocal path edges",
            ),
            (!FACTORS.contains(&old_factor), "unreviewed stock factor"),
            (
                !probe.unscaled_length.is_finite() || probe.unscaled_length <= 0.,
                "invalid local length",
            ),
        ];
        for (_, reason) in exclusions.iter().filter(|(exclude, _)| *exclude) {
            bump(&mut report.exclusions, *reason);
            report
                .samples
                .entry((*reason).into())
                .or_insert_with(|| location(owner));
        }
        if exclusions.iter().any(|(exclude, _)| *exclude) {
            continue;
        }
        let (forward, reverse) = reciprocal.unwrap();
        let costs = FACTORS
            .into_iter()
            .filter(|&factor| factor != old_factor)
            .map(|factor| probe.unscaled_length * factor)
            .collect::<Vec<_>>();
        if costs
            .iter()
            .any(|&cost| !cost.is_finite() || cost.to_bits() == probe.path_cost_bits)
            || costs
                .iter()
                .map(|cost| cost.to_bits())
                .collect::<BTreeSet<_>>()
                .len()
                != costs.len()
        {
            return Err(format!(
                "stock alternatives do not produce distinct costs at {}",
                location(owner)
            )
            .into());
        }
        report.eligible_paths += 1;
        report.alternate_factors += costs.len();
        report
            .samples
            .entry("eligible".into())
            .or_insert_with(|| location(owner));
        for slot in [(a, forward), (b, reverse)] {
            if changes.insert(slot, costs[0].to_bits()).is_some() {
                return Err("two paths claim the same graph cost field".into());
            }
        }
    }
    report.reciprocal_cost_fields = changes.len();
    report.changed_archive_bytes =
        super::cost_preview::verify(archive, graph_bytes, graph, &changes)?;
    Ok(report)
}
