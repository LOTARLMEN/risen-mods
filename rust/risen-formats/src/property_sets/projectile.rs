//! Observed gCProjectile2_PS project payloads (OpenSpec 2.2g step 1): strict read-only schema.
//! Native evidence: tools/check-gameplay-projectile.py, notes/gameplay-projectile-review.md.
//! Script, effect and target names are not resolved; nothing here approves an edit.
use crate::{
    lrent::PropertyId,
    props::{ClassData, PropertyObject},
    value::{ObjectValue, Value},
};

pub const CLASS: &str = "gCProjectile2_PS";
pub type Result<T> = std::result::Result<T, String>;

const FLIGHT_PATH_TYPE: &str = "bTPropertyContainer<enum gEFlightPathType>";
/// Rev.2045 StaticConstructor order (28 of 40 corpus sets).
pub const CURRENT_FIELDS: &[(&str, &str)] = &[
    ("StartVelocity", "float"),
    ("PivotOffset", "float"),
    ("PivotStuckOffset", "float"),
    ("FlightPathType", FLIGHT_PATH_TYPE),
    ("FlightPathBallistic", "gCFlightPathBallistic"),
    ("FlightPathSeeking", "gCFlightPathSeeking"),
    ("EnableSweepTest", "bool"),
    ("SweepTestRadius", "float"),
    ("ShootEffect", "bCString"),
    ("ShootScript", "eCScriptProxyScript"),
    ("OnIntersectScript", "eCScriptProxyScript"),
    ("OnHitScript", "eCScriptProxyScript"),
    ("DistanceToImpact", "float"),
    ("EnableSpining", "bool"),
    ("SpiningSpeed", "bCVector"),
];
/// Older lists keep the registration order and omit trailing or sweep-test properties; native
/// reads match properties by name, so absent ones keep their constructor defaults.
const FIELDS_NO_SPINING: &[(&str, &str)] = CURRENT_FIELDS.split_at(13).0;
const FIELDS_NO_DISTANCE: &[(&str, &str)] = CURRENT_FIELDS.split_at(12).0;
/// FIELDS_NO_DISTANCE without EnableSweepTest/SweepTestRadius (one event template).
const FIELDS_NO_SWEEP_TEST: &[(&str, &str)] = &[
    ("StartVelocity", "float"),
    ("PivotOffset", "float"),
    ("PivotStuckOffset", "float"),
    ("FlightPathType", FLIGHT_PATH_TYPE),
    ("FlightPathBallistic", "gCFlightPathBallistic"),
    ("FlightPathSeeking", "gCFlightPathSeeking"),
    ("ShootEffect", "bCString"),
    ("ShootScript", "eCScriptProxyScript"),
    ("OnIntersectScript", "eCScriptProxyScript"),
    ("OnHitScript", "eCScriptProxyScript"),
];
pub const BALLISTIC_CLASS: &str = "gCFlightPathBallistic";
pub const BALLISTIC_FIELDS: &[(&str, &str)] = &[
    ("VelocityLoss", "float"),
    ("DeactivationVelocity", "float"),
    ("Gravity", "float"),
];
pub const SEEKING_CLASS: &str = "gCFlightPathSeeking";
pub const SEEKING_FIELDS: &[(&str, &str)] = &[("TargetEntity", "eCEntityProxy")];
/// Embedded flight path objects: bCObjectBase version/properties version, empty class data
/// (their OnWrite writes nothing, like the set's own OnWrite).
pub const FLIGHT_PATH_VERSION: u16 = 201;
/// gEFlightPathType members: Ballistic 0, Seeking 1.
pub const FLIGHT_PATH_TYPES: [u32; 2] = [0, 1];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectileLayout {
    Current,
    WithoutSpining,
    WithoutDistanceToImpact,
    WithoutSweepTest,
}

impl ProjectileLayout {
    pub const ALL: [(Self, &'static [(&'static str, &'static str)]); 4] = [
        (Self::Current, CURRENT_FIELDS),
        (Self::WithoutSpining, FIELDS_NO_SPINING),
        (Self::WithoutDistanceToImpact, FIELDS_NO_DISTANCE),
        (Self::WithoutSweepTest, FIELDS_NO_SWEEP_TEST),
    ];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ballistic {
    pub velocity_loss: f32,
    pub deactivation_velocity: f32,
    pub gravity: f32,
}

/// Typed values; `None` marks a property absent from the set's layout.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectileData {
    pub layout: ProjectileLayout,
    pub start_velocity: f32,
    pub pivot_offset: f32,
    pub pivot_stuck_offset: f32,
    pub flight_path_type: u32,
    pub ballistic: Ballistic,
    /// Seeking target entity proxy; `None` is an empty proxy.
    pub seeking_target: Option<PropertyId>,
    pub enable_sweep_test: Option<bool>,
    pub sweep_test_radius: Option<f32>,
    pub shoot_effect: String,
    pub shoot_script: Option<String>,
    pub on_intersect_script: Option<String>,
    pub on_hit_script: Option<String>,
    pub distance_to_impact: Option<f32>,
    pub enable_spining: Option<bool>,
    pub spining_speed: Option<[f32; 3]>,
}

fn same_fields(object: &PropertyObject, strings: &[String], fields: &[(&str, &str)]) -> bool {
    let list = &object.body.as_ref().unwrap().props.list;
    list.len() == fields.len()
        && list.iter().zip(fields).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
}

/// Exact embedded header, empty class data and field list; returns the field values.
fn flight_path<'a>(
    value: &'a Value,
    class: &str,
    fields: &[(&str, &str)],
) -> Result<Vec<&'a Value>> {
    let Value::Object(o) = value else {
        return Err(format!("{CLASS}: {class} is not an object"));
    };
    if o.type_name() != class
        || o.version() != FLIGHT_PATH_VERSION
        || o.properties_version() != FLIGHT_PATH_VERSION
        || !o.class_data().is_empty()
    {
        return Err(format!("{CLASS}: unreviewed {class} header/class data"));
    }
    if !same_object_fields(o, fields) {
        return Err(format!("{CLASS}: unreviewed {class} property list"));
    }
    Ok(o.fields().iter().map(|f| f.value()).collect())
}
fn same_object_fields(o: &ObjectValue, fields: &[(&str, &str)]) -> bool {
    o.fields().len() == fields.len()
        && o.fields()
            .iter()
            .zip(fields)
            .all(|(f, (name, ty))| f.name() == *name && f.type_name() == *ty && f.version() == 30)
}

/// Exact observed header, one of four observed lists, empty class data, and typed values
/// including both embedded flight path objects. Native OnRead/OnWrite carry no class data.
pub fn check_projectile_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<ProjectileData> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(CLASS) {
        return Err(format!("{CLASS}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{CLASS}: unreviewed object/property header"));
    }
    if b.class_version != 1 {
        return Err(format!(
            "{CLASS}: unreviewed class version {}",
            b.class_version
        ));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw.is_empty()) {
        return Err(format!("{CLASS}: unreviewed class data"));
    }
    let layout = ProjectileLayout::ALL
        .iter()
        .find(|(_, fields)| same_fields(object, strings, fields))
        .map(|(layout, _)| *layout)
        .ok_or_else(|| format!("{CLASS}: unreviewed property list/type/version"))?;
    let mut data = ProjectileData {
        layout,
        start_velocity: 0.0,
        pivot_offset: 0.0,
        pivot_stuck_offset: 0.0,
        flight_path_type: 0,
        ballistic: Ballistic {
            velocity_loss: 0.0,
            deactivation_velocity: 0.0,
            gravity: 0.0,
        },
        seeking_target: None,
        enable_sweep_test: None,
        sweep_test_radius: None,
        shoot_effect: String::new(),
        shoot_script: None,
        on_intersect_script: None,
        on_hit_script: None,
        distance_to_impact: None,
        enable_spining: None,
        spining_speed: None,
    };
    for p in &b.props.list {
        let name = strings[p.name.0 as usize].as_str();
        let value = p
            .typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {name}: {e}"))?;
        let unexpected = || format!("{CLASS}: unexpected {name} value");
        match (name, value) {
            ("StartVelocity", Value::Float(v)) => data.start_velocity = v,
            ("PivotOffset", Value::Float(v)) => data.pivot_offset = v,
            ("PivotStuckOffset", Value::Float(v)) => data.pivot_stuck_offset = v,
            ("FlightPathType", Value::Enum { name: e, value })
                if e == "gEFlightPathType" && FLIGHT_PATH_TYPES.contains(&value) =>
            {
                data.flight_path_type = value
            }
            ("FlightPathBallistic", value) => {
                match flight_path(&value, BALLISTIC_CLASS, BALLISTIC_FIELDS)?[..] {
                    [Value::Float(velocity_loss), Value::Float(deactivation_velocity), Value::Float(gravity)] => {
                        data.ballistic = Ballistic {
                            velocity_loss: *velocity_loss,
                            deactivation_velocity: *deactivation_velocity,
                            gravity: *gravity,
                        }
                    }
                    _ => return Err(unexpected()),
                }
            }
            ("FlightPathSeeking", value) => {
                match flight_path(&value, SEEKING_CLASS, SEEKING_FIELDS)?[..] {
                    [Value::EntityProxy(target)] => data.seeking_target = *target,
                    _ => return Err(unexpected()),
                }
            }
            ("EnableSweepTest", Value::Bool(v)) => data.enable_sweep_test = Some(v),
            ("SweepTestRadius", Value::Float(v)) => data.sweep_test_radius = Some(v),
            ("ShootEffect", Value::String(v)) => data.shoot_effect = v,
            ("ShootScript", Value::StringProxy(v)) => data.shoot_script = v,
            ("OnIntersectScript", Value::StringProxy(v)) => data.on_intersect_script = v,
            ("OnHitScript", Value::StringProxy(v)) => data.on_hit_script = v,
            ("DistanceToImpact", Value::Float(v)) => data.distance_to_impact = Some(v),
            ("EnableSpining", Value::Bool(v)) => data.enable_spining = Some(v),
            ("SpiningSpeed", Value::Vector3(v)) => data.spining_speed = Some(v),
            _ => return Err(unexpected()),
        }
    }
    super::validate_object(object, strings)?;
    Ok(data)
}

#[cfg(test)]
#[path = "projectile_tests.rs"]
mod tests;
