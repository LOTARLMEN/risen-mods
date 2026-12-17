//! Read-only local boundary refresh for ordinary retained physical sets.

use crate::{lrent::EMPTY_BOX, property_sets::collider::ShapeData};

use super::{
    collider::owner_scale,
    hierarchy::{check_box, dynamic_local_boundary_from_union},
    merge_native_box,
};

/// When the native empty box overflows under positive scaling, its lower
/// endpoints become positive infinity and its upper endpoints negative infinity.
pub const OVERFLOWED_EMPTY_COLLIDER_BOX: [f32; 6] = [
    f32::INFINITY,
    f32::INFINITY,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::NEG_INFINITY,
    f32::NEG_INFINITY,
];

#[derive(Debug, Clone, Copy)]
pub enum PhysicalBoundarySet<'a> {
    Illumination,
    Collider(&'a [ShapeData]),
    RigidBody,
}

#[derive(Debug, Clone, Copy)]
pub enum PhysicalBoundaryOwner<'a> {
    Dynamic {
        /// The world matrix available to callbacks after any template transfer.
        world: &'a [f32; 16],
        local_translation: [f32; 3],
        has_visual: bool,
    },
    DirectTemplate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalBoundaryPreview {
    /// Effective scratch boxes in set array order after the respective callbacks.
    pub outputs: Vec<[f32; 6]>,
    pub local_box: [f32; 6],
}

/// Refresh a supplied sequence of ordinary physical and illumination sets, using
/// their decoded shape snapshot. The callbacks visit the set array in reverse order
/// and share an output box. A direct template's empty union stays empty.
/// For an instance patched from a template, supply its final attached sets and pose.
pub fn preview_physical_local_boundary(
    owner: PhysicalBoundaryOwner<'_>,
    sets: &[PhysicalBoundarySet<'_>],
) -> Result<PhysicalBoundaryPreview, String> {
    let has_collider = sets
        .iter()
        .any(|set| matches!(set, PhysicalBoundarySet::Collider(_)));
    let nonvisual_world = match owner {
        PhysicalBoundaryOwner::Dynamic {
            world,
            has_visual: false,
            ..
        } => Some(world),
        _ => None,
    };
    let body_provides_origin = !has_collider
        && !matches!(
            owner,
            PhysicalBoundaryOwner::Dynamic {
                has_visual: true,
                ..
            }
        );

    let mut outputs = vec![EMPTY_BOX; sets.len()];
    let mut scratch = EMPTY_BOX;
    let mut local_box = EMPTY_BOX;
    for (set, output) in sets.iter().zip(&mut outputs).rev() {
        match set {
            PhysicalBoundarySet::Illumination => scratch = EMPTY_BOX,
            PhysicalBoundarySet::Collider(shapes) => {
                update_collider_output(&mut scratch, shapes, nonvisual_world)?;
            }
            PhysicalBoundarySet::RigidBody if body_provides_origin => scratch = [0.; 6],
            PhysicalBoundarySet::RigidBody => {}
        }
        // A raw shape must pass check_box in update_collider_output. Only the
        // generated overflow of an empty union can reach this exception.
        if scratch != OVERFLOWED_EMPTY_COLLIDER_BOX {
            check_box(scratch)?;
        }
        *output = scratch;
        merge_native_box(&mut local_box, scratch);
    }
    if let PhysicalBoundaryOwner::Dynamic {
        local_translation, ..
    } = owner
    {
        local_box = dynamic_local_boundary_from_union(local_box, local_translation)?;
    }
    Ok(PhysicalBoundaryPreview { outputs, local_box })
}

fn update_collider_output(
    scratch: &mut [f32; 6],
    shapes: &[ShapeData],
    nonvisual_world: Option<&[f32; 16]>,
) -> Result<(), String> {
    if nonvisual_world.is_some() {
        *scratch = EMPTY_BOX;
    }
    for shape in shapes {
        if nonvisual_world.is_none() && !shape.override_entity_aabb {
            continue;
        }
        let bounds = shape.outer_aabb;
        check_box(bounds).map_err(|_| "unsupported collider outer boundary")?;
        merge_native_box(scratch, bounds);
    }
    if let Some(world) = nonvisual_world {
        let scale = owner_scale(world)?;
        if scale != 1.0 {
            *scratch = scratch.map(|value| value * scale);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(bounds: [f32; 6], overrides: bool) -> ShapeData {
        ShapeData {
            layout: crate::property_sets::collider::ShapeLayout::Current,
            kind: 3,
            outer_aabb: bounds,
            override_entity_aabb: overrides,
            nonfinite: Vec::new(),
        }
    }

    #[test]
    fn collider_uses_final_world_axis_and_suppressed_body_retains_scratch() {
        let overriding = [-0., -1., -2., 2., 3., 4.];
        let second = [0., -4., -2., 6., 3., 4.];
        let shapes = [shape(overriding, true), shape(second, false)];
        let sets = [
            PhysicalBoundarySet::RigidBody,
            PhysicalBoundarySet::Collider(&shapes),
            PhysicalBoundarySet::Illumination,
        ];
        let mut world = [0.; 16];
        world[..3].copy_from_slice(&[3., 4., 0.]);
        let attached =
            preview_physical_local_boundary(PhysicalBoundaryOwner::DirectTemplate, &sets).unwrap();
        let moved = preview_physical_local_boundary(
            PhysicalBoundaryOwner::Dynamic {
                world: &world,
                local_translation: [100.; 3],
                has_visual: false,
            },
            &sets,
        )
        .unwrap();
        assert_eq!(attached.outputs, [overriding, overriding, EMPTY_BOX]);
        assert_eq!(moved.outputs, [moved.local_box, moved.local_box, EMPTY_BOX]);
        assert_eq!(moved.local_box, [-0., -20., -10., 30., 15., 20.]);
        assert_eq!(moved.local_box[0].to_bits(), (-0.0_f32).to_bits());
    }

    #[test]
    fn empty_template_and_dynamic_fallbacks_are_distinct() {
        let mut world = [0.; 16];
        world[0] = 1.;
        let dynamic = PhysicalBoundaryOwner::Dynamic {
            world: &world,
            local_translation: [10., -20., 30.],
            has_visual: false,
        };
        let direct = PhysicalBoundaryOwner::DirectTemplate;
        let bounds = [-3., -2., -1., 1., 2., 3.];
        let shapes = [shape(EMPTY_BOX, false), shape(bounds, false)];
        let sets = [PhysicalBoundarySet::Collider(&shapes)];
        assert_eq!(
            preview_physical_local_boundary(direct, &sets)
                .unwrap()
                .local_box,
            EMPTY_BOX
        );
        assert_eq!(
            preview_physical_local_boundary(dynamic, &sets)
                .unwrap()
                .local_box,
            bounds
        );
        let empty = [PhysicalBoundarySet::Collider(&[])];
        assert_eq!(
            preview_physical_local_boundary(dynamic, &empty)
                .unwrap()
                .local_box,
            [9., -21., 29., 11., -19., 31.]
        );
        assert_eq!(
            preview_physical_local_boundary(dynamic, &[PhysicalBoundarySet::RigidBody])
                .unwrap()
                .local_box,
            [0.; 6]
        );
        world[0] = 0.5;
        let unsupported = PhysicalBoundaryOwner::Dynamic {
            world: &world,
            local_translation: [0.; 3],
            has_visual: false,
        };
        assert!(preview_physical_local_boundary(unsupported, &empty).is_err());
    }

    #[test]
    fn scaled_empty_overflow_keeps_the_callback_bits_and_leaves_the_owner_union_empty() {
        let shapes = [shape(EMPTY_BOX, false)];
        let mut world = [0.; 16];
        world[0] = 1.0001;
        let owner = PhysicalBoundaryOwner::Dynamic {
            world: &world,
            local_translation: [8., 10., 12.],
            has_visual: false,
        };
        let sets = [
            PhysicalBoundarySet::RigidBody,
            PhysicalBoundarySet::Collider(&shapes),
        ];
        let preview = preview_physical_local_boundary(owner, &sets).unwrap();
        assert_eq!(preview.outputs, [OVERFLOWED_EMPTY_COLLIDER_BOX; 2]);
        assert_eq!(preview.local_box, [7., 9., 11., 9., 11., 13.]);

        let malformed = [shape(OVERFLOWED_EMPTY_COLLIDER_BOX, false)];
        let sets = [PhysicalBoundarySet::Collider(&malformed)];
        assert!(preview_physical_local_boundary(owner, &sets).is_err());
    }
}
