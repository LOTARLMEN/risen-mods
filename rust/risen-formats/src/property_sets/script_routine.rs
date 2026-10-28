//! Strict inspection of the observed gCScriptRoutine_PS project payloads.
//! Native evidence: tools/check-gameplay-routine*.py, notes/gameplay-routine-review.md.
//! Replacements follow the narrow rule table of OpenSpec 2.2d step 3 (NPC owners, `Routine`
//! only, allowed names); presence changes are refused.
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

/// Rule R4 target names (tasks.md 2.2d step 3): the class default plus every `Rtn_*` entry of the
/// Script_Game ScriptInit Script table, exact case. Generated and compared with the native census
/// by tools/check-gameplay-routine-domain.py (`--print-rust`); do not edit by hand.
pub const ALLOWED_ROUTINES: [&str; 31] = [
    "ContinueRoutine",
    "Rtn_AmbientObserve",
    "Rtn_AttackPlayer",
    "Rtn_Beast",
    "Rtn_BoneHeap",
    "Rtn_CombatTest",
    "Rtn_Dead",
    "Rtn_DeepWater_Player",
    "Rtn_DestroySummoned",
    "Rtn_FlatWater_Player",
    "Rtn_FlatWater_Tideworm",
    "Rtn_Illusion",
    "Rtn_Inferno",
    "Rtn_LieDead",
    "Rtn_Light",
    "Rtn_Nautilus",
    "Rtn_Player",
    "Rtn_PlayerDeadEndBoss",
    "Rtn_PlayerLevitating",
    "Rtn_PlayerTransformed",
    "Rtn_Sara",
    "Rtn_Sarcophagus_Spawn",
    "Rtn_SitDead",
    "Rtn_Summoned",
    "Rtn_Test",
    "Rtn_TitanPlate_01",
    "Rtn_TitanPlate_02",
    "Rtn_TitanPlate_03",
    "Rtn_Titan_01",
    "Rtn_Titan_02",
    "Rtn_Titan_03",
];

/// Step 3a rules R2–R4 (tasks.md 2.2d): a current layout kept as is, only `Routine` may differ,
/// and then both the old and the new value are present nonempty names with the new one in
/// [`ALLOWED_ROUTINES`]. The old value need not be allowed (stock `Rtn_Titan` may be replaced).
/// Returns the new name when Routine changed. Owner rule R1 belongs to the edit profile.
pub fn check_routine_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<Option<String>> {
    let old = check_script_routine_schema(before, strings)?;
    let new = check_script_routine_schema(after, strings)?;
    if old.layout.is_legacy() {
        return Err(format!("{CLASS}: legacy layouts are not editable"));
    }
    if old.layout != new.layout {
        return Err(format!("{CLASS}: replacement changes the property list"));
    }
    let list = |o: &PropertyObject| o.body.as_ref().unwrap().props.list.clone();
    let mut changed = false;
    for (old_p, new_p) in list(before).iter().zip(list(after).iter()) {
        if old_p.value == new_p.value {
            continue;
        }
        let name = &strings[old_p.name.0 as usize];
        if name != "Routine" {
            return Err(format!(
                "{CLASS}: {name} is runtime AI state and not editable"
            ));
        }
        if new_p.value[..2] != old_p.value[..2] {
            return Err(format!("{CLASS}: Routine proxy header must be kept"));
        }
        changed = true;
    }
    if !changed || old.routine == new.routine {
        return Ok(None);
    }
    match (old.routine.as_deref(), new.routine.as_deref()) {
        (Some(o), Some(n)) if !o.is_empty() && !n.is_empty() => {
            if ALLOWED_ROUTINES.contains(&n) {
                Ok(Some(n.to_owned()))
            } else {
                Err(format!(
                    "{CLASS}: Routine {n:?} is not ContinueRoutine or a registered Rtn_* script (exact case)"
                ))
            }
        }
        _ => Err(format!(
            "{CLASS}: an empty or absent Routine is neither filled nor cleared"
        )),
    }
}

/// Retained actor systems only; none becomes editable through this profile.
pub const PEERS: &[&str] = super::character_movement::PEERS;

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
    ) -> Result<Self> {
        // Presence is refused by policy (user decision 2026-10-28): every NPC carries the set and
        // the AI reads it per call; only the start routine name is in scope.
        let before = before.ok_or_else(|| format!("{CLASS}: adding ScriptRoutine is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing ScriptRoutine is refused"))?;
        check_routine_values(&before.object, &after.object, strings)?;
        // Only the Routine value may differ; wrappers and headers stay the recipient's.
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        // R1: NPC owners only (PC_Hero included); system, plate and item owners are refused.
        let classes: std::collections::BTreeSet<_> =
            entries.iter().map(|e| e.object.class(strings)).collect();
        if !classes.contains("gCNPC_PS") || classes.contains("gCItem_PS") {
            return Err(format!(
                "{CLASS}: replacements require an NPC owner without Item"
            ));
        }
        for class in classes {
            if !PEERS.contains(&class) {
                return Err(format!("{CLASS}: owner peer {class} is not reviewed"));
            }
        }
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
    /// R5: the final authored owner still holds the planned frames and passes R2–R4.
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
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
            .ok_or_else(|| format!("{CLASS}: final save removes ScriptRoutine"))?;
        check_routine_values(&self.before, object, &strings)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "script_routine_tests.rs"]
mod tests;
