//! Paired save proof for the endpoint move checked by the Testlevel live probe.
use super::{
    Complete, Geometry, PathIntersection, cache_path, complete,
    cost_save::{
        NAVIGATION, PROJECTS, distance, entity_key, has_guid, matches_projection, project_point,
    },
    path_cost,
    path_geometry::{load_zone, path_radii},
    plan_monastery_path_endpoint_move, plan_monastery_path_endpoint_moves,
    plan_testlevel_path_endpoint_move, zone_cost,
};
use crate::{
    archive::Archive,
    bounds::{hierarchy::preview_world_node_update, navigation::local_boundary, valid_box},
    document::{FileChange, Plan, Target},
    lrent::{Lrent, PropertyId},
    project::restore_documents,
    property_sets::{clock::save_tests as fixture, navigation::check_navigation_schema},
    props::format_guid,
    references::{self, TemplateChainEnd},
    registry::{self, SelectedLayer},
    value::Value,
    vfs::GameVfs,
};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::PathBuf};

const LAYER: &str = "data/common/projects/Testlevel/_Dyn/Testlevel_Nav.lrent";
const OWNER: usize = 4;
const MONASTERY: &str = "data/common/projects/World/Cities/Monastery/Monastery_Nav.lrent";
const GUID: &str = "{F2389BA6-9207-421A-92B4-8F3E5DBBC528}";
const ORIGINAL_POINT: [u32; 3] = [1133910499, 956301312, 3295590226];
const OTHER_POINT: [u32; 3] = [1102229920, 0, 3268573824];
const RADIUS: u32 = 1114636286;
const WORLD_MATRIX: [u32; 16] = [
    3211885341, 0, 1051326945, 0, 0, 1065353216, 0, 0, 3198810593, 0, 3211885341, 0, 3255648904,
    3103784960, 3306823930, 1065353216,
];
const AUTHORED_B_MARGINS: [[u32; 3]; 2] = [
    [1121695773, 929088410, 3274954072],
    [3226520162, 929539255, 3277585680],
];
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

#[derive(Deserialize)]
struct Evidence {
    preview: Preview,
}

#[derive(Deserialize)]
struct Preview {
    path: String,
    local_delta_cm: [f32; 3],
    new_point_bits: [u32; 3],
    cells: Vec<[usize; 2]>,
    old_intersections_bits: [[[u32; 3]; 3]; 2],
    new_intersections_bits: [[[u32; 3]; 3]; 2],
    node_positions: [Node; 2],
    edge_weights: [Edge; 6],
    changed_bytes: usize,
}

#[derive(Deserialize)]
struct Node {
    index: usize,
    before: [u32; 3],
    after: [u32; 3],
}

#[derive(Deserialize)]
struct Edge {
    source: usize,
    target: usize,
    through_path: bool,
    before: u32,
    after: u32,
}

#[derive(Deserialize)]
struct WorldEvidence {
    reviewed_candidates: BTreeMap<String, WorldPreview>,
}

#[derive(Deserialize)]
struct WorldPreview {
    path: String,
    new_point_bits: [u32; 3],
    new_intersections_bits: [[[u32; 3]; 3]; 2],
    in_memory_xnav_sha256: String,
    changed_bytes: usize,
}

#[test]
#[ignore = "uses mounted World and the two separately verified staged pairs"]
fn monastery_navpath_geometry_combines_and_restores() {
    let game = PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_GAME").unwrap());
    let references =
        PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_REFERENCE_PAIRS").unwrap());
    let installed = std::env::var("RISEN_NAV_PATH_EDIT_INSTALL").as_deref() == Ok("both");
    let vfs = GameVfs::open(game).unwrap();
    let layer = vfs.find(PROJECTS, MONASTERY).unwrap();
    let cache = vfs.find(NAVIGATION, &cache_path("world.wrl")).unwrap();
    let original_layer = vfs.read(layer).unwrap();
    let original_cache = vfs.read(cache).unwrap();
    let sandbox = fixture::ReferenceGame::new();
    let stage = sandbox.0.join("staged");
    let plan = plan_monastery_path_endpoint_moves(&vfs, (!installed).then_some(&stage)).unwrap();
    let [layer, cache] = plan.files() else {
        panic!("expected a paired plan")
    };
    let layer = layer.after.clone().unwrap();
    let cache = cache.after.clone().unwrap();
    for (name, original, combined) in [
        ("staged-layer.lrent", &original_layer, &layer),
        ("staged-cache.xnav", &original_cache, &cache),
    ] {
        let first = fs::read(references.join("3").join(name)).unwrap();
        let second = fs::read(references.join("43").join(name)).unwrap();
        assert_eq!(first.len(), original.len());
        assert_eq!(second.len(), original.len());
        assert_eq!(combined.len(), original.len());
        for ((&base, &actual), (&left, &right)) in
            original.iter().zip(combined).zip(first.iter().zip(&second))
        {
            assert!(left == base || right == base);
            assert_eq!(actual, if left == base { right } else { left });
        }
        assert_eq!(
            combined
                .iter()
                .zip(original)
                .filter(|(a, b)| a != b)
                .count(),
            168
        );
    }
    let saved = plan.apply().unwrap();
    let backup = saved.backup.unwrap();
    if installed {
        println!("MONASTERY_BACKUP={}", backup.display());
    }
    check_files(&saved.files, &layer, &cache);
    if !installed {
        restore_documents(&backup, false).unwrap();
        assert!(saved.files.iter().all(|file| !file.path.exists()));
    }
    if let Some(output) = std::env::var_os("RISEN_NAV_PATH_EDIT_OUTPUT").map(PathBuf::from) {
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("staged-layer.lrent"), &layer).unwrap();
        fs::write(output.join("staged-cache.xnav"), &cache).unwrap();
    }
    println!(
        "Both Monastery paths: 168 layer bytes and 168 XNAV bytes match the two independent saves"
    );
}

#[test]
#[ignore = "uses mounted World and the independent navigation preview report"]
fn monastery_navpath_geometry_pairs_stage_and_restore() {
    use sha2::{Digest, Sha256};

    let game = PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_GAME").unwrap());
    let evidence = PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_EVIDENCE").unwrap());
    let report: WorldEvidence =
        serde_json::from_slice(&fs::read(evidence.join("verification.json")).unwrap()).unwrap();
    let vfs = GameVfs::open(game).unwrap();
    let layer_entry = vfs.find(PROJECTS, MONASTERY).unwrap();
    let cache_entry = vfs.find(NAVIGATION, &cache_path("world.wrl")).unwrap();
    let before_layer = vfs.read(layer_entry).unwrap();
    let before_cache = vfs.read(cache_entry).unwrap();
    let original = Lrent::read(&before_layer).unwrap();
    assert_eq!(original.write(), before_layer);
    let sandbox = fixture::ReferenceGame::new();
    let stage = sandbox.0.join("staged");
    let case = std::env::var("RISEN_NAV_PATH_EDIT_INSTALL").ok();
    let invalid = PropertyId {
        extra: 1,
        ..original.entities()[3].id
    };
    assert!(plan_monastery_path_endpoint_move(&vfs, invalid, Some(&stage)).is_err());
    let selected = [(3, "no linked exclusions"), (43, "linked exclusions")];
    assert!(
        case.as_ref()
            .is_none_or(|case| selected.iter().any(|(_, name)| case == name))
    );
    for (index, name) in selected {
        if case.as_ref().is_some_and(|case| case != name) {
            continue;
        }
        let preview = &report.reviewed_candidates[name];
        let owner = &original.entities()[index];
        assert_eq!(
            preview.path,
            format!("{} / {}", owner.id.text(), owner.id.extra)
        );
        let plan =
            plan_monastery_path_endpoint_move(&vfs, owner.id, case.is_none().then_some(&stage))
                .unwrap_or_else(|error| panic!("Monastery path {index}: {error}"));
        assert_eq!(plan.is_installed(), case.is_some());
        let [layer, cache] = plan.files() else {
            panic!("expected a paired plan")
        };
        let after_layer = layer.after.clone().unwrap();
        let after_cache = cache.after.clone().unwrap();
        assert_eq!(after_layer.len(), before_layer.len());
        let edited = Lrent::read(&after_layer).unwrap();
        let entity = &edited.entities()[index];
        assert_eq!(entity.id, owner.id);
        assert_eq!(entity.world_matrix, owner.world_matrix);
        let object = &entity.property_sets[0].object;
        let Value::Array(points) = object.typed(edited.strings(), "Point").unwrap() else {
            panic!("missing edited NavPath points")
        };
        let Value::Array(stock_points) = owner.property_sets[0]
            .object
            .typed(original.strings(), "Point")
            .unwrap()
        else {
            panic!("missing stock NavPath points")
        };
        let vector_bits = |value: &Value| match value {
            Value::Vector3(vector) => vector.map(f32::to_bits),
            _ => panic!("expected a vector"),
        };
        assert_eq!(points.len(), 2);
        assert_eq!(vector_bits(&points[0].value), preview.new_point_bits);
        assert_eq!(
            vector_bits(&points[1].value),
            vector_bits(&stock_points[1].value)
        );
        for (fields, expected) in VECTOR_FIELDS
            .into_iter()
            .zip(&preview.new_intersections_bits)
        {
            for (name, vector) in fields.into_iter().zip(expected) {
                assert_eq!(
                    vector_bits(&object.typed(edited.strings(), name).unwrap()),
                    *vector
                );
            }
        }
        assert_eq!(
            format!("{:x}", Sha256::digest(&after_cache)),
            preview.in_memory_xnav_sha256
        );
        assert_eq!(after_cache.len(), before_cache.len());
        assert_eq!(
            after_cache
                .iter()
                .zip(&before_cache)
                .filter(|(a, b)| a != b)
                .count(),
            preview.changed_bytes
        );
        let save = plan.apply().unwrap();
        let backup = save.backup.unwrap();
        if case.is_some() {
            println!("MONASTERY_BACKUP={}", backup.display());
        }
        check_files(&save.files, &after_layer, &after_cache);
        if case.is_none() {
            restore_documents(&backup, false).unwrap();
            assert!(save.files.iter().all(|file| !file.path.exists()));
        }
        if let Some(output) = std::env::var_os("RISEN_NAV_PATH_EDIT_OUTPUT").map(PathBuf::from) {
            let output = output.join(index.to_string());
            fs::create_dir_all(&output).unwrap();
            fs::write(output.join("staged-layer.lrent"), &after_layer).unwrap();
            fs::write(output.join("staged-cache.xnav"), &after_cache).unwrap();
        }
        let layer_diff = after_layer
            .iter()
            .zip(&before_layer)
            .filter(|(a, b)| a != b)
            .count();
        println!(
            "Monastery path {index}: {layer_diff} layer bytes, {} cache bytes",
            preview.changed_bytes
        );
    }
}

fn edit_fixture_layer(layer: &mut Lrent, preview: &Preview) {
    let mut strings = layer.strings().to_vec();
    let original = &layer.entities()[OWNER];
    let mut changed = original.clone();
    let [set] = changed.property_sets.as_mut_slice() else {
        panic!("expected one NavPath set");
    };
    let object = &mut set.object;
    assert_eq!(format_guid(&original.id.guid, true), GUID);
    assert_eq!(original.id.extra, 0);
    assert_eq!(original.world_matrix.map(f32::to_bits), WORLD_MATRIX);
    assert_eq!(object.class(&strings), path_cost::CLASS);
    check_navigation_schema(object, &strings).unwrap();
    let old_box = local_boundary(object, &strings).unwrap();
    assert_eq!(old_box, original.local_box);
    let Value::Array(radii) = object.typed(&strings, "Radius").unwrap() else {
        panic!("expected a path radius array");
    };
    assert_eq!(radii.len(), 2);
    assert!(
        radii
            .iter()
            .all(|radius| radius.value == Value::Float(f32::from_bits(RADIUS)))
    );
    let Value::Array(mut points) = object.typed(&strings, "Point").unwrap() else {
        panic!("expected a path point array");
    };
    assert_eq!(points.len(), 2);
    assert_eq!(
        points[0].value,
        Value::Vector3(ORIGINAL_POINT.map(f32::from_bits))
    );
    assert_eq!(
        points[1].value,
        Value::Vector3(OTHER_POINT.map(f32::from_bits))
    );
    assert_eq!(
        preview.new_point_bits,
        [
            (f32::from_bits(ORIGINAL_POINT[0]) + 25.).to_bits(),
            ORIGINAL_POINT[1],
            ORIGINAL_POINT[2]
        ]
    );
    points[0].value = Value::Vector3(preview.new_point_bits.map(f32::from_bits));
    object
        .set_typed(&mut strings, "Point", &Value::Array(points), None)
        .unwrap();
    for (side, fields) in VECTOR_FIELDS.iter().enumerate() {
        for (index, name) in fields.iter().enumerate() {
            let old = match (side, index) {
                (1, 1 | 2) => AUTHORED_B_MARGINS[index - 1],
                _ => preview.old_intersections_bits[side][index],
            };
            let new = preview.new_intersections_bits[side][index].map(f32::from_bits);
            assert_eq!(
                object.typed(&strings, name).unwrap(),
                Value::Vector3(old.map(f32::from_bits))
            );
            object
                .set_typed(&mut strings, name, &Value::Vector3(new), None)
                .unwrap();
        }
    }
    assert_eq!(strings, layer.strings());
    let local_box = local_boundary(object, &strings).unwrap();
    eprintln!(
        "NavPath local box stored={:?}, native={old_box:?}, proposed={local_box:?}",
        original.local_box
    );
    assert_eq!(local_box[3], old_box[3] + 25.);
    let world = preview_world_node_update(
        local_box,
        &original.world_matrix,
        original.world_box,
        valid_box(original.geo_box),
    )
    .unwrap();
    layer
        .context_mut()
        .unwrap()
        .replace_entity_bounds(OWNER, changed, local_box, Some(world))
        .unwrap();
}

fn mounted_zone_factor(
    vfs: &GameVfs,
    refs: &references::Index,
    registry: &registry::Index,
    world: &str,
    id: PropertyId,
) -> f32 {
    let owner = refs.require(entity_key(id)).unwrap();
    assert_eq!(
        SelectedLayer::find(registry, &owner.document)
            .unwrap()
            .world,
        world
    );
    let bytes = vfs
        .read(vfs.find(PROJECTS, &owner.document).unwrap())
        .unwrap();
    let layer = Lrent::read(&bytes).unwrap();
    refs.verify_layer(&owner.document, &layer).unwrap();
    let entity = &layer.entities()[owner.entity];
    assert_eq!(entity.id, id);
    let strings = layer.strings();
    let sets = entity
        .property_sets
        .iter()
        .filter(|set| set.object.class(strings) == "gCNavZone_PS");
    let [set] = sets.collect::<Vec<_>>()[..] else {
        panic!("expected one mounted NavZone set")
    };
    check_navigation_schema(&set.object, strings).unwrap();
    assert_eq!(set.object.body.as_ref().unwrap().class_version, set.unknown);
    let Value::Float(factor) = set.object.typed(strings, "CostFactor").unwrap() else {
        panic!("expected a mounted NavZone CostFactor")
    };
    assert!(factor.is_finite() && factor > 0.);
    factor
}

fn clear_of_circles(
    geometry: &Geometry<'_>,
    [start, end]: [[f32; 3]; 2],
    matrix: &[f32; 16],
    radius: f32,
) -> bool {
    let axes = [0, 2];
    let extent = axes
        .map(|axis| f64::from(matrix[axis]).hypot(f64::from(matrix[axis + 8])) * f64::from(radius));
    geometry.collision_circles().iter().all(|circle| {
        circle.world_offsets.len() == circle.radii.len()
            && circle
                .world_offsets
                .iter()
                .zip(&circle.radii)
                .all(|(center, radius)| {
                    center.iter().all(|value| value.is_finite())
                        && radius.is_finite()
                        && *radius >= 0.
                        && axes.into_iter().zip(extent).any(|(axis, extent)| {
                            let lower = f64::from(start[axis].min(end[axis])) - extent;
                            let upper = f64::from(start[axis].max(end[axis])) + extent;
                            let center = f64::from(center[axis]);
                            let radius = f64::from(*radius);
                            upper < center - radius || center + radius < lower
                        })
                })
    })
}

fn check_geometry_footprint(
    cache: &Complete<'_>,
    id: PropertyId,
    matrix: &[f32; 16],
    preview: &Preview,
) {
    path_cost::check_path_grid(&cache.grid, id).unwrap();
    let mut registered = Vec::new();
    for (x, column) in cache.grid.columns().iter().enumerate() {
        for (z, cell) in column.iter().enumerate() {
            if cell.paths.iter().any(|proxy| proxy.id == Some(id)) {
                registered.push([x, z]);
            }
        }
    }
    assert_eq!(registered, preview.cells);
    let geometry = cache.grid.geometry().unwrap();
    assert!(geometry.negative_zones().is_empty());
    let radius = f32::from_bits(RADIUS);
    let radii = [radius; 2];
    for first in [ORIGINAL_POINT, preview.new_point_bits] {
        let points =
            [first, OTHER_POINT].map(|point| project_point(point.map(f32::from_bits), matrix));
        assert_eq!(cache.grid.path_cells(points, radii).unwrap(), registered);
        assert!(clear_of_circles(&geometry, points, matrix, radius));
    }
    let mut far = ORIGINAL_POINT.map(f32::from_bits);
    far[0] += 25000.;
    let points = [far, OTHER_POINT.map(f32::from_bits)].map(|point| project_point(point, matrix));
    assert_ne!(cache.grid.path_cells(points, radii).unwrap(), registered);
    let blocker = geometry
        .collision_circles()
        .iter()
        .find_map(|circle| circle.world_offsets.first())
        .unwrap();
    assert!(!clear_of_circles(&geometry, [*blocker; 2], matrix, radius));
}

fn edit_fixture_cache(
    bytes: &[u8],
    original_layer: &Lrent,
    preview: &Preview,
    zone_factor: impl Fn(PropertyId) -> f32,
) -> Vec<u8> {
    let mut archive = Archive::read(bytes).unwrap();
    let cache = complete(&archive).unwrap();
    let original = &original_layer.entities()[OWNER];
    let object = &original.property_sets[0].object;
    let strings = original_layer.strings();
    let schema = check_navigation_schema(object, strings).unwrap();
    let endpoints = [0, 1].map(|side| {
        path_cost::endpoint(object, strings, &schema.values, side)
            .unwrap()
            .0
    });
    let id = original.id;
    let path = path_cost::cached_path(&cache.paths, id).unwrap();
    assert_eq!(path.nav_test_result, 0);
    let topology_index = cache
        .paths
        .paths()
        .iter()
        .position(|row| std::ptr::eq(row, path))
        .unwrap();
    check_geometry_footprint(&cache, id, &original.world_matrix, preview);
    let nodes = path_cost::check_path_endpoints(&cache.graph, id, endpoints).unwrap();
    assert_eq!(
        nodes,
        preview.node_positions.each_ref().map(|node| node.index)
    );
    let old_intersections = [&path.zone_a, &path.zone_b];
    let new_intersections = preview.new_intersections_bits.map(|vectors| {
        let [center, margin1, margin2] = vectors.map(|point| point.map(f32::from_bits));
        PathIntersection {
            center,
            margin1,
            margin2,
        }
    });
    let mut positions = BTreeMap::new();
    for (side, node) in nodes.into_iter().enumerate() {
        let old = old_intersections[side];
        assert_eq!(
            [old.center, old.margin1, old.margin2].map(|point| point.map(f32::to_bits)),
            preview.old_intersections_bits[side],
        );
        let old_position = cache.graph.nodes()[node].position;
        assert_eq!(
            old_position.map(f32::to_bits),
            preview.node_positions[side].before
        );
        assert!(matches_projection(
            old.center,
            &original.world_matrix,
            old_position
        ));
        let new_position = project_point(new_intersections[side].center, &original.world_matrix);
        assert_eq!(
            new_position.map(f32::to_bits),
            preview.node_positions[side].after
        );
        positions.insert(node, new_position);
    }

    assert_ne!(endpoints[0], endpoints[1]);
    let Value::Float(path_factor) = object.typed(strings, "CostFactor").unwrap() else {
        panic!("expected a mounted NavPath CostFactor")
    };
    assert!(path_factor.is_finite() && path_factor > 0.);
    let next = OTHER_POINT.map(f32::from_bits);
    let old_cost = distance(ORIGINAL_POINT.map(f32::from_bits), next) * path_factor;
    let new_cost = distance(preview.new_point_bits.map(f32::from_bits), next) * path_factor;
    assert!(old_cost.is_finite() && new_cost.is_finite());
    let [a, b] = nodes;
    let mut weights = BTreeMap::from([
        (
            path_cost::edge(&cache.graph, a, b, old_cost).unwrap(),
            new_cost,
        ),
        (
            path_cost::edge(&cache.graph, b, a, old_cost).unwrap(),
            new_cost,
        ),
    ]);
    for (source, row) in cache.graph.adjacency().iter().enumerate() {
        for edge in row.iter().filter(|edge| edge.through_path) {
            let target = edge.target as usize;
            if nodes.contains(&source) || nodes.contains(&target) {
                assert!((source, target) == (a, b) || (source, target) == (b, a));
            }
        }
    }
    for zone in endpoints {
        let members = zone_cost::zone_nodes(&cache, zone).unwrap();
        let factor = zone_factor(zone);
        let (zone_weights, _) = zone_cost::zone_edges_with_positions(
            &cache.graph,
            &members,
            factor,
            factor,
            &positions,
        )
        .unwrap();
        weights.extend(zone_weights);
    }
    let changed: BTreeMap<_, _> = weights
        .iter()
        .filter_map(|(&(from, slot), cost)| {
            let edge = &cache.graph.adjacency()[from][slot];
            let (before, after) = (edge.cost.to_bits(), cost.to_bits());
            (before != after).then_some((
                (from, edge.target as usize, edge.through_path),
                (before, after),
            ))
        })
        .collect();
    assert_eq!(
        changed,
        preview
            .edge_weights
            .iter()
            .map(|edge| {
                (
                    (edge.source, edge.target, edge.through_path),
                    (edge.before, edge.after),
                )
            })
            .collect()
    );

    let graph_offset = cache.graph_offset;
    let graph = cache.graph.with_transitions(&positions, &weights);
    let original_topology = cache.paths.reconstructed_graph();
    let topology = cache
        .paths
        .with_intersections(Some((topology_index, &new_intersections)));
    let topology_offset = archive.body.len() - original_topology.len();
    assert_eq!(original_topology, archive.body[topology_offset..]);
    assert_eq!(topology.len(), original_topology.len());
    archive.body.truncate(topology_offset);
    archive
        .body
        .extend_from_slice(&topology[..graph_offset - topology_offset]);
    archive.body.extend(graph);
    let after = archive.write();
    super::validate_complete(&after).unwrap();
    let updated = complete(&archive).unwrap();
    assert_eq!(
        path_cost::check_path_endpoints(&updated.graph, id, endpoints).unwrap(),
        nodes
    );
    let path = path_cost::cached_path(&updated.paths, id).unwrap();
    for (index, (node, intersection)) in nodes
        .into_iter()
        .zip([&path.zone_a, &path.zone_b])
        .enumerate()
    {
        let position = updated.graph.nodes()[node].position;
        assert_eq!(
            position.map(f32::to_bits),
            preview.node_positions[index].after
        );
        assert!(matches_projection(
            intersection.center,
            &original.world_matrix,
            position
        ));
        assert_eq!(
            [
                intersection.center,
                intersection.margin1,
                intersection.margin2
            ]
            .map(|p| p.map(f32::to_bits)),
            preview.new_intersections_bits[index],
        );
    }
    for change in &preview.edge_weights {
        let edge = updated.graph.adjacency()[change.source]
            .iter()
            .find(|edge| {
                edge.target as usize == change.target && edge.through_path == change.through_path
            })
            .unwrap();
        assert_eq!(edge.cost.to_bits(), change.after);
    }
    assert_eq!(bytes.len(), after.len());
    assert_eq!(
        bytes
            .iter()
            .zip(&after)
            .filter(|(old, new)| old != new)
            .count(),
        preview.changed_bytes
    );
    after
}

fn check_files(files: &[FileChange], layer: &[u8], cache: &[u8]) {
    assert_eq!(files.len(), 2);
    assert_eq!(fs::read(&files[0].path).unwrap(), layer);
    assert_eq!(fs::read(&files[1].path).unwrap(), cache);
    let readback = Lrent::read(layer).unwrap();
    assert_eq!(readback.write(), layer);
    super::validate_complete(cache).unwrap();
}

fn report_path_consumers(bytes: &[u8], refs: &references::Index, selected: PropertyId) {
    let archive = Archive::read(bytes).unwrap();
    let cache = complete(&archive).unwrap();
    let geometry = cache.grid.geometry().unwrap();
    let clusters = cache.zones.circle_clusters().unwrap();
    let interactions = cache.paths.interaction_bindings().unwrap();
    let mut paths_with_consumers = [0; 4];
    for path in cache.paths.paths() {
        let id = path.entity.id.unwrap();
        let incoming = refs.incoming(entity_key(id)).count();
        let bindings = interactions
            .bindings()
            .iter()
            .filter(|row| has_guid(row.area.id, id))
            .count();
        let circles = geometry
            .collision_circles()
            .iter()
            .filter(|row| row.zone_ids.iter().any(|area| area.guid == id.guid))
            .count();
        let groups = clusters
            .records()
            .iter()
            .flat_map(|row| &row.groups)
            .filter(|group| group.area_id.guid == id.guid)
            .count();
        for (count, found) in paths_with_consumers
            .iter_mut()
            .zip([incoming, bindings, circles, groups])
        {
            *count += usize::from(found > 0);
        }
        if id == selected {
            eprintln!(
                "Fixture: {incoming} mounted incoming GUID references, {bindings} cached Interaction rows, {circles} cached circle associations, {groups} cached circle cluster groups"
            );
            for row in interactions
                .bindings()
                .iter()
                .filter(|row| row.area.id == Some(id))
            {
                assert!(row.area_is_path());
                let peer = row.interaction.id.unwrap();
                let key = entity_key(peer);
                let owner = refs.require(key).unwrap();
                assert_eq!(refs.layer_owner_id(key).unwrap(), peer);
                let matrix = refs.owner_layer_world_matrix(key).unwrap();
                eprintln!(
                    "Fixture Interaction: {} / {} in {}#{} ({}), world position {:?}",
                    format_guid(&peer.guid, true),
                    peer.extra,
                    owner.document,
                    owner.entity,
                    owner.name,
                    &matrix[12..15]
                );
            }
        }
    }
    let [incoming, bindings, circles, groups] = paths_with_consumers;
    eprintln!(
        "Testlevel: {incoming} paths with incoming GUIDs, {bindings} with Interaction rows, {circles} with circle associations, {groups} with circle cluster groups, out of {} cached paths",
        cache.paths.paths().len()
    );
}

fn replay_crossings(world: &str, bytes: &[u8], refs: &references::Index, expected: [usize; 5]) {
    let archive = Archive::read(bytes).unwrap();
    let cache = complete(&archive).unwrap();
    let geometry = cache.grid.geometry().unwrap();
    let mut checked = 0;
    let mut different_zone_ids = 0;
    let mut exclusion_checks = [0; 3];
    for record in cache.paths.paths() {
        let id = record.entity.id.unwrap();
        let owner = refs.require(entity_key(id)).unwrap();
        let layer = refs.layer_baseline(&owner.document).unwrap();
        let entity = &layer.entities()[owner.entity];
        assert_eq!(entity.id, id);
        let set = entity
            .property_sets
            .iter()
            .find(|set| set.object.class(layer.strings()) == path_cost::CLASS)
            .unwrap();
        let object = &set.object;
        let strings = layer.strings();
        let schema = check_navigation_schema(object, strings).unwrap();
        let Value::Array(points) = object.typed(strings, "Point").unwrap() else {
            panic!("expected path points for {id:?}");
        };
        let radii = path_radii(object, strings).unwrap();
        assert!(points.len() >= 2);
        assert_eq!(points.len(), radii.len());
        let last = points.len() - 1;
        let nodes = path_cost::path_nodes(&cache.graph, id).unwrap();
        let zone_ids = nodes.map(|node| cache.graph.nodes()[node].zone.id.unwrap());
        assert_eq!(
            path_cost::check_path_endpoints(&cache.graph, id, zone_ids).unwrap(),
            nodes
        );
        for (side, (indices, cached)) in
            [([0, 1], &record.zone_a), ([last, last - 1], &record.zone_b)]
                .into_iter()
                .enumerate()
        {
            let zone_id = zone_ids[side];
            let authored_zone = path_cost::endpoint(object, strings, &schema.values, side)
                .ok()
                .map(|(zone, _)| zone);
            different_zone_ids += usize::from(authored_zone != Some(zone_id));
            let zone = load_zone(refs, &cache.zones, &geometry, zone_id).unwrap();
            let local = indices.map(|index| match points[index].value {
                Value::Vector3(point) => point,
                _ => panic!("expected a path point vector"),
            });
            let local_radii = indices.map(|index| radii[index]);
            let actual = zone
                .crossing
                .intersection(local, local_radii, &entity.world_matrix)
                .unwrap_or_else(|error| panic!("{world} {id:?} side {side}: {error}"));
            let counts = zone
                .crossing
                .exclusion_checks(local, local_radii, &entity.world_matrix);
            for (total, count) in exclusion_checks.iter_mut().zip(counts) {
                *total += count;
            }
            let bits = |vectors: [[f32; 3]; 3]| vectors.map(|point| point.map(f32::to_bits));
            assert_eq!(
                bits(actual.vectors()),
                bits(cached.vectors()),
                "{world} {id:?} side {side}"
            );
            checked += 3;
        }
    }
    let [cylinders, candidates, contours] = exclusion_checks;
    assert_eq!(
        [checked, different_zone_ids, cylinders, candidates, contours],
        expected
    );
    eprintln!(
        "{world}: {checked} exact vectors, {different_zone_ids} authored zone ID differences"
    );
    eprintln!(
        "{world}: {cylinders} cylinder checks, {candidates} candidates, {contours} contour results"
    );
}

#[test]
#[ignore = "uses the mounted navigation caches and Testlevel paired preview evidence"]
fn testlevel_navpath_geometry_pair_stages_and_restores() {
    let game = PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_GAME").unwrap());
    let evidence = PathBuf::from(std::env::var_os("RISEN_NAV_PATH_EDIT_EVIDENCE").unwrap());
    let report: Evidence =
        serde_json::from_slice(&fs::read(evidence.join("verification.json")).unwrap()).unwrap();
    let preview = report.preview;
    assert_eq!(preview.path, format!("{GUID} / 0"));
    assert_eq!(preview.local_delta_cm, [25., 0., 0.]);
    assert_eq!(preview.changed_bytes, 83);
    let vfs = GameVfs::open(game).unwrap();
    let layer_entry = vfs.find(PROJECTS, LAYER).unwrap();
    let before_layer = vfs.read(layer_entry).unwrap();
    let original = Lrent::read(&before_layer).unwrap();
    assert_eq!(original.write(), before_layer);
    let source = layer_entry.path.to_ascii_lowercase();
    let mut layer = original.clone();
    edit_fixture_layer(&mut layer, &preview);
    let after_layer = layer.write();
    let refs = references::Index::from_vfs(&vfs, PROJECTS).unwrap();
    refs.verify_layer(&source, &original).unwrap();
    let key = entity_key(original.entities()[OWNER].id);
    let owner = refs.require(key).unwrap();
    assert_eq!(owner.document, source);
    assert_eq!(owner.entity, OWNER);
    assert!(matches!(
        refs.authored_template_chain(key).unwrap().end,
        TemplateChainEnd::Direct(_)
    ));
    let registry = registry::Index::from_vfs(&vfs).unwrap();
    let selected = SelectedLayer::find(&registry, &source).unwrap();
    let cache_entry = vfs.find(NAVIGATION, &cache_path(&selected.world)).unwrap();
    let before_cache = vfs.read(cache_entry).unwrap();
    report_path_consumers(&before_cache, &refs, original.entities()[OWNER].id);
    replay_crossings("Testlevel", &before_cache, &refs, [96, 0, 0, 0, 0]);
    let world_entry = vfs.find(NAVIGATION, &cache_path("world.wrl")).unwrap();
    let world_cache = vfs.read(world_entry).unwrap();
    replay_crossings("World", &world_cache, &refs, [7128, 2, 1482, 50, 47]);
    let after_cache = edit_fixture_cache(&before_cache, &original, &preview, |id| {
        mounted_zone_factor(&vfs, &refs, &registry, &selected.world, id)
    });
    let sandbox = fixture::ReferenceGame::new();
    let stage = sandbox.0.join("staged");
    drop(refs);
    drop(registry);
    let plan = plan_testlevel_path_endpoint_move(&vfs, Some(&stage)).unwrap();
    assert_eq!(plan.files().len(), 2);
    assert!(!plan.is_installed());
    let staged = plan.apply().unwrap();
    check_files(&staged.files, &after_layer, &after_cache);
    restore_documents(&staged.backup.unwrap(), false).unwrap();
    assert!(staged.files.iter().all(|file| !file.path.exists()));

    fs::write(
        sandbox.0.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/compiled/navigation\n",
    ).unwrap();
    let layer_path = fixture::write(&sandbox, LAYER, &before_layer);
    let cache_path = fixture::write(&sandbox, &cache_entry.path, &before_cache);
    let plan = || {
        let vfs = GameVfs::open(&sandbox.0).unwrap();
        let layer =
            Target::mounted(&vfs, vfs.find(PROJECTS, LAYER).unwrap(), &before_layer).unwrap();
        let cache = Target::mounted(
            &vfs,
            vfs.find(NAVIGATION, &cache_entry.path).unwrap(),
            &before_cache,
        )
        .unwrap();
        Plan::navigation_pair(
            (&layer, after_layer.clone()),
            (&cache, after_cache.clone()),
            None,
        )
        .unwrap()
    };
    let check_originals = || {
        assert_eq!(fs::read(&layer_path).unwrap(), before_layer);
        assert_eq!(fs::read(&cache_path).unwrap(), before_cache);
    };
    let stale = plan();
    fs::write(&cache_path, &after_cache).unwrap();
    assert!(
        stale
            .apply()
            .unwrap_err()
            .to_string()
            .contains("document changed")
    );
    assert_eq!(fs::read(&layer_path).unwrap(), before_layer);
    assert_eq!(fs::read(&cache_path).unwrap(), after_cache);
    fs::write(&cache_path, &before_cache).unwrap();
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        for path in [&layer_path, &cache_path] {
            let locked = fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .open(path)
                .unwrap();
            let error = plan().apply().unwrap_err().to_string();
            assert!(error.contains("rollback failures: []"), "{error}");
            check_originals();
            drop(locked);
        }
    }
    let installed = plan().apply().unwrap();
    check_files(&installed.files, &after_layer, &after_cache);
    let backup = installed.backup.unwrap();
    let mut later = Archive::read(&after_cache).unwrap();
    let date_start = super::SIGNATURE.len() + 2 * size_of::<u32>();
    later.body[date_start] ^= 1;
    let later = later.write();
    super::validate_complete(&later).unwrap();
    fs::write(&cache_path, &later).unwrap();
    assert!(restore_documents(&backup, false).is_err());
    assert_eq!(fs::read(&layer_path).unwrap(), after_layer);
    assert_eq!(fs::read(&cache_path).unwrap(), later);
    fs::write(&cache_path, &after_cache).unwrap();
    restore_documents(&backup, false).unwrap();
    check_originals();

    fs::write(&cache_path, &later).unwrap();
    let altered = GameVfs::open(&sandbox.0).unwrap();
    let refusal = match plan_testlevel_path_endpoint_move(&altered, Some(&stage)) {
        Ok(_) => panic!("reviewed planner accepted a changed cache"),
        Err(error) => error,
    };
    assert!(refusal.to_string().contains("stock Testlevel XNAV"));
    assert_eq!(fs::read(&layer_path).unwrap(), before_layer);
    assert_eq!(fs::read(&cache_path).unwrap(), later);
    assert!(staged.files.iter().all(|file| !file.path.exists()));
    fs::write(&cache_path, &before_cache).unwrap();

    let fresh = GameVfs::open(&vfs.root).unwrap();
    assert_eq!(
        fresh.read(fresh.find(PROJECTS, LAYER).unwrap()).unwrap(),
        before_layer
    );
    assert_eq!(
        fresh
            .read(fresh.find(NAVIGATION, &cache_entry.path).unwrap())
            .unwrap(),
        before_cache
    );
    if let Some(output) = std::env::var_os("RISEN_NAV_PATH_EDIT_OUTPUT").map(PathBuf::from) {
        fs::create_dir_all(&output).unwrap();
        fs::write(output.join("before-layer.lrent"), &before_layer).unwrap();
        fs::write(output.join("staged-layer.lrent"), &after_layer).unwrap();
        fs::write(output.join("staged-cache.xnav"), &after_cache).unwrap();
    }
}
