use crate::{
    bounds::{
        merge_native_box,
        transform::{is_affine, transform_position},
    },
    lrent::{EMPTY_BOX, transform_vector},
};

use super::check_box;

/// The candidate world node box and optional sphere from the same setter call.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldNodePreview {
    pub world_box: [f32; 6],
    /// Radius and center. `None` means the native branch retains the stored node state.
    pub replacement_sphere: Option<[f32; 4]>,
}

/// Preview the world node branch for a dynamic entity with a parent, after setting
/// its local box. Supply the previous world node box and the current tree-validity
/// flag. The native gate compares that flag with the new local-box validity.
pub fn preview_world_node_update(
    local_box: [f32; 6],
    world_matrix: &[f32; 16],
    previous_world_box: [f32; 6],
    tree_valid: bool,
) -> Result<WorldNodePreview, &'static str> {
    preview_world_node(
        local_box,
        world_matrix,
        previous_world_box,
        tree_valid,
        false,
    )
}

pub(super) fn preview_world_node(
    local_box: [f32; 6],
    world_matrix: &[f32; 16],
    previous_world_box: [f32; 6],
    tree_valid: bool,
    matrix_changed: bool,
) -> Result<WorldNodePreview, &'static str> {
    check_box(local_box)?;
    check_box(previous_world_box)?;
    if !world_matrix.iter().all(|component| component.is_finite()) {
        return Err("nonfinite world node matrix");
    }

    let local_valid = local_box != EMPTY_BOX;
    let world_box = if local_valid {
        transform_node_box(local_box, world_matrix)?
    } else {
        EMPTY_BOX
    };
    let replacement_sphere = (matrix_changed || tree_valid != local_valid || world_box != previous_world_box)
        .then(|| native_boundary_sphere(world_box));
    if replacement_sphere.is_some_and(|sphere| sphere.iter().any(|v| !v.is_finite())) {
        return Err("nonfinite world node sphere");
    }
    Ok(WorldNodePreview {
        world_box,
        replacement_sphere,
    })
}

pub(in crate::bounds) fn transform_node_box(
    bounds: [f32; 6],
    matrix: &[f32; 16],
) -> Result<[f32; 6], &'static str> {
    const NONFINITE: &str = "nonfinite world node transform";
    let world_box = if is_affine(matrix) {
        let center = transform_position(box_center(bounds), matrix, true).ok_or(NONFINITE)?;
        let half = std::array::from_fn(|i| (bounds[i + 3] - bounds[i]) * 0.5);
        let extent = transform_vector(half, &matrix.map(f32::abs));
        let [x, y, z] = center;
        let [dx, dy, dz] = extent;
        [x - dx, y - dy, z - dz, dx + x, dy + y, dz + z]
    } else {
        // Native SharedBase jump-table order. The first equal endpoint keeps its bits.
        const CORNERS: [[usize; 3]; 8] = [
            [3, 4, 5],
            [3, 1, 5],
            [0, 1, 5],
            [0, 4, 5],
            [3, 4, 2],
            [3, 1, 2],
            [0, 1, 2],
            [0, 4, 2],
        ];
        let mut world_box = EMPTY_BOX;
        for indices in CORNERS {
            let point =
                transform_position(indices.map(|i| bounds[i]), matrix, false).ok_or(NONFINITE)?;
            let [x, y, z] = point;
            merge_native_box(&mut world_box, [x, y, z, x, y, z]);
        }
        world_box
    };
    check_box(world_box)?;
    Ok(world_box)
}

fn box_center(bounds: [f32; 6]) -> [f32; 3] {
    std::array::from_fn(|i| (bounds[i + 3] + bounds[i]) * 0.5)
}

/// Sphere arithmetic shared by the native dynamic world node and tree setters.
/// The caller checks for overflow before storing the result.
pub(crate) fn native_boundary_sphere(bounds: [f32; 6]) -> [f32; 4] {
    if bounds == EMPTY_BOX {
        return [-f32::MAX, 0., 0., 0.];
    }
    let [dx, dy, dz] = std::array::from_fn(|i| bounds[i + 3] - bounds[i]);
    let radius = (dx * dx + dy * dy + dz * dz).sqrt() * 0.5;
    let [x, y, z] = box_center(bounds);
    [radius, x, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lrent::IDENTITY;

    #[test]
    fn world_box_equality_and_tree_validity_control_the_setter() {
        let bounds = [-1., -1., -1., 1., 1., 1.];
        let unchanged = preview_world_node_update(bounds, &IDENTITY, bounds, true).unwrap();
        assert_eq!(unchanged.replacement_sphere, None);
        let validity = preview_world_node_update(bounds, &IDENTITY, bounds, false).unwrap();
        assert_eq!(
            validity.replacement_sphere,
            Some([3_f32.sqrt(), 0., 0., 0.])
        );
        let empty = preview_world_node_update(EMPTY_BOX, &IDENTITY, bounds, true).unwrap();
        assert_eq!(empty.world_box, EMPTY_BOX);
        assert_eq!(empty.replacement_sphere, Some([-f32::MAX, 0., 0., 0.]));
    }

    #[test]
    fn projected_corner_order_preserves_first_signed_zero() {
        let bounds = [-1., -1., -1., 1., 1., 1.];
        let mut matrix = [-0.; 16];
        matrix[15] = 2.;
        let preview = preview_world_node_update(bounds, &matrix, [0.; 6], true).unwrap();
        assert_eq!(
            preview.world_box.map(f32::to_bits),
            [(-0.0_f32).to_bits(); 6]
        );
        assert_eq!(preview.replacement_sphere, None);
        matrix[15] = 0.;
        let almost_zero = preview_world_node_update(bounds, &matrix, [0.; 6], true).unwrap();
        assert_eq!(almost_zero.world_box.map(f32::to_bits), [0; 6]);
    }

    #[test]
    fn affine_center_and_sphere_refuse_overflow() {
        let huge = [f32::MAX * 0.75; 6];
        assert!(preview_world_node_update(huge, &IDENTITY, [0.; 6], true).is_err());
        let wide = [-1.0e20, 0., 0., 1.0e20, 0., 0.];
        assert_eq!(
            preview_world_node_update(wide, &IDENTITY, [0.; 6], true),
            Err("nonfinite world node sphere")
        );
    }
}
