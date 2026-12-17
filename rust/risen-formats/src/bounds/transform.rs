use crate::lrent::transform_vector;

pub(super) fn is_affine(matrix: &[f32; 16]) -> bool {
    [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.]
}

// SharedBase bCVector::SetTransformed for a finite source and matrix.
pub(super) fn transform_position(
    position: [f32; 3],
    matrix: &[f32; 16],
    affine: bool,
) -> Option<[f32; 3]> {
    let divisor = if affine {
        1.
    } else {
        let [x, y, z] = position;
        let w = x * matrix[3] + y * matrix[7] + z * matrix[11] + matrix[15];
        if !w.is_finite() {
            return None;
        }
        if w.abs() < f32::from_bits(0x3727c5ac) {
            return Some([0.; 3]);
        }
        w
    };
    let linear = transform_vector(position, matrix);
    let result = std::array::from_fn(|axis| {
        let translated = linear[axis] + matrix[12 + axis];
        if affine {
            translated
        } else {
            translated * (1. / divisor)
        }
    });
    result
        .iter()
        .all(|value| value.is_finite())
        .then_some(result)
}
