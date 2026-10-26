//! Damage/Door schemas and constrained offline donors. See notes/gameplay-damage-door-review.md.
use crate::props::{ClassData, PropertyObject};
use crate::value::Value;

pub type Result<T> = std::result::Result<T, String>;
type Field = (&'static str, &'static str);

const DAMAGE_CURRENT: &[Field] = &[
    ("DamageType", "bTPropertyContainer<enum gEDamageType>"),
    ("Agressor", "eCEntityProxy"),
    ("DamageBonus", "long"),
    ("DamageAmount", "long"),
    ("DamageMultiplier", "float"),
    ("DamageScript", "eCScriptProxyScript"),
];
const DAMAGE_LEGACY: &[Field] = &[
    ("DamageType", "bTPropertyContainer<enum gEDamageType>"),
    ("Agressor", "eCEntityProxy"),
    ("DamageBonus", "long"),
    ("DamageAmount", "long"),
    ("DamageScript", "eCScriptProxyScript"),
];
const DOOR: &[Field] = &[("Status", "bTPropertyContainer<enum gEDoorStatus>")];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageLayout {
    /// Native v78 wire format, including DamageMultiplier.
    Current,
    /// Stock v77 has no multiplier field. Native OnRead resets it to 1 without
    /// adding a serialized property; the reader preserves that absence.
    LegacyWithoutMultiplier,
}

fn check(
    object: &PropertyObject,
    strings: &[String],
    class: &str,
    class_version: u16,
    fields: &[Field],
) -> Result<()> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{class}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(class) {
        return Err(format!("{class}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{class}: unreviewed object/property header"));
    }
    if b.class_version != class_version
        || !matches!(&b.data, ClassData::Raw(raw) if raw == &class_version.to_le_bytes())
    {
        return Err(format!("{class}: unreviewed class version/data"));
    }
    if b.props.list.len() != fields.len()
        || !b.props.list.iter().zip(fields).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
    {
        return Err(format!(
            "{class}: unreviewed property list/version combination"
        ));
    }
    super::validate_object(object, strings)
}

/// Match the two observed version/list pairs and validate every typed payload.
/// Unknown enum numbers and entity/script bindings stay raw; resolving them and
/// establishing an owner/donor policy are separate work.
pub fn check_damage_schema(object: &PropertyObject, strings: &[String]) -> Result<DamageLayout> {
    let version = object
        .body
        .as_ref()
        .ok_or("gCDamage_PS: empty property set")?
        .class_version;
    let (layout, fields) = match version {
        77 => (DamageLayout::LegacyWithoutMultiplier, DAMAGE_LEGACY),
        78 => (DamageLayout::Current, DAMAGE_CURRENT),
        _ => return Err("gCDamage_PS: unreviewed class version".into()),
    };
    check(object, strings, "gCDamage_PS", version, fields)?;
    Ok(layout)
}

/// Exact v1 Status field and u16-only payload. Does not validate navigation,
/// StateGraph or save conditions, and does not constrain enum values for reading.
pub fn check_door_schema(object: &PropertyObject, strings: &[String]) -> Result<()> {
    check(object, strings, "gCDoor_PS", 1, DOOR)
}

/// Retained unchanged around Damage-only edits; not construction/edit profiles for these sets.
pub const DAMAGE_PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCRigidBody_PS",
    "gCCharacterMovement_PS",
    "gCCombatSystem_PS",
    "gCDynamicCollisionCircle_PS",
    "gCFocus_PS",
    "gCMapInfo_PS",
    "gCNavigation_PS",
    "gCParty_PS",
    "gCProjectile2_PS",
    "gCScriptRoutine_PS",
    "gCSkills_PS",
    "gCNPC_PS",
    "gCInventory_PS",
];
/// Door peers from the mounted census. Keeping them does not permit changing their state.
pub const DOOR_PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCMover_PS",
    "eCRigidBody_PS",
    "gCNavHelper_PS",
    "gCNavOffset_PS",
    "gCStateGraph_PS",
];
const SYSTEM_PEERS: &[&str] = &[
    "gCClock_PS",
    "gCGameScript_PS",
    "gCSectorPersistence_PS",
    "eCPhysicsScene_PS",
    "eCPrecipitation_PS",
    "eCSkydome_PS",
    "eCSpeedTreeWind_PS",
    "eCDirectionalLight_PS",
    "eCHemisphere_PS",
];
// Presence changes must not manufacture/strip a weapon, character, projectile or navigable door.
// Exact allowlist also refuses future, unreviewed systems. No collision/effect/audio peers.
pub const NEUTRAL_PEERS: &[&str] = &[
    "gCInteraction_PS",
    "eCMesh_PS",
    "eCIlluminated_PS",
    "eCBillboard_PS",
    "eCDecal_PS",
    "eCStrip_PS",
];
fn value(o: &PropertyObject, strings: &[String], name: &str) -> Result<Value> {
    o.typed(strings, name).map_err(|e| e.to_string())
}
fn damage_bindings(o: &PropertyObject, strings: &[String]) -> Result<(Value, Value)> {
    Ok((
        value(o, strings, "DamageType")?,
        value(o, strings, "DamageScript")?,
    ))
}
fn damage_state(o: &PropertyObject, strings: &[String]) -> Result<()> {
    if value(o, strings, "Agressor")? != Value::EntityProxy(None)
        || value(o, strings, "DamageBonus")? != Value::Integer(0)
        || (check_damage_schema(o, strings)? == DamageLayout::Current
            && value(o, strings, "DamageMultiplier")? != Value::Float(1.0))
    {
        return Err("gCDamage_PS: requires null Agressor, zero Bonus and unit Multiplier".into());
    }
    if !matches!(value(o, strings, "DamageAmount")?, Value::Integer(n) if (0..=200).contains(&n)) {
        return Err("gCDamage_PS: DamageAmount outside reviewed authored range 0..200".into());
    }
    Ok(())
}
/// Current wire only; arithmetic stays inside the stock authored envelope. Script identity is
/// retained on replacement, and must be null on presence transitions; no script resolver invented.
pub fn validate_damage_donor(o: &PropertyObject, strings: &[String]) -> Result<()> {
    if check_damage_schema(o, strings)? != DamageLayout::Current {
        return Err("gCDamage_PS: donor needs the current property list".into());
    }
    damage_state(o, strings)?;
    let Value::Enum { value: n, .. } = value(o, strings, "DamageType")? else {
        return Err("gCDamage_PS: invalid DamageType".into());
    };
    if n > 6
        || !crate::enums::schema("gEDamageType")
            .is_some_and(|s| s.status(n) == crate::enums::EnumStatus::Known)
    {
        return Err("gCDamage_PS: unreviewed DamageType donor (authored values 0..6 only)".into());
    }
    Ok(())
}
/// Both values are proven by native SetIsOpen; physical doors keep their original status.
pub fn validate_door_donor(o: &PropertyObject, strings: &[String]) -> Result<()> {
    check_door_schema(o, strings)?;
    if !matches!(
        value(o, strings, "Status")?,
        Value::Enum { value: 0..=1, .. }
    ) {
        return Err("gCDoor_PS: unknown Status donor".into());
    }
    Ok(())
}
fn neutral_value(class: &str, o: &PropertyObject, strings: &[String]) -> Result<()> {
    let neutral = if class == "gCDamage_PS" {
        matches!(
            value(o, strings, "DamageType")?,
            Value::Enum { value: 0, .. }
        ) && value(o, strings, "DamageAmount")? == Value::Integer(0)
            && value(o, strings, "DamageScript")? == Value::StringProxy(None)
    } else {
        matches!(value(o, strings, "Status")?, Value::Enum { value: 1, .. })
    };
    if !neutral {
        return Err(format!(
            "{class}: add/remove requires neutral authored values"
        ));
    }
    Ok(())
}
fn owner(objects: &[PropertyObject], strings: &[String], class: &str, neutral: bool) -> Result<()> {
    let mut classes = std::collections::BTreeSet::new();
    for o in objects {
        let c = o.class(strings);
        if !classes.insert(c) {
            return Err(format!("{class}: duplicate final property-set class"));
        }
        if SYSTEM_PEERS.contains(&c) {
            return Err(format!(
                "{class}: system owner {c} is not reviewed for edits"
            ));
        }
        if neutral && c != class && !NEUTRAL_PEERS.contains(&c) {
            return Err(format!("{class}: neutral owner cannot retain {c}"));
        }
    }
    if neutral {
        let interaction = objects
            .iter()
            .find(|o| o.class(strings) == "gCInteraction_PS")
            .ok_or_else(|| format!("{class}: neutral owner requires gCInteraction_PS"))?;
        if super::interaction_script_names(interaction, strings)?
            .iter()
            .any(|s| !s.is_empty())
        {
            return Err(format!(
                "{class}: neutral owner requires a scriptless Interaction"
            ));
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    class: String,
    present: bool,
    presence_change: bool,
    pub(super) neutral_owner: bool,
    added: bool,
    damage_bindings: Option<(Value, Value)>,
    door_status: Option<Value>,
    peers: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
}
impl SavePolicy {
    pub(super) fn new(
        class: &str,
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self> {
        let after = entries.iter().find(|e| e.object.class(strings) == class);
        if let Some(b) = before {
            if class == "gCDamage_PS" {
                check_damage_schema(&b.object, strings)?;
                damage_state(&b.object, strings)?;
            } else {
                validate_door_donor(&b.object, strings)?;
            }
        }
        let presence_change = before.is_none() || after.is_none();
        let status_change = class == "gCDoor_PS"
            && match (before, after) {
                (Some(b), Some(a)) => {
                    value(&b.object, strings, "Status")? != value(&a.object, strings, "Status")?
                }
                _ => false,
            };
        let policy = Self {
            class: class.into(),
            present: after.is_some(),
            presence_change,
            neutral_owner: presence_change || status_change,
            added: before.is_none(),
            damage_bindings: if class == "gCDamage_PS" {
                before
                    .map(|e| damage_bindings(&e.object, strings))
                    .transpose()?
            } else {
                None
            },
            door_status: if class == "gCDoor_PS" {
                after
                    .map(|e| value(&e.object, strings, "Status"))
                    .transpose()?
            } else {
                None
            },
            peers: entries
                .iter()
                .filter(|e| e.object.class(strings) != class)
                .map(|e| e.bytes(template))
                .collect(),
            strings: strings.into(),
        };
        if presence_change && let Some(e) = before.or(after) {
            neutral_value(class, &e.object, strings)?;
        }
        let objects = entries.iter().map(|e| e.object.clone()).collect::<Vec<_>>();
        policy.validate_objects(&objects, strings)?;
        Ok(policy)
    }
    fn validate_objects(&self, objects: &[PropertyObject], strings: &[String]) -> Result<()> {
        let class = self.class.as_str();
        let after = objects.iter().find(|o| o.class(strings) == class);
        if after.is_some() != self.present {
            return Err(format!(
                "{class}: final presence differs from structural edit"
            ));
        }
        owner(objects, strings, class, self.neutral_owner)?;
        if let Some(o) = after {
            if class == "gCDamage_PS" {
                validate_damage_donor(o, strings)?;
                if let Some(b) = &self.damage_bindings
                    && damage_bindings(o, strings)? != *b
                {
                    return Err(
                        "gCDamage_PS: replacement changes DamageType/DamageScript bindings".into(),
                    );
                }
            } else {
                validate_door_donor(o, strings)?;
                if Some(value(o, strings, "Status")?) != self.door_status {
                    return Err("gCDoor_PS: final Status differs from planned state".into());
                }
            }
            if self.presence_change {
                neutral_value(class, o, strings)?;
            }
        }
        if !strings.starts_with(&self.strings) {
            return Err(format!(
                "{class}: final save changes retained peers or string bindings"
            ));
        }
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let node = index.require(key)?;
        if self.neutral_owner && !node.name.is_empty() {
            return Err(format!("{}: neutral owner must remain unnamed", self.class));
        }
        if self.neutral_owner {
            index.require_metadata_hierarchy(key)?;
        }
        let (objects, strings, envelope, frames) = index.authored_owner(key)?;
        self.validate_objects(&objects, &strings)?;
        let peers = objects
            .iter()
            .zip(frames)
            .filter(|(o, _)| o.class(&strings) != self.class)
            .map(|(_, bytes)| bytes)
            .collect::<Vec<_>>();
        if peers != self.peers {
            return Err(format!(
                "{}: final save changes retained peers or wrapper bytes",
                self.class
            ));
        }
        if self.added && self.class == "gCDoor_PS" && !envelope {
            return Err("gCDoor_PS: addition needs reviewed save-relevant owner envelope".into());
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "damage_door_tests.rs"]
mod tests;
