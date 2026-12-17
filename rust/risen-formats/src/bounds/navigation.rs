//! Reviewed native navigation boundary callbacks on authored property snapshots only.
use crate::{props::PropertyObject, property_sets::navigation::check_navigation_schema, value::Value};
use super::{merge_native_box, valid_box};

pub const CLASSES: &[&str] = &["gCNavOffset_PS", "gCNavZone_PS", "gCNegZone_PS", "gCNavPath_PS", "gCPrefPath_PS"];

/// Callback model after strict historical schema inspection. No polygon/path legality,
/// XNAV graph/load equivalence, owner transform or donor/edit eligibility follows.
pub fn local_boundary(object: &PropertyObject, strings: &[String]) -> Result<[f32; 6], String> {
    let class = object.class(strings);
    if !CLASSES.contains(&class) { return Err("unreviewed navigation boundary callback".into()); }
    check_navigation_schema(object, strings)?;
    let props = &object.body.as_ref().unwrap().props;
    let get = |name| props.typed(strings, name).map_err(|e| e.to_string());
    let mut b = [0.; 6]; // Every reviewed callback starts with Clear, including empty arrays.
    if class == "gCNavOffset_PS" {
        let Value::Array(poses) = get("OffsetPose")? else { return Err("invalid OffsetPose array".into()); };
        for pose in poses {
            let Value::Motion { position: p, .. } = pose.value else { return Err("invalid OffsetPose motion".into()); };
            merge_native_box(&mut b, [p[0], p[1], p[2], p[0], p[1], p[2]]);
        }
    } else {
        let Value::Array(points) = get("Point")? else { return Err("invalid navigation Point array".into()); };
        let radii = if ["gCNavPath_PS", "gCPrefPath_PS"].contains(&class) {
            let Value::Array(radii) = get(if class == "gCPrefPath_PS" { "PointRadius" } else { "Radius" })? else {
                return Err("invalid navigation radius array".into());
            };
            // Native indexes radii by point count without a local count check. The
            // inspection profile requires exact pairing, including trailing elements.
            if radii.len() != points.len() { return Err("navigation point/radius count mismatch".into()); }
            Some(radii)
        } else { None };
        for (at, point) in points.iter().enumerate() {
            let Value::Vector3(p) = point.value else { return Err("invalid navigation point".into()); };
            let part = if let Some(radii) = &radii {
                let Value::Float(radius) = radii[at].value else { return Err("invalid navigation radius".into()); };
                if radius < 0. { return Err("negative navigation point radius".into()); }
                std::array::from_fn(|i| if i < 3 { p[i] - radius } else { p[i - 3] + radius })
            } else { [p[0], p[1], p[2], p[0], p[1], p[2]] };
            if !valid_box(part) { return Err("invalid or overflowing navigation contribution".into()); }
            merge_native_box(&mut b, part);
        }
    }
    Ok(b)
}
