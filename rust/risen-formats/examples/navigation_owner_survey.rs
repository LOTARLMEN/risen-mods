//! Read-only navigation owners/creators/world registrations, references and compiled-cache headers.
#[path = "navigation_owner_survey/aizone.rs"]
mod aizone;
#[path = "navigation_owner_survey/aizone_group.rs"]
mod aizone_group;
#[path = "navigation_owner_survey/aizone_security.rs"]
mod aizone_security;
#[path = "navigation_owner_survey/anchor_membership.rs"]
mod anchor_membership;
#[path = "navigation_owner_survey/area_graph.rs"]
mod area_graph;
#[path = "navigation_owner_survey/area_graph_inputs.rs"]
mod area_graph_inputs;
#[path = "navigation_owner_survey/arena_status.rs"]
mod arena_status;
#[path = "census/mod.rs"]
mod census;
#[path = "navigation_owner_survey/circle_areas.rs"]
mod circle_areas;
#[path = "navigation_owner_survey/circle_clusters.rs"]
mod circle_clusters;
#[path = "navigation_owner_survey/circle_obstacles.rs"]
mod circle_obstacles;
#[path = "navigation_owner_survey/circle_shapes.rs"]
mod circle_shapes;
#[path = "navigation_owner_survey/dynamic_circle.rs"]
mod dynamic_circle;
#[path = "navigation_owner_survey/free_points.rs"]
mod free_points;
#[path = "navigation_owner_survey/geometry.rs"]
mod geometry;
#[path = "navigation_owner_survey/guide_walk.rs"]
mod guide_walk;
#[path = "navigation_owner_survey/helper_test_results.rs"]
mod helper_test_results;
#[path = "navigation_owner_survey/interaction_bindings.rs"]
mod interaction_bindings;
#[path = "navigation_owner_survey/label_presence.rs"]
mod label_presence;
#[path = "navigation_owner_survey/last_usable_position.rs"]
mod last_usable_position;
#[path = "navigation_owner_survey/nav_helper_links.rs"]
mod nav_helper_links;
#[path = "navigation_owner_survey/nav_path_geometry.rs"]
mod nav_path_geometry;
#[path = "navigation_owner_survey/nav_zone_geometry.rs"]
mod nav_zone_geometry;
#[path = "navigation_owner_survey/negative_zones.rs"]
mod negative_zones;
#[path = "navigation_owner_survey/offset_pairs.rs"]
mod offset_pairs;
#[path = "navigation_owner_survey/path_target_flag.rs"]
mod path_target_flag;
#[path = "navigation_owner_survey/path_topology.rs"]
mod path_topology;
#[path = "navigation_owner_survey/preferred_paths.rs"]
mod preferred_paths;
#[path = "navigation_owner_survey/routines.rs"]
mod routines;
#[path = "navigation_owner_survey/start_position.rs"]
mod start_position;
#[path = "navigation_owner_survey/state_proxies.rs"]
mod state_proxies;
#[path = "navigation_owner_survey/trail_state.rs"]
mod trail_state;
#[path = "navigation_owner_survey/water_callbacks.rs"]
mod water_callbacks;
#[path = "navigation_owner_survey/zone_topology.rs"]
mod zone_topology;
use census::Document;
use risen_formats::{
    archive::Archive,
    lrent::Creator,
    property_sets::navigation::{self, CLASSES},
    references::{self, Key, Namespace, Resolution},
    registry,
    value::Value,
    vfs::GameVfs,
    xnav,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Class {
    sets: usize,
    kinds: Counts,
    signatures: Counts,
    owners: Counts,
    creators: Counts,
    worlds: Counts,
    array_shapes: Counts,
    dates: Counts,
    references: Counts,
    missing_runtime_tolerated: Counts,
    resolved_target_signatures: Counts,
    samples: BTreeMap<String, String>,
}
#[derive(Serialize)]
struct Cache {
    path: String,
    bytes: usize,
    prefix_hex: String,
    prefix_ascii: String,
    archive_version: u16,
    table_version: u8,
    strings: usize,
    body_signature: String,
    native_version: u32,
    header_word: u32,
    date_hex: String,
    list_counts: Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    grid: Option<GridReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    geometry: Option<geometry::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zone_topology: Option<zone_topology::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    circle_clusters: Option<circle_clusters::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path_topology: Option<path_topology::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interaction_bindings: Option<interaction_bindings::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    helper_test_results: Option<helper_test_results::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area_graph: Option<area_graph::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    area_graph_inputs: Option<area_graph_inputs::Report>,
}

#[derive(PartialEq, PartialOrd)]
enum CacheDetail {
    Header,
    Grid,
    Geometry,
    ZoneTopology,
    CircleClusters,
    PathTopology,
    InteractionBindings,
    HelperTestResults,
    AreaGraph,
    AreaGraphInputs,
    PathCostPreview,
    ZoneCostPreview,
}

#[derive(Serialize)]
struct GridReport {
    columns: usize,
    rows_per_column: Vec<usize>,
    parameters: [f32; 6],
    inspected_body_bytes: usize,
    remaining_graph_bytes: usize,
    cell_center_checks: usize,
    zones: GridList,
    paths: GridList,
}

#[derive(Default, Serialize)]
struct GridList {
    proxies: usize,
    populated_cells: usize,
    distinct_ids: usize,
    within_cell_duplicates: usize,
    resolutions: Counts,
    selected_owners_outside_grid: Vec<String>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    reference_gaps: usize,
    registry_gaps: usize,
    classes: BTreeMap<String, Class>,
    world_set_counts: BTreeMap<String, Counts>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    world_dates: BTreeMap<String, BTreeMap<String, WorldDates>>,
    caches: Vec<Cache>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path_target_flag: Option<path_target_flag::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label_presence: Option<label_presence::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nav_helper_links: Option<nav_helper_links::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset_pairs: Option<offset_pairs::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    circle_obstacles: Option<circle_obstacles::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aizone_group: Option<aizone_group::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    aizone_security: Option<aizone_security::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    arena_status: Option<arena_status::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor_membership: Option<anchor_membership::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    routines: Option<routines::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_proxies: Option<state_proxies::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    water_callbacks: Option<water_callbacks::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trail_state: Option<trail_state::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guide_walk: Option<guide_walk::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_position: Option<start_position::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_usable_position: Option<last_usable_position::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dynamic_circle: Option<dynamic_circle::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    free_points: Option<free_points::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    negative_zones: Option<negative_zones::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preferred_paths: Option<preferred_paths::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nav_path_geometry: Option<nav_path_geometry::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nav_zone_geometry: Option<nav_zone_geometry::Report>,
}

#[derive(Default, Serialize)]
struct WorldDates {
    dates: Counts,
    latest_sample: Option<String>,
    #[serde(skip)]
    latest: u64,
}
fn bump(c: &mut Counts, key: impl Into<String>) {
    *c.entry(key.into()).or_default() += 1;
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn grid_report(
    grid: &xnav::Grid<'_>,
    body_bytes: usize,
    refs: &references::Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> GridReport {
    let selected = |node: &references::Node| {
        worlds
            .get(&node.document)
            .is_some_and(|memberships| memberships.contains(world))
    };
    let list = |class: &str, cell_refs: fn(&xnav::Cell) -> &[risen_formats::lrent::EntityProxy]| {
        let mut result = GridList::default();
        let mut ids = BTreeSet::new();
        for cell in grid.columns().iter().flatten() {
            let proxies = cell_refs(cell);
            result.populated_cells += usize::from(!proxies.is_empty());
            result.proxies += proxies.len();
            let mut cell_ids = BTreeSet::new();
            for proxy in proxies {
                let Some(id) = proxy.id else {
                    bump(&mut result.resolutions, "empty proxy");
                    continue;
                };
                ids.insert(id.guid);
                result.within_cell_duplicates += usize::from(!cell_ids.insert(id.guid));
                let status = match refs.resolve(Key {
                    namespace: Namespace::Entity,
                    guid: id.guid,
                }) {
                    Resolution::Missing => "missing target",
                    Resolution::Ambiguous(_) => "ambiguous target",
                    Resolution::Unique(node) if !node.classes.iter().any(|p| p == class) => {
                        "wrong class"
                    }
                    Resolution::Unique(node) if selected(node) => "selected world owner",
                    Resolution::Unique(_) => "owner outside selected world",
                };
                bump(&mut result.resolutions, status);
            }
        }
        result.distinct_ids = ids.len();
        result.selected_owners_outside_grid = refs
            .nodes()
            .filter(|n| {
                selected(n) && n.classes.iter().any(|p| p == class) && !ids.contains(&n.key.guid)
            })
            .map(|n| format!("{}#{} {}", n.document, n.entity, n.name))
            .collect();
        result.selected_owners_outside_grid.sort();
        result
    };
    let [min_x, _, min_z, _, width_x, width_z] = grid.parameters();
    let mut cell_center_checks = 0;
    for (x, column) in grid.columns().iter().enumerate() {
        for z in 0..column.len() {
            let position = [
                min_x + (x as f32 + 0.5) * width_x,
                min_z + (z as f32 + 0.5) * width_z,
            ];
            assert_eq!(
                grid.cell_at(position).map(|(indices, _)| indices),
                Some([x, z])
            );
            cell_center_checks += 1;
        }
    }
    GridReport {
        columns: grid.columns().len(),
        rows_per_column: grid.columns().iter().map(Vec::len).collect(),
        parameters: grid.parameters(),
        inspected_body_bytes: body_bytes - grid.remaining_graph().len(),
        remaining_graph_bytes: grid.remaining_graph().len(),
        cell_center_checks,
        zones: list("gCNavZone_PS", |c| &c.zones),
        paths: list("gCNavPath_PS", |c| &c.paths),
    }
}

fn cache_report(
    path: &str,
    bytes: &[u8],
    detail: &CacheDetail,
    refs: &references::Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    docs: &[(String, Document)],
    vfs: &GameVfs,
) -> Result<Cache, Box<dyn std::error::Error>> {
    let archive = Archive::read(bytes)?;
    let grid = xnav::Grid::read(&archive)?;
    assert_eq!(grid.reconstructed_body(), archive.body);
    assert_eq!(archive.write(), bytes);
    let header = grid.header();
    let list_counts = xnav::LIST_CLASSES
        .into_iter()
        .zip(header.registered_counts)
        .map(|(class, count)| (class.into(), count as usize))
        .collect();
    let prefix = &bytes[..bytes.len().min(64)];
    let mut cache = Cache {
        path: path.to_owned(),
        bytes: bytes.len(),
        prefix_hex: hex(prefix),
        prefix_ascii: prefix[..prefix.len().min(11)]
            .iter()
            .map(|&b| if b.is_ascii_graphic() { b as char } else { '.' })
            .collect(),
        archive_version: archive.version,
        table_version: archive.table_version,
        strings: archive.strings.len(),
        body_signature: xnav::SIGNATURE.to_owned(),
        native_version: header.version,
        header_word: header.reserved,
        date_hex: hex(&header.date),
        list_counts,
        grid: None,
        geometry: None,
        zone_topology: None,
        circle_clusters: None,
        path_topology: None,
        interaction_bindings: None,
        helper_test_results: None,
        area_graph: None,
        area_graph_inputs: None,
    };
    if *detail < CacheDetail::Grid {
        return Ok(cache);
    }
    let world = cache_world(path)?;
    cache.grid = Some(grid_report(&grid, archive.body.len(), refs, &world, worlds));
    if *detail < CacheDetail::Geometry {
        return Ok(cache);
    }
    let geometry = grid.geometry()?;
    assert_eq!(geometry.reconstructed_graph(), grid.remaining_graph());
    cache.geometry = Some(geometry::report(
        &geometry, &grid, refs, &world, worlds, docs, vfs,
    )?);
    if *detail < CacheDetail::ZoneTopology {
        return Ok(cache);
    }
    let topology = geometry.zone_topology()?;
    assert_eq!(topology.reconstructed_graph(), geometry.remaining_graph());
    cache.zone_topology = Some(zone_topology::report(
        &topology, &geometry, &grid, refs, &world, worlds, docs,
    )?);
    if *detail < CacheDetail::CircleClusters {
        return Ok(cache);
    }
    let clusters = topology.circle_clusters()?;
    assert_eq!(clusters.reconstructed_graph(), topology.remaining_graph());
    cache.circle_clusters = Some(circle_clusters::report(
        &clusters, &geometry, &topology, refs,
    ));
    if *detail < CacheDetail::PathTopology {
        return Ok(cache);
    }
    let paths = clusters.path_topology()?;
    assert_eq!(paths.reconstructed_graph(), clusters.remaining_graph());
    cache.path_topology = Some(path_topology::report(
        &paths, &clusters, &grid, refs, &world, worlds, docs,
    )?);
    if *detail < CacheDetail::InteractionBindings {
        return Ok(cache);
    }
    let bindings = paths.interaction_bindings()?;
    assert_eq!(bindings.reconstructed_graph(), paths.remaining_graph());
    cache.interaction_bindings = Some(interaction_bindings::report(
        &bindings,
        &paths,
        &grid,
        &archive.strings,
        refs,
        &world,
        worlds,
    ));
    if *detail < CacheDetail::HelperTestResults {
        return Ok(cache);
    }
    let helper_results = bindings.helper_test_results()?;
    assert_eq!(
        helper_results.reconstructed_graph(),
        bindings.remaining_graph()
    );
    cache.helper_test_results = Some(helper_test_results::report(
        &helper_results,
        bindings.remaining_graph().len(),
        refs,
        &world,
        worlds,
        docs,
    )?);
    if *detail < CacheDetail::AreaGraph {
        return Ok(cache);
    }
    let graph = helper_results.area_graph()?;
    assert_eq!(
        graph.reconstructed_graph(),
        helper_results.remaining_graph()
    );
    cache.area_graph = Some(area_graph::report(&graph, &grid, refs, &world, worlds));
    if *detail < CacheDetail::AreaGraphInputs {
        return Ok(cache);
    }
    let mut inputs = area_graph_inputs::report(&graph, &paths, refs, docs)?;
    if *detail == CacheDetail::PathCostPreview {
        inputs.path_cost_preview = Some(area_graph_inputs::path_cost_preview::report(
            &archive,
            helper_results.remaining_graph(),
            &graph,
            &paths,
            &inputs,
            refs,
            &world,
            worlds,
        )?);
    }
    if *detail == CacheDetail::ZoneCostPreview {
        inputs.zone_cost_preview = Some(area_graph_inputs::zone_cost_preview::report(
            area_graph_inputs::zone_cost_preview::Context {
                archive: &archive,
                graph_bytes: helper_results.remaining_graph(),
                graph: &graph,
                grid: &grid,
                topology: &topology,
                refs,
                world: &world,
                worlds,
            },
            &inputs,
        )?);
    }
    cache.area_graph_inputs = Some(inputs);
    Ok(cache)
}

fn cache_world(path: &str) -> Result<String, &'static str> {
    let basename = path.rsplit('/').next().unwrap().to_ascii_lowercase();
    let name = basename
        .strip_prefix("compiled_navigation_")
        .and_then(|name| name.strip_suffix(".xnav"))
        .ok_or("unexpected compiled navigation name")?;
    Ok(format!(
        "data/common/projects/{name}/{name}.wrl/selectedtrue"
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("navigation_owner_survey GAME [--grid|--geometry|--zone-topology|--nav-zone-geometry|--negative-zones|--preferred-paths|--circle-clusters|--circle-obstacles|--circle-shapes|--circle-areas|--path-topology|--nav-path-geometry|--interaction-bindings|--helper-test-results|--free-point-results|--area-graph|--area-graph-inputs|--path-cost-preview|--zone-cost-preview|--path-target-flag|--label-presence|--label-removal-preview|--story-markers|--nav-helper-links|--offset-pairs|--aizone-group|--aizone-security|--arena-status|--anchor-membership|--anchor-values|--anchor-type|--cache-freshness|--routines SAVE_DIRECTORY|--state-proxies SAVE_DIRECTORY|--water-callbacks|--trail-state SAVE_DIRECTORY|--guide-walk SAVE_DIRECTORY|--start-position SAVE_DIRECTORY|--last-usable-position SAVE_DIRECTORY|--dynamic-circle SAVE_DIRECTORY]")?;
    let mode = args.next();
    let saves = if matches!(
        mode.as_deref(),
        Some(
            "--routines"
                | "--state-proxies"
                | "--trail-state"
                | "--guide-walk"
                | "--start-position"
                | "--last-usable-position"
                | "--dynamic-circle"
        )
    ) {
        Some(args.next().ok_or("a SAVE_DIRECTORY is required")?)
    } else {
        None
    };
    if args.next().is_some() {
        return Err("unknown navigation owner survey option".into());
    }
    let detail = match mode.as_deref() {
        None
        | Some(
            "--cache-freshness"
            | "--path-target-flag"
            | "--label-presence"
            | "--label-removal-preview"
            | "--story-markers"
            | "--nav-helper-links"
            | "--offset-pairs"
            | "--circle-obstacles"
            | "--circle-shapes"
            | "--circle-areas"
            | "--aizone-group"
            | "--aizone-security"
            | "--arena-status"
            | "--anchor-membership"
            | "--anchor-values"
            | "--anchor-type"
            | "--routines"
            | "--state-proxies"
            | "--water-callbacks"
            | "--trail-state"
            | "--guide-walk"
            | "--start-position"
            | "--last-usable-position"
            | "--dynamic-circle",
        ) => CacheDetail::Header,
        Some("--grid") => CacheDetail::Grid,
        Some("--geometry") => CacheDetail::Geometry,
        Some("--zone-topology" | "--negative-zones" | "--preferred-paths") => {
            CacheDetail::ZoneTopology
        }
        Some("--circle-clusters") => CacheDetail::CircleClusters,
        Some("--path-topology") => CacheDetail::PathTopology,
        Some("--interaction-bindings") => CacheDetail::InteractionBindings,
        Some("--helper-test-results" | "--free-point-results") => CacheDetail::HelperTestResults,
        Some("--area-graph" | "--nav-path-geometry" | "--nav-zone-geometry") => {
            CacheDetail::AreaGraph
        }
        Some("--area-graph-inputs") => CacheDetail::AreaGraphInputs,
        Some("--path-cost-preview") => CacheDetail::PathCostPreview,
        Some("--zone-cost-preview") => CacheDetail::ZoneCostPreview,
        _ => return Err("unknown navigation owner survey option".into()),
    };
    let collect_dates = mode.as_deref() == Some("--cache-freshness");
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut builder = references::Builder::new();
    for (path, d) in &docs {
        match d {
            Document::Layer(l) => builder.add_layer(path, l)?,
            Document::Template(t) => builder.add_template(path, t)?,
        }
    }
    let refs = builder.finish();
    let index = registry::Index::from_vfs(&vfs)?;
    let mut worlds: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for n in index
        .files()
        .filter(|n| n.kind == registry::FileKind::World)
    {
        for s in index.world_view(&n.path)?.sectors {
            for e in s.layers {
                if let registry::Resolution::Unique(layer) = e.resolution {
                    worlds
                        .entry(layer)
                        .or_default()
                        .insert(format!("{}/selected{}", n.path, s.selected_by_world));
                }
            }
        }
    }
    let mut report = Report {
        files: docs.len(),
        reference_gaps: refs.gaps().len(),
        registry_gaps: index.gaps().len(),
        ..Report::default()
    };
    for (path, d) in &docs {
        let layer_worlds = worlds.get(&path.to_ascii_lowercase());
        for at in d.owners() {
            let mut peers = d.classes(at);
            peers.sort();
            for world in layer_worlds.into_iter().flatten() {
                for cls in peers
                    .iter()
                    .filter(|c| CLASSES.contains(&c.as_str()) || c.as_str() == "gCInteraction_PS")
                {
                    bump(
                        report.world_set_counts.entry(world.clone()).or_default(),
                        cls,
                    );
                }
                if peers.iter().any(|c| c == "gCCollisionCircle_PS") {
                    let data = navigation::check_navigation_schema(
                        &d.object(at, "gCCollisionCircle_PS"),
                        d.strings(),
                    )?;
                    if matches!(data.values.first(), Some(Value::Bool(true))) {
                        bump(
                            report.world_set_counts.entry(world.clone()).or_default(),
                            "gCCollisionCircle_PS/EnabledAsObstacle",
                        );
                    }
                }
            }
            let (name, creator, flags, children) = match d {
                Document::Layer(l) => {
                    let e = &l.entities()[at];
                    let id = match &e.creator {
                        Creator::Proxy(p) => p.id,
                        Creator::Old { id, .. } => *id,
                    };
                    (
                        &d.strings()[e.name.0 as usize],
                        id,
                        format!(
                            "enabled{}/collision{}/saved{:?}",
                            e.enabled, e.collision_enabled, e.save_game_relevant
                        ),
                        l.context().unwrap().children(at).len(),
                    )
                }
                Document::Template(t) => {
                    let e = &t.entities[at];
                    (
                        &d.strings()[e.name.0 as usize],
                        e.ref_template,
                        format!("flags{:?}", e.flags),
                        0,
                    )
                }
            };
            for cls in CLASSES.iter().filter(|c| peers.iter().any(|p| p == **c)) {
                let object = d.object(at, cls);
                let data = navigation::check_navigation_schema(&object, d.strings())?;
                let c = report.classes.entry((*cls).into()).or_default();
                c.sets += 1;
                bump(&mut c.kinds, d.kind());
                if let Some(date) = data.timestamp_bytes {
                    bump(&mut c.dates, hex(&date));
                    if collect_dates && xnav::LIST_CLASSES.contains(cls) {
                        for world in layer_worlds.into_iter().flatten() {
                            let world_dates = report
                                .world_dates
                                .entry(world.clone())
                                .or_default()
                                .entry((*cls).into())
                                .or_default();
                            bump(&mut world_dates.dates, hex(&date));
                            let date = u64::from_le_bytes(date);
                            if date > world_dates.latest || world_dates.latest_sample.is_none() {
                                world_dates.latest = date;
                                world_dates.latest_sample = Some(format!("{path}#{at} {name}"));
                            }
                        }
                    }
                }
                let mut shape = Vec::new();
                for (p, value) in object
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .zip(&data.values)
                {
                    let field = &d.strings()[p.name.0 as usize];
                    match value {
                        Value::Array(elements)
                            if [
                                "Point",
                                "PointRadius",
                                "Offset",
                                "Radius",
                                "OffsetPose",
                                "AniDirection",
                                "ZoneEntityProxies",
                            ]
                            .contains(&field.as_str()) =>
                        {
                            let nonpositive = elements
                                .iter()
                                .filter(|e| matches!(e.value, Value::Float(x) if x <= 0.0))
                                .count();
                            shape.push(format!(
                                "{field}={}/nonpositive_floats{nonpositive}",
                                elements.len()
                            ));
                        }
                        Value::Integer(n) if field == "CircleCount" => {
                            shape.push(format!("{field}={n}"))
                        }
                        _ => {}
                    }
                }
                if !shape.is_empty() {
                    bump(&mut c.array_shapes, shape.join(","));
                }
                let signature = peers.join(",");
                bump(&mut c.signatures, &signature);
                c.samples.entry(signature).or_insert(format!("{path}#{at}"));
                bump(
                    &mut c.owners,
                    format!(
                        "{}/named{}/children{children}/{flags}",
                        d.kind(),
                        !name.is_empty()
                    ),
                );
                let binding = if let Some(id) = creator {
                    match refs.resolve(Key {
                        namespace: Namespace::Template,
                        guid: id.guid,
                    }) {
                        Resolution::Missing => "missing".into(),
                        Resolution::Ambiguous(_) => "ambiguous".into(),
                        Resolution::Unique(n) => {
                            format!("unique/same_class{}", n.classes.iter().any(|p| p == *cls))
                        }
                    }
                } else {
                    "none".into()
                };
                bump(&mut c.creators, binding);
                for world in layer_worlds.into_iter().flatten() {
                    bump(&mut c.worlds, world);
                }
            }
        }
    }
    for r in refs.references() {
        let Some(class) = r.source.field.split('/').find(|p| CLASSES.contains(p)) else {
            continue;
        };
        let c = report
            .classes
            .get_mut(class)
            .ok_or("reference class missing from owner census")?;
        let field = r.source.field.split_once(class).unwrap().1;
        // Preserve field identity but group repeated array positions.
        let mut normalized = String::new();
        let mut depth = 0;
        for ch in field.chars() {
            match ch {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ if depth == 0 => normalized.push(ch),
                _ => {}
            }
        }
        let label = match refs.resolve(r.target) {
            Resolution::Missing => "missing",
            Resolution::Ambiguous(_) => "ambiguous",
            Resolution::Unique(n) => {
                let mut peers = n.classes.clone();
                peers.sort();
                bump(
                    &mut c.resolved_target_signatures,
                    format!("{normalized}: {}", peers.join(",")),
                );
                if n.document == r.source.document {
                    "local"
                } else {
                    "external"
                }
            }
        };
        bump(
            &mut c.references,
            format!("{normalized}/{:?}/{label}", r.target.namespace),
        );
        if label == "missing" && references::Index::runtime_tolerates_missing(r) {
            bump(&mut c.missing_runtime_tolerated, normalized);
        }
    }
    if mode.as_deref() == Some("--path-target-flag") {
        report.path_target_flag = Some(path_target_flag::inspect(&docs, &refs, &worlds)?);
    }
    if matches!(
        mode.as_deref(),
        Some("--label-presence" | "--label-removal-preview" | "--story-markers")
    ) {
        let mut labels = label_presence::inspect(&docs, &refs, &mut vfs)?;
        if mode.as_deref() != Some("--label-presence") {
            labels.inspect_removal_families(
                &docs,
                &refs,
                &worlds,
                mode.as_deref() == Some("--story-markers"),
            )?;
        }
        if mode.as_deref() == Some("--story-markers") {
            labels.inspect_story_quests(&vfs)?;
        }
        report.label_presence = Some(labels);
    }
    if mode.as_deref() == Some("--free-point-results") {
        report.free_points = Some(free_points::inspect(&docs, &refs, &mut vfs)?);
    }
    if mode.as_deref() == Some("--negative-zones") {
        report.negative_zones = Some(negative_zones::inspect(&docs, &refs, &mut vfs)?);
    }
    if mode.as_deref() == Some("--preferred-paths") {
        report.preferred_paths = Some(preferred_paths::inspect(&docs, &refs, &mut vfs)?);
    }
    if mode.as_deref() == Some("--nav-path-geometry") {
        report.nav_path_geometry = Some(nav_path_geometry::inspect(&docs, &refs, &mut vfs)?);
    }
    if mode.as_deref() == Some("--nav-zone-geometry") {
        report.nav_zone_geometry = Some(nav_zone_geometry::inspect(&docs, &refs, &mut vfs)?);
    }
    if mode.as_deref() == Some("--offset-pairs") {
        report.offset_pairs = Some(offset_pairs::inspect(&docs, &refs, &mut vfs)?);
    }
    let circle_detail = match mode.as_deref() {
        Some("--circle-obstacles") => Some(circle_obstacles::Detail::Registration),
        Some("--circle-shapes") => Some(circle_obstacles::Detail::Shapes),
        Some("--circle-areas") => Some(circle_obstacles::Detail::Areas),
        _ => None,
    };
    if let Some(detail) = circle_detail {
        report.circle_obstacles = Some(circle_obstacles::inspect(
            &docs, &refs, &worlds, &mut vfs, detail,
        )?);
    }
    if mode.as_deref() == Some("--nav-helper-links") {
        report.nav_helper_links = Some(nav_helper_links::inspect(&docs, &refs, &worlds, &mut vfs)?);
    }
    if mode.as_deref() == Some("--aizone-group") {
        report.aizone_group = Some(aizone_group::inspect(&docs, &refs, &worlds, &mut vfs)?);
    }
    if mode.as_deref() == Some("--aizone-security") {
        report.aizone_security = Some(aizone_security::inspect(&docs, &refs, &worlds, &mut vfs)?);
    }
    if mode.as_deref() == Some("--arena-status") {
        report.arena_status = Some(arena_status::inspect(&docs, &refs, &worlds, &mut vfs)?);
    }
    let anchor_detail = match mode.as_deref() {
        Some("--anchor-membership") => Some(anchor_membership::Detail::Membership),
        Some("--anchor-values") => Some(anchor_membership::Detail::Values),
        Some("--anchor-type") => Some(anchor_membership::Detail::Type),
        _ => None,
    };
    if let Some(detail) = anchor_detail {
        report.anchor_membership = Some(anchor_membership::inspect(
            &docs, &refs, &worlds, &mut vfs, detail,
        )?);
    }
    if mode.as_deref() == Some("--water-callbacks") {
        report.water_callbacks = Some(water_callbacks::inspect(&docs, &refs, &worlds, &mut vfs)?);
    }
    if let Some(saves) = saves {
        let directory = std::path::Path::new(&saves);
        match mode.as_deref() {
            Some("--routines") => {
                report.routines = Some(routines::inspect(&docs, &refs, &mut vfs, directory)?);
            }
            Some("--state-proxies") => {
                report.state_proxies = Some(state_proxies::inspect(
                    &docs, &refs, &worlds, &mut vfs, directory,
                )?);
            }
            Some("--trail-state") => {
                report.trail_state = Some(trail_state::inspect(&docs, &refs, &mut vfs, directory)?);
            }
            Some("--guide-walk") => {
                report.guide_walk = Some(guide_walk::inspect(&docs, &refs, &mut vfs, directory)?);
            }
            Some("--start-position") => {
                report.start_position =
                    Some(start_position::inspect(&docs, &refs, &mut vfs, directory)?);
            }
            Some("--last-usable-position") => {
                report.last_usable_position = Some(last_usable_position::inspect(
                    &docs, &refs, &mut vfs, directory,
                )?);
            }
            Some("--dynamic-circle") => {
                report.dynamic_circle =
                    Some(dynamic_circle::inspect(&docs, &refs, &mut vfs, directory)?);
            }
            _ => unreachable!("save directory selected only for the save survey modes"),
        }
    }
    let mut cache_baselines = Vec::new();
    for e in vfs.files("data/compiled/navigation", ".xnav") {
        let bytes = vfs.read(e)?;
        if let Some(flags) = &mut report.path_target_flag {
            flags.check_cache(&e.path, &bytes)?;
        }
        if let Some(labels) = &mut report.label_presence {
            labels.check_cache(&e.path, &bytes)?;
        }
        if let Some(points) = &mut report.free_points {
            points.check_cache(&e.path, &bytes)?;
        }
        if let Some(zones) = &mut report.negative_zones {
            zones.check_cache(&e.path, &bytes)?;
        }
        if let Some(paths) = &mut report.preferred_paths {
            paths.check_cache(&e.path, &bytes)?;
        }
        if let Some(paths) = &mut report.nav_path_geometry {
            paths.check_cache(&e.path, &bytes)?;
        }
        if let Some(zones) = &mut report.nav_zone_geometry {
            zones.check_cache(&e.path, &bytes)?;
        }
        if let Some(links) = &mut report.nav_helper_links {
            links.check_cache(&e.path, &bytes)?;
        }
        if let Some(offsets) = &mut report.offset_pairs {
            offsets.check_cache(&e.path, &bytes)?;
        }
        if let Some(circles) = &mut report.circle_obstacles {
            circles.check_cache(&e.path, &bytes)?;
        }
        if let Some(anchors) = &mut report.anchor_membership {
            anchors.check_cache(&e.path, &bytes)?;
        }
        report.caches.push(cache_report(
            &e.path, &bytes, &detail, &refs, &worlds, &docs, &vfs,
        )?);
        cache_baselines.push((e.path.clone(), bytes));
    }
    let fresh = GameVfs::open(&game)?;
    // The read-only reference graph was built from these exact decoded documents, not
    // mounted for editing. Verify their complete baselines in the loop below instead.
    index.verify_vfs(&fresh)?;
    for (path, bytes) in cache_baselines {
        assert_eq!(
            fresh.read(fresh.find("data/compiled/navigation", &path)?)?,
            bytes
        );
    }
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    assert_eq!(report.classes.len(), CLASSES.len());
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
