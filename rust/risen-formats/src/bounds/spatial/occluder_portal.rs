use super::{
    PortalOpening, PortalRoomNode,
    bsp::{Plane, Point, dot},
    frustum::{portal_room_frustum, valid_plane},
    portal::portal_point_area,
    valid_box,
};

/// Preview the index of the first occluder triangle accepted by the frustum.
/// Supply the attached owner's world node box and the world vertices in cell order.
/// The native checks reject a box or triangle only when one frustum plane excludes it.
/// Disabled, detached and sentinel-invalid owners produce no hit.
pub fn occluder_frustum_hit(
    disabled: bool,
    owner_world_box: Option<[f32; 6]>,
    positions: &[[f32; 3]],
    triangles: &[[usize; 3]],
    frustum: &[[f32; 4]; 6],
) -> Result<Option<usize>, String> {
    let Some(bounds) = owner_world_box.filter(|_| !disabled) else {
        return Ok(None);
    };
    if bounds[..3].contains(&f32::MAX) || bounds[3..].contains(&-f32::MAX) {
        return Ok(None);
    }
    if !valid_box(bounds) || !frustum.iter().all(valid_plane) {
        return Err("invalid occluder world node box or frustum plane".into());
    }
    if !box_intersects(bounds, frustum)? {
        return Ok(None);
    }
    for (index, &[a, b, c]) in triangles.iter().enumerate() {
        let (Some(&a), Some(&b), Some(&c)) = (positions.get(a), positions.get(b), positions.get(c))
        else {
            return Err(format!(
                "occluder triangle {index} references a missing vertex"
            ));
        };
        if triangle_intersects([a, b, c], frustum)? {
            return Ok(Some(index));
        }
    }
    Ok(None)
}

fn box_intersects(bounds: [f32; 6], frustum: &[Plane; 6]) -> Result<bool, String> {
    let center: Point = std::array::from_fn(|i| (bounds[i] + bounds[i + 3]) * 0.5);
    let extent: Point = std::array::from_fn(|i| (bounds[i + 3] - bounds[i]) * 0.5);
    for &[nx, ny, nz, d] in frustum.iter().rev() {
        let distance = dot([nx, ny, nz, d], center) + d;
        let farthest =
            ((distance + (nz * extent[2]).abs()) + (ny * extent[1]).abs()) + (nx * extent[0]).abs();
        if !farthest.is_finite() {
            return Err("nonfinite occluder box classification".into());
        }
        if farthest < 0. {
            return Ok(false);
        }
    }
    Ok(true)
}

fn triangle_intersects(vertices: [Point; 3], frustum: &[Plane; 6]) -> Result<bool, String> {
    for &plane in frustum.iter().rev() {
        let distances = vertices.map(|point| dot(plane, point) + plane[3]);
        if distances.iter().any(|d| !d.is_finite()) {
            return Err("nonfinite occluder triangle classification".into());
        }
        if distances.iter().all(|&d| d < 0.) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// An opening on the occluder side, derived from its target room.
#[derive(Debug)]
pub struct OccluderPortalOpening {
    pub opening: PortalOpening,
    /// Native area from the target room's point order, before winding reversal.
    pub area: f32,
}

/// Preview the occluder-side portal record for the supplied target room tree.
/// Pass `None` for an outdoor link, a non-room target or a room with no tree.
/// The intersection/dispatch step supplies the target independently.
pub fn occluder_portal_opening(
    target_room: Option<(&PortalRoomNode, &[[f32; 4]])>,
    frustum: &[[f32; 4]; 6],
) -> Result<Option<OccluderPortalOpening>, String> {
    let Some((tree, source_planes)) = target_room else {
        return Ok(None);
    };
    let Some(mut opening) = portal_room_frustum(tree, source_planes, frustum)?.opening else {
        return Ok(None);
    };
    let area = portal_point_area(&opening.corners).ok_or("nonfinite occluder portal area")?;
    opening.normal = opening.normal.map(|value| -value);
    opening.corners.reverse();
    Ok(Some(OccluderPortalOpening { opening, area }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bounds::spatial::{PortalRoomFragment, PortalRoomNodeKind},
        lrent::EMPTY_BOX,
    };

    const CUBE: [Plane; 6] = [
        [1., 0., 0., 1.],
        [-1., 0., 0., 1.],
        [0., 1., 0., 1.],
        [0., -1., 0., 1.],
        [0., 0., 1., 1.],
        [0., 0., -1., 1.],
    ];
    const BOUNDS: [f32; 6] = [-1., -1., -1., 2., 2., 2.];

    #[test]
    fn occluder_hit_applies_owner_gate_before_triangles() {
        let bad = [[0, 1, 2]];
        for (disabled, bounds) in [
            (true, Some(BOUNDS)),
            (false, None),
            (false, Some(EMPTY_BOX)),
            (false, Some([2., 2., 2., 3., 3., 3.])),
        ] {
            assert_eq!(
                occluder_frustum_hit(disabled, bounds, &[], &bad, &CUBE).unwrap(),
                None
            );
        }
        assert!(occluder_frustum_hit(false, Some(BOUNDS), &[], &bad, &CUBE).is_err());
    }

    #[test]
    fn conservative_cull_retains_contact_and_first_possible_triangle() {
        let positions = [
            [2., 0., 0.],
            [2., 1., 0.],
            [2., 0., 1.],
            [2., 0.5, 0.5],
            [0.5, 2., 0.5],
            [2., 2., 0.5],
            [1., 0., 0.],
            [1., 0.5, 0.],
            [1., 0., 0.5],
        ];
        let triangles = [[0, 1, 2], [3, 4, 5], [6, 7, 8]];
        assert_eq!(
            occluder_frustum_hit(false, Some(BOUNDS), &positions, &triangles, &CUBE).unwrap(),
            Some(1)
        );
        assert_eq!(
            occluder_frustum_hit(false, Some(BOUNDS), &positions, &triangles[2..], &CUBE).unwrap(),
            Some(0)
        );
    }

    #[test]
    fn reciprocal_opening_uses_target_room_and_inverts_its_winding() {
        let tree = PortalRoomNode {
            sphere: None,
            kind: PortalRoomNodeKind::Leaf(vec![PortalRoomFragment {
                source_triangle: 0,
                vertices: vec![[-2., -2., 0.], [2., -2., 0.], [0., 2., 0.]],
            }]),
        };
        let planes = [[0., -0., 1., 0.]];
        let room = portal_room_frustum(&tree, &planes, &CUBE)
            .unwrap()
            .opening
            .unwrap();
        let result = occluder_portal_opening(Some((&tree, &planes)), &CUBE)
            .unwrap()
            .unwrap();
        let mut reversed = room.corners;
        reversed.reverse();
        assert_eq!(result.opening.corners, reversed);
        assert_eq!(
            result.opening.normal.map(f32::to_bits),
            [-0., 0., -1.0_f32].map(f32::to_bits)
        );
        assert_eq!(result.area, portal_point_area(&room.corners).unwrap());
        assert!(occluder_portal_opening(None, &CUBE).unwrap().is_none());
    }
}
