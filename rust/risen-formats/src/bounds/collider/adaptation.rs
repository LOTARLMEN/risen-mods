//! Pure preview of SetByLocalAABB's live setter arguments, not authored geometry.
use crate::bounds::{hierarchy::transform_node_box, valid_box};

/// Explicit source snapshots from an enabled, live collider's owner.
#[derive(Debug, Clone, Copy)]
pub enum OwnerBounds<'a> {
    LocalNode([f32; 6]),
    WorldTree {
        bounds: [f32; 6],
        /// The inverse world matrix produced for the current owner pose.
        inverse_world: &'a [f32; 16],
    },
}

/// Compute the local box passed to the physics buffer for a reviewed active
/// mode. The caller supplies the mode's source and the runtime `AdaptScale`.
pub fn preview_owner_box(source: OwnerBounds<'_>, scale: f32) -> Result<[f32; 6], &'static str> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err("unsupported collider adaptation scale");
    }
    let bounds = match source {
        OwnerBounds::LocalNode(bounds) if valid_box(bounds) => bounds,
        OwnerBounds::WorldTree { bounds, inverse_world }
            if valid_box(bounds) && inverse_world.iter().all(|v| v.is_finite()) =>
        {
            transform_node_box(bounds, inverse_world)?
        }
        _ => return Err("invalid collider adaptation source"),
    };
    let scaled = if scale == 1.0 {
        bounds
    } else {
        bounds.map(|v| v * scale)
    };
    if !valid_box(scaled) {
        return Err("invalid scaled collider adaptation box");
    }
    Ok(scaled)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Parameters {
    /// The attached triangle or convex mesh keeps its geometry.
    PositionOnly,
    Sphere { radius_metres: f32 },
    Box { dimensions_metres: [f32; 3] },
    Capsule {
        radius_metres: f32,
        /// Native height uses a live radius getter after the radius setter. Without
        /// an explicit stable readback, the resulting height is unknown.
        height_metres: Option<f32>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub center_metres: [f32; 3],
    pub parameters: Parameters,
}

/// Preview native live-shape arguments for triangle meshes, boxes, capsules,
/// spheres and convex meshes (authored kinds 1, 3, 4, 5 and 6).
/// The caller must separately establish the live shape's matching type and the
/// actual local AABB after native source selection, inversion and AdaptScale.
/// No shape existence, setter success, resource load, authored outer-box rewrite
/// or structural permission follows. Zero dimensions may be previewed even if
/// PhysX would reject them. A capsule's optional readback is in metres and must
/// remain stable across the two native getter calls.
pub fn preview(local_box: [f32; 6], kind: u32, capsule_radius_readback: Option<f32>) -> Result<Preview, String> {
    if !valid_box(local_box) { return Err("invalid adaptation input AABB".into()); }
    if !matches!(kind, 1 | 3..=6) { return Err("unsupported AABB setter shape kind".into()); }
    if capsule_radius_readback.is_some() && kind != 4 {
        return Err("capsule readback does not apply to this primitive".into());
    }
    if capsule_radius_readback.is_some_and(|r| !r.is_finite() || r < 0.) {
        return Err("invalid live capsule radius readback".into());
    }
    if capsule_radius_readback.is_some_and(|r| !(r * 2.).is_finite()) {
        return Err("native capsule radius arithmetic overflows".into());
    }
    let cm_to_metres = f32::from_bits(0x3c23d70a);
    // SharedBase GetCenter adds max+min before half scaling. Avoid rearranging
    // overflow-prone additions, fusing operations or normalizing signed zeros.
    let center = std::array::from_fn(|i| ((local_box[i + 3] + local_box[i]) * 0.5) * cm_to_metres);
    if !center.iter().all(|x| x.is_finite()) {
        return Err("native adaptation center arithmetic overflows".into());
    }
    if matches!(kind, 1 | 6) {
        return Ok(Preview { center_metres: center, parameters: Parameters::PositionOnly });
    }
    let extent: [f32; 3] = std::array::from_fn(|i| local_box[i + 3] - local_box[i]);
    if !extent.iter().all(|x| x.is_finite()) {
        return Err("native adaptation extent arithmetic overflows".into());
    }
    let quarter_metres = |v: f32| (v * 0.25) * cm_to_metres;
    let parameters = match kind {
        3 => Parameters::Box { dimensions_metres: extent.map(quarter_metres) },
        5 => {
            // GetMaxExtend uses MAXSS(z,1e-5), MAXSS(y,z), MAXSS(x,y), then half.
            // Equal finite operands select the second operand, including zero bits.
            let max = |a: f32, b: f32| if a > b { a } else { b };
            let minimum = f32::from_bits(0x3727c5ac);
            let max_extend = max(extent[0], max(extent[1], max(extent[2], minimum))) * 0.5;
            Parameters::Sphere { radius_metres: quarter_metres(max_extend) }
        }
        _ => {
            // Native J(A) chooses Z only when strictly greater than X.
            let radius = quarter_metres(if extent[2] > extent[0] { extent[2] } else { extent[0] });
            let height = capsule_radius_readback.map(|readback| {
                let difference = quarter_metres(extent[1]) - readback * 2.;
                let minimum = f32::from_bits(0x3a83126f);
                if minimum > difference { minimum } else { difference }
            });
            if height.is_some_and(|h| !h.is_finite()) {
                return Err("native capsule height arithmetic overflows".into());
            }
            Parameters::Capsule { radius_metres: radius, height_metres: height }
        }
    };
    Ok(Preview { center_metres: center, parameters })
}
