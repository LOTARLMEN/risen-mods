//! Read-only Rev.2045 rigid-body inspection. No donor/edit domain is inferred.
use crate::props::{ClassData, PropertyObject};
pub const CLASS: &str = "eCRigidBody_PS";
mod save;
pub(crate) use save::SavePolicy;
/// Thirteen own registrations followed by the inherited PhysicsEnabled property.
pub const FIELDS: &[(&str, &str)] = &[
    ("TotalMass", "float"),
    ("MassSpaceInertia", "bCVector"),
    ("StartVelocity", "bCVector"),
    ("StartAngularVelocity", "bCVector"),
    ("StartForce", "bCVector"),
    ("StartTorque", "bCVector"),
    ("WakeUpCounter", "float"),
    ("LinearDamping", "float"),
    ("AngularDamping", "float"),
    ("MaxAngularVelocity", "float"),
    ("CenterOfMass", "bCVector"),
    ("CCDMotionTreshold", "float"),
    ("BodyFlag", "bTPropertyContainer<enum eERigidbody_Flag>"),
    ("PhysicsEnabled", "bool"),
];
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RigidBodyData {
    /// Native members +0x98, +0x9a, +0x9b, then +0x99, in wire order.
    pub state_flags: [bool; 4],
    /// Native vector members +0x9c and +0xa8; retain raw float bits, including outliers.
    pub vector_bits: [[u32; 3]; 2],
    /// Native +0xd0 then +0xb4: current/prior interpolation translation + quaternion.
    /// OnRead/OnWrite copy exactly 28 bytes each. Keep bytes opaque: stock caches can
    /// contain unreviewed bit patterns. Consumer review does not authorize cache edits.
    pub opaque_blocks: [[u8; 28]; 2],
}
pub fn check_rigid_body_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<RigidBodyData, String> {
    let bad = || format!("{CLASS}: unreviewed header/property list/version/payload");
    let b = object.body.as_ref().ok_or_else(bad)?;
    if object.class(strings) != CLASS
        || object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.class_version != 65
        || b.unknown5 != 201
        || b.props.version != 201
        || b.props.list.len() != FIELDS.len()
        || !b.props.list.iter().zip(FIELDS).all(|(p, &(name, ty))| {
            strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(ty)
                && p.version == 30
        })
    {
        return Err(bad());
    }
    let ClassData::Raw(raw) = &b.data else {
        return Err(bad());
    };
    if raw.len() != 86 || raw[..2] != 65u16.to_le_bytes() {
        return Err(bad());
    }
    let flags = [raw[2], raw[3], raw[4], raw[85]];
    if flags.iter().any(|&v| v > 1) {
        return Err(format!("{CLASS}: noncanonical raw state bool"));
    }
    super::validate_object(object, strings)?;
    Ok(RigidBodyData {
        state_flags: flags.map(|v| v != 0),
        vector_bits: std::array::from_fn(|vector| {
            std::array::from_fn(|component| {
                let at = 5 + vector * 12 + component * 4;
                u32::from_le_bytes(raw[at..at + 4].try_into().unwrap())
            })
        }),
        opaque_blocks: [
            raw[29..57].try_into().unwrap(),
            raw[57..85].try_into().unwrap(),
        ],
    })
}

/// Accepted R2/R3 value and frozen-wire rules only. Owner, bindings and final-save guards
/// are separate. This function never repairs cached interpolation state.
pub fn check_rigid_body_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<Vec<&'static str>, String> {
    for object in [before, after] {
        let data = check_rigid_body_schema(object, strings)?;
        if data.state_flags != [false; 4]
            || crate::bounds::enum_value(object, strings, "BodyFlag")
                .is_none_or(|v| !matches!(v, 0 | 126))
            || crate::collision::checked_boolean(object, strings, "PhysicsEnabled")
                .map_err(|e| e.to_string())?
                != Some(true)
        {
            return Err(format!(
                "{CLASS}: special body/AI/physics state remains read-only"
            ));
        }
        let mass = crate::bounds::floats::<1>(object, strings, "TotalMass")
            .ok_or_else(|| format!("{CLASS}: invalid TotalMass"))?[0];
        if !(0.2..=300.).contains(&mass) {
            return Err(format!("{CLASS}: TotalMass must be finite in 0.2..=300"));
        }
    }
    let a = before.body.as_ref().unwrap();
    let b = after.body.as_ref().unwrap();
    if a.class != b.class {
        return Err(format!("{CLASS}: class metadata must stay exact"));
    }
    let (ClassData::Raw(old), ClassData::Raw(new)) = (&a.data, &b.data) else {
        unreachable!()
    };
    if old != new {
        return Err(format!("{CLASS}: raw interpolation/AI data is frozen"));
    }
    let mut changed = Vec::new();
    for (i, (old, new)) in a.props.list.iter().zip(&b.props.list).enumerate() {
        if old.name != new.name || old.ty != new.ty || old.version != new.version {
            return Err(format!("{CLASS}: {} metadata must stay exact", FIELDS[i].0));
        }
        if old.value == new.value {
            continue;
        }
        if i != 0 {
            return Err(format!(
                "{CLASS}: {} is frozen by the TotalMass policy",
                FIELDS[i].0
            ));
        }
        changed.push("TotalMass");
    }
    Ok(changed)
}
#[cfg(test)]
#[path = "rigid_body_tests.rs"]
mod tests;
