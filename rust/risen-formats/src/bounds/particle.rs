//! Read-only preview of the noninstanced particle boundary callback.

use crate::lrent::EMPTY_BOX;

use super::{hierarchy::transform_node_box, merge_native_box, valid_box};

/// Values used by the boundary callback from one live record.
#[derive(Debug, Clone, Copy)]
pub struct ParticleBoundarySample {
    pub position: [f32; 3],
    pub extent: [f32; 3],
    /// The second vector tested for zero length, at record offset 0x6c.
    pub secondary: [f32; 3],
    /// The compared fields at record offsets 0xb8 and 0xbc, in that order.
    pub times: [f32; 2],
    /// The fields tested against zero at offsets 0x90 and 0xb0.
    pub positive_fields: [f32; 2],
    pub flags: u32,
}

#[derive(Debug, Clone, Copy)]
pub enum ParticleBoundarySpace {
    Owner,
    /// Records use world coordinates. Supply the native inverse owner matrix.
    World {
        world_to_owner: [f32; 16],
    },
}

#[derive(Debug, PartialEq)]
pub struct ParticleBoundaryPreview {
    pub local_box: [f32; 6],
    pub accepted: usize,
}

/// Replay the callback on a complete ordered snapshot of a noninstanced buffer.
/// An empty accepted set returns the local origin without a coordinate transform.
pub fn preview_particle_boundary(
    records: &[ParticleBoundarySample],
    space: ParticleBoundarySpace,
) -> Result<ParticleBoundaryPreview, &'static str> {
    let mut boundary = EMPTY_BOX;
    let mut accepted = 0;
    for record in records {
        if !record
            .position
            .iter()
            .chain(&record.extent)
            .chain(&record.secondary)
            .chain(&record.times)
            .chain(&record.positive_fields)
            .all(|value| value.is_finite())
        {
            return Err("nonfinite particle boundary record");
        }
        if record.times[0] > record.times[1]
            || record.flags & 1 != 0
            || record.positive_fields.iter().any(|&value| value <= 0.)
            || squared_length(record.extent) == 0.
            || squared_length(record.secondary) == 0.
        {
            continue;
        }
        let [x, y, z] = record.position;
        let [dx, dy, dz] = record.extent;
        for [x, y, z] in [[x - dx, y - dy, z - dz], [x + dx, y + dy, z + dz]] {
            if ![x, y, z].iter().all(|value| value.is_finite()) {
                return Err("particle boundary overflow");
            }
            merge_native_box(&mut boundary, [x, y, z, x, y, z]);
        }
        accepted += 1;
    }
    let local_box = match (accepted, space) {
        (0, _) => [0.; 6],
        (_, ParticleBoundarySpace::Owner) => boundary,
        (_, ParticleBoundarySpace::World { world_to_owner }) => {
            if !world_to_owner.iter().all(|component| component.is_finite()) {
                return Err("nonfinite particle inverse owner matrix");
            }
            transform_node_box(boundary, &world_to_owner)?
        }
    };
    if !valid_box(local_box) || local_box == EMPTY_BOX {
        return Err("invalid particle boundary");
    }
    Ok(ParticleBoundaryPreview {
        local_box,
        accepted,
    })
}

fn squared_length([x, y, z]: [f32; 3]) -> f32 {
    (x * x + y * y) + z * z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lrent::IDENTITY;

    const SAMPLE: ParticleBoundarySample = ParticleBoundarySample {
        position: [15., -5., 10.],
        extent: [3., 5., 7.],
        secondary: [0., 2., 0.],
        times: [1., 2.],
        positive_fields: [1., 2.],
        flags: 0,
    };

    #[test]
    fn particle_preview_filters_each_gate_and_keeps_equal_time() {
        let rejected = [
            ParticleBoundarySample {
                times: [3., 2.],
                ..SAMPLE
            },
            ParticleBoundarySample { flags: 1, ..SAMPLE },
            ParticleBoundarySample {
                positive_fields: [0., 2.],
                ..SAMPLE
            },
            ParticleBoundarySample {
                positive_fields: [1., -1.],
                ..SAMPLE
            },
            ParticleBoundarySample {
                extent: [0.; 3],
                ..SAMPLE
            },
            ParticleBoundarySample {
                secondary: [-0.; 3],
                ..SAMPLE
            },
        ];
        let empty = preview_particle_boundary(&rejected, ParticleBoundarySpace::Owner).unwrap();
        assert_eq!(empty.local_box.map(f32::to_bits), [0; 6]);
        assert_eq!(empty.accepted, 0);
        let mut records = rejected.to_vec();
        records.push(ParticleBoundarySample {
            times: [2., 2.],
            ..SAMPLE
        });
        let preview = preview_particle_boundary(&records, ParticleBoundarySpace::Owner).unwrap();
        assert_eq!(preview.accepted, 1);
        assert_eq!(preview.local_box, [12., -10., 3., 18., 0., 17.]);
    }

    #[test]
    fn particle_preview_transforms_world_union_and_rejects_invalid_input() {
        let mut world_to_owner = IDENTITY;
        world_to_owner[12..15].copy_from_slice(&[-8., -2., 5.]);
        let space = ParticleBoundarySpace::World { world_to_owner };
        assert_eq!(
            preview_particle_boundary(&[SAMPLE], space)
                .unwrap()
                .local_box,
            [4., -12., 8., 10., -2., 22.]
        );
        assert_eq!(
            preview_particle_boundary(&[], space)
                .unwrap()
                .local_box
                .map(f32::to_bits),
            [0; 6]
        );
        for invalid in [
            ParticleBoundarySample {
                position: [f32::NAN, 0., 0.],
                ..SAMPLE
            },
            ParticleBoundarySample {
                position: [f32::MAX, 0., 0.],
                extent: [f32::MAX, 0., 0.],
                ..SAMPLE
            },
        ] {
            assert!(preview_particle_boundary(&[invalid], space).is_err());
        }
    }
}
