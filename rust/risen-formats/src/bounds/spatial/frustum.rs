use super::bsp::{MAX_POLYGON_POINTS, MAX_TREE_DEPTH, Plane, Point, dot, edge_intersection};
use super::{PortalRoomFragment, PortalRoomNode, PortalRoomNodeKind};

const FACE_NORMAL_THRESHOLD: f32 = 0.707;
const FACE_EDGES: [[usize; 4]; 6] = [
    [2, 5, 3, 4],
    [2, 4, 3, 5],
    [0, 4, 1, 5],
    [0, 5, 1, 4],
    [2, 0, 3, 1],
    [2, 1, 3, 0],
];

/// Four opening corners in native order, with the selected polygon normal.
#[derive(Debug)]
pub struct PortalOpening {
    pub face: usize,
    pub source_triangle: usize,
    pub normal: Point,
    pub corners: [Point; 4],
}

/// Read-only geometry of a room/frustum intersection.
#[derive(Debug)]
pub struct PortalRoomIntersection {
    pub fragments: Vec<PortalRoomFragment>,
    pub opening: Option<PortalOpening>,
}

/// Clip a room tree against six inward-facing frustum planes in native order.
/// Each pair (0/1, 2/3, 4/5) contains opposite faces. The tree's source triangle
/// indices must address their corresponding planes. Preserve fragment and corner order.
pub fn portal_room_frustum(
    tree: &PortalRoomNode,
    source_planes: &[[f32; 4]],
    frustum: &[[f32; 4]; 6],
) -> Result<PortalRoomIntersection, String> {
    if !frustum.iter().all(valid_plane) {
        return Err("invalid portal frustum plane".into());
    }
    let corners = frustum_corners(frustum)?;
    let fragments = room_frustum_fragments(tree, source_planes, frustum, &corners)?;
    let opening = select_opening(&fragments, source_planes, frustum)?;
    Ok(PortalRoomIntersection { fragments, opening })
}

pub(super) fn room_frustum_fragments(
    tree: &PortalRoomNode,
    source_planes: &[Plane],
    frustum: &[Plane; 6],
    corners: &[Point; 8],
) -> Result<Vec<PortalRoomFragment>, String> {
    let mut fragments = Vec::new();
    visit(tree, source_planes, frustum, corners, 0, &mut fragments)?;
    Ok(fragments)
}

pub(super) fn frustum_corners(frustum: &[Plane; 6]) -> Result<[Point; 8], String> {
    let mut corners = [[0.; 3]; 8];
    for (index, corner) in corners.iter_mut().enumerate() {
        *corner = intersect_planes(
            frustum[index & 1],
            frustum[2 + (1 - ((index >> 1) & 1))],
            frustum[4 + (1 - ((index >> 2) & 1))],
        )?;
    }
    Ok(corners)
}

pub(super) fn valid_plane(plane: &Plane) -> bool {
    plane.iter().all(|v| v.is_finite()) && plane[..3] != [0.; 3]
}

fn source_plane(planes: &[Plane], fragment: &PortalRoomFragment) -> Result<Plane, String> {
    planes
        .get(fragment.source_triangle)
        .copied()
        .filter(valid_plane)
        .ok_or_else(|| "invalid portal source plane".into())
}

fn visit(
    node: &PortalRoomNode,
    planes: &[Plane],
    frustum: &[Plane; 6],
    corners: &[Point; 8],
    depth: usize,
    fragments: &mut Vec<PortalRoomFragment>,
) -> Result<(), String> {
    if depth > MAX_TREE_DEPTH {
        return Err("portal room tree exceeds diagnostic depth".into());
    }
    let polygons = match &node.kind {
        PortalRoomNodeKind::Leaf(polygons) => polygons.as_slice(),
        PortalRoomNodeKind::Split { splitter, .. } => std::slice::from_ref(splitter),
    };
    for polygon in polygons {
        source_plane(planes, polygon)?;
        if !(3..=MAX_POLYGON_POINTS).contains(&polygon.vertices.len()) {
            return Err("invalid portal source polygon point count".into());
        }
        let mut vertices = polygon.vertices.clone();
        for &plane in frustum {
            vertices = clip_to_face(&vertices, plane)?;
            if vertices.is_empty() {
                break;
            }
        }
        if !vertices.is_empty() {
            fragments.push(PortalRoomFragment {
                source_triangle: polygon.source_triangle,
                vertices,
            });
        }
    }
    if let PortalRoomNodeKind::Split {
        splitter,
        negative,
        positive,
    } = &node.kind
    {
        let plane = source_plane(planes, splitter)?;
        let mut has_negative = false;
        let mut has_positive = false;
        for &corner in corners {
            let distance = dot(plane, corner) + plane[3];
            if !distance.is_finite() {
                return Err("nonfinite portal frustum corner classification".into());
            }
            has_negative |= distance < 0.;
            has_positive |= distance >= 0.;
        }
        for child in [
            negative.as_deref().filter(|_| has_negative),
            positive.as_deref().filter(|_| has_positive),
        ]
        .into_iter()
        .flatten()
        {
            visit(child, planes, frustum, corners, depth + 1, fragments)?;
        }
    }
    Ok(())
}

fn clip_to_face(vertices: &[Point], plane: Plane) -> Result<Vec<Point>, String> {
    let mut dots = [0.; MAX_POLYGON_POINTS];
    let mut inside = [false; MAX_POLYGON_POINTS];
    for (index, &point) in vertices.iter().enumerate() {
        dots[index] = dot(plane, point);
        let distance = dots[index] + plane[3];
        if !distance.is_finite() {
            return Err("nonfinite portal polygon classification".into());
        }
        inside[index] = distance >= 0.;
    }
    let mut result = Vec::with_capacity(vertices.len() + 1);
    for (index, &point) in vertices.iter().enumerate() {
        let next = (index + 1) % vertices.len();
        if inside[index] {
            result.push(point);
        }
        if inside[index] != inside[next] {
            result.push(edge_intersection(
                point,
                vertices[next],
                dots[index],
                dots[next],
                plane[3],
            )?);
        }
    }
    if result.len() > MAX_POLYGON_POINTS {
        return Err("portal polygon exceeds native point capacity".into());
    }
    if result.len() < 3 {
        result.clear();
    }
    Ok(result)
}

fn select_opening(
    fragments: &[PortalRoomFragment],
    planes: &[Plane],
    frustum: &[Plane; 6],
) -> Result<Option<PortalOpening>, String> {
    let mut best = None;
    let mut best_alignment = FACE_NORMAL_THRESHOLD;
    for fragment in fragments {
        let plane = source_plane(planes, fragment)?;
        let [nx, ny, nz, _] = plane;
        for (face, &side) in frustum.iter().enumerate() {
            let alignment = dot(side, [nx, ny, nz]);
            if !alignment.is_finite() {
                return Err("nonfinite portal face alignment".into());
            }
            if alignment > best_alignment {
                best_alignment = alignment;
                best = Some((fragment.source_triangle, plane, face));
            }
        }
    }
    let Some((source_triangle, plane, face)) = best else {
        return Ok(None);
    };
    let [nx, ny, nz, _] = plane;
    let edges = FACE_EDGES[face];
    let mut corners = [[0.; 3]; 4];
    for (index, corner) in corners.iter_mut().enumerate() {
        *corner = intersect_planes(
            frustum[edges[index]],
            frustum[edges[(index + 1) % 4]],
            plane,
        )?;
    }
    Ok(Some(PortalOpening {
        face,
        source_triangle,
        normal: [nx, ny, nz],
        corners,
    }))
}

fn intersect_planes(p: Plane, q: Plane, r: Plane) -> Result<Point, String> {
    // Native packs the normals as columns and applies the inverse to the negated offsets.
    let [a, d, g, x] = p;
    let [b, e, h, y] = q;
    let [c, f, i, z] = r;
    let m00 = e * i - f * h;
    let m10 = d * i - g * f;
    let m20 = d * h - g * e;
    let determinant = (m00 * a - m10 * b) + m20 * c;
    if determinant == 0. || !determinant.is_finite() {
        return Err("singular or nonfinite portal plane intersection".into());
    }
    let scale = 1. / determinant;
    let inverse = [
        [
            m00 * scale,
            -((b * i - h * c) * scale),
            (b * f - c * e) * scale,
        ],
        [
            -(m10 * scale),
            (a * i - c * g) * scale,
            -((a * f - c * d) * scale),
        ],
        [
            m20 * scale,
            -((h * a - b * g) * scale),
            (e * a - b * d) * scale,
        ],
    ];
    let result = std::array::from_fn(|axis| {
        let a = inverse[0][axis] * -x;
        let b = inverse[1][axis] * -y;
        (a + b) + inverse[2][axis] * -z
    });
    if result.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite portal plane intersection".into());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUBE: [Plane; 6] = [
        [1., 0., 0., 1.],
        [-1., 0., 0., 1.],
        [0., 1., 0., 1.],
        [0., -1., 0., 1.],
        [0., 0., 1., 1.],
        [0., 0., -1., 1.],
    ];

    fn triangle(source_triangle: usize, z: f32) -> PortalRoomFragment {
        PortalRoomFragment {
            source_triangle,
            vertices: vec![[-2., -2., z], [2., -2., z], [0., 2., z]],
        }
    }

    fn leaf(polygons: Vec<PortalRoomFragment>) -> PortalRoomNode {
        PortalRoomNode {
            sphere: None,
            kind: PortalRoomNodeKind::Leaf(polygons),
        }
    }

    #[test]
    fn clipping_retains_native_edge_order_including_on_plane_duplicates() {
        let polygon = [[-2., 0., 0.], [0., 0., 0.], [2., 0., 0.], [2., 2., 0.]];
        assert_eq!(
            clip_to_face(&polygon, [1., 0., 0., 0.]).unwrap(),
            [
                [0., 0., 0.],
                [0., 0., 0.],
                [2., 0., 0.],
                [2., 2., 0.],
                [0., 1., 0.]
            ]
        );
        assert!(
            clip_to_face(&polygon, [1., 0., 0., -3.])
                .unwrap()
                .is_empty()
        );
        let mut over_capacity = [[1., 0., 0.]; 9];
        over_capacity[0][0] = -1.;
        assert!(
            clip_to_face(&over_capacity, [1., 0., 0., 0.])
                .unwrap_err()
                .contains("capacity")
        );
    }

    #[test]
    fn opening_uses_first_tie_and_intersects_the_selected_polygon_plane() {
        let planes = [[0., 0., 1., -0.125], [0., 0., -1., -0.25]];
        let tree = leaf(vec![triangle(0, 0.125), triangle(1, -0.25)]);
        let query = portal_room_frustum(&tree, &planes, &CUBE).unwrap();
        assert_eq!(
            query
                .fragments
                .iter()
                .map(|p| p.source_triangle)
                .collect::<Vec<_>>(),
            [0, 1]
        );
        let opening = query.opening.unwrap();
        assert_eq!((opening.source_triangle, opening.face), (0, 4));
        assert_eq!(opening.normal, [0., 0., 1.]);
        assert_eq!(
            opening.corners,
            [
                [-1., -1., 0.125],
                [-1., 1., 0.125],
                [1., 1., 0.125],
                [1., -1., 0.125]
            ]
        );
        assert!(
            select_opening(
                &query.fragments[..1],
                &[[0., 0., FACE_NORMAL_THRESHOLD, 0.]],
                &CUBE
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn child_routing_uses_frustum_corners_and_visits_negative_first() {
        let planes = [[0., 0., 1., 0.], [0., 0., 1., 0.25], [0., 0., -1., 0.25]];
        let tree = PortalRoomNode {
            sphere: None,
            kind: PortalRoomNodeKind::Split {
                splitter: triangle(0, 0.),
                negative: Some(Box::new(leaf(vec![triangle(1, -0.25)]))),
                positive: Some(Box::new(leaf(vec![triangle(2, 0.25)]))),
            },
        };
        let both = portal_room_frustum(&tree, &planes, &CUBE).unwrap();
        assert_eq!(
            both.fragments
                .iter()
                .map(|p| p.source_triangle)
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
        let mut frustum = CUBE;
        frustum[4][3] = 0.;
        let positive = portal_room_frustum(&tree, &planes, &frustum).unwrap();
        assert_eq!(
            positive
                .fragments
                .iter()
                .map(|p| p.source_triangle)
                .collect::<Vec<_>>(),
            [0, 2]
        );
    }

    #[test]
    fn malformed_planes_and_tree_fragments_refuse_before_returning_an_opening() {
        let tree = leaf(vec![triangle(0, 0.)]);
        assert!(
            portal_room_frustum(&tree, &[], &CUBE)
                .unwrap_err()
                .contains("source plane")
        );
        let mut collapsed = CUBE;
        collapsed[0] = CUBE[2];
        assert!(
            portal_room_frustum(&tree, &[[0., 0., 1., 0.]], &collapsed)
                .unwrap_err()
                .contains("singular")
        );
        collapsed[0][3] = f32::NAN;
        assert!(
            portal_room_frustum(&tree, &[[0., 0., 1., 0.]], &collapsed)
                .unwrap_err()
                .contains("frustum plane")
        );
    }
}
