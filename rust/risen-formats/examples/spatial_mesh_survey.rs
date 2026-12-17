//! Separate portal/occluder stored boxes, mesh headers and cache observations.
#[path = "census/mod.rs"]
mod census;
#[path = "spatial_marker_survey/mod.rs"]
mod marker_survey;
#[path = "occluder_frustum_survey/mod.rs"]
mod occluder_frustum_survey;
#[path = "portal_dispatch_survey/mod.rs"]
mod portal_dispatch_survey;
use census::Document;
use risen_formats::{bin_io::Reader, bounds::{self, mesh_lod, spatial}, geometry::Mesh,
    props::{ClassData, PropertyObject}, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize, owners: Counts, schemas: Counts, dependencies: Counts, errors: Counts,
    names: Counts, mesh_comparison: Counts, cache_comparison: Counts, partial: Counts,
    typed_noops: usize, cache_entries: usize, resource_files: usize,
    observations: BTreeMap<String, Observation>, scope: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    room_inputs: BTreeMap<String, RoomInput>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    room_splits: BTreeMap<String, RoomSplit>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    room_trees: BTreeMap<String, RoomTree>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    occluder_inputs: BTreeMap<String, OccluderInput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    marker_preview: Option<marker_survey::Report>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    occluder_frusta: BTreeMap<String, occluder_frustum_survey::Occluder>,
    #[serde(skip_serializing_if = "Option::is_none")]
    marker_dispatch: Option<portal_dispatch_survey::Report>,
}
#[derive(Serialize)]
struct Observation {
    resource: Option<String>, stored_bits: [u32; 6], inline_bits: Option<[u32; 6]>,
    cache_bits: Option<[u32; 6]>,
}
#[derive(Serialize)]
struct RoomInput {
    matrix_bits: [u32; 16],
    positions_bits: Vec<[u32; 3]>,
    triangles: Vec<[u32; 3]>,
    world_positions_bits: Vec<[u32; 3]>,
    planes_bits: Vec<[u32; 4]>,
}
#[derive(Serialize)]
struct RoomSplit {
    splitter_triangle: Option<usize>,
    negative: Vec<(usize, Vec<[u32; 3]>)>,
    positive: Vec<(usize, Vec<[u32; 3]>)>,
    stored: Option<StoredNode>,
}
#[derive(Serialize)]
struct StoredNode {
    plane_bits: [u32; 4],
    polygons: Vec<StoredPolygon>,
    leaf: bool,
    negative: Option<Box<StoredNode>>,
    positive: Option<Box<StoredNode>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sphere_bits: Option<[u32; 4]>,
}
#[derive(Serialize)]
struct StoredPolygon {
    plane_bits: [u32; 4],
    vertices: Vec<[u32; 3]>,
}

#[derive(Serialize)]
struct RoomTree {
    preview: PreviewNode,
    stored: Option<StoredNode>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    frusta: BTreeMap<String, FrustumSample>,
}

#[derive(Serialize)]
struct PreviewNode {
    sphere_bits: Option<[u32; 4]>,
    polygons: Vec<StoredPolygon>,
    splitter_triangle: Option<usize>,
    negative: Option<Box<PreviewNode>>,
    positive: Option<Box<PreviewNode>>,
}

#[derive(Serialize)]
struct FrustumSample {
    planes: [[u32; 4]; 6],
    fragments: Vec<(usize, Vec<[u32; 3]>)>,
    opening: Option<Opening>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reciprocal: Option<occluder_frustum_survey::Reciprocal>,
}

#[derive(Serialize)]
struct Opening {
    face: usize,
    source_triangle: usize,
    normal: [u32; 3],
    corners: [[u32; 3]; 4],
}

#[derive(Serialize)]
struct OccluderInput {
    matrix_bits: [u32; 16],
    positions_bits: Vec<[u32; 3]>,
    triangles: Vec<[u32; 3]>,
    submesh_counts: Vec<usize>,
    preview_positions: Vec<[u32; 3]>,
    preview_triangles: Vec<OccluderTriangle>,
    stored_positions: Vec<[u32; 3]>,
    stored_triangles: Vec<OccluderTriangle>,
    stored_edge_count: usize,
    stored_shape_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    edges: Option<OccluderEdgeComparison>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shape_groups: Option<Vec<OccluderShape>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    geometry: Option<OccluderGeometryComparison>,
}

#[derive(Clone, Copy)]
enum OccluderMode {
    Inputs,
    Edges,
    Groups,
    Geometry,
}

#[derive(Serialize)]
struct OccluderGeometryComparison {
    triangle_order: Vec<usize>,
    preview_triangle_edges: Vec<[usize; 3]>,
    preview_edges: Vec<[usize; 5]>,
    preview_shapes: Vec<OccluderShapeRecord>,
    stored_triangle_edges: Vec<[u32; 3]>,
    stored_edges: Vec<[u32; 5]>,
    stored_shapes: Vec<OccluderShapeRecord>,
}

#[derive(Serialize)]
struct OccluderShapeRecord {
    sphere_bits: [u32; 4],
    first_triangle: usize,
    triangle_count: usize,
    first_edge: usize,
    edge_count: usize,
}

#[derive(Serialize)]
struct OccluderShape {
    triangles: Vec<usize>,
    distance_range_bits: [u32; 2],
}

#[derive(Serialize)]
struct OccluderEdgeComparison {
    preview: Vec<[usize; 5]>,
    preview_triangle_edges: Vec<[usize; 3]>,
    stored: Vec<[u32; 5]>,
    stored_triangle_edges: Vec<[u32; 3]>,
}

#[derive(Serialize)]
struct OccluderTriangle {
    submesh_or_shape: usize,
    vertices: [usize; 3],
    normal_bits: [u32; 3],
    area_bits: u32,
}

// Called after mesh_dependency has checked the complete Occluder v3 frame.
fn occluder_input(
    object: &PropertyObject, bytes: &[u8], matrix: &[f32; 16], mode: OccluderMode,
) -> Result<OccluderInput, Box<dyn std::error::Error>> {
    let Some(ClassData::Raw(raw)) = object.body.as_ref().map(|body| &body.data) else {
        return Err("missing occluder payload".into());
    };
    let mut reader = Reader::new(raw);
    reader.bytes(29)?;
    let stored_shape_count = reader.u32()? as usize;
    let mut stored_shapes = Vec::new();
    if matches!(mode, OccluderMode::Geometry) {
        for _ in 0..stored_shape_count {
            stored_shapes.push(OccluderShapeRecord {
                sphere_bits: reader.f32s::<4>()?.map(f32::to_bits),
                first_triangle: reader.u32()? as usize,
                triangle_count: reader.u32()? as usize,
                first_edge: reader.u32()? as usize,
                edge_count: reader.u32()? as usize,
            });
        }
    } else {
        reader.bytes(stored_shape_count * 32)?;
    }
    reader.u8()?;
    let position_count = reader.u32()?;
    let stored_positions = (0..position_count).map(|_| reader.f32s::<3>().map(|p| p.map(f32::to_bits)))
        .collect::<Result<Vec<_>, _>>()?;
    reader.u8()?;
    let triangle_count = reader.u32()?;
    let mut stored_triangles = Vec::new();
    let mut stored_triangle_edges = Vec::new();
    let read_edges = matches!(mode, OccluderMode::Edges | OccluderMode::Geometry);
    for _ in 0..triangle_count {
        let submesh_or_shape = reader.u32()? as usize;
        let vertices = [reader.u32()? as usize, reader.u32()? as usize, reader.u32()? as usize];
        let edge_indices = [reader.u32()?, reader.u32()?, reader.u32()?];
        if read_edges {
            stored_triangle_edges.push(edge_indices);
        }
        let normal_bits = reader.f32s::<3>()?.map(f32::to_bits);
        let area_bits = reader.u32()?;
        stored_triangles.push(OccluderTriangle { submesh_or_shape, vertices, normal_bits, area_bits });
    }
    reader.u8()?;
    let stored_edge_count = reader.u32()? as usize;
    let (mesh, submesh_counts) = Mesh::read_xmsh_submeshes(bytes)?;
    let input = spatial::occluder_mesh_input(&mesh, &submesh_counts, matrix)?;
    let shape_groups = if matches!(mode, OccluderMode::Groups) {
        Some(spatial::occluder_shape_groups(&input)?.into_iter().map(|group| OccluderShape {
            triangles: group.triangles,
            distance_range_bits: group.distance_range.map(|distance| {
                if distance == 0. { 0 } else { distance.to_bits() }
            }),
        }).collect())
    } else {
        None
    };
    let stored_edges = if read_edges {
        (0..stored_edge_count)
            .map(|_| Ok([reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?, reader.u32()?]))
            .collect::<risen_formats::bin_io::Result<Vec<_>>>()?
    } else {
        Vec::new()
    };
    let (edges, geometry) = match mode {
        OccluderMode::Edges => {
            let preview = spatial::occluder_edges(&input)?;
            (Some(OccluderEdgeComparison {
                preview: preview.edges.into_iter().map(|edge| {
                    let [start, end] = edge.vertices;
                    let [first, second] = edge.triangles;
                    [start, end, first, second, edge.submesh]
                }).collect(),
                preview_triangle_edges: preview.triangle_edges,
                stored: stored_edges,
                stored_triangle_edges,
            }), None)
        }
        OccluderMode::Geometry => {
            let preview = spatial::occluder_geometry(&input)?;
            (None, Some(OccluderGeometryComparison {
                triangle_order: preview.triangle_order,
                preview_triangle_edges: preview.triangle_edges,
                preview_edges: preview.edges.into_iter().map(|edge| {
                    let [start, end] = edge.vertices;
                    let [first, second] = edge.triangles;
                    [start, end, first, second, edge.shape]
                }).collect(),
                preview_shapes: preview.shapes.into_iter().map(|shape| {
                    let [x, y, z] = shape.center;
                    OccluderShapeRecord {
                        sphere_bits: [shape.radius, x, y, z].map(f32::to_bits),
                        first_triangle: shape.triangles.start,
                        triangle_count: shape.triangles.len(),
                        first_edge: shape.edges.start,
                        edge_count: shape.edges.len(),
                    }
                }).collect(),
                stored_triangle_edges,
                stored_edges,
                stored_shapes,
            }))
        }
        _ => (None, None),
    };
    Ok(OccluderInput {
        matrix_bits: matrix.map(f32::to_bits),
        positions_bits: mesh.vertices.iter().map(|p| p.map(f32::to_bits)).collect(),
        triangles: mesh.triangles,
        submesh_counts,
        preview_positions: input.world_positions.iter().map(|p| p.map(f32::to_bits)).collect(),
        preview_triangles: input.triangles.into_iter().map(|triangle| OccluderTriangle {
            submesh_or_shape: triangle.submesh,
            vertices: triangle.vertices,
            normal_bits: triangle.world_normal.map(f32::to_bits),
            area_bits: triangle.local_area.to_bits(),
        }).collect(),
        stored_positions,
        stored_triangles,
        stored_edge_count,
        stored_shape_count,
        edges,
        shape_groups,
        geometry,
    })
}

fn room_frusta(
    tree: &spatial::PortalRoomNode, input: &spatial::PortalRoomMeshInput,
    include_reciprocal: bool,
) -> Result<BTreeMap<String, FrustumSample>, String> {
    let mut lo = [f32::MAX; 3];
    let mut hi = [-f32::MAX; 3];
    for point in &input.world_positions {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(point[axis]);
            hi[axis] = hi[axis].max(point[axis]);
        }
    }
    let extent: [f32; 3] = std::array::from_fn(|axis| hi[axis] - lo[axis]);
    let low: [f32; 3] = std::array::from_fn(|axis| lo[axis] + 0.25 * extent[axis]);
    let high: [f32; 3] = std::array::from_fn(|axis| hi[axis] - 0.25 * extent[axis]);
    let mut cases = BTreeMap::from([
        ("whole".into(), axis_box(lo.map(|v| v - 1.), hi.map(|v| v + 1.))),
        ("inner".into(), axis_box(low, high)),
        ("outside".into(), axis_box([hi[0] + 1., low[1], low[2]], [hi[0] + 2., high[1], high[2]])),
    ]);
    for axis in 0..3 {
        let mut from = low;
        from[axis] = lo[axis] - 1.;
        cases.insert(format!("face-{}", axis * 2), axis_box(from, high));
        let mut to = high;
        to[axis] = hi[axis] + 1.;
        cases.insert(format!("face-{}", axis * 2 + 1), axis_box(low, to));
    }
    let center: [f32; 3] = std::array::from_fn(|axis| (lo[axis] + hi[axis]) * 0.5);
    let xy = 0.8 * center[0] + 0.6 * center[1];
    let yx = -0.6 * center[0] + 0.8 * center[1];
    let radius = 0.25 * (extent[0] + extent[1]);
    cases.insert("oblique".into(), [
        [0.8, 0.6, 0., radius - xy], [-0.8, -0.6, 0., radius + xy],
        [-0.6, 0.8, 0., radius - yx], [0.6, -0.8, 0., radius + yx],
        [0.02, 0., 1., -low[2] - 0.02 * center[0]], [0., 0., -1., high[2]],
    ]);
    cases.into_iter().map(|(name, planes)| {
        let result = spatial::portal_room_frustum(tree, &input.planes, &planes)
            .map_err(|error| format!("{name}: {error}"))?;
        let reciprocal = if include_reciprocal {
            spatial::occluder_portal_opening(Some((tree, &input.planes)), &planes)?
                .map(occluder_frustum_survey::reciprocal_report)
        } else { None };
        Ok((name, FrustumSample {
            planes: planes.map(|plane| plane.map(f32::to_bits)),
            fragments: fragment_bits(result.fragments),
            opening: result.opening.map(|o| Opening { face: o.face, source_triangle: o.source_triangle,
                normal: o.normal.map(f32::to_bits), corners: o.corners.map(|p| p.map(f32::to_bits)) }),
            reciprocal,
        }))
    }).collect()
}

fn axis_box(lo: [f32; 3], hi: [f32; 3]) -> [[f32; 4]; 6] {
    [
        [1., 0., 0., -lo[0]], [-1., 0., 0., hi[0]],
        [0., 1., 0., -lo[1]], [0., -1., 0., hi[1]],
        [0., 0., 1., -lo[2]], [0., 0., -1., hi[2]],
    ]
}

fn preview_node(node: spatial::PortalRoomNode, planes: &[[f32; 4]]) -> PreviewNode {
    let sphere_bits = node.sphere.map(|s| {
        let [x, y, z] = s.center;
        [s.radius, x, y, z].map(f32::to_bits)
    });
    let (polygons, splitter_triangle, negative, positive) = match node.kind {
        spatial::PortalRoomNodeKind::Leaf(polygons) => (polygons, None, None, None),
        spatial::PortalRoomNodeKind::Split { splitter, negative, positive } => {
            let source = splitter.source_triangle;
            (vec![splitter], Some(source), negative, positive)
        }
    };
    let polygons = polygons.into_iter().map(|p| StoredPolygon {
        plane_bits: planes[p.source_triangle].map(f32::to_bits),
        vertices: p.vertices.into_iter().map(|point| point.map(f32::to_bits)).collect(),
    }).collect();
    PreviewNode { sphere_bits, polygons, splitter_triangle,
        negative: negative.map(|child| Box::new(preview_node(*child, planes))),
        positive: positive.map(|child| Box::new(preview_node(*child, planes))),
    }
}

// Called after mesh_dependency has validated the complete room and BSP framing.
fn stored_root(object: &PropertyObject, tree: bool) -> Result<Option<StoredNode>, Box<dyn std::error::Error>> {
    let Some(ClassData::Raw(raw)) = object.body.as_ref().map(|body| &body.data) else {
        return Err("missing room payload".into());
    };
    let mut reader = Reader::new(raw);
    reader.bytes(28)?;
    read_bsp(&mut reader, tree)
}

fn read_bsp(reader: &mut Reader<'_>, tree: bool) -> Result<Option<StoredNode>, Box<dyn std::error::Error>> {
    if reader.u8()? == 0 {
        return Ok(None);
    }
    reader.bytes(6)?;
    let plane_bits = reader.f32s::<4>()?.map(f32::to_bits);
    let sphere = reader.f32s::<4>()?.map(f32::to_bits);
    reader.bytes(1)?;
    let count = reader.u32()?;
    let mut polygons = Vec::new();
    for _ in 0..count {
        let plane_bits = reader.f32s::<4>()?.map(f32::to_bits);
        let mut vertices = (0..9).map(|_| reader.f32s::<3>().map(|point| point.map(f32::to_bits)))
            .collect::<Result<Vec<_>, _>>()?;
        let count = reader.u32()? as usize;
        if count > vertices.len() {
            return Err("stored room polygon has an invalid point count".into());
        }
        vertices.truncate(count);
        polygons.push(StoredPolygon { plane_bits, vertices });
    }
    let leaf = reader.u8()? == 1;
    let negative = read_bsp(reader, tree)?.map(Box::new);
    let positive = read_bsp(reader, tree)?.map(Box::new);
    Ok(Some(StoredNode { plane_bits, polygons, leaf, negative, positive,
        sphere_bits: tree.then_some(sphere) }))
}

fn fragment_bits(fragments: Vec<spatial::PortalRoomFragment>) -> Vec<(usize, Vec<[u32; 3]>)> {
    fragments.into_iter().map(|fragment| {
        (fragment.source_triangle, fragment.vertices.into_iter().map(|point| point.map(f32::to_bits)).collect())
    }).collect()
}

fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("spatial_mesh_survey GAME [--room-inputs | --room-split | --room-tree | --room-frustum | --portal-markers | --portal-marker-dispatch | --occluder-inputs | --occluder-edges | --occluder-groups | --occluder-geometry | --occluder-frustum]")?;
    let option = args.next();
    let inspect_room_split = option.as_deref() == Some("--room-split");
    let inspect_dispatch = option.as_deref() == Some("--portal-marker-dispatch");
    let inspect_occluder_frustum = option.as_deref() == Some("--occluder-frustum");
    let inspect_frustum = inspect_occluder_frustum || option.as_deref() == Some("--room-frustum");
    let inspect_markers = inspect_dispatch || option.as_deref() == Some("--portal-markers");
    let inspect_room_tree = inspect_frustum || inspect_markers || option.as_deref() == Some("--room-tree");
    let inspect_room_inputs = inspect_room_split || inspect_room_tree || option.as_deref() == Some("--room-inputs");
    let occluder_mode = match option.as_deref() {
        Some("--occluder-inputs") => Some(OccluderMode::Inputs),
        Some("--occluder-edges") => Some(OccluderMode::Edges),
        Some("--occluder-groups") => Some(OccluderMode::Groups),
        Some("--occluder-geometry") => Some(OccluderMode::Geometry),
        _ => None,
    };
    let vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
    let cache_entry = vfs.find("data/common/meshes", "compiled_meshes.bin")?;
    let cache_bytes = vfs.read(cache_entry)?;
    let cache = mesh_lod::cache_boundaries(&cache_bytes)?;
    let mut resources = BTreeMap::new();
    let mut r = Report { files: docs.len(), cache_entries: cache.len(),
        scope: "Read-only full authored spatial frames and separate mesh/cache header observations. No topology/BSP rebuild, resource loaded-state proof, source repair or structural authorization.".into(),
        ..Report::default() };
    for (path, doc) in &docs {
        for at in doc.owners() {
            for class in doc.classes(at) {
                if ![spatial::OCCLUDER, spatial::ROOM].contains(&class.as_str()) { continue; }
                add(&mut r.owners, format!("{class}/{}", doc.kind()));
                let o = doc.object(at, &class); let strings = doc.strings();
                let dependency = match spatial::mesh_dependency(&o, strings) {
                    Ok(d) => d,
                    Err(e) => { add(&mut r.errors, format!("{class}/{e}")); continue; }
                };
                let b = o.body.as_ref().unwrap();
                add(&mut r.schemas, format!("{class}/v{}", b.class_version));
                for p in &b.props.list {
                    let value = p.typed(strings)?; let mut copy = p.clone(); let mut pool = strings.to_vec();
                    copy.set_typed(&mut pool, &value, None)?;
                    assert_eq!(copy.value, p.value); assert_eq!(pool, strings); r.typed_noops += 1;
                }
                let name = &dependency.compiled_name; add(&mut r.names, name);
                let asset = match resources.entry(name.to_ascii_lowercase()) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => {
                        let found = vfs.find_candidates("data/common/meshes", name)?;
                        let value = match found.as_slice() {
                            [] => None,
                            [entry] => {
                                let bytes = vfs.read(entry)?;
                                let box_ = spatial::mesh_header_boundary(&bytes)?;
                                Some((entry.path.clone(), bytes, box_))
                            }
                            _ => return Err(format!("ambiguous spatial mesh {name}").into()),
                        };
                        e.insert(value)
                    }
                };
                let inline = asset.as_ref().map(|(_, _, b)| *b);
                let key = name.strip_suffix("._xmsh").unwrap().to_ascii_lowercase();
                let cached = cache.get(&key).copied();
                add(&mut r.dependencies, format!("{class}/{}", if inline.is_some() { "inline_present" } else { "inline_missing" }));
                for (counts, value) in [(&mut r.mesh_comparison, inline), (&mut r.cache_comparison, cached)] {
                    add(counts, format!("{class}/{}", match value {
                        Some(b) if b.map(f32::to_bits) == dependency.cached.local_box.map(f32::to_bits) => "same_bits",
                        Some(_) => "different_preserved", None => "missing",
                    }));
                }
                let (objects, strings) = match doc {
                    Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings()),
                    Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(), t.strings()),
                };
                let got = bounds::object_bounds(&objects, strings, |_, _| Ok(None))?;
                assert!(got.approximate);
                let key = format!("{path}#{at}/{name}");
                if class == spatial::OCCLUDER
                    && let Some(mode) = occluder_mode.or((inspect_occluder_frustum || inspect_dispatch).then_some(OccluderMode::Inputs))
                    && let (Document::Layer(layer), Some((_, bytes, _))) = (doc, asset.as_ref())
                {
                    let input = occluder_input(&o, bytes, &layer.entities()[at].world_matrix, mode)
                        .map_err(|error| format!("{key}: {error}"))?;
                    if inspect_occluder_frustum || inspect_dispatch {
                        let owner = &layer.entities()[at];
                        let cases = occluder_frustum_survey::inspect(&input, owner.world_box)
                            .map_err(|error| format!("{key}: {error}"))?;
                        r.occluder_frusta.insert(key.clone(), cases);
                    } else {
                        r.occluder_inputs.insert(key.clone(), input);
                    }
                }
                if inspect_room_inputs && class == spatial::ROOM
                    && let (Document::Layer(layer), Some((_, bytes, _))) = (doc, asset.as_ref())
                {
                    let mesh = Mesh::read_xmsh(bytes)?;
                    let matrix = &layer.entities()[at].world_matrix;
                    let input = spatial::portal_room_mesh_input(&mesh, matrix)
                        .map_err(|error| format!("{key}: {error}"))?;
                    if inspect_room_split {
                        let split = spatial::portal_room_root_split(&input, &mesh.triangles)
                            .map_err(|error| format!("{key}: {error}"))?;
                        let mut row = RoomSplit { splitter_triangle: None, negative: Vec::new(),
                            positive: Vec::new(), stored: stored_root(&o, false)? };
                        if let Some(split) = split {
                            row.splitter_triangle = Some(split.splitter_triangle);
                            row.negative = fragment_bits(split.negative);
                            row.positive = fragment_bits(split.positive);
                        }
                        r.room_splits.insert(key.clone(), row);
                    }
                    if inspect_room_tree {
                        let root = spatial::portal_room_tree(&input, &mesh.triangles)
                            .map_err(|error| format!("{key}: {error}"))?;
                        let frusta = if inspect_frustum {
                            room_frusta(&root, &input, inspect_occluder_frustum).map_err(|error| format!("{key}: {error}"))?
                        } else { BTreeMap::new() };
                        r.room_trees.insert(key.clone(), RoomTree {
                            preview: preview_node(root, &input.planes), stored: stored_root(&o, true)?, frusta,
                        });
                    }
                    r.room_inputs.insert(key.clone(), RoomInput {
                        matrix_bits: matrix.map(f32::to_bits),
                        positions_bits: mesh.vertices.iter().map(|p| p.map(f32::to_bits)).collect(),
                        triangles: mesh.triangles,
                        world_positions_bits: input.world_positions.iter().map(|p| p.map(f32::to_bits)).collect(),
                        planes_bits: input.planes.iter().map(|p| p.map(f32::to_bits)).collect(),
                    });
                }
                add(&mut r.partial, class);
                r.observations.insert(key, Observation {
                    resource: asset.as_ref().map(|(p, _, _)| p.clone()),
                    stored_bits: dependency.cached.local_box.map(f32::to_bits),
                    inline_bits: inline.map(|b| b.map(f32::to_bits)), cache_bits: cached.map(|b| b.map(f32::to_bits)),
                });
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    for (path, bytes, _) in resources.values().flatten() {
        assert_eq!(vfs.read(vfs.find("data/common/meshes", path)?)?, *bytes, "mesh source changed");
        r.resource_files += 1;
    }
    assert_eq!(vfs.read(cache_entry)?, cache_bytes, "cache changed");
    if inspect_markers {
        let markers = marker_survey::run(&vfs, &r.room_trees)?;
        if inspect_dispatch {
            r.marker_dispatch = Some(portal_dispatch_survey::run(&markers, &r.room_trees, &r.occluder_frusta)?);
        }
        r.marker_preview = Some(markers);
    }
    println!("{}", serde_json::to_string_pretty(&r)?); Ok(())
}
