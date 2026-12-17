//! Reviewed authored-only short boundary callbacks, Rev.2045. No set edit authorization.
use crate::{props::PropertyObject, value::Value};
use super::valid_box;

pub const CLASSES: &[&str] = &[
    "eCArea_StringProperty_PS", "eCPointLight_PS", "eCStaticAmbientLight_PS",
    "eCStaticPointLight_PS", "eCDirectionalLight_PS", "eCHemisphere_PS",
    "eCSkydome_PS", "eCPrecipitation_PS",
];

pub(super) fn field(object: &PropertyObject, strings: &[String], name: &str, ty: &str) -> Result<Value, String> {
    let body = object.body.as_ref().ok_or("missing boundary object")?;
    let mut found = body.props.list.iter().filter(|p| strings.get(p.name.0 as usize).is_some_and(|s| s == name));
    let p = found.next().ok_or_else(|| format!("missing boundary field {name}"))?;
    if found.next().is_some() || p.version != 30 || strings.get(p.ty.0 as usize).map(String::as_str) != Some(ty) {
        return Err(format!("unreviewed boundary field {name}"));
    }
    p.typed(strings).map_err(|e| e.to_string())
}

/// Only the registered fields consumed by the native callback are required; omitted fields
/// do not receive assumed defaults. All unrelated fields/payloads are retained by the caller.
pub fn local_boundary(object: &PropertyObject, strings: &[String]) -> Result<[f32; 6], String> {
    let b = match object.class(strings) {
        "eCDirectionalLight_PS" | "eCHemisphere_PS" => {
            // Initial SharedBase g_fHuge; not infinity and not the sky literal.
            let huge = f32::from_bits(0x5d5e0b6b);
            [-huge, -huge, -huge, huge, huge, huge]
        }
        "eCSkydome_PS" | "eCPrecipitation_PS" => {
            let huge = f32::from_bits(0x501502f9);
            [-huge, -huge, -huge, huge, huge, huge]
        }
        "eCArea_StringProperty_PS" => {
            let Value::Range3(b) = field(object, strings, "AreaBox", "bCRange3")? else {
                return Err("invalid AreaBox boundary".into());
            };
            b
        }
        "eCPointLight_PS" | "eCStaticAmbientLight_PS" | "eCStaticPointLight_PS" => {
            let Value::Float(radius) = field(object, strings, "Range", "float")? else {
                return Err("invalid light Range".into());
            };
            let Value::Vector3(center) = field(object, strings, "Offset", "bCVector")? else {
                return Err("invalid light Offset".into());
            };
            std::array::from_fn(|i| if i < 3 { center[i] - radius } else { center[i - 3] + radius })
        }
        _ => return Err("unreviewed short boundary callback".into()),
    };
    if !valid_box(b) { return Err("invalid or overflowing short boundary".into()); }
    Ok(b)
}

/// SharedBase bCVector2::GetMagnitude uses separate f32 squares/add and sqrt.
/// hypot rescales its inputs and therefore does not reproduce native rounding/overflow.
pub fn billboard_radius(size: [f32; 2]) -> Result<f32, String> {
    let squared = size[0] * size[0] + size[1] * size[1];
    let radius = squared.sqrt() * 0.5;
    if !size.iter().all(|v| v.is_finite()) || !radius.is_finite() {
        return Err("billboard magnitude overflows or is nonfinite".into());
    }
    Ok(radius)
}

/// Engine 0x658820 for an attached ordinary layer owner only. The schema and the
/// HasVisual/type14 checks are independent of mass, PhysicsEnabled and cached body state.
pub fn attached_rigid_body_boundary(object: &PropertyObject, strings: &[String],
    has_visual: Option<bool>, has_collider: bool) -> Result<Option<[f32; 6]>, String>
{
    crate::property_sets::rigid_body::check_rigid_body_schema(object, strings)?;
    if has_visual == Some(true) || has_collider { return Ok(None); }
    if has_visual == Some(false) { return Ok(Some([0.; 6])); }
    Err("unknown rigid-body owner visual predicate".into())
}

/// Direct template attachment bypasses HasVisual, but the ordinary body's second
/// type14 lookup still uses its attached template's property-set map. No instance
/// creator or inherited-template resolution follows from this raw callback model.
pub fn template_rigid_body_boundary(object: &PropertyObject, strings: &[String],
    has_collider: bool) -> Result<Option<[f32; 6]>, String>
{
    crate::property_sets::rigid_body::check_rigid_body_schema(object, strings)?;
    Ok(if has_collider { None } else { Some([0.; 6]) })
}
