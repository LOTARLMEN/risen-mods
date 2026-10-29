//! Observed gCProjectile2_PS project payloads (OpenSpec 2.2g): strict read-only schema and the
//! narrow value rules. Native evidence: tools/check-gameplay-projectile*.py,
//! notes/gameplay-projectile-review.md. Schema acceptance resolves no names; value rules resolve
//! only ShootEffect library keys and the R4 script lists. Seeking targets are never resolved.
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
                    [
                        Value::Float(velocity_loss),
                        Value::Float(deactivation_velocity),
                        Value::Float(gravity),
                    ] => {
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

/// Rule R4 script names (tasks.md 2.2g step 3): the stock names of each role that the Script_Game
/// ScriptInit Script table registers, exact case (QueryScript compares exactly). Generated and
/// compared with the native census by tools/check-gameplay-projectile-domain.py (`--print-rust`);
/// do not edit by hand.
pub const ALLOWED_SHOOT_SCRIPTS: [&str; 1] = ["OnShoot_Base"];
pub const ALLOWED_INTERSECT_SCRIPTS: [&str; 3] =
    ["OnIntersect_Arrow", "OnIntersect_Base", "OnIntersect_Magic"];
pub const ALLOWED_HIT_SCRIPTS: [&str; 12] = [
    "Arrow_OnHit",
    "OnGnomeProjectileHit",
    "OnHitFireball_S0",
    "OnHitFireball_S1",
    "OnHitFireball_S2",
    "OnHitFrost_S0",
    "OnHitFrost_S1",
    "OnHitFrost_S2",
    "OnHitTitanLaserBeam",
    "OnHitTitanProjectile",
    "OnHitTitanProjectileStone",
    "OnHit_Missile",
];

fn layout_fields(layout: ProjectileLayout) -> &'static [(&'static str, &'static str)] {
    ProjectileLayout::ALL
        .iter()
        .find(|(l, _)| *l == layout)
        .unwrap()
        .1
}

/// R5 for the embedded Ballistic object: re-encoding the old object with only the three new
/// floats must give the new bytes, so headers, field metadata and string bindings stay exact.
fn check_ballistic_bytes(
    before: &crate::props::Property,
    after: &crate::props::Property,
    strings: &[String],
) -> Result<()> {
    let (Ok(Value::Object(mut expected)), Ok(Value::Object(new))) =
        (before.typed(strings), after.typed(strings))
    else {
        return Err(format!("{CLASS}: FlightPathBallistic is not an object"));
    };
    for (name, _) in BALLISTIC_FIELDS {
        *expected.get_mut(name).map_err(|e| e.to_string())? =
            new.get(name).map_err(|e| e.to_string())?.clone();
    }
    let mut property = before.clone();
    let mut pool = strings.to_vec();
    property
        .set_typed(&mut pool, &Value::Object(expected), None)
        .map_err(|e| format!("{CLASS}: FlightPathBallistic: {e}"))?;
    if property.value != after.value || pool.len() != strings.len() {
        return Err(format!(
            "{CLASS}: FlightPathBallistic header/property bytes must stay exact"
        ));
    }
    Ok(())
}

fn check_script(
    field: &str,
    old: &Option<String>,
    new: &Option<String>,
    allowed: &[&str],
) -> Result<()> {
    match new {
        Some(name) if old != new && !allowed.contains(&name.as_str()) => Err(format!(
            "{CLASS}: {field} {name:?} is not a registered stock script of this role (exact case)"
        )),
        _ => Ok(()),
    }
}

/// R1–R5 for one replacement: same non-legacy layout and byte-exact property metadata; StartVelocity
/// and SweepTestRadius > 0 (finiteness of every float comes from the typed decode); Ballistic may
/// change only its three floats; ShootEffect empty or a key of the mounted effect library
/// (lowercase ASCII match like eCDocObject::GetFileKey, no trimming); scripts absent or in the R4
/// role lists. FlightPathType, FlightPathSeeking and DistanceToImpact are frozen. Unchanged stock
/// values (e.g. an unresolved ShootEffect) are retained without review. Returns the changed fields.
pub fn check_projectile_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    library: &super::effect::EffectLibrary,
) -> Result<Vec<&'static str>> {
    let old = check_projectile_schema(before, strings)?;
    let new = check_projectile_schema(after, strings)?;
    if old.layout != new.layout {
        return Err(format!(
            "{CLASS}: the property list must stay unchanged (adding/removing properties is refused)"
        ));
    }
    if old.layout == ProjectileLayout::WithoutSweepTest {
        return Err(format!(
            "{CLASS}: the legacy layout without the sweep test is not editable"
        ));
    }
    let fields = layout_fields(old.layout);
    let (old_props, new_props) = (
        &before.body.as_ref().unwrap().props.list,
        &after.body.as_ref().unwrap().props.list,
    );
    let mut changed = Vec::new();
    for (index, (a, b)) in old_props.iter().zip(new_props).enumerate() {
        let field = fields[index].0;
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!(
                "{CLASS}: {field} property metadata must stay byte-exact"
            ));
        }
        if a.value == b.value {
            continue;
        }
        changed.push(field);
        match field {
            "StartVelocity" if new.start_velocity <= 0.0 => {
                return Err(format!("{CLASS}: StartVelocity must be > 0"));
            }
            "SweepTestRadius" if new.sweep_test_radius.is_some_and(|r| r <= 0.0) => {
                return Err(format!("{CLASS}: SweepTestRadius must be > 0"));
            }
            "StartVelocity" | "SweepTestRadius" | "PivotOffset" | "PivotStuckOffset"
            | "EnableSweepTest" | "EnableSpining" | "SpiningSpeed" => {}
            "FlightPathBallistic" => check_ballistic_bytes(a, b, strings)?,
            "ShootEffect" => {
                if old.shoot_effect != new.shoot_effect
                    && !new.shoot_effect.is_empty()
                    && !library.contains(&new.shoot_effect)
                {
                    return Err(format!(
                        "{CLASS}: ShootEffect {:?} is not in the effect library",
                        new.shoot_effect
                    ));
                }
            }
            "ShootScript" => check_script(
                field,
                &old.shoot_script,
                &new.shoot_script,
                &ALLOWED_SHOOT_SCRIPTS,
            )?,
            "OnIntersectScript" => check_script(
                field,
                &old.on_intersect_script,
                &new.on_intersect_script,
                &ALLOWED_INTERSECT_SCRIPTS,
            )?,
            "OnHitScript" => check_script(
                field,
                &old.on_hit_script,
                &new.on_hit_script,
                &ALLOWED_HIT_SCRIPTS,
            )?,
            _ => return Err(format!("{CLASS}: {field} is frozen by the narrow policy")),
        }
    }
    Ok(changed)
}

/// R6: the 7 sorted peer signatures of the 40 mounted owners (projectile_owner_survey). The owner's
/// other sets must form exactly one of them and stay unchanged; this authorizes no peer edits.
pub const PEER_SIGNATURES: [&[&str]; 7] = [
    &[
        "eCCollisionShape_PS",
        "eCIlluminated_PS",
        "eCMesh_PS",
        "eCRigidBody_PS",
        "eCStrip_PS",
        "gCDamage_PS",
        "gCEffect_PS",
        "gCInteraction_PS",
        "gCItem_PS",
    ],
    &["eCIlluminated_PS", "eCMesh_PS", "gCDamage_PS"],
    &[
        "eCIlluminated_PS",
        "eCMesh_PS",
        "gCDamage_PS",
        "gCInteraction_PS",
        "gCItem_PS",
    ],
    &["eCStrip_PS", "gCDamage_PS", "gCEffect_PS"],
    &["gCDamage_PS", "gCEffect_PS"],
    &["gCDamage_PS", "gCEffect_PS", "gCInteraction_PS"],
    &["gCEffect_PS"],
];
/// Classes of [`PEER_SIGNATURES`], for the generic owner-dependency check.
pub const PEERS: &[&str] = &[
    CLASS,
    "eCCollisionShape_PS",
    "eCIlluminated_PS",
    "eCMesh_PS",
    "eCRigidBody_PS",
    "eCStrip_PS",
    "gCDamage_PS",
    "gCEffect_PS",
    "gCInteraction_PS",
    "gCItem_PS",
];

fn check_signature(entries: &[super::Entry], strings: &[String]) -> Result<()> {
    let mut peers: Vec<_> = entries
        .iter()
        .map(|e| e.object.class(strings))
        .filter(|c| *c != CLASS)
        .collect();
    peers.sort_unstable();
    if !PEER_SIGNATURES.iter().any(|s| s[..] == peers[..]) {
        return Err(format!(
            "{CLASS}: owner peer signature {} is not reviewed",
            peers.join(",")
        ));
    }
    Ok(())
}

/// R1/R6/R7 for one owner: replacement of an existing Projectile2 set only.
#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    before: PropertyObject,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
        library: &super::effect::EffectLibrary,
    ) -> Result<Self> {
        let before = before.ok_or_else(|| format!("{CLASS}: adding the set is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing the set is refused"))?;
        check_projectile_values(&before.object, &after.object, strings, library)?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        check_signature(entries, strings)?;
        Ok(Self {
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            owner_frame: None,
            before: before.object.clone(),
        })
    }
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
    /// R7: frames, string meanings, owner/ancestor envelope and R1–R6 against a fresh library.
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
        library: &super::effect::EffectLibrary,
    ) -> Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLASS}: final save changes planned sets, peer frames or string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: final save removes the set"))?;
        check_projectile_values(&self.before, object, &strings, library)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "projectile_tests.rs"]
mod tests;
