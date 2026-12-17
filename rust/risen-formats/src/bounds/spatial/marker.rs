use crate::{
    bin_io::{Reader, Result as ReadResult},
    bounds::transform::{is_affine, transform_position},
    lrent::{EMPTY_BOX, IDENTITY},
    resource,
};

use super::{
    bsp::{Plane, Point, dot},
    frustum::frustum_corners,
};

const MARKER_NORMAL_TOLERANCE: f32 = 0.001;
const LOOK_AT_TOLERANCE: f32 = f32::from_bits(0x3727c5ac);

/// Position and normal values in the order supplied to the portal importer.
#[derive(Debug)]
pub struct PortalMarkerMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
}

impl PortalMarkerMesh {
    /// Read the primary inline float3 position and normal streams of a compiled static mesh.
    /// Index buffers do not contribute to the marker volume.
    pub fn read_xmsh(data: &[u8]) -> ReadResult<Self> {
        let mut header = Reader::new(data);
        if header.bytes(8)? != b"GR01MS02" {
            return header.err("expected MS02 portal marker mesh");
        }
        header.bytes(8)?;
        let payload = header.u32()? as usize;
        let length = header.u32()? as usize;
        let (class, _, class_data) = resource::properties(data)?;
        if class != "eCMeshResource2"
            || class_data.checked_add(2) != Some(payload)
            || payload.checked_add(length) != Some(data.len())
        {
            return header.err("invalid portal marker mesh payload");
        }
        let mut reader = Reader::new(&data[payload..]);
        let mut offsets = [None; 2];
        let mut terminated = false;
        for decl in reader.bytes(128)?.chunks_exact(8) {
            if decl[4] == 17 {
                terminated = true;
                break;
            }
            let slot = match decl {
                [0, 0, _, _, 2, 0, 0, 0] => 0,
                [0, 0, _, _, 2, 0, 3, 0] => 1,
                _ => continue,
            };
            let offset = u16::from_le_bytes([decl[2], decl[3]]) as usize;
            if offsets[slot].replace(offset).is_some() {
                return reader.err("duplicate portal marker vertex semantic");
            }
        }
        let [Some(pos), Some(norm)] = offsets else {
            return reader.err("missing float3 portal marker streams");
        };
        let bytes = reader.u32()? as usize;
        reader.bytes(12)?;
        let stride = reader.u32()? as usize;
        reader.bytes(56)?;
        if !terminated
            || stride == 0
            || bytes == 0
            || !bytes.is_multiple_of(stride)
            || pos.max(norm) + 12 > stride
            || pos.abs_diff(norm) < 12
        {
            return reader.err("invalid portal marker vertex layout");
        }
        let mut positions = Vec::with_capacity(bytes.min(reader.remaining()) / stride);
        let mut normals = Vec::with_capacity(positions.capacity());
        for vertex in reader.bytes(bytes)?.chunks_exact(stride) {
            positions.push(Reader::new(&vertex[pos..]).f32s()?);
            normals.push(Reader::new(&vertex[norm..]).f32s()?);
        }
        if positions
            .iter()
            .chain(&normals)
            .flatten()
            .any(|v| !v.is_finite())
        {
            return reader.err("nonfinite portal marker vertex stream");
        }
        Ok(Self { positions, normals })
    }
}

/// Read-only marker volume. Planes face inward and use the room clipping order.
#[derive(Debug)]
pub struct PortalMarkerFrustum {
    pub normal_indices: [usize; 2],
    pub frame: [f32; 16],
    pub local_box: [f32; 6],
    pub planes: [[f32; 4]; 6],
    pub corners: [[f32; 3]; 8],
}

/// Reproduce the importer volume for one explicitly supplied source scene transform.
/// Return `None` when the importer finds no second normal. Reject malformed streams
/// and undefined arithmetic. Use the resulting planes with `portal_room_frustum`.
pub fn portal_marker_frustum(
    mesh: &PortalMarkerMesh,
    scene_matrix: &[f32; 16],
) -> Result<Option<PortalMarkerFrustum>, String> {
    if mesh.positions.is_empty()
        || mesh.positions.len() != mesh.normals.len()
        || mesh
            .positions
            .iter()
            .chain(&mesh.normals)
            .flatten()
            .any(|v| !v.is_finite())
        || scene_matrix.iter().any(|v| !v.is_finite())
    {
        return Err("invalid portal marker input".into());
    }
    let first = mesh
        .normals
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, normal)| normal[1].abs() < MARKER_NORMAL_TOLERANCE)
        .map_or(0, |(index, _)| index);
    let forward = mesh.normals[first];
    let Some(second) = mesh
        .normals
        .iter()
        .position(|&normal| dot(vector4(forward), normal).abs() < MARKER_NORMAL_TOLERANCE)
    else {
        return Ok(None);
    };
    let frame = marker_frame(forward, mesh.normals[second], scene_matrix)?;
    let inverse = invert_frame(&frame)?;
    let mut local_box = EMPTY_BOX;
    let scene_affine = is_affine(scene_matrix);
    let inverse_affine = is_affine(&inverse);
    for &position in &mesh.positions {
        let world = transform_position(position, scene_matrix, scene_affine);
        let [x, y, z] = world
            .and_then(|point| transform_position(point, &inverse, inverse_affine))
            .ok_or("nonfinite portal marker position")?;
        for (axis, value) in [x, y, z].into_iter().enumerate() {
            if value < local_box[axis] {
                local_box[axis] = value;
            }
            if value > local_box[axis + 3] {
                local_box[axis + 3] = value;
            }
        }
    }
    let [x, y, z, max_x, max_y, max_z] = local_box;
    let planes = [
        [0., 0., 1., -z],
        [0., 0., -1., max_z],
        [1., 0., 0., -x],
        [-1., 0., 0., max_x],
        [0., 1., 0., -y],
        [0., -1., 0., max_y],
    ]
    .map(|[x, y, z, d]| {
        // SharedBase transforms each plane as a row vector by the transposed inverse.
        std::array::from_fn(|axis| {
            let [a, b, c, e] = inverse[4 * axis..4 * axis + 4].try_into().unwrap();
            ((a * x + b * y) + c * z) + e * d
        })
    });
    if planes.iter().flatten().any(|v| !v.is_finite()) {
        return Err("nonfinite portal marker plane".into());
    }
    let corners = frustum_corners(&planes)?;
    Ok(Some(PortalMarkerFrustum {
        normal_indices: [first, second],
        frame,
        local_box,
        planes,
        corners,
    }))
}

fn vector4([x, y, z]: Point) -> Plane {
    [x, y, z, 0.]
}

fn marker_frame(
    forward: Point,
    normal: Point,
    scene_matrix: &[f32; 16],
) -> Result<[f32; 16], String> {
    let forward_squared = dot(vector4(forward), forward);
    if forward_squared == 0. || !forward_squared.is_finite() {
        return Err("undefined portal marker forward axis".into());
    }
    let [mut x, mut y, mut z] = if dot(vector4(normal), normal) > LOOK_AT_TOLERANCE {
        normal
    } else {
        [0., 1., 0.]
    };
    let [fx, fy, fz] = forward;
    let projection = dot(vector4(forward), [x, y, z]) / forward_squared;
    [x, y, z] = [
        x - fx * projection,
        y - fy * projection,
        z - fz * projection,
    ];
    let mut squared = dot(vector4([x, y, z]), [x, y, z]);
    if squared < LOOK_AT_TOLERANCE {
        let projection = (fx * 0. + fy * 0.) + fz;
        [x, y, z] = [
            0. - fx * projection,
            0. - fy * projection,
            1. - fz * projection,
        ];
        squared = dot(vector4([x, y, z]), [x, y, z]);
        if squared < LOOK_AT_TOLERANCE {
            let projection = (fx * 0. + fy) + fz * 0.;
            [x, y, z] = [
                0. - fx * projection,
                1. - fy * projection,
                0. - fz * projection,
            ];
            squared = dot(vector4([x, y, z]), [x, y, z]);
        }
    }
    if squared == 0. || !squared.is_finite() {
        return Err("undefined portal marker up axis".into());
    }
    let scale = 1. / squared.sqrt();
    let [x, y, z] = [x * scale, y * scale, z * scale];
    let mut frame = IDENTITY;
    frame[..3].copy_from_slice(&[y * fz - z * fy, z * fx - x * fz, x * fy - y * fx]);
    frame[4..7].copy_from_slice(&[x, y, z]);
    frame[8..11].copy_from_slice(&forward);
    frame[12..15].copy_from_slice(&scene_matrix[12..15]);
    Ok(frame)
}

fn invert_frame(frame: &[f32; 16]) -> Result<[f32; 16], String> {
    // Retain the native 4x4 cofactor grouping even for an affine frame. Rounding
    // the inverse translation or homogeneous entry separately changes the planes.
    let &[a, b, c, w0, d, e, f, w1, g, h, i, w2, x, y, z, w3] = frame;
    let cf = c * w1 - w0 * f;
    let ci = c * w2 - i * w0;
    let fi = f * w2 - i * w1;
    let fz = w3 * f - z * w1;
    let iz = w3 * i - z * w2;
    let zc = z * w0 - w3 * c;
    let ae = a * e - d * b;
    let ah = a * h - g * b;
    let dh = d * h - g * e;
    let xb = x * b - a * y;
    let dy = d * y - x * e;
    let gy = g * y - x * h;
    let row0 = [
        (e * iz - h * fz) + y * fi,
        -((b * iz + h * zc) + y * ci),
        (b * fz + e * zc) + y * cf,
        -((b * fi - e * ci) + h * cf),
    ];
    let determinant = ((d * row0[1] + a * row0[0]) + g * row0[2]) + x * row0[3];
    if determinant == 0. || !determinant.is_finite() {
        return Err("singular or nonfinite portal marker frame".into());
    }
    let scale = 1. / determinant;
    let inverse = [
        row0,
        [
            -((d * iz - g * fz) + x * fi),
            (g * zc + a * iz) + x * ci,
            -((a * fz + d * zc) + x * cf),
            (a * fi - d * ci) + g * cf,
        ],
        [
            (w1 * gy - w2 * dy) + w3 * dh,
            -((w2 * xb + w0 * gy) + w3 * ah),
            (w0 * dy + w1 * xb) + w3 * ae,
            -((w0 * dh - w1 * ah) + w2 * ae),
        ],
        [
            -((f * gy - i * dy) + z * dh),
            (i * xb + c * gy) + z * ah,
            -((f * xb + c * dy) + z * ae),
            (c * dh - f * ah) + i * ae,
        ],
    ];
    let inverse = std::array::from_fn(|i| inverse[i / 4][i % 4] * scale);
    if inverse.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite portal marker inverse".into());
    }
    Ok(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bin_io::Writer;

    const POSITIONS: [Point; 2] = [[-2., -3., -5.], [2., 3., 5.]];
    const NORMALS: [Point; 2] = [[0., 1., 0.], [-1., 0., 0.]];

    fn compiled_marker() -> (Vec<u8>, usize) {
        let mut out = Writer::default();
        out.bytes(b"GR01MS02");
        out.u32(40);
        out.bytes(&[0; 28]);
        out.u16(1);
        out.bytes(&[1, 0, 0, 0]);
        out.u16(15);
        out.bytes(b"eCMeshResource2");
        out.bytes(&[0; 11]);
        out.u16(201);
        out.u32(0);
        out.u16(1);
        let payload = out.buf.len();
        let mut declarations = [0; 128];
        declarations[..8].copy_from_slice(&[0, 0, 12, 0, 2, 0, 0, 0]);
        declarations[8..16].copy_from_slice(&[0, 0, 0, 0, 2, 0, 3, 0]);
        declarations[20] = 17;
        out.bytes(&declarations);
        out.u32(48);
        out.bytes(&[0; 12]);
        out.u32(24);
        out.bytes(&[0; 56]);
        for (position, normal) in POSITIONS.into_iter().zip(NORMALS) {
            out.f32s(&normal);
            out.f32s(&position);
        }
        let size = out.buf.len() - payload;
        out.buf[16..20].copy_from_slice(&(payload as u32).to_le_bytes());
        out.buf[20..24].copy_from_slice(&(size as u32).to_le_bytes());
        (out.buf, payload)
    }

    #[test]
    fn marker_vertices_follow_declarations_and_require_complete_streams() {
        let (bytes, payload) = compiled_marker();
        let mesh = PortalMarkerMesh::read_xmsh(&bytes).unwrap();
        assert_eq!(mesh.positions, POSITIONS);
        assert_eq!(mesh.normals, NORMALS);
        for n in 0..bytes.len() {
            assert!(
                PortalMarkerMesh::read_xmsh(&bytes[..n]).is_err(),
                "prefix {n}"
            );
        }
        let mut duplicate = bytes.clone();
        duplicate.copy_within(payload..payload + 8, payload + 16);
        duplicate[payload + 28] = 17;
        assert!(
            PortalMarkerMesh::read_xmsh(&duplicate)
                .unwrap_err()
                .msg
                .contains("duplicate")
        );
        let mut overlapping = bytes;
        overlapping[payload + 2] = 8;
        assert!(
            PortalMarkerMesh::read_xmsh(&overlapping)
                .unwrap_err()
                .msg
                .contains("layout")
        );
    }

    #[test]
    fn marker_uses_normal_order_and_explicit_scene_placement() {
        let mesh = PortalMarkerMesh {
            positions: POSITIONS.to_vec(),
            normals: NORMALS.to_vec(),
        };
        let pose = [
            0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0., 10., 20., 30., 1.,
        ];
        let volume = portal_marker_frustum(&mesh, &pose).unwrap().unwrap();
        assert_eq!(volume.normal_indices, [1, 0]);
        assert_eq!(volume.frame[12..15], [10., 20., 30.]);
        let lo: Point = std::array::from_fn(|axis| {
            volume
                .corners
                .iter()
                .map(|point| point[axis])
                .fold(f32::MAX, f32::min)
        });
        let hi: Point = std::array::from_fn(|axis| {
            volume
                .corners
                .iter()
                .map(|point| point[axis])
                .fold(-f32::MAX, f32::max)
        });
        assert_eq!((lo, hi), ([5., 17., 28.], [15., 23., 32.]));
    }

    #[test]
    fn marker_distinguishes_importer_skip_from_invalid_input() {
        let mut mesh = PortalMarkerMesh {
            positions: POSITIONS.to_vec(),
            normals: vec![[1., 0., 0.]; 2],
        };
        assert!(portal_marker_frustum(&mesh, &IDENTITY).unwrap().is_none());
        mesh.normals = vec![[0., 0., 0.]; 2];
        assert!(
            portal_marker_frustum(&mesh, &IDENTITY)
                .unwrap_err()
                .contains("forward axis")
        );
        mesh.normals = NORMALS.to_vec();
        let mut oversized = IDENTITY;
        oversized[0] = f32::MAX;
        assert!(
            portal_marker_frustum(&mesh, &oversized)
                .unwrap_err()
                .contains("position")
        );
        mesh.normals.pop();
        assert!(portal_marker_frustum(&mesh, &IDENTITY).is_err());
    }
}
