//! Anchor boundary arithmetic. Its runtime Interaction list is not serialized in v2.
use crate::{property_sets::navigation::check_navigation_schema, props::PropertyObject};

/// Native Game.dll 0x7a66f0 starts at origin +/-300, then merges linked Interactions'
/// world positions. This seed is a partial contribution, never a complete local boundary.
/// In particular, MaxUsers=0 and no authored links do not prove an empty runtime list.
pub fn seed_boundary(object: &PropertyObject, strings: &[String]) -> Result<[f32; 6], String> {
    if object.class(strings) != "gCAnchor_PS" {
        return Err("not an Anchor boundary".into());
    }
    check_navigation_schema(object, strings)?;
    Ok([-300., -300., -300., 300., 300., 300.])
}

/// Preview the native callback with an explicit snapshot of all linked Interaction positions.
/// The engine merges world coordinates directly into the seed. Callers supply the complete
/// list from the same runtime state. Authored inspection continues to use only the seed.
pub fn preview_runtime_boundary(
    object: &PropertyObject,
    strings: &[String],
    member_world_positions: &[[f32; 3]],
) -> Result<[f32; 6], String> {
    let mut boundary = seed_boundary(object, strings)?;
    for (index, &[x, y, z]) in member_world_positions.iter().enumerate() {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(format!(
                "nonfinite Anchor Interaction world position at index {index}"
            ));
        }
        super::merge_native_box(&mut boundary, [x, y, z, x, y, z]);
    }
    Ok(boundary)
}
