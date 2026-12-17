use std::{collections::HashMap, hash::Hash};

use super::{
    PortalCellOrder, PortalDispatch, PortalMarkerFrustum, PortalMarkerMesh, PortalOpening,
    PortalRoomNode, frustum::room_frustum_fragments, occluder_frustum_hit, occluder_portal_opening,
    portal_marker_frustum, portal_point_area, portal_room_frustum,
};

/// A room tree and the source planes indexed by its fragments.
#[derive(Clone, Copy)]
pub struct PortalRoomTree<'a> {
    pub root: &'a PortalRoomNode,
    pub planes: &'a [[f32; 4]],
}

/// Geometry and owner state supplied for an explicitly registered cell.
#[derive(Clone, Copy)]
pub enum PortalPreviewCell<'a> {
    Room(Option<PortalRoomTree<'a>>),
    Occluder {
        disabled: bool,
        owner_world_box: Option<[f32; 6]>,
        positions: &'a [[f32; 3]],
        triangles: &'a [[usize; 3]],
    },
}

#[derive(Debug)]
pub struct PortalLinkGeometry {
    pub opening: PortalOpening,
    pub area: f32,
}

/// One usable marker volume, with the requests and any resulting geometry.
#[derive(Debug)]
pub struct PortalMarkerPreview<K> {
    pub frustum: PortalMarkerFrustum,
    pub dispatch: PortalDispatch<K>,
    /// Each slot corresponds to a request in dispatch order. A request can yield no opening.
    pub openings: Vec<Option<PortalLinkGeometry>>,
}

impl<K: Copy + Eq + Hash> PortalCellOrder<K> {
    /// Preview the importer's cell scan and opening calls for a supplied marker pose.
    /// A marker without a second normal skips the cell scan. Each registered identity
    /// must have an input, even if it is a room without a tree or a disabled occluder.
    pub fn preview_marker(
        &self,
        marker: &PortalMarkerMesh,
        scene_matrix: &[f32; 16],
        cells: &HashMap<K, PortalPreviewCell<'_>>,
    ) -> Result<Option<PortalMarkerPreview<K>>, String> {
        let Some(frustum) = portal_marker_frustum(marker, scene_matrix)? else {
            return Ok(None);
        };
        let dispatch = self.dispatch(|key| {
            let cell = cells
                .get(&key)
                .ok_or("missing registered portal cell input")?;
            cell.intersects(&frustum)
        })?;
        let requests = match &dispatch {
            PortalDispatch::NoHits | PortalDispatch::TooMany(_) => &[][..],
            PortalDispatch::Outdoor(request) => std::slice::from_ref(request),
            PortalDispatch::Reciprocal(requests) => requests.as_slice(),
        };
        let openings = requests
            .iter()
            .map(|request| {
                let target = request.target.map(|key| cells[&key]);
                cells[&request.source].opening(target, &frustum)
            })
            .collect::<Result<_, _>>()?;
        Ok(Some(PortalMarkerPreview {
            frustum,
            dispatch,
            openings,
        }))
    }
}

impl PortalPreviewCell<'_> {
    fn intersects(self, frustum: &PortalMarkerFrustum) -> Result<bool, String> {
        match self {
            Self::Room(Some(tree)) => Ok(!room_frustum_fragments(
                tree.root,
                tree.planes,
                &frustum.planes,
                &frustum.corners,
            )?
            .is_empty()),
            Self::Room(None) => Ok(false),
            Self::Occluder {
                disabled,
                owner_world_box,
                positions,
                triangles,
            } => Ok(occluder_frustum_hit(
                disabled,
                owner_world_box,
                positions,
                triangles,
                &frustum.planes,
            )?
            .is_some()),
        }
    }

    fn opening(
        self,
        target: Option<Self>,
        frustum: &PortalMarkerFrustum,
    ) -> Result<Option<PortalLinkGeometry>, String> {
        match self {
            Self::Room(Some(tree)) => {
                let Some(opening) =
                    portal_room_frustum(tree.root, tree.planes, &frustum.planes)?.opening
                else {
                    return Ok(None);
                };
                let area =
                    portal_point_area(&opening.corners).ok_or("nonfinite room portal area")?;
                Ok(Some(PortalLinkGeometry { opening, area }))
            }
            Self::Room(None) => Ok(None),
            Self::Occluder { .. } => {
                let target_room = match target {
                    Some(Self::Room(Some(tree))) => Some((tree.root, tree.planes)),
                    _ => None,
                };
                Ok(
                    occluder_portal_opening(target_room, &frustum.planes)?.map(|geometry| {
                        PortalLinkGeometry {
                            opening: geometry.opening,
                            area: geometry.area,
                        }
                    }),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bounds::spatial::{PortalLinkRequest, PortalRoomFragment, PortalRoomNodeKind},
        lrent::IDENTITY,
    };

    fn marker() -> PortalMarkerMesh {
        PortalMarkerMesh {
            positions: vec![[-1.; 3], [1.; 3]],
            normals: vec![[0., 1., 0.], [0., 0., 1.]],
        }
    }

    fn room(vertices: Vec<[f32; 3]>) -> PortalRoomNode {
        PortalRoomNode {
            sphere: None,
            kind: PortalRoomNodeKind::Leaf(vec![PortalRoomFragment {
                source_triangle: 0,
                vertices,
            }]),
        }
    }

    #[test]
    fn mixed_reciprocal_calls_use_the_room_plane_and_keep_registration_order() {
        let vertices = [[-2., -2., 0.], [2., -2., 0.], [0., 2., 0.]];
        let root = room(vertices.to_vec());
        let cells = HashMap::from([
            (
                1,
                PortalPreviewCell::Room(Some(PortalRoomTree {
                    root: &root,
                    planes: &[[0., -0., 1., 0.]],
                })),
            ),
            (
                2,
                PortalPreviewCell::Occluder {
                    disabled: false,
                    owner_world_box: Some([-2., -2., 0., 2., 2., 0.]),
                    positions: &vertices,
                    triangles: &[[0, 1, 2]],
                },
            ),
        ]);
        let mesh = marker();
        let mut order = PortalCellOrder::default();
        order.register(2);
        let outdoor = order
            .preview_marker(&mesh, &IDENTITY, &cells)
            .unwrap()
            .unwrap();
        assert_eq!(
            outdoor.dispatch,
            PortalDispatch::Outdoor(PortalLinkRequest {
                source: 2,
                target: None
            })
        );
        assert!(matches!(&outdoor.openings[..], [None]));

        order.register(1);
        let preview = order
            .preview_marker(&mesh, &IDENTITY, &cells)
            .unwrap()
            .unwrap();
        assert_eq!(
            preview.dispatch,
            PortalDispatch::Reciprocal([
                PortalLinkRequest {
                    source: 2,
                    target: Some(1)
                },
                PortalLinkRequest {
                    source: 1,
                    target: Some(2)
                },
            ])
        );
        let [Some(occluder), Some(room)] = &preview.openings[..] else {
            panic!("expected both sides of the opening");
        };
        let mut reversed = room.opening.corners;
        reversed.reverse();
        assert_eq!(occluder.opening.corners, reversed);
        assert_eq!(
            occluder.opening.normal.map(f32::to_bits),
            [-0., 0., -1_f32].map(f32::to_bits)
        );
        assert_eq!(occluder.area.to_bits(), room.area.to_bits());

        order.register(2);
        let overloaded = order
            .preview_marker(&mesh, &IDENTITY, &cells)
            .unwrap()
            .unwrap();
        assert_eq!(overloaded.dispatch, PortalDispatch::TooMany(vec![2, 1, 2]));
        assert!(overloaded.openings.is_empty());
    }

    #[test]
    fn a_room_can_select_without_an_opening_and_a_marker_can_skip_before_selection() {
        let root = room(vec![[0., 0., 0.], [1., -1., 0.], [0., 1., -1.]]);
        let normal = 1.0_f32 / 3.0_f32.sqrt();
        let planes = [[normal, normal, normal, 0.]];
        let cells = HashMap::from([
            (1, PortalPreviewCell::Room(None)),
            (
                2,
                PortalPreviewCell::Room(Some(PortalRoomTree {
                    root: &root,
                    planes: &planes,
                })),
            ),
        ]);
        let mut order = PortalCellOrder::default();
        order.register(1);
        let mut mesh = marker();
        let empty = order
            .preview_marker(&mesh, &IDENTITY, &cells)
            .unwrap()
            .unwrap();
        assert_eq!(empty.dispatch, PortalDispatch::NoHits);
        assert!(empty.openings.is_empty());
        order.register(2);
        let outdoor = order
            .preview_marker(&mesh, &IDENTITY, &cells)
            .unwrap()
            .unwrap();
        assert_eq!(
            outdoor.dispatch,
            PortalDispatch::Outdoor(PortalLinkRequest {
                source: 2,
                target: None
            })
        );
        assert!(matches!(&outdoor.openings[..], [None]));

        order.register(3);
        assert_eq!(
            order.preview_marker(&mesh, &IDENTITY, &cells).unwrap_err(),
            "missing registered portal cell input"
        );
        mesh.normals.fill([0., 0., 1.]);
        assert!(
            order
                .preview_marker(&mesh, &IDENTITY, &cells)
                .unwrap()
                .is_none()
        );
    }
}
