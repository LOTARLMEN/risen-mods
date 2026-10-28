//! Strict read-only inspection of the observed gCScriptRoutine_PS project payloads.
//! Native evidence: tools/check-gameplay-routine.py, notes/gameplay-routine-review.md.
//! No edit profile is enabled by schema acceptance.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};

pub const CLASS: &str = "gCScriptRoutine_PS";
pub type Result<T> = std::result::Result<T, String>;

const ANI: &str = "bTPropertyContainer<enum gEAniState>";
const AMBIENT: &str = "bTPropertyContainer<enum gEAmbientAction>";
const AI_MODE: &str = "bTPropertyContainer<enum gEAIMode>";
const HIT: &str = "bTPropertyContainer<enum gEHitDirection>";
/// Legacy only: gEAction is not registered by Rev.2045.
const ACTION: &str = "bTPropertyContainer<enum gEAction>";

/// Native StaticConstructor order (1869 corpus sets).
pub const CURRENT_FIELDS: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LockAIInterrupt", "bool"),
    ("LockAIResult", "bool"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("LastAIMode", AI_MODE),
    ("EndAttackTimestamp", "float"),
    ("HitDirection", HIT),
    ("RoutineChanged", "bool"),
];
/// Saved before EndAttackTimestamp existed (709 corpus sets).
pub const FIELDS_NO_END_ATTACK: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LockAIInterrupt", "bool"),
    ("LockAIResult", "bool"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("LastAIMode", AI_MODE),
    ("HitDirection", HIT),
    ("RoutineChanged", "bool"),
];
/// Also before RoutineChanged (59 corpus sets).
pub const FIELDS_NO_ROUTINE_CHANGED: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LockAIInterrupt", "bool"),
    ("LockAIResult", "bool"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("LastAIMode", AI_MODE),
    ("HitDirection", HIT),
];
/// RoutineChanged stored as a bool container (8 corpus sets).
pub const FIELDS_ROUTINE_CHANGED_CONTAINER: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LockAIInterrupt", "bool"),
    ("LockAIResult", "bool"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("LastAIMode", AI_MODE),
    ("HitDirection", HIT),
    ("RoutineChanged", "bTPropertyContainer<bool>"),
];
/// Legacy Action layout without Lock*/AIDelay/LastAIMode (61 corpus sets).
pub const LEGACY_ACTION_FIELDS: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("Action", ACTION),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("HitDirection", HIT),
];
/// Legacy Action layout with AIDelay (1 test set).
pub const LEGACY_ACTION_DELAY_FIELDS: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("Action", ACTION),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("HitDirection", HIT),
];
/// Legacy Action layout with LockDamageInterrupt (1 set); not a Rev.2045 property.
pub const LEGACY_LOCK_DAMAGE_FIELDS: &[(&str, &str)] = &[
    ("Routine", "eCScriptProxyScript"),
    ("CurrentTask", "bCString"),
    ("TaskTime", "float"),
    ("TaskPosition", "long"),
    ("StateTime", "float"),
    ("StatePosition", "long"),
    ("CommandTime", "long"),
    ("LockAIInterrupt", "bool"),
    ("LockDamageInterrupt", "bool"),
    ("AIDelay", "long"),
    ("LastTask", "bCString"),
    ("CurrentState", "bCString"),
    ("CurrentBreakBlock", "long"),
    ("AniState", ANI),
    ("FallbackAniState", ANI),
    ("Action", ACTION),
    ("ActionString", "bCString"),
    ("ActionTarget", "eCEntityProxy"),
    ("AmbientAction", AMBIENT),
    ("AIMode", AI_MODE),
    ("HitDirection", HIT),
];
/// OnWrite stores only u16 1; OnRead discards it.
pub const CLASS_DATA: [u8; 2] = [1, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineLayout {
    Current,
    WithoutEndAttack,
    WithoutRoutineChanged,
    RoutineChangedContainer,
    LegacyAction,
    LegacyActionDelay,
    LegacyLockDamage,
}

impl RoutineLayout {
    pub const ALL: [(Self, &'static [(&'static str, &'static str)]); 7] = [
        (Self::Current, CURRENT_FIELDS),
        (Self::WithoutEndAttack, FIELDS_NO_END_ATTACK),
        (Self::WithoutRoutineChanged, FIELDS_NO_ROUTINE_CHANGED),
        (
            Self::RoutineChangedContainer,
            FIELDS_ROUTINE_CHANGED_CONTAINER,
        ),
        (Self::LegacyAction, LEGACY_ACTION_FIELDS),
        (Self::LegacyActionDelay, LEGACY_ACTION_DELAY_FIELDS),
        (Self::LegacyLockDamage, LEGACY_LOCK_DAMAGE_FIELDS),
    ];
    pub fn is_legacy(self) -> bool {
        matches!(
            self,
            Self::LegacyAction | Self::LegacyActionDelay | Self::LegacyLockDamage
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutineData {
    pub layout: RoutineLayout,
    /// The `Routine` script proxy; `None` when the proxy is absent.
    pub routine: Option<String>,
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

/// Exact observed header, property lists and class data, with every typed value validated.
/// Native OnRead accepts any u16, but only `01 00` occurs; other payloads stay outside this
/// schema. Runtime AI state values are not judged here and nothing is approved for editing.
pub fn check_script_routine_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<RoutineData> {
    let body = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    if strings.get(body.class.0 as usize).map(String::as_str) != Some(CLASS) {
        return Err(format!("{CLASS}: wrong class"));
    }
    if object.version != 1
        || body.unknown1 != 1
        || body.unknown2 != 1
        || body.unknown3 != 1
        || body.unknown4 != 0
        || body.unknown5 != 201
        || body.props.version != 201
    {
        return Err(format!("{CLASS}: unreviewed object/property header"));
    }
    if body.class_version != 1 {
        return Err(format!(
            "{CLASS}: unreviewed class version {}",
            body.class_version
        ));
    }
    let ClassData::Raw(raw) = &body.data else {
        return Err(format!("{CLASS}: expected raw class data"));
    };
    if raw[..] != CLASS_DATA {
        return Err(format!("{CLASS}: unreviewed class data"));
    }
    let layout = RoutineLayout::ALL
        .iter()
        .find(|(_, fields)| same_fields(object, strings, fields))
        .map(|(layout, _)| *layout)
        .ok_or_else(|| format!("{CLASS}: unreviewed property list/type/version"))?;
    let mut routine = None;
    for p in &body.props.list {
        let value = p
            .typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {}: {e}", strings[p.name.0 as usize]))?;
        if strings[p.name.0 as usize] == "Routine" {
            let Value::StringProxy(name) = value else {
                unreachable!("checked Routine type")
            };
            routine = name;
        }
    }
    super::validate_object(object, strings)?;
    Ok(RoutineData { layout, routine })
}

#[cfg(test)]
#[path = "script_routine_tests.rs"]
mod tests;
