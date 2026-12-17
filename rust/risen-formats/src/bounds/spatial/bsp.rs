use super::PortalRoomMeshInput;
use std::borrow::Cow;

pub(super) type Point = [f32; 3];
pub(super) type Plane = [f32; 4];
const EPSILON: f32 = f32::from_bits(0x3727c5ac);
const INITIAL_BALANCE: f32 = 0.8;
pub(super) const MAX_POLYGON_POINTS: usize = 9;
pub(super) const MAX_TREE_DEPTH: usize = 128;
const MAX_PARTITIONS: usize = 4_000_000;

/// A polygon passed to a child node, with its source plane identified by triangle index.
#[derive(Debug)]
pub struct PortalRoomFragment {
    pub source_triangle: usize,
    pub vertices: Vec<Point>,
}

/// The root plane and the polygon lists supplied to its two children.
#[derive(Debug)]
pub struct PortalRoomRootSplit {
    pub splitter_triangle: usize,
    pub negative: Vec<PortalRoomFragment>,
    pub positive: Vec<PortalRoomFragment>,
}

/// The sphere calculated by the room node builder.
#[derive(Debug, Clone, Copy)]
pub struct PortalRoomSphere {
    pub radius: f32,
    pub center: [f32; 3],
}

/// A preview node. A leaf holds its input polygons, and a split holds its selected polygon.
#[derive(Debug)]
pub struct PortalRoomNode {
    /// An empty leaf has no sphere.
    pub sphere: Option<PortalRoomSphere>,
    pub kind: PortalRoomNodeKind,
}

#[derive(Debug)]
pub enum PortalRoomNodeKind {
    Leaf(Vec<PortalRoomFragment>),
    Split {
        splitter: PortalRoomFragment,
        negative: Option<Box<PortalRoomNode>>,
        positive: Option<Box<PortalRoomNode>>,
    },
}

/// Preview one level of the room binary space partition from reviewed mesh input.
/// The triangle indices must refer to the positions used to construct the planes.
/// A leaf is returned as None. Child fragments remain in native append order.
pub fn portal_room_root_split(
    input: &PortalRoomMeshInput,
    triangles: &[[u32; 3]],
) -> Result<Option<PortalRoomRootSplit>, String> {
    let polygons = mesh_polygons(input, triangles)?;
    let Some(index) = choose_splitter(&score_candidates(&polygons, &input.planes)?) else {
        return Ok(None);
    };
    let (negative, positive) = child_polygons(&polygons, &input.planes, index)?;
    Ok(Some(PortalRoomRootSplit {
        splitter_triangle: polygons[index].source_triangle,
        negative,
        positive,
    }))
}

/// Preview the recursive room tree for the supplied mesh and owner transform.
/// Refuse arithmetic overflow and trees beyond the reviewed diagnostic limits.
pub fn portal_room_tree(
    input: &PortalRoomMeshInput,
    triangles: &[[u32; 3]],
) -> Result<PortalRoomNode, String> {
    let mut partitions_left = MAX_PARTITIONS;
    build_tree(
        mesh_polygons(input, triangles)?,
        &input.planes,
        0,
        &mut partitions_left,
    )
}

fn mesh_polygons(
    input: &PortalRoomMeshInput,
    triangles: &[[u32; 3]],
) -> Result<Vec<PortalRoomFragment>, String> {
    if triangles.len() != input.planes.len() {
        return Err("room triangle and plane counts differ".into());
    }
    triangles
        .iter()
        .zip(&input.planes)
        .enumerate()
        .map(|(source_triangle, (&[a, b, c], &plane))| {
            if plane.iter().any(|v| !v.is_finite()) || plane[..3] == [0.; 3] {
                return Err("invalid room polygon plane".into());
            }
            let vertices =
                [c, b, a].map(|index| input.world_positions.get(index as usize).copied());
            let [Some(a), Some(b), Some(c)] = vertices else {
                return Err("room polygon index outside world positions".into());
            };
            if [a, b, c].iter().flatten().any(|v| !v.is_finite()) {
                return Err("nonfinite room polygon point".into());
            }
            Ok(PortalRoomFragment {
                source_triangle,
                vertices: vec![a, b, c],
            })
        })
        .collect()
}

fn child_polygons(
    polygons: &[PortalRoomFragment],
    planes: &[Plane],
    splitter: usize,
) -> Result<(Vec<PortalRoomFragment>, Vec<PortalRoomFragment>), String> {
    let mut negative = Vec::new();
    let mut positive = Vec::new();
    let plane = planes[polygons[splitter].source_triangle];
    for (index, polygon) in polygons.iter().enumerate().rev() {
        if index == splitter {
            continue;
        }
        let fragments = partition(&polygon.vertices, planes[polygon.source_triangle], plane)?;
        for (vertices, child) in [
            (fragments.negative, &mut negative),
            (fragments.positive, &mut positive),
        ] {
            if vertices.len() >= 3 {
                child.push(PortalRoomFragment {
                    source_triangle: polygon.source_triangle,
                    vertices: vertices.into_owned(),
                });
            }
        }
    }
    Ok((negative, positive))
}

fn build_tree(
    mut polygons: Vec<PortalRoomFragment>,
    planes: &[Plane],
    depth: usize,
    partitions_left: &mut usize,
) -> Result<PortalRoomNode, String> {
    if depth > MAX_TREE_DEPTH {
        return Err("room tree depth exceeds diagnostic limit".into());
    }
    // Charge the candidate comparisons and one pass for routing the selected split.
    let work = polygons.len().saturating_mul(polygons.len());
    *partitions_left = partitions_left
        .checked_sub(work)
        .ok_or("room tree partition count exceeds diagnostic limit")?;
    let mut sphere = None;
    let kind = if let Some(index) = choose_splitter(&score_candidates(&polygons, planes)?) {
        let (negative, positive) = child_polygons(&polygons, planes, index)?;
        let splitter = polygons.swap_remove(index);
        drop(polygons);
        let mut build_child = |polygons: Vec<PortalRoomFragment>| {
            (!polygons.is_empty())
                .then(|| build_tree(polygons, planes, depth + 1, partitions_left).map(Box::new))
                .transpose()
        };
        let negative = build_child(negative)?;
        let positive = build_child(positive)?;
        for child in [&negative, &positive].into_iter().flatten() {
            if let Some(child_sphere) = child.sphere {
                sphere = Some(merge_sphere(sphere, child_sphere)?);
            }
        }
        PortalRoomNodeKind::Split {
            splitter,
            negative,
            positive,
        }
    } else {
        for &center in polygons.iter().flat_map(|polygon| &polygon.vertices) {
            sphere = Some(merge_sphere(
                sphere,
                PortalRoomSphere { radius: 0., center },
            )?);
        }
        PortalRoomNodeKind::Leaf(polygons)
    };
    Ok(PortalRoomNode { sphere, kind })
}

pub(super) fn merge_sphere(
    left: Option<PortalRoomSphere>,
    right: PortalRoomSphere,
) -> Result<PortalRoomSphere, String> {
    let Some(left) = left else {
        return Ok(right);
    };
    let delta = std::array::from_fn(|axis| right.center[axis] - left.center[axis]);
    let [x, y, z] = delta;
    let distance_squared = (y * y + x * x) + z * z;
    let radius_delta = right.radius - left.radius;
    let radius_delta_squared = radius_delta * radius_delta;
    if !distance_squared.is_finite() || !radius_delta_squared.is_finite() {
        return Err("nonfinite room sphere comparison".into());
    }
    if radius_delta_squared >= distance_squared {
        return Ok(if right.radius > left.radius {
            right
        } else {
            left
        });
    }
    let distance = distance_squared.sqrt();
    let fraction = (radius_delta / distance + 1.) * 0.5;
    let center = std::array::from_fn(|axis| left.center[axis] + delta[axis] * fraction);
    let radius = ((distance + right.radius) + left.radius) * 0.5;
    if !radius.is_finite() || center.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite room sphere merge".into());
    }
    Ok(PortalRoomSphere { radius, center })
}

struct Fragments<'a> {
    negative: Cow<'a, [Point]>,
    positive: Cow<'a, [Point]>,
}

impl Fragments<'_> {
    fn sides(&self) -> (bool, bool) {
        (self.negative.len() >= 3, self.positive.len() >= 3)
    }
}

pub(super) fn dot([nx, ny, nz, _]: Plane, [x, y, z]: Point) -> f32 {
    (ny * y + nx * x) + nz * z
}

pub(super) fn edge_intersection(
    start: Point,
    end: Point,
    a: f32,
    b: f32,
    d: f32,
) -> Result<Point, String> {
    let denominator = a - b;
    let t = (d + a) / denominator;
    let point = std::array::from_fn(|axis| start[axis] + (end[axis] - start[axis]) * t);
    if !denominator.is_finite() || point.iter().any(|value| !value.is_finite()) {
        return Err("nonfinite room polygon intersection".into());
    }
    Ok(point)
}

fn partition(
    vertices: &[Point],
    source_plane: Plane,
    plane: Plane,
) -> Result<Fragments<'_>, String> {
    let mut dots = [0.; MAX_POLYGON_POINTS];
    let mut has_negative = false;
    let mut has_positive = false;
    for (&point, value) in vertices.iter().zip(&mut dots) {
        *value = dot(plane, point);
        let distance = *value + plane[3];
        if !distance.is_finite() {
            return Err("nonfinite room polygon classification".into());
        }
        has_negative |= distance < -1.;
        has_positive |= distance > 1.;
    }
    if has_negative && has_positive {
        return clip(vertices, &dots[..vertices.len()], plane[3]);
    }
    let negative = if !has_positive && !has_negative {
        let [nx, ny, nz, _] = source_plane;
        let alignment = dot(plane, [nx, ny, nz]);
        if !alignment.is_finite() {
            return Err("nonfinite room polygon alignment".into());
        }
        alignment <= EPSILON - 1.
    } else {
        has_negative
    };
    let whole = Cow::Borrowed(vertices);
    let empty = Cow::Borrowed([].as_slice());
    let (negative, positive) = if negative {
        (whole, empty)
    } else {
        (empty, whole)
    };
    Ok(Fragments { negative, positive })
}

fn clip<'a>(vertices: &'a [Point], dots: &[f32], distance: f32) -> Result<Fragments<'a>, String> {
    let low = -distance - 1.;
    let high = 1. - distance;
    let mut negative = Vec::with_capacity(vertices.len() + 1);
    let mut positive = Vec::with_capacity(vertices.len() + 1);
    for current in 0..vertices.len() {
        let next = (current + 1) % vertices.len();
        let a = dots[current];
        let b = dots[next];
        let a_point = vertices[current];
        let b_point = vertices[next];
        if (b < low && a > high) || (b > high && a < low) {
            let intersection = edge_intersection(a_point, b_point, a, b, distance)?;
            negative.push(intersection);
            positive.push(intersection);
        }
        if b <= high {
            negative.push(b_point);
        }
        if b >= low {
            positive.push(b_point);
        }
    }
    if negative.len() > MAX_POLYGON_POINTS || positive.len() > MAX_POLYGON_POINTS {
        return Err("room polygon exceeds native point capacity".into());
    }
    Ok(Fragments {
        negative: Cow::Owned(negative),
        positive: Cow::Owned(positive),
    })
}

#[derive(Default)]
struct Candidate {
    negative: usize,
    positive: usize,
    split: usize,
}

fn score_candidates(
    polygons: &[PortalRoomFragment],
    planes: &[Plane],
) -> Result<Vec<Candidate>, String> {
    polygons
        .iter()
        .enumerate()
        .map(|(candidate, splitter)| {
            let mut score = Candidate::default();
            for (index, polygon) in polygons.iter().enumerate() {
                if index == candidate {
                    continue;
                }
                let (negative, positive) = partition(
                    &polygon.vertices,
                    planes[polygon.source_triangle],
                    planes[splitter.source_triangle],
                )?
                .sides();
                score.negative += usize::from(negative);
                score.positive += usize::from(positive);
                score.split += usize::from(negative && positive);
            }
            Ok(score)
        })
        .collect()
}

fn choose_splitter(scores: &[Candidate]) -> Option<usize> {
    if scores.iter().all(|score| score.negative == 0) {
        return None;
    }
    let mut threshold = INITIAL_BALANCE;
    loop {
        let mut best = None;
        let mut best_cost = 1_000_000;
        let mut best_balance = 0.;
        for (index, score) in scores
            .iter()
            .enumerate()
            .filter(|(_, score)| score.negative != 0)
        {
            let balance = score.negative.min(score.positive) as f32
                / score.negative.max(score.positive) as f32;
            if balance < threshold {
                continue;
            }
            if score.split < best_cost {
                best_cost = score.split;
            } else if best_cost != 0 && balance > best_balance {
                // The native balance-improvement branch writes 1, even for larger split counts.
                best_cost = 1;
            } else {
                continue;
            }
            best = Some(index);
            best_balance = balance;
        }
        if best.is_some() {
            return best;
        }
        threshold *= 0.5;
        if threshold < EPSILON {
            threshold = 0.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_clipping_inserts_intersections_and_retains_points_in_the_tolerance_band() {
        let plane = [1., 0., 0., 0.];
        let vertices = [[-3., 0., 0.], [3., 0., 0.], [1., 4., 0.]];
        let fragments = partition(&vertices, plane, plane).unwrap();
        assert_eq!(
            *fragments.negative,
            [[0., 0., 0.], [1., 4., 0.], [-3., 0., 0.]]
        );
        assert_eq!(
            *fragments.positive,
            [[0., 0., 0.], [3., 0., 0.], [1., 4., 0.]]
        );
        let vertices = [[-1., 0., 0.], [1., 0., 0.], [0., 4., 0.]];
        assert_eq!(
            partition(&vertices, plane, plane).unwrap().sides(),
            (false, true)
        );
        assert_eq!(
            partition(&vertices, [-1., 0., 0., 0.], plane)
                .unwrap()
                .sides(),
            (true, false)
        );
    }

    #[test]
    fn room_splitter_retries_balance_and_preserves_the_native_rank_update() {
        assert_eq!(
            choose_splitter(&[Candidate {
                negative: 0,
                positive: 9,
                split: 0
            }]),
            None
        );
        assert_eq!(
            choose_splitter(&[Candidate {
                negative: 9,
                positive: 0,
                split: 0
            }]),
            Some(0)
        );
        let scores = [
            Candidate {
                negative: 16,
                positive: 20,
                split: 3,
            },
            Candidate {
                negative: 10,
                positive: 10,
                split: 4,
            },
            Candidate {
                negative: 16,
                positive: 20,
                split: 2,
            },
        ];
        assert_eq!(choose_splitter(&scores), Some(1));
    }

    #[test]
    fn room_root_preview_uses_reverse_append_order_and_refuses_malformed_input() {
        let mut input = PortalRoomMeshInput {
            world_positions: Vec::new(),
            planes: Vec::new(),
        };
        let mut triangles = Vec::new();
        for x in [0., 3., -3., 5., -5.] {
            let first = input.world_positions.len() as u32;
            input
                .world_positions
                .extend([[x, 0., 0.], [x, 0., 2.], [x, 2., 0.]]);
            input.planes.push([1., 0., 0., -x]);
            triangles.push([first, first + 1, first + 2]);
        }
        let root = portal_room_root_split(&input, &triangles).unwrap().unwrap();
        assert_eq!(root.splitter_triangle, 0);
        assert_eq!(
            root.negative
                .iter()
                .map(|f| f.source_triangle)
                .collect::<Vec<_>>(),
            [4, 2]
        );
        assert_eq!(
            root.positive
                .iter()
                .map(|f| f.source_triangle)
                .collect::<Vec<_>>(),
            [3, 1]
        );
        assert_eq!(
            root.positive[0].vertices,
            [[5., 2., 0.], [5., 0., 2.], [5., 0., 0.]]
        );
        assert!(portal_room_root_split(&input, &triangles[..4]).is_err());
        triangles[4][0] = 999;
        assert!(portal_room_root_split(&input, &triangles).is_err());
        triangles[4][0] = 12;
        input.planes[0][0] = f32::MAX;
        assert!(
            portal_room_root_split(&input, &triangles)
                .unwrap_err()
                .contains("classification")
        );
    }

    #[test]
    fn room_tree_splits_child_lists_and_merges_child_spheres_in_order() {
        let mut input = PortalRoomMeshInput {
            world_positions: Vec::new(),
            planes: Vec::new(),
        };
        let mut triangles = Vec::new();
        for x in [0., 3., -3., 5., -5.] {
            let first = input.world_positions.len() as u32;
            input
                .world_positions
                .extend([[x, 0., 0.], [x, 0., 0.], [x, 0., 0.]]);
            input.planes.push([1., 0., 0., -x]);
            triangles.push([first, first + 1, first + 2]);
        }
        // Use supplied planes and repeated points to isolate the tree from mesh plane construction.
        let root = portal_room_tree(&input, &triangles).unwrap();
        let PortalRoomNodeKind::Split {
            splitter,
            negative: Some(negative),
            positive: Some(positive),
        } = root.kind
        else {
            panic!("expected split with both children");
        };
        assert_eq!(splitter.source_triangle, 0);
        for (child, splitter_index, leaf_index) in [(*negative, 2, 4), (*positive, 3, 1)] {
            let PortalRoomNodeKind::Split {
                splitter,
                negative: Some(leaf),
                positive: None,
            } = child.kind
            else {
                panic!("expected split with one child");
            };
            assert_eq!(splitter.source_triangle, splitter_index);
            let PortalRoomNodeKind::Leaf(polygons) = leaf.kind else {
                panic!("expected leaf");
            };
            assert_eq!(polygons[0].source_triangle, leaf_index);
            assert_eq!(leaf.sphere.unwrap().center, polygons[0].vertices[0]);
            assert_eq!(child.sphere.unwrap().radius, 0.);
        }
        let sphere = root.sphere.unwrap();
        assert_eq!(sphere.center, [-1., 0., 0.]);
        assert_eq!(sphere.radius, 4.);
    }

    #[test]
    fn room_tree_clips_existing_fragments_and_refuses_unrepresentable_outputs() {
        let plane = [1., 0., 0., 0.];
        let vertices = [[-3., 0., 0.], [3., 0., 0.], [3., 4., 0.], [-3., 4., 0.]];
        let fragments = partition(&vertices, [0., 0., 1., 0.], plane).unwrap();
        assert_eq!(
            *fragments.negative,
            [[0., 0., 0.], [0., 4., 0.], [-3., 4., 0.], [-3., 0., 0.]]
        );
        assert_eq!(
            *fragments.positive,
            [[0., 0., 0.], [3., 0., 0.], [3., 4., 0.], [0., 4., 0.]]
        );

        let mut too_many = [[3., 0., 0.]; 9];
        too_many[0][0] = -3.;
        let Err(error) = partition(&too_many, plane, plane) else {
            panic!("expected capacity refusal");
        };
        assert!(error.contains("point capacity"));
        let mut budget = MAX_PARTITIONS;
        assert!(
            build_tree(Vec::new(), &[], MAX_TREE_DEPTH + 1, &mut budget)
                .unwrap_err()
                .contains("depth")
        );
        let polygon = PortalRoomFragment {
            source_triangle: 0,
            vertices: vertices.to_vec(),
        };
        assert!(
            build_tree(vec![polygon], &[plane], 0, &mut 0)
                .unwrap_err()
                .contains("partition count")
        );
    }

    #[test]
    fn room_leaf_refuses_sphere_overflow() {
        let input = PortalRoomMeshInput {
            world_positions: vec![[f32::MAX, 0., 0.], [0.; 3]],
            planes: vec![[0., 1., 0., 0.]],
        };
        assert!(
            portal_room_tree(&input, &[[0, 1, 1]])
                .unwrap_err()
                .contains("sphere comparison")
        );

        let empty = PortalRoomMeshInput {
            world_positions: Vec::new(),
            planes: Vec::new(),
        };
        let leaf = portal_room_tree(&empty, &[]).unwrap();
        assert!(leaf.sphere.is_none());
        assert!(matches!(leaf.kind, PortalRoomNodeKind::Leaf(polygons) if polygons.is_empty()));
    }
}
