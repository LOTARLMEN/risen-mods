use crate::{bounds::transform::{is_affine, transform_position}, geometry::Mesh};

/// Geometry supplied to PortalRoom BSP construction. Plane coefficients are
/// [nx, ny, nz, d] in the source triangle order.
#[derive(Debug)]
pub struct PortalRoomMeshInput {
    pub world_positions: Vec<[f32; 3]>,
    pub planes: Vec<[f32; 4]>,
}

/// Preview the PortalRoom triangle input using an explicit mesh and owner matrix.
/// Coefficients use the native reversed triangle winding and single-precision
/// arithmetic. A nonfinite intermediate or an undefined plane rejects the preview.
pub fn portal_room_mesh_input(
    mesh: &Mesh,
    world_matrix: &[f32; 16],
) -> Result<PortalRoomMeshInput, String> {
    mesh.validate().map_err(|error| error.to_string())?;
    if world_matrix.iter().any(|value| !value.is_finite()) {
        return Err("nonfinite room world matrix".into());
    }
    let affine = is_affine(world_matrix);
    let world_positions = mesh.vertices.iter().enumerate().map(|(index, &position)| {
        transform_position(position, world_matrix, affine)
            .ok_or_else(|| format!("nonfinite room world position {index}"))
    }).collect::<Result<Vec<_>, _>>()?;
    let planes = mesh.triangles.iter().enumerate().map(|(index, &[a, b, c])| {
        triangle_plane(world_positions[c as usize], world_positions[b as usize], world_positions[a as usize])
            .ok_or_else(|| format!("undefined room plane {index}"))
    }).collect::<Result<_, _>>()?;
    Ok(PortalRoomMeshInput { world_positions, planes })
}

pub(super) fn length([x, y, z]: [f32; 3]) -> f32 {
    (x * x + y * y + z * z).sqrt()
}

fn direction(from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
    let edge = std::array::from_fn(|axis| to[axis] - from[axis]);
    let magnitude = length(edge);
    if !magnitude.is_finite() {
        return None;
    }
    if magnitude == 0. {
        return Some(edge);
    }
    let scale = 1. / magnitude;
    Some(edge.map(|component| component * scale))
}

fn triangle_plane(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<[f32; 4]> {
    // The constructor normalizes the two consecutive edges before crossing them.
    let [ux, uy, uz] = direction(a, b)?;
    let [vx, vy, vz] = direction(b, c)?;
    let normal = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    let magnitude = length(normal);
    if !magnitude.is_finite() || magnitude == 0. {
        return None;
    }
    let [nx, ny, nz] = normal;
    let distance = -(nx * a[0]) - ny * a[1] - nz * a[2];
    let scale = 1. / magnitude;
    let plane = [nx * scale, ny * scale, nz * scale, distance * scale];
    plane.iter().all(|value| value.is_finite()).then_some(plane)
}
