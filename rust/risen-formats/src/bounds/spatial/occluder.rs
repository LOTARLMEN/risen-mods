use super::{
    bsp::{Point, PortalRoomSphere, dot, merge_sphere},
    portal::triangle_edge_area,
    room::length,
};
use crate::{bounds::transform::{is_affine, transform_position}, geometry::Mesh, lrent::transform_vector};
use std::collections::{HashMap, VecDeque};
use std::ops::Range;

/// One triangle passed to native occluder edge construction.
#[derive(Debug)]
pub struct OccluderTriangleInput {
    pub submesh: usize,
    pub vertices: [usize; 3],
    pub world_normal: Point,
    pub local_area: f32,
}

/// World positions and triangles before native edge and shape construction.
#[derive(Debug)]
pub struct OccluderMeshInput {
    pub world_positions: Vec<Point>,
    pub triangles: Vec<OccluderTriangleInput>,
}

/// A paired edge in first encounter order, oriented as in the first triangle.
#[derive(Debug, PartialEq, Eq)]
pub struct OccluderEdge {
    pub vertices: [usize; 2],
    pub triangles: [usize; 2],
    pub submesh: usize,
}

/// Triangle edge indices follow the input triangle order and its three directed sides.
#[derive(Debug)]
pub struct OccluderEdges {
    pub edges: Vec<OccluderEdge>,
    pub triangle_edges: Vec<[usize; 3]>,
}

/// Preview BuildEdgeList before shape grouping. Closedness means that every
/// directed edge has a reverse in the same submesh, with each occurrence used once.
pub fn occluder_edges(input: &OccluderMeshInput) -> Result<OccluderEdges, String> {
    pair_edges(
        input.world_positions.len(),
        input.triangles.iter().map(|t| (t.submesh, t.vertices)),
    )
}

fn pair_edges(
    position_count: usize,
    triangles: impl ExactSizeIterator<Item = (usize, [usize; 3])>,
) -> Result<OccluderEdges, String> {
    let mut edges = Vec::<OccluderEdge>::new();
    let mut triangle_edges = Vec::with_capacity(triangles.len());
    let mut pending = HashMap::<(usize, [usize; 2]), VecDeque<usize>>::new();
    for (index, (submesh, [a, b, c])) in triangles.enumerate() {
        if [a, b, c].into_iter().any(|v| v >= position_count) {
            return Err(format!(
                "occluder triangle {index} has an invalid vertex index"
            ));
        }
        let indices = [[a, b], [b, c], [c, a]].map(|[start, end]| {
            if let Some(edge) = pending
                .get_mut(&(submesh, [end, start]))
                .and_then(VecDeque::pop_front)
            {
                edges[edge].triangles[1] = index;
                return edge;
            }
            let edge = edges.len();
            pending
                .entry((submesh, [start, end]))
                .or_default()
                .push_back(edge);
            edges.push(OccluderEdge {
                vertices: [start, end],
                triangles: [index, usize::MAX],
                submesh,
            });
            edge
        });
        triangle_edges.push(indices);
    }
    if let Some(edge) = edges.iter().find(|edge| edge.triangles[1] == usize::MAX) {
        let [start, end] = edge.vertices;
        return Err(format!(
            "occluder submesh {} is open at edge {start} -> {end} of triangle {}",
            edge.submesh, edge.triangles[0]
        ));
    }
    Ok(OccluderEdges {
        edges,
        triangle_edges,
    })
}

/// A connected shape in source triangle order, before the engine sorts its triangles.
#[derive(Debug)]
pub struct OccluderShapeGroup {
    pub triangles: Vec<usize>,
    /// Inclusive extrema of the signed distances checked by the convexity gate.
    pub distance_range: [f32; 2],
}

/// A shape's sphere and ranges in the ordered triangle and edge arrays.
#[derive(Debug)]
pub struct OccluderShape {
    pub radius: f32,
    pub center: Point,
    pub triangles: Range<usize>,
    pub edges: Range<usize>,
}

/// An edge in the second pairing pass, indexed by the sorted triangle order.
#[derive(Debug)]
pub struct OccluderShapeEdge {
    pub vertices: [usize; 2],
    pub triangles: [usize; 2],
    pub shape: usize,
}

/// Geometry in native shape order. The shapes are indexed by their original IDs.
#[derive(Debug)]
pub struct OccluderGeometry {
    /// Each sorted triangle's index in the mesh input.
    pub triangle_order: Vec<usize>,
    pub triangle_edges: Vec<[usize; 3]>,
    pub edges: Vec<OccluderShapeEdge>,
    pub shapes: Vec<OccluderShape>,
}

/// Preview the final shape arrays from an explicit mesh input.
pub fn occluder_geometry(input: &OccluderMeshInput) -> Result<OccluderGeometry, String> {
    let groups = occluder_shape_groups(input)?;
    let mut ids = vec![0; input.triangles.len()];
    for (id, group) in groups.iter().enumerate() {
        for &triangle in &group.triangles {
            ids[triangle] = id;
        }
    }
    let mut triangle_order: Vec<_> = (0..input.triangles.len()).collect();
    sort_shape_triangles(&mut triangle_order, &ids);
    let paired = pair_edges(
        input.world_positions.len(),
        triangle_order
            .iter()
            .map(|&source| (ids[source], input.triangles[source].vertices)),
    )?;
    let mut shapes = Vec::with_capacity(groups.len());
    let mut triangle_start = 0;
    let mut edge_start = 0;
    for (id, group) in groups.iter().enumerate().rev() {
        let triangle_end = triangle_start + group.triangles.len();
        let edge_end = edge_start
            + paired.edges[edge_start..]
                .iter()
                .take_while(|edge| edge.submesh == id)
                .count();
        let mut sphere = None;
        for &source in &triangle_order[triangle_start..triangle_end] {
            for vertex in input.triangles[source].vertices {
                let point = PortalRoomSphere {
                    radius: 0.,
                    center: input.world_positions[vertex],
                };
                sphere =
                    Some(merge_sphere(sphere, point).map_err(|_| {
                        format!("occluder shape {id}: nonfinite sphere arithmetic")
                    })?);
            }
        }
        let sphere = sphere.ok_or("empty occluder shape")?;
        shapes.push(OccluderShape {
            radius: sphere.radius,
            center: sphere.center,
            triangles: triangle_start..triangle_end,
            edges: edge_start..edge_end,
        });
        triangle_start = triangle_end;
        edge_start = edge_end;
    }
    shapes.reverse();
    let edges = paired
        .edges
        .into_iter()
        .map(|edge| OccluderShapeEdge {
            vertices: edge.vertices,
            triangles: edge.triangles,
            shape: edge.submesh,
        })
        .collect();
    Ok(OccluderGeometry {
        triangle_order,
        triangle_edges: paired.triangle_edges,
        edges,
        shapes,
    })
}

// Mirror the legacy qsort tie order used by Rev.2045. Its sort key is descending shape ID.
fn sort_shape_triangles(order: &mut [usize], ids: &[usize]) {
    const SHORT_SORT_LIMIT: usize = 8;
    let mut pending = vec![order];
    while let Some(order) = pending.pop() {
        if order.len() <= SHORT_SORT_LIMIT {
            for end in (1..order.len()).rev() {
                let mut pick = 0;
                for i in 1..=end {
                    if ids[order[i]] < ids[order[pick]] {
                        pick = i;
                    }
                }
                order.swap(pick, end);
            }
            continue;
        }

        let last = order.len() - 1;
        let mut pivot = order.len() / 2;
        // Put the median key at the midpoint and bound the scan with the endpoints.
        for (a, b) in [(0, pivot), (0, last), (pivot, last)] {
            if ids[order[a]] < ids[order[b]] {
                order.swap(a, b);
            }
        }
        let pivot_key = ids[order[pivot]];
        let mut lower = 0;
        let mut upper = last;
        loop {
            lower += 1;
            while lower <= last && ids[order[lower]] >= pivot_key {
                lower += 1;
            }
            upper -= 1;
            while upper > pivot && ids[order[upper]] < pivot_key {
                upper -= 1;
            }
            if upper < lower {
                break;
            }
            order.swap(lower, upper);
            if upper == pivot {
                pivot = lower;
            }
        }
        // Skip the keys equal to the pivot at the end of the left partition.
        while upper > 0 && ids[order[upper]] == pivot_key {
            upper -= 1;
        }
        let (left, remainder) = order.split_at_mut(upper + 1);
        let right = &mut remainder[lower - left.len()..];
        // Process the smaller partition first to bound the pending stack.
        let (larger, smaller) = if left.len() < right.len() {
            (right, left)
        } else {
            (left, right)
        };
        if larger.len() > 1 {
            pending.push(larger);
        }
        if smaller.len() > 1 {
            pending.push(smaller);
        }
    }
}

/// Build groups in first-triangle order and reject meshes that fail native convexity.
pub fn occluder_shape_groups(input: &OccluderMeshInput) -> Result<Vec<OccluderShapeGroup>, String> {
    let edges = occluder_edges(input)?;
    let mut group_ids = vec![usize::MAX; input.triangles.len()];
    let mut stack = Vec::new();
    let mut groups = Vec::new();
    for seed in 0..group_ids.len() {
        if group_ids[seed] != usize::MAX {
            continue;
        }
        let group = groups.len();
        groups.push(Vec::new());
        group_ids[seed] = group;
        stack.push(seed);
        while let Some(triangle) = stack.pop() {
            for edge in edges.triangle_edges[triangle] {
                for neighbor in edges.edges[edge].triangles {
                    if group_ids[neighbor] == usize::MAX {
                        group_ids[neighbor] = group;
                        stack.push(neighbor);
                    }
                }
            }
        }
    }
    for (triangle, group) in group_ids.into_iter().enumerate() {
        groups[group].push(triangle);
    }
    groups
        .into_iter()
        .enumerate()
        .map(|(group, triangles)| {
            let distance_range = shape_distance_range(input, &triangles)
                .map_err(|error| format!("occluder shape group {group}: {error}"))?;
            Ok(OccluderShapeGroup {
                triangles,
                distance_range,
            })
        })
        .collect()
}

fn shape_distance_range(
    input: &OccluderMeshInput,
    triangles: &[usize],
) -> Result<[f32; 2], &'static str> {
    const TOLERANCE: f32 = 0.01;
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for &source in triangles {
        let triangle = &input.triangles[source];
        let [nx, ny, nz] = triangle.world_normal;
        let [x, y, z] = input.world_positions[triangle.vertices[0]];
        let offset = -(nx * x) - ny * y - nz * z;
        if !offset.is_finite() {
            return Err("nonfinite plane offset");
        }
        let plane = [nx, ny, nz, offset];
        for &other in triangles {
            if other == source {
                continue;
            }
            for vertex in input.triangles[other].vertices {
                let distance = dot(plane, input.world_positions[vertex]) + offset;
                if !distance.is_finite() {
                    return Err("nonfinite plane distance");
                }
                low = low.min(distance);
                high = high.max(distance);
                // Native signs accumulate across all planes in the group.
                if low < -TOLERANCE && high > TOLERANCE {
                    return Err("nonconvex geometry or inconsistent winding");
                }
            }
        }
    }
    Ok([low, high])
}

/// Preview the data passed to BuildEdgeList from a mesh decoded in submesh order.
/// Merge equal local points in first encounter order before applying the explicit owner matrix.
pub fn occluder_mesh_input(
    mesh: &Mesh,
    submesh_counts: &[usize],
    world_matrix: &[f32; 16],
) -> Result<OccluderMeshInput, String> {
    mesh.validate().map_err(|error| error.to_string())?;
    if world_matrix.iter().any(|value| !value.is_finite()) {
        return Err("nonfinite occluder world matrix".into());
    }
    let affine = is_affine(world_matrix);
    let mut world_positions = Vec::new();
    let mut points = HashMap::new();
    let mut triangles = Vec::with_capacity(mesh.triangles.len());
    let mut remaining = mesh.triangles.as_slice();
    for (submesh, &count) in submesh_counts.iter().enumerate() {
        let Some((group, tail)) = remaining.split_at_checked(count) else {
            return Err("occluder submesh counts exceed mesh triangles".into());
        };
        remaining = tail;
        for &[a, b, c] in group {
            let [a, b, c] = [a, b, c].map(|index| mesh.vertices[index as usize]);
            let (normal, local_area) = triangle_geometry(a, b, c)?;
            let world_normal = transform_vector(normal, world_matrix);
            if world_normal.iter().any(|value| !value.is_finite()) {
                return Err("nonfinite occluder world normal".into());
            }
            let mut vertices = [0; 3];
            for (index, point) in vertices.iter_mut().zip([c, b, a]) {
                let key = point.map(|value| if value == 0. { 0 } else { value.to_bits() });
                let entry = match points.entry(key) {
                    std::collections::hash_map::Entry::Occupied(entry) => *entry.get(),
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        let point = transform_position(point, world_matrix, affine)
                            .ok_or("nonfinite occluder world position")?;
                        let next = world_positions.len();
                        world_positions.push(point);
                        *entry.insert(next)
                    }
                };
                *index = entry;
            }
            triangles.push(OccluderTriangleInput {
                submesh,
                vertices,
                world_normal,
                local_area,
            });
        }
    }
    if !remaining.is_empty() {
        return Err("occluder submesh counts leave mesh triangles unused".into());
    }
    Ok(OccluderMeshInput {
        world_positions,
        triangles,
    })
}

fn triangle_geometry(a: Point, b: Point, c: Point) -> Result<(Point, f32), String> {
    let delta = |a: Point, b: Point| std::array::from_fn(|index| a[index] - b[index]);
    let first = delta(b, c);
    let second = delta(a, c);
    let [ux, uy, uz] = first;
    let [vx, vy, vz] = second;
    let cross = [vz * uy - uz * vy, uz * vx - ux * vz, ux * vy - vx * uy];
    let magnitude = length(cross);
    let area = triangle_edge_area(length(first), length(second), length(delta(b, a)));
    if !magnitude.is_finite() || !area.is_finite() {
        return Err("nonfinite occluder triangle geometry".into());
    }
    let normal = if magnitude > 0. {
        let inverse = 1. / magnitude;
        cross.map(|value| value * inverse)
    } else {
        cross
    };
    Ok((normal, area))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lrent::IDENTITY;

    fn edge_input(rows: &[(usize, [usize; 3])]) -> OccluderMeshInput {
        OccluderMeshInput {
            world_positions: vec![[0.; 3]; 4],
            triangles: rows
                .iter()
                .map(|&(submesh, vertices)| OccluderTriangleInput {
                    submesh,
                    vertices,
                    world_normal: [0.; 3],
                    local_area: 0.,
                })
                .collect(),
        }
    }

    const TETRAHEDRON_VERTICES: [[f32; 3]; 4] =
        [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    const TETRAHEDRON_TRIANGLES: [[u32; 3]; 4] = [[0, 1, 2], [1, 0, 3], [2, 1, 3], [0, 2, 3]];

    #[cfg(windows)]
    #[test]
    fn occluder_shape_sort_matches_legacy_qsort_ties_and_partitions() {
        use std::ffi::{c_int, c_void};

        #[link(name = "msvcrt")]
        unsafe extern "C" {
            fn qsort(
                base: *mut c_void,
                count: usize,
                width: usize,
                compare: extern "C" fn(*const c_void, *const c_void) -> c_int,
            );
        }

        extern "C" fn compare(left: *const c_void, right: *const c_void) -> c_int {
            // qsort passes aligned pointers to the rows of the live test array.
            let (left, right) =
                unsafe { (*left.cast::<[usize; 2]>(), *right.cast::<[usize; 2]>()) };
            right[0] as c_int - left[0] as c_int
        }

        let mut random = 1_u32;
        for len in 0..=96 {
            for keys in 1..=16 {
                let ids: Vec<_> = (0..len)
                    .map(|_| {
                        random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                        (random >> 16) as usize % keys
                    })
                    .collect();
                let mut expected: Vec<_> = ids
                    .iter()
                    .enumerate()
                    .map(|(index, &id)| [id, index])
                    .collect();
                let mut order: Vec<_> = (0..len).collect();
                sort_shape_triangles(&mut order, &ids);
                // The array is writable and the callback matches its fixed-size record type.
                unsafe {
                    qsort(
                        expected.as_mut_ptr().cast(),
                        len,
                        size_of::<[usize; 2]>(),
                        compare,
                    )
                };
                assert_eq!(
                    order,
                    expected.iter().map(|row| row[1]).collect::<Vec<_>>(),
                    "{ids:?}"
                );
            }
        }
    }

    #[test]
    fn occluder_groups_follow_connectivity_and_restart_sidedness_for_each_shape() {
        let mut mesh = Mesh {
            vertices: TETRAHEDRON_VERTICES.to_vec(),
            triangles: Vec::new(),
        };
        mesh.vertices
            .extend(TETRAHEDRON_VERTICES.map(|[x, y, z]| [x + 3., y, z]));
        for [a, b, c] in TETRAHEDRON_TRIANGLES {
            mesh.triangles.extend([[a, b, c], [c + 4, b + 4, a + 4]]);
        }
        let input = occluder_mesh_input(&mesh, &[8], &IDENTITY).unwrap();
        let groups = occluder_shape_groups(&input).unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].triangles, [0, 2, 4, 6]);
        assert_eq!(groups[1].triangles, [1, 3, 5, 7]);
        let [low, high] = groups[0].distance_range;
        let [other_low, other_high] = groups[1].distance_range;
        assert!(low < -0.01 && high.abs() < 0.01);
        assert!(other_low.abs() < 0.01 && other_high > 0.01);

        let geometry = occluder_geometry(&input).unwrap();
        assert_eq!(geometry.triangle_order, [1, 5, 3, 7, 4, 6, 2, 0]);
        assert_eq!(geometry.shapes[0].triangles, 4..8);
        assert_eq!(geometry.shapes[0].edges, 6..12);
        assert_eq!(geometry.shapes[1].triangles, 0..4);
        assert_eq!(geometry.shapes[1].edges, 0..6);
        for (id, shape) in geometry.shapes.iter().enumerate() {
            assert!(shape.radius.is_finite() && shape.radius > 0.);
            for edge in &geometry.edges[shape.edges.clone()] {
                assert_eq!(edge.shape, id);
                assert!(
                    edge.triangles
                        .iter()
                        .all(|triangle| shape.triangles.contains(triangle))
                );
            }
        }
    }

    #[test]
    fn occluder_groups_refuse_mixed_sides_across_different_planes() {
        let mesh = Mesh {
            vertices: TETRAHEDRON_VERTICES.to_vec(),
            triangles: TETRAHEDRON_TRIANGLES.to_vec(),
        };
        let mut input = occluder_mesh_input(&mesh, &[4], &IDENTITY).unwrap();
        assert_eq!(occluder_shape_groups(&input).unwrap().len(), 1);
        input.triangles[0].world_normal = input.triangles[0].world_normal.map(|value| -value);
        assert!(
            occluder_shape_groups(&input)
                .unwrap_err()
                .contains("inconsistent winding")
        );
        input.triangles.pop();
        assert!(
            occluder_shape_groups(&input)
                .unwrap_err()
                .contains("is open")
        );
    }

    #[test]
    fn occluder_groups_apply_the_strict_tolerance_and_refuse_nonfinite_planes() {
        let rows = TETRAHEDRON_TRIANGLES.map(|triangle| (0, triangle.map(|index| index as usize)));
        let mut input = edge_input(&rows);
        input.world_positions = TETRAHEDRON_VERTICES.to_vec();
        input.triangles[0].world_normal = [0., 0., 0.01];
        input.triangles[1].world_normal = [0., -1., 0.];
        assert_eq!(
            occluder_shape_groups(&input).unwrap()[0].distance_range,
            [-1., 0.01]
        );
        input.triangles[0].world_normal[2] = f32::from_bits(0.01_f32.to_bits() + 1);
        assert!(
            occluder_shape_groups(&input)
                .unwrap_err()
                .contains("nonconvex")
        );
        input.triangles[0].world_normal[2] = f32::NAN;
        assert!(
            occluder_shape_groups(&input)
                .unwrap_err()
                .contains("nonfinite plane offset")
        );
        assert!(occluder_shape_groups(&edge_input(&[])).unwrap().is_empty());
    }

    #[test]
    fn occluder_edges_connect_closed_tetrahedron_in_directed_order() {
        let input = edge_input(&[
            (2, [0, 1, 2]),
            (2, [1, 0, 3]),
            (2, [2, 1, 3]),
            (2, [0, 2, 3]),
        ]);
        let result = occluder_edges(&input).unwrap();
        assert_eq!(
            result.triangle_edges,
            [[0, 1, 2], [0, 3, 4], [1, 4, 5], [2, 5, 3]]
        );
        assert_eq!(
            result.edges,
            [
                ([0, 1], [0, 1]),
                ([1, 2], [0, 2]),
                ([2, 0], [0, 3]),
                ([0, 3], [1, 3]),
                ([3, 1], [1, 2]),
                ([3, 2], [2, 3]),
            ]
            .map(|(vertices, triangles)| OccluderEdge {
                vertices,
                triangles,
                submesh: 2
            })
        );
    }

    #[test]
    fn occluder_edges_pair_duplicate_sides_in_first_match_order() {
        let input = edge_input(&[
            (0, [0, 1, 2]),
            (0, [0, 1, 2]),
            (0, [2, 1, 0]),
            (0, [2, 1, 0]),
        ]);
        let result = occluder_edges(&input).unwrap();
        assert_eq!(
            result.triangle_edges,
            [[0, 1, 2], [3, 4, 5], [1, 0, 2], [4, 3, 5]]
        );
        assert!(
            result.edges[..3]
                .iter()
                .all(|edge| edge.triangles == [0, 2])
        );
        assert!(
            result.edges[3..]
                .iter()
                .all(|edge| edge.triangles == [1, 3])
        );

        let self_edges = edge_input(&[(0, [0; 3]), (0, [0; 3])]);
        let result = occluder_edges(&self_edges).unwrap();
        assert_eq!(result.triangle_edges, [[0, 0, 1], [1, 2, 2]]);
        assert_eq!(result.edges[1].triangles, [0, 1]);
    }

    #[test]
    fn occluder_edges_refuse_open_submeshes_and_invalid_indices() {
        for rows in [
            &[(0, [0, 1, 2])][..],
            &[(0, [0, 1, 2]), (0, [0, 1, 2])],
            &[(0, [0, 1, 2]), (1, [2, 1, 0])],
        ] {
            assert_eq!(
                occluder_edges(&edge_input(rows)).unwrap_err(),
                "occluder submesh 0 is open at edge 0 -> 1 of triangle 0"
            );
        }
        assert!(
            occluder_edges(&edge_input(&[(0, [0, 1, 4])]))
                .unwrap_err()
                .contains("invalid vertex")
        );
        let empty = occluder_edges(&edge_input(&[])).unwrap();
        assert!(empty.edges.is_empty() && empty.triangle_edges.is_empty());
    }

    #[test]
    fn occluder_input_reverses_indices_and_welds_equal_local_points_in_first_order() {
        let mesh = Mesh {
            vertices: vec![[0., 0., 0.], [4., 0., 0.], [0., 3., 0.], [-0., 0., 0.]],
            triangles: vec![[0, 1, 2], [2, 1, 3]],
        };
        let mut matrix = IDENTITY;
        matrix[10] = 2.;
        matrix[12] = 10.;
        let input = occluder_mesh_input(&mesh, &[1, 0, 1], &matrix).unwrap();
        assert_eq!(
            input.world_positions,
            [[10., 3., 0.], [14., 0., 0.], [10., 0., 0.]]
        );
        assert_eq!(input.triangles[0].vertices, [0, 1, 2]);
        assert_eq!(input.triangles[1].vertices, [2, 1, 0]);
        assert_eq!(input.triangles[1].submesh, 2);
        assert_eq!(input.triangles[0].world_normal, [0., 0., -2.]);
        assert_eq!(input.triangles[1].world_normal, [0., 0., 2.]);
        assert!(
            input
                .triangles
                .iter()
                .all(|triangle| triangle.local_area == 6.)
        );
    }

    #[test]
    fn occluder_input_allows_zero_area_and_refuses_invalid_sources() {
        let mut mesh = Mesh {
            vertices: vec![[0.; 3]],
            triangles: vec![[0; 3]],
        };
        let input = occluder_mesh_input(&mesh, &[1], &IDENTITY).unwrap();
        assert_eq!(input.triangles[0].local_area, 0.);
        assert_eq!(input.triangles[0].world_normal, [0.; 3]);
        assert!(
            occluder_mesh_input(&mesh, &[2], &IDENTITY)
                .unwrap_err()
                .contains("counts exceed")
        );
        assert!(
            occluder_mesh_input(&mesh, &[], &IDENTITY)
                .unwrap_err()
                .contains("unused")
        );
        mesh.vertices.push([f32::MAX, 0., 0.]);
        mesh.triangles[0][2] = 1;
        assert!(
            occluder_mesh_input(&mesh, &[1], &IDENTITY)
                .unwrap_err()
                .contains("triangle geometry")
        );
    }
}
