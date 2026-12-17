//! Read-only eCCollisionShape_PS::GetBoundary attachment branches, Rev.2045.
use crate::{bounds::valid_box, lrent::{EMPTY_BOX, box_union}, props::PropertyObject};
pub mod adaptation;
pub mod resource;

/// Engine 0x652ba4..0x652c60 uses only the first world-matrix basis row. It tests
/// |squared_length - 1| < g_fEpsilon before sqrt, then scales all six coordinates
/// about the origin. This is neither max-axis scaling nor a full matrix transform.
pub fn owner_scale(world: &[f32; 16]) -> Result<f32, String> {
    let [x, y, z] = [world[0], world[1], world[2]];
    if ![x, y, z].iter().all(|v| v.is_finite()) {
        return Err("nonfinite collider owner basis".into());
    }
    // Match separate SSE mulss/addss and their f32 rounding; do not use mul_add/hypot.
    let squared = (x * x + y * y) + z * z;
    if !squared.is_finite() { return Err("collider owner basis magnitude overflows".into()); }
    // SharedBase g_fEpsilon's initial bits, not the unrelated physics 0.0001 threshold.
    let epsilon = f32::from_bits(0x3727c5ac);
    Ok(if (squared - 1.).abs() < epsilon { 1. } else { squared.sqrt() })
}

/// Complete reviewed raw-box contribution, before the entity's later world transform.
/// None means this callback contributed no valid box. This does not validate runtime
/// cooking, creator adaptation, navigation, templates or structural editing policies.
pub fn local_boundary(object: &PropertyObject, strings: &[String], world: &[f32; 16],
    has_visual: bool) -> Result<Option<[f32; 6]>, String>
{
    let merged = raw_boundary(object, strings, has_visual)?;
    let Some(mut merged) = merged else { return Ok(None); };
    if !has_visual {
        let scale = owner_scale(world)?;
        merged = merged.map(|v| v * scale);
        if !valid_box(merged) { return Err("scaled collider boundary overflows".into()); }
    }
    Ok(Some(merged))
}

/// A directly attached eCTemplateEntity sets flag +0x18/0x10 in SetEntity.
/// GetBoundary then merges only OverrideEntityAABB shapes, without HasVisual or
/// a world matrix. This is not the callback of an instance created from this template.
pub fn template_boundary(object: &PropertyObject, strings: &[String]) -> Result<Option<[f32; 6]>, String> {
    raw_boundary(object, strings, true)
}

fn raw_boundary(object: &PropertyObject, strings: &[String], overrides_only: bool) -> Result<Option<[f32; 6]>, String> {
    crate::property_sets::collider::check_collider_schema(object, strings)?;
    let mut merged = EMPTY_BOX;
    for shape in crate::collision::shapes(object, strings).map_err(|e| e.to_string())? {
        if !overrides_only || shape.override_entity_aabb == Some(true) {
            merged = box_union(merged, shape.outer_box.ok_or("invalid collider outer boundary")?);
        }
    }
    Ok(valid_box(merged).then_some(merged))
}

#[cfg(test)]
mod tests {
    use super::owner_scale;
    #[test]
    fn collider_scale_preserves_native_threshold_rounding_and_first_axis_selection() {
        let mut world = crate::lrent::quat_matrix([0., 0., 0., 1.], [100., 200., 300.]);
        for (axis, expected) in [([3., 4., 0.], 5.), ([-3., -4., 0.], 5.),
            ([0., 0., 0.], 0.), ([0.5, 0., 0.], 0.5),
            ([f32::from_bits(0x3f800029), 0., 0.], 1.),
            ([f32::from_bits(0x3f80002a), 0., 0.], f32::from_bits(0x3f80002a))] {
            world[..3].copy_from_slice(&axis);
            world[5] = 999.; world[10] = -30.;
            assert_eq!(owner_scale(&world).unwrap().to_bits(), expected.to_bits());
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX] {
            world[0] = bad;
            assert!(owner_scale(&world).is_err());
        }
    }
}
