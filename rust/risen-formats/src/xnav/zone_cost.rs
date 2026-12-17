use super::{
    AreaGraph, Complete, ZoneCostPlan, cache_path, complete,
    cost_save::{
        CostPlan, Edit, NAVIGATION, PROJECTS, affine, distance, entity_key, field, has_guid,
        matches_projection, set_factor,
    },
    path_cost,
};
use crate::{
    archive::Archive,
    document::Result,
    lrent::{Lrent, PropertyId},
    property_sets::{aizone, navigation::check_navigation_schema},
    references::{self, TemplateChainEnd},
    registry::{self, SelectedLayer},
    value::Value,
    vfs::GameVfs,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const CLASS: &str = "gCNavZone_PS";
const FACTORS: [f32; 3] = [1., 10., 100.];

/// Plan a stock cost-factor replacement for one mounted AIZone/NavZone pair.
/// Both the layer and its selected XNAV are staged together or saved as installed overrides.
/// An unchanged reviewed value needs no save.
pub fn plan_zone_cost(
    vfs: &GameVfs,
    layer: &str,
    entity: usize,
    factor: f32,
    stage: Option<&Path>,
) -> Result<Option<ZoneCostPlan>> {
    if !FACTORS.contains(&factor) {
        return Err("zone CostFactor must be one of 1, 10 or 100".into());
    }
    let layer_entry = vfs.find(PROJECTS, layer)?;
    let source = layer_entry.path.to_ascii_lowercase();
    let layer_before = vfs.read(layer_entry)?;
    let mut layer = Lrent::read(&layer_before)?;
    if layer.write() != layer_before {
        return Err("mounted zone layer does not round-trip exactly".into());
    }
    let zone = layer
        .entities()
        .get(entity)
        .filter(|_| entity != 0)
        .ok_or("zone owner must be an existing non-root layer entity")?;
    let strings = layer.strings();
    let [first, second] = zone.property_sets.as_slice() else {
        return Err("zone CostFactor requires exactly the AIZone and NavZone owner pair".into());
    };
    let set = match (first.object.class(strings), second.object.class(strings)) {
        (CLASS, aizone::CLASS) => 0,
        (aizone::CLASS, CLASS) => 1,
        _ => {
            return Err(
                "zone CostFactor requires exactly the AIZone and NavZone owner pair".into(),
            );
        }
    };
    for peer in [first, second] {
        if peer.object.body.as_ref().map(|body| body.class_version) != Some(peer.unknown) {
            return Err("zone wrapper class version differs from its property set".into());
        }
    }
    check_navigation_schema(&zone.property_sets[1 - set].object, strings)?;
    let object = &zone.property_sets[set].object;
    let schema = check_navigation_schema(object, strings)?;
    let factor_field = field(object, strings, "CostFactor")?;
    let Value::Float(old) = schema.values[factor_field] else {
        return Err("invalid existing zone CostFactor".into());
    };
    if !FACTORS.contains(&old) {
        return Err("existing zone CostFactor is outside the reviewed stock values".into());
    }

    let id = zone.id;
    let key = entity_key(id);
    let refs = references::Index::from_vfs(vfs, PROJECTS)?;
    refs.verify_layer(&source, &layer)?;
    let owner = refs.require(key)?;
    if owner.document != source
        || owner.entity != entity
        || !matches!(
            refs.authored_template_chain(key)?.end,
            TemplateChainEnd::Direct(_)
        )
    {
        return Err("zone owner and creator must resolve in the mounted layer".into());
    }
    let registry = registry::Index::from_vfs(vfs)?;
    let selected = SelectedLayer::find(&registry, &source)?;
    let cache_entry = vfs.find(NAVIGATION, &cache_path(&selected.world))?;
    let cache_before = vfs.read(cache_entry)?;
    let mut archive = Archive::read(&cache_before)?;
    if archive.write() != cache_before {
        return Err("mounted navigation archive does not round-trip exactly".into());
    }
    let cache = complete(&archive)?;
    let members = zone_nodes(&cache, id)?;
    let mut sources = TransitionSources {
        vfs,
        refs: &refs,
        registry: &registry,
        world: &selected.world,
        layers: BTreeMap::new(),
    };
    for &node in &members {
        sources.check(&cache, id, node)?;
    }
    let (costs, changed) = zone_edges(&cache.graph, &members, old, factor)?;
    if factor == old {
        return Ok(None);
    }
    if !changed {
        return Err("zone factor change does not produce a distinct weight".into());
    }
    let new_graph = cache.graph.with_costs(&costs);
    archive.body.truncate(cache.graph_offset);
    archive.body.extend(new_graph);
    set_factor(&mut layer, entity, set, factor_field, factor)?;
    Ok(Some(CostPlan::new(
        vfs,
        Edit {
            entry: layer_entry,
            before: layer_before,
            after: layer.write(),
        },
        Edit {
            entry: cache_entry,
            before: cache_before,
            after: archive.write(),
        },
        refs,
        registry,
        stage,
    )?))
}

pub(super) fn zone_nodes(cache: &Complete<'_>, id: PropertyId) -> Result<BTreeSet<usize>> {
    let mut grid = cache
        .grid
        .columns()
        .iter()
        .flatten()
        .flat_map(|cell| &cell.zones)
        .filter(|proxy| has_guid(proxy.id, id))
        .peekable();
    if grid.peek().is_none() || grid.any(|proxy| proxy.id != Some(id)) {
        return Err("zone is absent from the grid or has conflicting property IDs".into());
    }
    let mut topology = cache
        .zones
        .zones()
        .iter()
        .filter(|zone| has_guid(zone.entity.id, id));
    let zone = topology
        .next()
        .ok_or("zone is absent from the selected cache topology")?;
    if topology.next().is_some() || zone.entity.id != Some(id) || zone.class.is_none() {
        return Err("zone topology property ID is ambiguous or differs from the layer".into());
    }
    let areas = cache.graph.areas().iter().filter(|area| !area.is_path);
    let mut selected = areas.clone().filter(|area| has_guid(area.entity.id, id));
    let zone = selected
        .next()
        .ok_or("zone is absent from the selected navigation graph")?;
    if selected.next().is_some() || zone.entity.id != Some(id) || zone.class.is_none() {
        return Err("zone graph area property ID is ambiguous or differs from the layer".into());
    }
    let members: BTreeSet<_> = zone.nodes.iter().map(|&at| at as usize).collect();
    if members.len() < 2 {
        return Err("zone needs at least two transition nodes".into());
    }
    if members.len() != zone.nodes.len()
        || cache.graph.nodes().iter().enumerate().any(|(at, node)| {
            if members.contains(&at) {
                node.zone.id != Some(id) || node.zone_class.is_none()
            } else {
                has_guid(node.zone.id, id)
            }
        })
        || areas
            .filter(|area| !std::ptr::eq(*area, zone))
            .flat_map(|area| &area.nodes)
            .any(|&at| members.contains(&(at as usize)))
    {
        return Err("inconsistent zone incidence".into());
    }
    Ok(members)
}

struct TransitionSources<'a> {
    vfs: &'a GameVfs,
    refs: &'a references::Index,
    registry: &'a registry::Index,
    world: &'a str,
    layers: BTreeMap<String, Lrent>,
}

impl TransitionSources<'_> {
    fn check(&mut self, cache: &Complete<'_>, zone: PropertyId, at: usize) -> Result<()> {
        let node = &cache.graph.nodes()[at];
        let id = node
            .path
            .id
            .filter(|_| node.path_class.is_some())
            .ok_or("zone transition has no path property ID")?;
        let endpoints = path_cost::path_nodes(&cache.graph, id)?;
        let side = endpoints
            .iter()
            .position(|&node| node == at)
            .ok_or("zone transition is absent from its path incidence")?;
        if cache.graph.areas().iter().any(|area| {
            area.is_path && area.entity.id != Some(id) && area.nodes.contains(&(at as u32))
        }) {
            return Err("zone transition belongs to multiple path areas".into());
        }
        let cached = path_cost::cached_path(&cache.paths, id)?;
        let cached_center = [cached.zone_a.center, cached.zone_b.center][side];
        let owner = self.refs.require(entity_key(id))?;
        if SelectedLayer::find(self.registry, &owner.document)?.world != self.world {
            return Err("zone transition path is outside the selected world".into());
        }
        let layer = match self.layers.entry(owner.document.clone()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let mounted = self.vfs.find(PROJECTS, &owner.document)?;
                let layer = Lrent::read(&self.vfs.read(mounted)?)?;
                self.refs.verify_layer(&owner.document, &layer)?;
                entry.insert(layer)
            }
        };
        let path = layer
            .entities()
            .get(owner.entity)
            .filter(|path| path.id == id)
            .ok_or("zone transition path property ID differs from the mounted layer")?;
        let strings = layer.strings();
        let mut sets = path
            .property_sets
            .iter()
            .filter(|set| set.object.class(strings) == path_cost::CLASS);
        let set = sets
            .next()
            .ok_or("zone transition owner has no path property set")?;
        let schema = check_navigation_schema(&set.object, strings)?;
        if sets.next().is_some() || set.unknown != set.object.body.as_ref().unwrap().class_version {
            return Err(
                "zone transition path has an ambiguous or unreviewed property wrapper".into(),
            );
        }
        let (mounted_zone, mounted_center) =
            path_cost::endpoint(&set.object, strings, &schema.values, side)?;
        if mounted_zone != zone
            || !affine(&path.world_matrix)
            || [mounted_center, cached_center]
                .into_iter()
                .any(|center| !matches_projection(center, &path.world_matrix, node.position))
        {
            return Err("zone transition endpoint ID or position differs from its mounted and cached inputs".into());
        }
        Ok(())
    }
}

type EdgeCosts = BTreeMap<(usize, usize), f32>;

fn zone_edges(
    graph: &AreaGraph<'_>,
    members: &BTreeSet<usize>,
    old: f32,
    factor: f32,
) -> Result<(EdgeCosts, bool)> {
    zone_edges_with_positions(graph, members, old, factor, &BTreeMap::new())
}

pub(super) fn zone_edges_with_positions(
    graph: &AreaGraph<'_>,
    members: &BTreeSet<usize>,
    old: f32,
    factor: f32,
    positions: &BTreeMap<usize, [f32; 3]>,
) -> Result<(EdgeCosts, bool)> {
    let mut costs = BTreeMap::new();
    let mut changed = false;
    let position = |index| {
        positions
            .get(&index)
            .copied()
            .unwrap_or(graph.nodes()[index].position)
    };
    for (from, edges) in graph.adjacency().iter().enumerate() {
        let inside = members.contains(&from);
        let mut targets = BTreeSet::new();
        for (slot, edge) in edges
            .iter()
            .enumerate()
            .filter(|(_, edge)| !edge.through_path)
        {
            let to = edge.target as usize;
            if !inside && !members.contains(&to) {
                continue;
            }
            if !inside || !members.contains(&to) || from == to || !targets.insert(to) {
                return Err(
                    "zone edge crosses its incidence set, loops or duplicates a target".into(),
                );
            }
            let existing = distance(graph.nodes()[from].position, graph.nodes()[to].position) * old;
            let replacement = distance(position(from), position(to)) * factor;
            if !existing.is_finite()
                || !replacement.is_finite()
                || existing.to_bits() != edge.cost.to_bits()
            {
                return Err("zone edge does not match the finite reciprocal baseline".into());
            }
            costs.insert((from, slot), replacement);
            changed |= replacement.to_bits() != existing.to_bits();
        }
        if inside && targets.len() != members.len() - 1 {
            return Err("zone edge set does not cover every distinct node pair".into());
        }
    }
    Ok((costs, changed))
}
