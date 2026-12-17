//! Paired layer and XNAV saves for reviewed endpoint moves.
use super::{
    Complete, Geometry, NegativeZone, PathGeometryPlan, ZoneTopology, cache_path, complete,
    cost_save::{
        Edit, NAVIGATION, PROJECTS, distance, entity_key, has_guid, matches_projection,
        project_point,
    },
    path_cost,
    path_crossing::ZoneCrossing,
    zone_cost,
};
use crate::{
    archive::Archive,
    bounds::{hierarchy::preview_world_node_update, navigation::local_boundary, valid_box},
    document::Result,
    lrent::{Lrent, PropertyId},
    property_sets::navigation::check_navigation_schema,
    props::PropertyObject,
    references::{self, TemplateChainEnd},
    registry::{self, Resolution, SelectedLayer},
    value::Value,
    vfs::GameVfs,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const LAYER: &str = "data/common/projects/testlevel/_dyn/testlevel_nav.lrent";
const WORLD: &str = "data/common/projects/testlevel/testlevel.wrl";
const MONASTERY: &str = "data/common/projects/world/cities/monastery/monastery_nav.lrent";
const MAIN_WORLD: &str = "data/common/projects/world/world.wrl";
const BLUE_DOOR: &str = "{0A948F4B-51E8-42EB-9CE5-2A4ABD73B047}";
const TEMPLE_GATE: &str = "{80E5A764-518F-4E99-A3CB-1387CA403FCA}";
const GATE_LAYER: &str = "data/common/projects/testlevel/_dyn/testlevel_events.lrent";
const BLUE_DOOR_LAYER: &str =
    "data/common/projects/testlevel/_dyn/testlevel_mainroom_interacts.lrent";

// The signature binds the world registrations, layers and referenced templates to
// the observed Door owners, registration order and retained helper results.
struct WorldInputs {
    world: &'static str,
    layer: &'static str,
    signature: &'static str,
    layer_before: &'static str,
    cache_before: &'static str,
    cell: [usize; 2],
}

struct EndpointMove {
    guid: &'static str,
    owner: usize,
    output: OutputDigests,
}

struct OutputDigests {
    layer: &'static str,
    cache: &'static str,
}

const TESTLEVEL: WorldInputs = WorldInputs {
    world: WORLD,
    layer: LAYER,
    signature: "b0f39dff9231bb8b2950bdd1cf833b3ad06f0fa44789e8a66ebb9617294f76d0",
    layer_before: "f1113c0468fd69f00bb3819b1a2266c358080abae7f2a5f9a8207cc434ad50f6",
    cache_before: "098666daa1caf8f84dd4e9f852e005758cc74971dfeb414d0e9e49bde415ef61",
    cell: [1, 0],
};

const TESTLEVEL_MOVE: EndpointMove = EndpointMove {
    guid: "{F2389BA6-9207-421A-92B4-8F3E5DBBC528}",
    owner: 4,
    output: OutputDigests {
        layer: "1b0746388c297438645a2fbc39027d012b4a0a0993addd1f4dad108be16fdeac",
        cache: "e661c0cd642e40fa1e426f654f300c15df4518598d1757c216f432c113d9017d",
    },
};

const MONASTERY_INPUTS: WorldInputs = WorldInputs {
    world: MAIN_WORLD,
    layer: MONASTERY,
    signature: "a21df831706ef38b6540debeb108c6c6643dd9338c4c94e71fc1327617a41f3e",
    layer_before: "941c6fbe2b754e5cb41ce490f732193fbd5cb34e7de634d663cb7ce3a18936db",
    cache_before: "dabf793d2ac30e3501e249e7d3176d00b5b430aa6754d701afbcd250e4d5f76a",
    cell: [6, 5],
};

const MONASTERY_MOVES: [EndpointMove; 2] = [
    EndpointMove {
        guid: "{C329296A-0702-4CA2-B840-0EAF23EF72F9}",
        owner: 3,
        output: OutputDigests {
            layer: "d27c7ccdc73c82f174f5a86cda6c6082d4b9b92bda91c5db2fa24c74ce5b9c8f",
            cache: "945b85fc87b9f117d71f1c7cc995daf6111e368464360c2f4bb60d16634dcfc5",
        },
    },
    EndpointMove {
        guid: "{485950EF-893E-48EC-AE58-A694EF510EE3}",
        owner: 43,
        output: OutputDigests {
            layer: "94ecdf1c068e9d1888f2cc31ea91978f0f5ae3f27555e7252f2f335cf4edd74a",
            cache: "f4e84029015ec405b9c39b736cfdcb86fd8de2087af9acc0324d3d42f48928a5",
        },
    },
];

const MONASTERY_COMBINED: OutputDigests = OutputDigests {
    layer: "28f314c822bc671eb3978002519e2c3f9c1ac45b99867a251ea11a8e2bf92638",
    cache: "bb04f67e4969b24073698329b4bc301a59ae0673533e2ab2fbebc48cd99c2593",
};

const VECTOR_FIELDS: [[&str; 3]; 2] = [
    [
        "ZoneAIntersectionCenter",
        "ZoneAIntersectionMargin1",
        "ZoneAIntersectionMargin2",
    ],
    [
        "ZoneBIntersectionCenter",
        "ZoneBIntersectionMargin1",
        "ZoneBIntersectionMargin2",
    ],
];

/// Plan the retail-verified 25 cm local-X move of the first endpoint in stock Testlevel.
/// Pass a staging directory or omit it to plan installed overrides. Both files share one
/// backup. This profile requires the reviewed world, referenced templates, layer and XNAV bytes.
pub fn plan_testlevel_path_endpoint_move(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<PathGeometryPlan> {
    plan_endpoint_moves(
        vfs,
        stage,
        &TESTLEVEL,
        std::slice::from_ref(&TESTLEVEL_MOVE),
        &TESTLEVEL_MOVE.output,
    )
}

/// Plan one of the two reviewed 25 cm local-X moves of a Monastery path's first endpoint.
/// Pass its full property ID. The move requires the stock World inputs and saves both files.
pub fn plan_monastery_path_endpoint_move(
    vfs: &GameVfs,
    id: PropertyId,
    stage: Option<&Path>,
) -> Result<PathGeometryPlan> {
    let guid = id.text();
    let endpoint = MONASTERY_MOVES
        .iter()
        .find(|endpoint| id.extra == 0 && endpoint.guid == guid)
        .ok_or("path ID is outside the reviewed Monastery moves")?;
    plan_endpoint_moves(
        vfs,
        stage,
        &MONASTERY_INPUTS,
        std::slice::from_ref(endpoint),
        &endpoint.output,
    )
}

/// Plan both reviewed Monastery moves together from the stock World snapshot.
/// Both paths and their graph updates are saved as one layer and one XNAV with a shared backup.
pub fn plan_monastery_path_endpoint_moves(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<PathGeometryPlan> {
    plan_endpoint_moves(
        vfs,
        stage,
        &MONASTERY_INPUTS,
        &MONASTERY_MOVES,
        &MONASTERY_COMBINED,
    )
}

fn plan_endpoint_moves(
    vfs: &GameVfs,
    stage: Option<&Path>,
    inputs: &WorldInputs,
    endpoints: &[EndpointMove],
    expected: &OutputDigests,
) -> Result<PathGeometryPlan> {
    let world_name = if inputs.world == WORLD {
        "Testlevel"
    } else {
        "World"
    };
    let layer_entry = vfs.find(PROJECTS, inputs.layer)?;
    let cache_entry = vfs.find(NAVIGATION, &cache_path(inputs.world))?;
    let layer_before = vfs.read(layer_entry)?;
    let cache_before = vfs.read(cache_entry)?;
    check_digest(
        &layer_before,
        inputs.layer_before,
        &format!("stock {world_name} NavPath layer"),
    )?;
    check_digest(
        &cache_before,
        inputs.cache_before,
        &format!("stock {world_name} XNAV"),
    )?;

    let registry = registry::Index::from_vfs(vfs)?;
    if SelectedLayer::find(&registry, inputs.layer)?.world != inputs.world {
        return Err(format!("reviewed NavPath layer must belong to {world_name}").into());
    }
    let refs = references::Index::from_vfs(vfs, PROJECTS)?;
    let signature = world_signature(&registry, &refs, inputs.world)?;
    if signature != inputs.signature {
        return Err(format!(
            "mounted {world_name} inputs differ from the reviewed world ({signature})"
        )
        .into());
    }
    let mut layer = Lrent::read(&layer_before)?;
    refs.verify_layer(inputs.layer, &layer)?;
    let mut cache_after = cache_before.clone();
    for endpoint in endpoints {
        cache_after =
            apply_endpoint_move(&mut layer, &cache_after, &registry, &refs, inputs, endpoint)?;
    }
    let layer_after = layer.write();
    check_digest(&cache_after, expected.cache, "reviewed edited XNAV")?;
    check_digest(
        &layer_after,
        expected.layer,
        "reviewed edited NavPath layer",
    )?;

    PathGeometryPlan::new(
        vfs,
        Edit {
            entry: layer_entry,
            before: layer_before,
            after: layer_after,
        },
        Edit {
            entry: cache_entry,
            before: cache_before,
            after: cache_after,
        },
        refs,
        registry,
        stage,
    )
}

fn apply_endpoint_move(
    layer: &mut Lrent,
    cache_before: &[u8],
    registry: &registry::Index,
    refs: &references::Index,
    inputs: &WorldInputs,
    endpoint: &EndpointMove,
) -> Result<Vec<u8>> {
    let testlevel = inputs.world == WORLD;
    let path = layer
        .entities()
        .get(endpoint.owner)
        .ok_or("reviewed NavPath owner is absent")?;
    let id = path.id;
    let key = entity_key(id);
    let owner = refs.require(key)?;
    if id.text() != endpoint.guid
        || id.extra != 0
        || owner.document != inputs.layer
        || owner.entity != endpoint.owner
        || (testlevel
            && !matches!(
                refs.authored_template_chain(key)?.end,
                TemplateChainEnd::Direct(_)
            ))
        || refs.incoming(key).next().is_some()
    {
        return Err("reviewed NavPath identity, creator or incoming references changed".into());
    }

    let [set] = path.property_sets.as_slice() else {
        return Err("reviewed NavPath requires a one-set owner".into());
    };
    let object = &set.object;
    let strings = layer.strings();
    let schema = check_navigation_schema(object, strings)?;
    let Value::Array(points) = object.typed(strings, "Point")? else {
        return Err("reviewed NavPath point array is absent".into());
    };
    let [first, second] = points.as_slice() else {
        return Err("reviewed NavPath requires two points".into());
    };
    let (Value::Vector3(first), Value::Vector3(second)) = (&first.value, &second.value) else {
        return Err("reviewed NavPath points must be vectors".into());
    };
    let mut moved = *first;
    moved[0] += 25.;
    let original = [*first, *second];
    let edited = [moved, *second];
    let radii = path_radii(object, strings)?;
    let [radius_a, radius_b] = radii.as_slice() else {
        return Err("reviewed NavPath requires two radii".into());
    };
    let radii = [*radius_a, *radius_b];
    let endpoints = [0, 1].map(|side| path_cost::endpoint(object, strings, &schema.values, side));
    let [zone_a, zone_b] = endpoints;
    let zones = [zone_a?.0, zone_b?.0];
    let Value::Float(path_factor) = object.typed(strings, "CostFactor")? else {
        return Err("reviewed NavPath CostFactor is absent".into());
    };
    let matrix = path.world_matrix;

    let mut archive = Archive::read(cache_before)?;
    let cache = complete(&archive)?;
    let geometry = cache.grid.geometry()?;
    let cached = path_cost::cached_path(&cache.paths, id)?;
    if cached.nav_test_result != 0 {
        return Err("reviewed NavPath must have a passing XNAV test result".into());
    }
    let topology_index = cache
        .paths
        .paths()
        .iter()
        .position(|record| std::ptr::eq(record, cached))
        .ok_or("reviewed NavPath topology is absent")?;
    if testlevel {
        check_door_bindings(registry, &cache, id, original, edited, &matrix)?;
    } else {
        check_monastery_consumers(&cache, &geometry, id)?;
    }
    path_cost::check_path_grid(&cache.grid, id)?;
    let registered: Vec<_> = cache
        .grid
        .columns()
        .iter()
        .enumerate()
        .flat_map(|(x, column)| {
            column.iter().enumerate().flat_map(move |(z, cell)| {
                cell.paths
                    .iter()
                    .filter(move |proxy| proxy.id == Some(id))
                    .map(move |_| [x, z])
            })
        })
        .collect();
    if registered != [inputs.cell] {
        return Err("reviewed NavPath must appear once in its registered grid cell".into());
    }
    for points in [original, edited] {
        let world = points.map(|point| project_point(point, &matrix));
        if cache.grid.path_cells(world, radii).as_deref() != Some(&[inputs.cell]) {
            return Err("reviewed NavPath must retain its registered grid cell".into());
        }
    }
    let nodes = path_cost::check_path_endpoints(&cache.graph, id, zones)?;
    let [zone_a, zone_b] = [
        load_zone(refs, &cache.zones, &geometry, zones[0])?,
        load_zone(refs, &cache.zones, &geometry, zones[1])?,
    ];
    let reverse = |[a, b]: [[f32; 3]; 2]| [b, a];
    let reverse_radii = [radii[1], radii[0]];
    let stock = [
        zone_a.crossing.intersection(original, radii, &matrix)?,
        zone_b
            .crossing
            .intersection(reverse(original), reverse_radii, &matrix)?,
    ];
    let intersections = [
        zone_a.crossing.intersection(edited, radii, &matrix)?,
        zone_b
            .crossing
            .intersection(reverse(edited), reverse_radii, &matrix)?,
    ];
    let mut positions = BTreeMap::new();
    for (side, node) in nodes.into_iter().enumerate() {
        let old = [&cached.zone_a, &cached.zone_b][side];
        let bits = |vectors: [[f32; 3]; 3]| vectors.map(|point| point.map(f32::to_bits));
        if bits(stock[side].vectors()) != bits(old.vectors()) {
            return Err(format!("stock NavPath endpoint {side} crossings differ from XNAV").into());
        }
        if !matches_projection(old.center, &matrix, cache.graph.nodes()[node].position) {
            return Err("reviewed XNAV transition does not match the stock path".into());
        }
        positions.insert(node, project_point(intersections[side].center, &matrix));
    }
    let old_cost = distance(original[0], original[1]) * path_factor;
    let new_cost = distance(edited[0], edited[1]) * path_factor;
    let [a, b] = nodes;
    let mut weights = BTreeMap::from([
        (path_cost::edge(&cache.graph, a, b, old_cost)?, new_cost),
        (path_cost::edge(&cache.graph, b, a, old_cost)?, new_cost),
    ]);
    for (zone, factor) in zones.into_iter().zip([zone_a.factor, zone_b.factor]) {
        let members = zone_cost::zone_nodes(&cache, zone)?;
        let (zone_weights, _) = zone_cost::zone_edges_with_positions(
            &cache.graph,
            &members,
            factor,
            factor,
            &positions,
        )?;
        weights.extend(zone_weights);
    }
    let graph_offset = cache.graph_offset;
    let graph = cache.graph.with_transitions(&positions, &weights);
    let topology = cache
        .paths
        .with_intersections(Some((topology_index, &intersections)));
    let topology_offset = archive.body.len() - topology.len();
    archive.body.truncate(topology_offset);
    archive
        .body
        .extend_from_slice(&topology[..graph_offset - topology_offset]);
    archive.body.extend(graph);
    let mut changed = path.clone();
    let mut strings = strings.to_vec();
    let mut points = points;
    points[0].value = Value::Vector3(moved);
    let object = &mut changed.property_sets[0].object;
    object.set_typed(&mut strings, "Point", &Value::Array(points), None)?;
    for (fields, intersection) in VECTOR_FIELDS.into_iter().zip(&intersections) {
        for (name, vector) in fields.into_iter().zip(intersection.vectors()) {
            object.set_typed(&mut strings, name, &Value::Vector3(vector), None)?;
        }
    }
    let local_box = local_boundary(object, &strings)?;
    let world_box =
        preview_world_node_update(local_box, &matrix, path.world_box, valid_box(path.geo_box))?;
    layer
        .context_mut()
        .ok_or("reviewed NavPath context is absent")?
        .replace_entity_bounds(endpoint.owner, changed, local_box, Some(world_box))?;
    Ok(archive.write())
}

pub(super) fn path_radii(object: &PropertyObject, strings: &[String]) -> Result<Vec<f32>> {
    let Value::Array(radii) = object.typed(strings, "Radius")? else {
        return Err("NavPath radius array is absent".into());
    };
    radii
        .into_iter()
        .map(|radius| match radius.value {
            Value::Float(value) if value.is_finite() && value > 0. => Ok(value),
            _ => Err("NavPath radius must be a positive finite float".into()),
        })
        .collect()
}

pub(super) struct BoundZone {
    pub crossing: ZoneCrossing,
    factor: f32,
}

pub(super) fn load_zone(
    refs: &references::Index,
    topology: &ZoneTopology<'_>,
    geometry: &Geometry<'_>,
    zone: PropertyId,
) -> Result<BoundZone> {
    let owner = refs.require(entity_key(zone))?;
    let layer = refs.layer_baseline(&owner.document)?;
    let strings = layer.strings();
    let entity = layer
        .entities()
        .get(owner.entity)
        .filter(|entity| entity.id == zone)
        .ok_or("reviewed NavZone identity changed")?;
    let sets: Vec<_> = entity
        .property_sets
        .iter()
        .filter(|set| set.object.class(strings) == "gCNavZone_PS")
        .collect();
    let [set] = sets.as_slice() else {
        return Err("reviewed owner requires one NavZone set".into());
    };
    check_navigation_schema(&set.object, strings)?;
    let Value::Float(factor) = set.object.typed(strings, "CostFactor")? else {
        return Err("reviewed NavZone CostFactor is absent".into());
    };
    let Value::Array(vertices) = set.object.typed(strings, "Point")? else {
        return Err("reviewed NavZone polygon is absent".into());
    };
    let vertices = vertices
        .into_iter()
        .map(|vertex| match vertex.value {
            Value::Vector3(point) => Ok(point),
            _ => Err("NavZone polygon vertex must be a vector"),
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let exclusions = bound_exclusions(topology, geometry, zone)?;
    let crossing = ZoneCrossing::new(&vertices, &entity.world_matrix, &exclusions)?;
    Ok(BoundZone { crossing, factor })
}

fn bound_exclusions<'a>(
    topology: &ZoneTopology<'_>,
    geometry: &'a Geometry<'_>,
    zone: PropertyId,
) -> Result<Vec<&'a NegativeZone>> {
    let mut candidates = topology
        .zones()
        .iter()
        .filter(|row| row.entity.id.is_some_and(|id| id.guid == zone.guid));
    let row = candidates
        .next()
        .ok_or("bound NavZone is absent from XNAV")?;
    if row.entity.id != Some(zone) || row.class.is_none() || candidates.next().is_some() {
        return Err("bound NavZone has conflicting XNAV property IDs".into());
    }
    let linked: BTreeSet<_> = row
        .negative_zones
        .iter()
        .map(|&index| index as usize)
        .collect();
    let exclusions = geometry.negative_zones();
    let reciprocal: BTreeSet<_> = exclusions
        .iter()
        .enumerate()
        .filter(|(_, exclusion)| exclusion.zone_id.guid == zone.guid)
        .map(|(index, _)| index)
        .collect();
    if linked.len() != row.negative_zones.len()
        || linked != reciprocal
        || linked
            .iter()
            .any(|&index| exclusions[index].zone_id != zone)
    {
        return Err("compiled negative-zone links do not match the bound NavZone".into());
    }
    Ok(row
        .negative_zones
        .iter()
        .map(|&index| &exclusions[index as usize])
        .collect())
}

fn check_digest(bytes: &[u8], expected: &str, description: &str) -> Result<()> {
    let actual = format!("{:x}", Sha256::digest(bytes));
    if actual != expected {
        return Err(format!("bytes do not match the {description} ({actual})").into());
    }
    Ok(())
}

fn world_signature(
    registry: &registry::Index,
    refs: &references::Index,
    world: &str,
) -> Result<String> {
    let view = registry.world_view(world)?;
    let mut paths = BTreeSet::from([view.world.as_str(), view.world_data.as_str()]);
    paths.extend(view.local_world_data.as_deref());
    for sector in view
        .sectors
        .iter()
        .filter(|sector| sector.selected_by_world)
    {
        paths.insert(sector.sector.require()?);
        for layer in &sector.layers {
            if !layer.optional || layer.resolution != Resolution::Missing {
                paths.insert(layer.resolution.require()?);
            }
        }
    }
    let mut links = BTreeMap::<_, Vec<_>>::new();
    for reference in refs
        .references()
        .iter()
        .filter(|reference| reference.target.namespace == references::Namespace::Template)
    {
        links
            .entry(reference.source.document.as_str())
            .or_default()
            .push(reference.target);
    }
    let mut templates = BTreeSet::new();
    let mut pending: Vec<_> = paths.iter().copied().collect();
    while let Some(source) = pending.pop() {
        for &target in links.get(source).into_iter().flatten() {
            let candidates = match refs.resolve(target) {
                references::Resolution::Unique(node) => std::slice::from_ref(node),
                references::Resolution::Ambiguous(nodes) => nodes,
                references::Resolution::Missing => continue,
            };
            for node in candidates {
                if templates.insert(node.document.as_str()) {
                    pending.push(node.document.as_str());
                }
            }
        }
    }
    let template_baselines = refs.template_baselines();
    let mut signature = Sha256::new();
    for path in paths {
        hash_document(&mut signature, path, registry.baseline(path)?);
    }
    for path in templates {
        let bytes = template_baselines
            .get(path)
            .ok_or("missing referenced template baseline")?;
        hash_document(&mut signature, path, bytes);
    }
    Ok(format!("{:x}", signature.finalize()))
}

fn hash_document(signature: &mut Sha256, path: &str, bytes: &[u8]) {
    signature.update(path.as_bytes());
    signature.update([0]);
    signature.update(Sha256::digest(bytes));
}

fn check_monastery_consumers(
    cache: &Complete<'_>,
    geometry: &Geometry<'_>,
    path: PropertyId,
) -> Result<()> {
    let interactions = cache.paths.interaction_bindings()?;
    let clusters = cache.zones.circle_clusters()?;
    if interactions
        .bindings()
        .iter()
        .any(|row| has_guid(row.area.id, path))
        || geometry.collision_circles().iter().any(|circle| {
            circle
                .zone_ids
                .iter()
                .any(|area| has_guid(Some(*area), path))
        })
        || clusters
            .records()
            .iter()
            .flat_map(|record| &record.groups)
            .any(|group| has_guid(Some(group.area_id), path))
    {
        return Err("reviewed Monastery NavPath acquired an Interaction or circle binding".into());
    }
    Ok(())
}

fn check_door_bindings(
    registry: &registry::Index,
    cache: &Complete<'_>,
    path: PropertyId,
    original: [[f32; 3]; 2],
    edited: [[f32; 3]; 2],
    matrix: &[f32; 16],
) -> Result<()> {
    let blue = Lrent::read(registry.baseline(BLUE_DOOR_LAYER)?)?;
    let door = &blue.entities()[83];
    let gate_layer = Lrent::read(registry.baseline(GATE_LAYER)?)?;
    let gate = &gate_layer.entities()[109];
    let bindings = cache.paths.interaction_bindings()?;
    let mut owners = bindings
        .bindings()
        .iter()
        .filter(|row| row.area.id.is_some_and(|area| area.guid == path.guid));
    let binding = owners
        .next()
        .ok_or("reviewed blue door binding is absent")?;
    if door.id.text() != BLUE_DOOR
        || door.id.extra != 0
        || gate.id.text() != TEMPLE_GATE
        || gate.id.extra != 0
        || binding.interaction.id != Some(door.id)
        || binding.area.id != Some(path)
        || !binding.area_is_path()
        || owners.next().is_some()
    {
        return Err("reviewed Testlevel Door and XNAV Interaction bindings changed".into());
    }
    let point = [
        (gate.world_box[0] + gate.world_box[3]) * 0.5,
        gate.world_matrix[13],
        (gate.world_box[2] + gate.world_box[5]) * 0.5,
    ];
    // Compare the geometric projection with the two native observations. Allow for the
    // native calculation in local float coordinates versus this check in world coordinates.
    for (points, native) in [(original, 1049424422), (edited, 1049654921)] {
        let [a, b] = points.map(|point| project_point(point, matrix).map(f64::from));
        let segment: [f64; 3] = std::array::from_fn(|axis| b[axis] - a[axis]);
        let along: f64 = (0..3)
            .map(|axis| (f64::from(point[axis]) - a[axis]) * segment[axis])
            .sum();
        let squared_length: f64 = segment.iter().map(|value| value * value).sum();
        let factor = along / squared_length;
        if !(0. ..=1.).contains(&factor)
            || (factor - f64::from(f32::from_bits(native))).abs() > 0.000001
        {
            return Err("reviewed temple gate threshold does not match its path projection".into());
        }
    }
    Ok(())
}
