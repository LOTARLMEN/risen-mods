use std::collections::BTreeMap;
use std::error::Error;

use risen_formats::{
    bounds::spatial::{
        self, PortalMarkerMesh, PortalRoomFragment, PortalRoomNode, PortalRoomNodeKind,
    },
    lrent::IDENTITY,
    vfs::GameVfs,
};
use serde::Serialize;

use super::{Opening, RoomTree, StoredNode, fragment_bits};

pub(super) const POSES: [(&str, [f32; 16]); 3] = [
    ("identity", IDENTITY),
    (
        "rotated_translated",
        [
            0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0., 10., 20., 30., 1.,
        ],
    ),
    (
        "oblique",
        [
            0.8, 0.6, 0., 0., -0.6, 0.8, 0., 0., 0., 0., 1., 0., -13., 7., 4., 1.,
        ],
    ),
];

#[derive(Serialize)]
pub(super) struct Report {
    poses: BTreeMap<&'static str, [u32; 16]>,
    pub(super) markers: BTreeMap<String, Marker>,
    fixtures: BTreeMap<&'static str, Marker>,
}

#[derive(Serialize)]
pub(super) struct Marker {
    pub(super) positions: Vec<[u32; 3]>,
    pub(super) normals: Vec<[u32; 3]>,
    volumes: BTreeMap<&'static str, Option<Volume>>,
}

#[derive(Serialize)]
struct Volume {
    geometry: Geometry,
    rooms: BTreeMap<usize, RoomIntersection>,
}

#[derive(Serialize)]
struct Geometry {
    normals: [usize; 2],
    axes_bits: [u32; 16],
    local_box_bits: [u32; 6],
    planes: [[u32; 4]; 6],
    corners: [[u32; 3]; 8],
}

#[derive(Serialize)]
struct RoomIntersection {
    fragments: Vec<(usize, Vec<[u32; 3]>)>,
    opening: Option<Opening>,
}

type RoomInputs = BTreeMap<usize, (PortalRoomNode, Vec<[f32; 4]>)>;

pub(super) fn run(
    vfs: &GameVfs,
    source: &BTreeMap<String, RoomTree>,
) -> Result<Report, Box<dyn Error>> {
    let mut rooms = BTreeMap::new();
    for (key, room) in source.iter().filter(|(key, _)| key.contains("/Testlevel/")) {
        let entity = key
            .rsplit_once('#')
            .ok_or("missing room entity")?
            .1
            .split_once('/')
            .ok_or("missing room mesh")?
            .0
            .parse()?;
        let mut planes = Vec::new();
        let tree = stored_tree(
            room.stored.as_ref().ok_or("missing stored room tree")?,
            &mut planes,
        )?;
        assert!(rooms.insert(entity, (tree, planes)).is_none());
    }
    let mut markers = BTreeMap::new();
    for entry in vfs.files("data/common/meshes", "._xmsh") {
        let name = entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        if !name.contains("portal") || name.contains("_portalhull") {
            continue;
        }
        let bytes = vfs.read(entry)?;
        let mesh = PortalMarkerMesh::read_xmsh(&bytes)
            .map_err(|error| format!("{}: {error}", entry.path))?;
        markers.insert(entry.path.clone(), inspect(&mesh, &rooms)?);
        assert_eq!(
            vfs.read(entry)?,
            bytes,
            "marker source changed: {}",
            entry.path
        );
    }
    let fixtures = [
        (
            "nonunit_oblique",
            [[0., 0., 1.], [1.2, 0., 1.6], [0.48, 0.8, -0.36]],
        ),
        (
            "tiny_up_fallback",
            [[0.0001, 0., 0.], [0., 0., 1.], [0., 0., 1.]],
        ),
        ("parallel", [[1., 0., 0.]; 3]),
    ]
    .into_iter()
    .map(|(name, normals)| {
        let mesh = PortalMarkerMesh {
            positions: vec![[-2., -3., -5.], [2., 3., 5.], [3., -4., 1.]],
            normals: normals.to_vec(),
        };
        Ok((name, inspect(&mesh, &RoomInputs::new())?))
    })
    .collect::<Result<_, String>>()?;
    Ok(Report {
        poses: POSES
            .map(|(key, pose)| (key, pose.map(f32::to_bits)))
            .into(),
        markers,
        fixtures,
    })
}

fn inspect(mesh: &PortalMarkerMesh, rooms: &RoomInputs) -> Result<Marker, String> {
    let mut volumes = BTreeMap::new();
    for (name, pose) in POSES {
        let Some(frustum) = spatial::portal_marker_frustum(mesh, &pose)? else {
            volumes.insert(name, None);
            continue;
        };
        let mut intersections = BTreeMap::new();
        for (&entity, (tree, planes)) in rooms {
            let result = spatial::portal_room_frustum(tree, planes, &frustum.planes)?;
            let opening = result.opening.map(|o| Opening {
                face: o.face,
                source_triangle: o.source_triangle,
                normal: o.normal.map(f32::to_bits),
                corners: o.corners.map(|point| point.map(f32::to_bits)),
            });
            intersections.insert(
                entity,
                RoomIntersection {
                    fragments: fragment_bits(result.fragments),
                    opening,
                },
            );
        }
        let geometry = Geometry {
            normals: frustum.normal_indices,
            axes_bits: frustum.frame.map(f32::to_bits),
            local_box_bits: frustum.local_box.map(f32::to_bits),
            planes: frustum.planes.map(|plane| plane.map(f32::to_bits)),
            corners: frustum.corners.map(|point| point.map(f32::to_bits)),
        };
        volumes.insert(
            name,
            Some(Volume {
                geometry,
                rooms: intersections,
            }),
        );
    }
    Ok(Marker {
        positions: mesh.positions.iter().map(|p| p.map(f32::to_bits)).collect(),
        normals: mesh.normals.iter().map(|n| n.map(f32::to_bits)).collect(),
        volumes,
    })
}

pub(super) fn stored_tree(node: &StoredNode, planes: &mut Vec<[f32; 4]>) -> Result<PortalRoomNode, String> {
    let mut fragments = node.polygons.iter().map(|polygon| {
        let source_triangle = planes.len();
        planes.push(polygon.plane_bits.map(f32::from_bits));
        let vertices = polygon
            .vertices
            .iter()
            .map(|point| point.map(f32::from_bits))
            .collect();
        PortalRoomFragment {
            source_triangle,
            vertices,
        }
    });
    let kind = if node.leaf {
        PortalRoomNodeKind::Leaf(fragments.collect())
    } else {
        let splitter = fragments.next().ok_or("missing stored room splitter")?;
        if fragments.next().is_some()
            || planes[splitter.source_triangle].map(f32::to_bits) != node.plane_bits
        {
            return Err("unreviewed stored room splitter".into());
        }
        let mut read_child = |child: Option<&StoredNode>| {
            child
                .map(|node| stored_tree(node, planes).map(Box::new))
                .transpose()
        };
        PortalRoomNodeKind::Split {
            splitter,
            negative: read_child(node.negative.as_deref())?,
            positive: read_child(node.positive.as_deref())?,
        }
    };
    Ok(PortalRoomNode { kind, sphere: None })
}
