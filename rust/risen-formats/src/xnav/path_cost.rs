use super::{
    AreaGraph, Complete, PathCostPlan, PathRecord, PathTopology, cache_path, complete,
    cost_save::{
        self, Edit, NAVIGATION, PROJECTS, affine, distance, entity_key, field, has_guid,
        matches_projection, set_factor,
    },
};
use crate::{
    archive::Archive,
    document::Result,
    lrent::{Lrent, PropertyId},
    property_sets::navigation::check_navigation_schema,
    props::PropertyObject,
    references::{self, TemplateChainEnd},
    registry::{self, SelectedLayer},
    value::Value,
    vfs::GameVfs,
};
use std::path::Path;

pub(super) const CLASS: &str = "gCNavPath_PS";
const FACTORS: [f32; 4] = [1., 3., 3.5, 10.];

/// Plan a cost-factor replacement for an existing ordinary path. Pass a directory to stage
/// both files or omit it for installed overrides. An unchanged reviewed value needs no save.
pub fn plan_path_cost(
    vfs: &GameVfs,
    layer: &str,
    entity: usize,
    factor: f32,
    stage: Option<&Path>,
) -> Result<Option<PathCostPlan>> {
    if !FACTORS.contains(&factor) {
        return Err("path CostFactor must be one of 1, 3, 3.5 or 10".into());
    }
    let layer_entry = vfs.find(PROJECTS, layer)?;
    let source = layer_entry.path.to_ascii_lowercase();
    let layer_before = vfs.read(layer_entry)?;
    let mut layer = Lrent::read(&layer_before)?;
    if layer.write() != layer_before {
        return Err("mounted path layer does not round-trip exactly".into());
    }
    let path = layer
        .entities()
        .get(entity)
        .ok_or("path owner index is out of range")?;
    let [set] = path.property_sets.as_slice() else {
        return Err("path CostFactor requires an ordinary one-set owner".into());
    };
    let strings = layer.strings();
    if set.object.class(strings) != CLASS || entity == 0 {
        return Err("path CostFactor requires an existing layer gCNavPath_PS owner".into());
    }
    let schema = check_navigation_schema(&set.object, strings)?;
    let body = set.object.body.as_ref().unwrap();
    if set.unknown != body.class_version {
        return Err("path wrapper class version differs from its property set".into());
    }
    let factor_field = field(&set.object, strings, "CostFactor")?;
    let Value::Float(old) = schema.values[factor_field] else {
        return Err("invalid existing path CostFactor".into());
    };
    if !FACTORS.contains(&old) {
        return Err("existing path CostFactor is outside the reviewed stock values".into());
    }
    let length = local_length(&schema.values[field(&set.object, strings, "Point")?])?;
    let endpoints = [
        endpoint(&set.object, strings, &schema.values, 0)?,
        endpoint(&set.object, strings, &schema.values, 1)?,
    ];
    let matrix = path.world_matrix;
    if !affine(&matrix) {
        return Err("path CostFactor requires a finite affine world matrix".into());
    }
    let id = path.id;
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
        return Err("path owner and creator must resolve in the mounted layer".into());
    }
    let registry = registry::Index::from_vfs(vfs)?;
    let selected = SelectedLayer::find(&registry, &source)?;
    for (zone, _) in endpoints {
        let owner = refs.require(entity_key(zone))?;
        if !owner.classes.iter().any(|class| class == "gCNavZone_PS")
            || SelectedLayer::find(&registry, &owner.document)?.world != selected.world
        {
            return Err("path endpoint does not resolve to a zone in the selected world".into());
        }
    }
    let cache = cache_path(&selected.world);
    let cache_entry = vfs.find(NAVIGATION, &cache)?;
    let cache_before = vfs.read(cache_entry)?;
    let mut archive = Archive::read(&cache_before)?;
    if archive.write() != cache_before {
        return Err("mounted navigation archive does not round-trip exactly".into());
    }
    let Complete {
        grid,
        paths,
        graph,
        graph_offset,
        ..
    } = complete(&archive)?;
    check_path_grid(&grid, id)?;
    let cached = cached_path(&paths, id)?;
    let nodes = check_path_endpoints(&graph, id, endpoints.map(|(zone, _)| zone))?;
    let cached_centers = [cached.zone_a.center, cached.zone_b.center];
    for (side, &index) in nodes.iter().enumerate() {
        let node = &graph.nodes()[index];
        if [endpoints[side].1, cached_centers[side]]
            .into_iter()
            .any(|value| !matches_projection(value, &matrix, node.position))
        {
            return Err(
                "path graph endpoint IDs or positions differ from the mounted and cached inputs"
                    .into(),
            );
        }
    }
    let [a, b] = nodes;
    let old_weight = length * old;
    let new_weight = length * factor;
    if !old_weight.is_finite() || !new_weight.is_finite() {
        return Err("path weight is nonfinite".into());
    }
    let slots = [
        edge(&graph, a, b, old_weight)?,
        edge(&graph, b, a, old_weight)?,
    ];
    if factor == old {
        return Ok(None);
    }
    if old_weight.to_bits() == new_weight.to_bits() {
        return Err("path factor change does not produce a distinct weight".into());
    }
    let new_graph = graph.with_costs(&slots.map(|slot| (slot, new_weight)).into());
    archive.body.truncate(graph_offset);
    archive.body.extend(new_graph);

    set_factor(&mut layer, entity, 0, factor_field, factor)?;
    Ok(Some(cost_save::CostPlan::new(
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

pub(super) fn endpoint(
    object: &PropertyObject,
    strings: &[String],
    values: &[Value],
    side: usize,
) -> Result<(PropertyId, [f32; 3])> {
    let (zone, center) = [
        ("ZoneAEntityProxy", "ZoneAIntersectionCenter"),
        ("ZoneBEntityProxy", "ZoneBIntersectionCenter"),
    ][side];
    match (
        &values[field(object, strings, zone)?],
        &values[field(object, strings, center)?],
    ) {
        (Value::EntityProxy(Some(id)), Value::Vector3(center)) => Ok((*id, *center)),
        _ => Err("path endpoint must have a zone and intersection center".into()),
    }
}

fn local_length(value: &Value) -> Result<f32> {
    let Value::Array(elements) = value else {
        return Err("missing local path points".into());
    };
    let points = elements
        .iter()
        .map(|element| match element.value {
            Value::Vector3(point) if point.iter().all(|value| value.is_finite()) => Ok(point),
            _ => Err("local path point is not a finite vector"),
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let length = points
        .windows(2)
        .fold(0., |total, pair| total + distance(pair[0], pair[1]));
    if !length.is_finite() || length <= 0. {
        return Err("path needs a positive finite local segment length".into());
    }
    Ok(length)
}

pub(super) fn cached_path<'a>(
    paths: &'a PathTopology<'_>,
    id: PropertyId,
) -> Result<&'a PathRecord> {
    let mut topology = paths
        .paths()
        .iter()
        .filter(|record| has_guid(record.entity.id, id));
    let cached = topology
        .next()
        .ok_or("path is absent from the selected cache topology")?;
    if topology.next().is_some() || cached.entity.id != Some(id) || cached.class.is_none() {
        return Err("path topology property ID is ambiguous or differs from the layer".into());
    }
    Ok(cached)
}

pub(super) fn check_path_grid(grid: &super::Grid<'_>, id: PropertyId) -> Result<()> {
    let mut refs = grid
        .columns()
        .iter()
        .flatten()
        .flat_map(|cell| &cell.paths)
        .filter(|proxy| has_guid(proxy.id, id))
        .peekable();
    if refs.peek().is_none() || refs.any(|proxy| proxy.id != Some(id)) {
        return Err(
            "path is absent from the navigation grid or has conflicting property IDs".into(),
        );
    }
    Ok(())
}

pub(super) fn check_path_endpoints(
    graph: &AreaGraph<'_>,
    id: PropertyId,
    endpoints: [PropertyId; 2],
) -> Result<[usize; 2]> {
    let nodes = path_nodes(graph, id)?;
    for (node, zone) in nodes.into_iter().zip(endpoints) {
        let mut zones = graph
            .areas()
            .iter()
            .filter(|area| !area.is_path && has_guid(area.entity.id, zone));
        let zone_area = zones
            .next()
            .ok_or("path endpoint is absent from the navigation graph")?;
        let transition = &graph.nodes()[node];
        if transition.path_class.is_none()
            || transition.zone_class.is_none()
            || transition.path.id != Some(id)
            || transition.zone.id != Some(zone)
            || zones.next().is_some()
            || zone_area.entity.id != Some(zone)
            || zone_area.class.is_none()
            || zone_area
                .nodes
                .iter()
                .filter(|&&at| at as usize == node)
                .count()
                != 1
        {
            return Err(
                "path graph endpoint IDs or positions differ from the mounted and cached inputs"
                    .into(),
            );
        }
    }
    Ok(nodes)
}

pub(super) fn path_nodes(graph: &AreaGraph<'_>, id: PropertyId) -> Result<[usize; 2]> {
    let mut paths = graph
        .areas()
        .iter()
        .filter(|area| area.is_path && has_guid(area.entity.id, id));
    let path = paths
        .next()
        .ok_or("path is absent from the selected navigation graph")?;
    if paths.next().is_some() || path.entity.id != Some(id) || path.class.is_none() {
        return Err("path graph area property ID is ambiguous or differs from the layer".into());
    }
    match path.nodes.as_slice() {
        [a, b] if a != b => Ok([*a as usize, *b as usize]),
        _ => Err("path must bind two distinct transition nodes".into()),
    }
}

pub(super) fn edge(graph: &AreaGraph<'_>, from: usize, to: usize, old: f32) -> Result<(usize, usize)> {
    let mut edges = graph.adjacency()[from]
        .iter()
        .enumerate()
        .filter(|(_, edge)| edge.through_path);
    let (slot, edge) = edges.next().ok_or("path is missing a reciprocal edge")?;
    if edges.next().is_some() || edge.target as usize != to || edge.cost.to_bits() != old.to_bits()
    {
        return Err("path reciprocal edge differs from the requested baseline".into());
    }
    Ok((from, slot))
}

#[cfg(test)]
#[path = "path_cost_tests.rs"]
pub(super) mod tests;
