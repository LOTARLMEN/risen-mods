//! Strict read-only Rev.2045 physics-scene inspection. No edit domain is inferred.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};

pub const CLASS: &str = "eCPhysicsScene_PS";
/// Reviewed stock World_MCP peers, sorted and pinned independently of other edit profiles.
pub const PEER_SIGNATURES: [&[&str]; 2] = [
    &[
        "eCDirectionalLight_PS",
        "eCHemisphere_PS",
        "eCIlluminated_PS",
        "eCPrecipitation_PS",
        "eCSkydome_PS",
        "eCSpeedTreeBBMesh_PS",
        "eCSpeedTreeWind_PS",
        "gCClock_PS",
        "gCDamage_PS",
        "gCGameScript_PS",
        "gCScriptRoutine_PS",
        "gCSectorPersistence_PS",
    ],
    &[
        "eCDirectionalLight_PS",
        "eCHemisphere_PS",
        "eCPrecipitation_PS",
        "eCSkydome_PS",
        "eCSpeedTreeWind_PS",
        "gCClock_PS",
        "gCDamage_PS",
        "gCGameScript_PS",
        "gCScriptRoutine_PS",
        "gCSectorPersistence_PS",
    ],
];
mod save;
pub(crate) use save::SavePolicy;
/// Native registration order; keep the native spelling of BounceTreshold.
pub const FIELDS: &[(&str, &str)] = &[
    ("IsPhysicsEnabled", "bool"),
    ("GravityVector", "bCVector"),
    ("DefaultSkinWidth", "float"),
    ("DefaultSleepLinVeloSquared", "float"),
    ("DefaultSleepAngVeloSquared", "float"),
    ("BounceTreshold", "float"),
    ("DynFrictionScaling", "float"),
    ("StatFrictionScaling", "float"),
    ("MaximumAngularVelocity", "float"),
    ("SimulationFPS", "float"),
];

#[derive(Debug, Clone)]
pub struct PhysicsSceneData {
    /// Authored values in registration order. Schema acceptance defines no numeric edit limits.
    /// Collision matrices/configuration and the active PhysX scene are not project class data.
    pub values: Vec<Value>,
}

pub fn check_physics_scene_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<PhysicsSceneData, String> {
    let bad = || format!("{CLASS}: unreviewed header/property list/version/payload");
    let b = object.body.as_ref().ok_or_else(bad)?;
    if object.class(strings) != CLASS
        || object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.class_version != 211
        || b.unknown5 != 201
        || b.props.version != 201
        || b.props.list.len() != FIELDS.len()
        || !b.props.list.iter().zip(FIELDS).all(|(p, &(name, ty))| {
            strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(ty)
                && p.version == 30
        })
        || !matches!(&b.data, ClassData::Raw(raw) if raw == &211u16.to_le_bytes())
    {
        return Err(bad());
    }
    super::validate_object(object, strings)?;
    let values = b
        .props
        .list
        .iter()
        .map(|p| p.typed(strings).map_err(|e| format!("{CLASS}: {e}")))
        .collect::<Result<_, _>>()?;
    Ok(PhysicsSceneData { values })
}

/// Native default bits for the eight scalar fields, in FIELDS[2..] order.
const DEFAULT_FLOAT_BITS: [u32; 8] = [
    0x3a83126f, 0x3cb851ec, 0x3ca0902e, 0xc0000000, 0x3f800000, 0x3f800000, 0x40e00000, 0x42700000,
];

/// Accepted R2/R3 values only. Owner/world binding and final-save checks are separate.
pub fn check_physics_scene_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<bool, String> {
    for object in [before, after] {
        let data = check_physics_scene_schema(object, strings)?;
        let b = object.body.as_ref().unwrap();
        if !matches!(data.values[0], Value::Bool(true))
            || b.props.list[2..]
                .iter()
                .zip(DEFAULT_FLOAT_BITS)
                .any(|(p, bits)| p.value != bits.to_le_bytes())
        {
            return Err(format!(
                "{CLASS}: the other nine fields must retain exact native defaults"
            ));
        }
        let Value::Vector3(gravity) = data.values[1] else {
            unreachable!()
        };
        if gravity[0] != 0. || gravity[2] != 0. || !(-981. ..=0.).contains(&gravity[1]) {
            return Err(format!(
                "{CLASS}: gravity requires X/Z=0 and finite Y in -981..=0"
            ));
        }
    }
    let a = before.body.as_ref().unwrap();
    let b = after.body.as_ref().unwrap();
    if a.class != b.class
        || a.props
            .list
            .iter()
            .zip(&b.props.list)
            .any(|(x, y)| x.name != y.name || x.ty != y.ty || x.version != y.version)
    {
        return Err(format!(
            "{CLASS}: property/class metadata must remain exact"
        ));
    }
    let old = &a.props.list[1].value;
    let new = &b.props.list[1].value;
    if old[..4] != new[..4] || old[8..] != new[8..] {
        return Err(format!("{CLASS}: gravity X/Z bits are frozen"));
    }
    Ok(old[4..8] != new[4..8])
}

#[cfg(test)]
#[path = "physics_scene_save_tests.rs"]
mod save_tests;
#[cfg(test)]
#[path = "physics_scene_tests.rs"]
mod tests;
