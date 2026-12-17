use std::collections::{BTreeMap, HashMap};

use risen_formats::{
    bounds::spatial::{
        PortalCellOrder, PortalDispatch, PortalMarkerMesh, PortalPreviewCell, PortalRoomFragment,
        PortalRoomNode, PortalRoomNodeKind, PortalRoomTree, portal_marker_frustum,
    },
    lrent::IDENTITY,
};
use serde::Serialize;

use super::{Opening, RoomTree, marker_survey, occluder_frustum_survey::Occluder};

#[derive(Serialize)]
pub(super) struct Report {
    cells: Vec<String>,
    mounted: Vec<Case>,
    fixtures: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    marker: String,
    pose: [u32; 16],
    order: Vec<usize>,
    output: Option<Dispatch>,
}

#[derive(Serialize)]
struct Dispatch {
    requests: Vec<(usize, Option<usize>)>,
    diagnostic: Vec<usize>,
    openings: Vec<Option<Geometry>>,
}

#[derive(Serialize)]
struct Geometry {
    opening: Opening,
    area: u32,
}

pub(super) fn run(
    markers: &marker_survey::Report,
    rooms: &BTreeMap<String, RoomTree>,
    occluders: &BTreeMap<String, Occluder>,
) -> Result<Report, String> {
    let mut paths: Vec<_> = rooms.keys().chain(occluders.keys()).cloned().collect();
    paths.sort();
    let rooms = rooms
        .iter()
        .map(|(key, room)| {
            let mut planes = Vec::new();
            let tree = marker_survey::stored_tree(
                room.stored.as_ref().ok_or("missing stored room tree")?,
                &mut planes,
            )?;
            Ok((key, (tree, planes)))
        })
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let positions: BTreeMap<_, Vec<_>> = occluders
        .iter()
        .map(|(key, cell)| {
            let positions = cell
                .positions
                .iter()
                .map(|p| p.map(f32::from_bits))
                .collect();
            (key, positions)
        })
        .collect();
    let cells = paths
        .iter()
        .enumerate()
        .map(|(index, key)| {
            let cell = if let Some((root, planes)) = rooms.get(key) {
                PortalPreviewCell::Room(Some(PortalRoomTree { root, planes }))
            } else {
                let cell = &occluders[key];
                PortalPreviewCell::Occluder {
                    disabled: false,
                    owner_world_box: Some(cell.owner_box.map(f32::from_bits)),
                    positions: &positions[key],
                    triangles: &cell.triangles,
                }
            };
            (index, cell)
        })
        .collect();
    let forward: Vec<_> = (0..paths.len()).collect();
    let reverse: Vec<_> = forward.iter().rev().copied().collect();
    let mut mounted = Vec::new();
    for (name, marker) in &markers.markers {
        let mesh = PortalMarkerMesh {
            positions: marker
                .positions
                .iter()
                .map(|p| p.map(f32::from_bits))
                .collect(),
            normals: marker
                .normals
                .iter()
                .map(|p| p.map(f32::from_bits))
                .collect(),
        };
        for (_, pose) in marker_survey::POSES {
            for order in [&forward, &reverse] {
                mounted.push(inspect(name, &mesh, pose, order, &cells)?);
            }
        }
        if markers
            .markers
            .first_key_value()
            .is_some_and(|(first, _)| first == name)
        {
            let volume = portal_marker_frustum(&mesh, &IDENTITY)?.ok_or("missing probe volume")?;
            let center: [f32; 3] = std::array::from_fn(|i| {
                volume.corners.iter().map(|point| point[i]).sum::<f32>() * 0.125
            });
            for (key, cell) in occluders {
                let [a, b, c] = cell.triangles[0].map(|index| positions[key][index]);
                let mut pose = IDENTITY;
                for i in 0..3 {
                    pose[12 + i] = ((a[i] + b[i]) + c[i]) / 3. - center[i];
                }
                mounted.push(inspect(name, &mesh, pose, &forward, &cells)?);
            }
        }
    }
    Ok(Report {
        cells: paths,
        mounted,
        fixtures: fixtures()?,
    })
}

fn inspect(
    name: &str,
    mesh: &PortalMarkerMesh,
    pose: [f32; 16],
    order: &[usize],
    inputs: &HashMap<usize, PortalPreviewCell<'_>>,
) -> Result<Case, String> {
    let mut registrations = PortalCellOrder::default();
    for &cell in order {
        registrations.register(cell);
    }
    let output = registrations
        .preview_marker(mesh, &pose, inputs)?
        .map(|preview| {
            let (requests, diagnostic) = match preview.dispatch {
                PortalDispatch::NoHits => (Vec::new(), Vec::new()),
                PortalDispatch::TooMany(cells) => (Vec::new(), cells),
                PortalDispatch::Outdoor(request) => {
                    (vec![(request.source, request.target)], Vec::new())
                }
                PortalDispatch::Reciprocal(requests) => (
                    requests
                        .map(|request| (request.source, request.target))
                        .into(),
                    Vec::new(),
                ),
            };
            let openings = preview
                .openings
                .into_iter()
                .map(|geometry| {
                    geometry.map(|geometry| Geometry {
                        opening: Opening {
                            face: geometry.opening.face,
                            source_triangle: geometry.opening.source_triangle,
                            normal: geometry.opening.normal.map(f32::to_bits),
                            corners: geometry
                                .opening
                                .corners
                                .map(|point| point.map(f32::to_bits)),
                        },
                        area: geometry.area.to_bits(),
                    })
                })
                .collect();
            Dispatch {
                requests,
                diagnostic,
                openings,
            }
        });
    Ok(Case {
        marker: name.into(),
        pose: pose.map(f32::to_bits),
        order: order.into(),
        output,
    })
}

fn fixtures() -> Result<Vec<Case>, String> {
    let mesh = PortalMarkerMesh {
        positions: vec![[-1.; 3], [1.; 3]],
        normals: vec![[0., 1., 0.], [0., 0., 1.]],
    };
    let flat = [[-2., -2., 0.], [2., -2., 0.], [0., 2., 0.]];
    let root = |vertices: [[f32; 3]; 3]| PortalRoomNode {
        sphere: None,
        kind: PortalRoomNodeKind::Leaf(vec![PortalRoomFragment {
            source_triangle: 0,
            vertices: vertices.into(),
        }]),
    };
    let flat_tree = root(flat);
    let oblique_tree = root([[0., 0., 0.], [1., -1., 0.], [0., 1., -1.]]);
    let n = 1.0_f32 / 3.0_f32.sqrt();
    let oblique_plane = [[n, n, n, 0.]];
    let cells = HashMap::from([
        (
            0,
            PortalPreviewCell::Room(Some(PortalRoomTree {
                root: &flat_tree,
                planes: &[[0., -0., 1., 0.]],
            })),
        ),
        (
            1,
            PortalPreviewCell::Occluder {
                disabled: false,
                owner_world_box: Some([-2., -2., 0., 2., 2., 0.]),
                positions: &flat,
                triangles: &[[0, 1, 2]],
            },
        ),
        (
            2,
            PortalPreviewCell::Room(Some(PortalRoomTree {
                root: &oblique_tree,
                planes: &oblique_plane,
            })),
        ),
        (3, PortalPreviewCell::Room(None)),
    ]);
    let orders: &[&[usize]] = &[
        &[3],
        &[0],
        &[1],
        &[2],
        &[0, 1],
        &[1, 0],
        &[1, 1],
        &[0, 2],
        &[1, 0, 1],
    ];
    orders
        .iter()
        .map(|order| inspect("cube", &mesh, IDENTITY, order, &cells))
        .collect()
}
