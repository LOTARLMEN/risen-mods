//! Read-only gCNPC_PS schema. Native OnRead/OnWrite consume/write a u16 (current version 80).
//! Historical enum types remain distinct and raw; edit donors use only the current field list.
//! Evidence and limits: notes/gameplay-npc-review.md.
use crate::props::{ClassData, PropertyObject};

#[cfg(test)]
#[path = "npc_tests.rs"]
mod tests;

pub type Result<T> = std::result::Result<T, String>;
type Field = (&'static str, &'static str);

/// The eight complete property lists observed in the mounted corpus. These describe wire
/// layouts, not semantic equivalence or selectable enum values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NpcLayout {
    Current,
    BeforeBravery,
    BeforeEffects,
    BeforeLastReason,
    DeprecatedSpellFields,
    LegacyFight,
    LegacyAttackReason,
    LegacyBearing,
}
const LAYOUTS: &[NpcLayout] = &[
    NpcLayout::Current,
    NpcLayout::BeforeBravery,
    NpcLayout::BeforeEffects,
    NpcLayout::BeforeLastReason,
    NpcLayout::DeprecatedSpellFields,
    NpcLayout::LegacyFight,
    NpcLayout::LegacyAttackReason,
    NpcLayout::LegacyBearing,
];

#[derive(Debug, Clone)]
pub struct NpcData {
    pub class_version: u16,
    pub layout: NpcLayout,
    /// Field names with unconfirmed historical enum types. No aliases or domains are added.
    pub legacy_enum_fields: Vec<String>,
}

/// Character systems whose native/script behaviour may require an NPC. NPC-only changes can
/// retain these byte-identical, but adding/removing NPC around them is not reviewed. In
/// particular, Animation/Info/voice uses are not made safe by Entity::IsNPC (which tests Nav).
pub const CHARACTER_PEERS: &[&str] = &[
    "eCAnimation_PS",
    "gCCharacterMovement_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCDynamicCollisionCircle_PS",
    "gCEffect_PS",
    "gCDialog_PS",
    "gCFocus_PS",
    "gCMapInfo_PS",
];

/// Fields tied to the retained body, motions and voice/effect resources. A replacement may
/// change gameplay metadata (e.g. guild, group, attitude, bravery, role), not this binding.
const APPEARANCE: &[&str] = &[
    "Gender",
    "Species",
    "Voice",
    "AnimationBearing",
    "EffectSpecies",
    "EffectMaterial",
    "DamageCalculationType",
];

fn value(object: &PropertyObject, strings: &[String], name: &str) -> Result<crate::value::Value> {
    object.typed(strings, name).map_err(|e| e.to_string())
}

/// Current complete property list, known enum values and authored (not runtime combat) state.
/// GuardPoint is initially null-only: copying or clearing another actor's authored guard
/// assignment needs a separate target/quest policy. Historical lists remain readable only.
pub fn validate_npc_donor(object: &PropertyObject, strings: &[String]) -> Result<NpcData> {
    use crate::value::Value;
    let data = check_npc_schema(object, strings)?;
    if data.layout != NpcLayout::Current {
        return Err("gCNPC_PS: donor needs the current complete property list".into());
    }
    for p in &object.body.as_ref().unwrap().props.list {
        if let Value::Enum { name, value } = p.typed(strings).map_err(|e| e.to_string())?
            && !crate::enums::schema(&name)
                .is_some_and(|s| s.status(value) == crate::enums::EnumStatus::Known)
        {
            return Err(format!("gCNPC_PS: unreviewed enum value {name} {value}"));
        }
    }
    for name in [
        "CurrentTargetEntity",
        "CurrentAttackerEntity",
        "LastAttackerEntity",
        "SpellTarget",
        "GuardPoint",
    ] {
        if value(object, strings, name)? != Value::EntityProxy(None) {
            return Err(format!("gCNPC_PS: donor {name} must be null"));
        }
    }
    for name in [
        "LastPlayerCrime",
        "LastPlayerComment",
        "Reason",
        "LastReason",
        "LastPlayerAR",
        "LastFightAgainstPlayer",
        "GuardStatus",
    ] {
        if !matches!(value(object, strings, name)?, Value::Enum { value: 0, .. }) {
            return Err(format!("gCNPC_PS: donor {name} must be zero"));
        }
    }
    for name in [
        "LastFightTimestamp",
        "PlayerWeaponTimestamp",
        "LastDistToTarget",
        "LastDistToGuardPoint",
    ] {
        if !matches!(value(object, strings, name)?, Value::Float(n) if n == 0.0) {
            return Err(format!("gCNPC_PS: donor {name} must be zero"));
        }
    }
    for name in ["DefeatedByPlayer", "Ransacked", "Discovered"] {
        if value(object, strings, name)? != Value::Bool(false) {
            return Err(format!("gCNPC_PS: donor {name} must be false"));
        }
    }
    Ok(data)
}

/// Stable key for selecting compatible stock replacement donors in the operation census.
pub fn appearance_key(object: &PropertyObject, strings: &[String]) -> Result<String> {
    check_npc_schema(object, strings)?;
    APPEARANCE
        .iter()
        .map(|name| value(object, strings, name).map(|v| format!("{name}={v:?}")))
        .collect::<Result<Vec<_>>>()
        .map(|fields| fields.join("\n"))
}

pub(super) fn validate_change(
    before: Option<&super::Entry>,
    entries: &[super::Entry],
    strings: &[String],
) -> Result<()> {
    let after = entries
        .iter()
        .find(|e| e.object.class(strings) == "gCNPC_PS");
    if let (Some(before), Some(after)) = (before, after) {
        // Replacing a runtime/legacy state with a fresh donor is not a migration policy.
        validate_npc_donor(&before.object, strings)?;
        for name in APPEARANCE {
            if value(&before.object, strings, name)? != value(&after.object, strings, name)? {
                return Err(format!(
                    "gCNPC_PS: replacement changes retained appearance field {name}"
                ));
            }
        }
    } else if let Some(peer) = entries
        .iter()
        .map(|e| e.object.class(strings))
        .find(|c| CHARACTER_PEERS.contains(c))
    {
        return Err(format!(
            "gCNPC_PS: add/remove with character peer {peer} is not reviewed"
        ));
    }
    Ok(())
}

const CURRENT: &[Field] = &[
    ("Voice", "bCString"),
    ("RoleDescription", "bCString"),
    ("Gender", "bTPropertyContainer<enum gEGender>"),
    (
        "BraveryOverride",
        "bTPropertyContainer<enum gEBraveryOverride>",
    ),
    ("Species", "bTPropertyContainer<enum gESpecies>"),
    ("AttitudeLock", "bTPropertyContainer<enum gEAttitude>"),
    ("LastPlayerCrime", "bTPropertyContainer<enum gECrime>"),
    ("LastPlayerComment", "bTPropertyContainer<enum gEComment>"),
    ("Reason", "bTPropertyContainer<enum gEReason>"),
    ("LastReason", "bTPropertyContainer<enum gEReason>"),
    ("LastPlayerAR", "bTPropertyContainer<enum gEReason>"),
    (
        "LastFightAgainstPlayer",
        "bTPropertyContainer<enum gEFight>",
    ),
    ("LastFightTimestamp", "float"),
    ("PlayerWeaponTimestamp", "float"),
    ("LastDistToTarget", "float"),
    ("DefeatedByPlayer", "bool"),
    ("Ransacked", "bool"),
    ("Discovered", "bool"),
    ("CurrentTargetEntity", "eCEntityProxy"),
    ("CurrentAttackerEntity", "eCEntityProxy"),
    ("LastAttackerEntity", "eCEntityProxy"),
    ("GuardPoint", "eCEntityProxy"),
    ("GuardStatus", "bTPropertyContainer<enum gEGuardStatus>"),
    ("LastDistToGuardPoint", "float"),
    ("AnimationBearing", "bCString"),
    ("SpellTarget", "eCEntityProxy"),
    (
        "DamageCalculationType",
        "bTPropertyContainer<enum gEDamageCalculationType>",
    ),
    ("Guild", "bTPropertyContainer<enum gEGuild>"),
    ("Group", "bCString"),
    ("EffectSpecies", "bCString"),
    ("EffectMaterial", "bCString"),
];
const LEGACY_ENUM_TYPES: &[&str] = &[
    "bTPropertyContainer<enum gEPoliticalAlignment>",
    "bTPropertyContainer<enum gEClass>",
    "bTPropertyContainer<enum gEPlayerCrime>",
    "bTPropertyContainer<enum gEAttackReason>",
    "bTPropertyContainer<enum gELastFightAgainstPlayer>",
    "bTPropertyContainer<enum gEBearing>",
];

impl NpcLayout {
    fn legacy(self) -> bool {
        matches!(
            self,
            Self::LegacyFight | Self::LegacyAttackReason | Self::LegacyBearing
        )
    }

    fn accepts_version(self, version: u16) -> bool {
        if self.legacy() {
            version == 78
        } else if self == Self::Current {
            matches!(version, 79 | 80)
        } else {
            version == 79
        }
    }

    fn fields(self) -> Vec<Field> {
        let mut out = Vec::new();
        for &(name, ty) in CURRENT {
            if self != Self::Current && matches!(name, "BraveryOverride" | "PlayerWeaponTimestamp")
            {
                continue;
            }
            if !matches!(self, Self::Current | Self::BeforeBravery)
                && matches!(name, "EffectSpecies" | "EffectMaterial")
            {
                continue;
            }
            if !matches!(
                self,
                Self::Current | Self::BeforeBravery | Self::BeforeEffects
            ) && name == "LastReason"
            {
                continue;
            }
            if self.legacy() {
                if matches!(name, "LastPlayerComment" | "Discovered") {
                    continue;
                }
                match name {
                    "AttitudeLock" => out.extend([
                        (
                            "PoliticalAlignment",
                            "bTPropertyContainer<enum gEPoliticalAlignment>",
                        ),
                        ("Class", "bTPropertyContainer<enum gEClass>"),
                    ]),
                    "LastFightAgainstPlayer" => {
                        out.push((name, "bTPropertyContainer<enum gELastFightAgainstPlayer>"));
                        continue;
                    }
                    "CurrentTargetEntity" => out.push(("LastFightComment", "bool")),
                    "LastAttackerEntity" => out.push(("AlternativeTargetEntity", "eCEntityProxy")),
                    _ => {}
                }
                if matches!(self, Self::LegacyAttackReason | Self::LegacyBearing) {
                    if name == "Group" {
                        continue;
                    }
                    match name {
                        "LastPlayerCrime" => {
                            out.push((name, "bTPropertyContainer<enum gEPlayerCrime>"));
                            continue;
                        }
                        "Reason" => {
                            out.push(("AttackReason", "bTPropertyContainer<enum gEAttackReason>"));
                            continue;
                        }
                        "LastPlayerAR" => {
                            out.push((name, "bTPropertyContainer<enum gEAttackReason>"));
                            continue;
                        }
                        _ => {}
                    }
                }
                if self == Self::LegacyBearing && name == "AnimationBearing" {
                    out.push(("Bearing", "bTPropertyContainer<enum gEBearing>"));
                    continue;
                }
            }
            if self == Self::DeprecatedSpellFields || self.legacy() {
                if name == "SpellTarget" {
                    out.push(("ManaUsed", "int"));
                }
                out.push((name, ty));
                if name == "SpellTarget" {
                    out.push(("LastSpell", "bCString"));
                }
            } else {
                out.push((name, ty));
            }
        }
        out
    }
}

/// Check the complete observed header, property list, field encodings and u16 class payload.
/// Missing/unknown/duplicate/reordered fields and unreviewed version/layout combinations refuse.
/// Does not resolve entity references, validate resources/owners, authorize copying old enums,
/// or enable NPC add/remove/replace. Accepted inputs are never modified.
pub fn check_npc_schema(object: &PropertyObject, strings: &[String]) -> Result<NpcData> {
    let b = object.body.as_ref().ok_or("gCNPC_PS: empty property set")?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some("gCNPC_PS") {
        return Err("gCNPC_PS: wrong class".into());
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err("gCNPC_PS: unreviewed object/property header".into());
    }
    if !(78..=80).contains(&b.class_version) {
        return Err("gCNPC_PS: unreviewed class version".into());
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw == &b.class_version.to_le_bytes()) {
        return Err("gCNPC_PS: unreviewed class-data version/layout".into());
    }
    let layout = LAYOUTS
        .iter()
        .copied()
        .find(|l| {
            let fields = l.fields();
            l.accepts_version(b.class_version)
                && b.props.list.len() == fields.len()
                && b.props.list.iter().zip(fields).all(|(p, (name, ty))| {
                    p.version == 30
                        && strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                        && strings.get(p.ty.0 as usize).map(String::as_str) == Some(ty)
                })
        })
        .ok_or("gCNPC_PS: unreviewed property list/version combination")?;
    super::validate_object(object, strings)?;
    let legacy_enum_fields = b
        .props
        .list
        .iter()
        .filter(|p| LEGACY_ENUM_TYPES.contains(&strings[p.ty.0 as usize].as_str()))
        .map(|p| strings[p.name.0 as usize].clone())
        .collect();
    Ok(NpcData {
        class_version: b.class_version,
        layout,
        legacy_enum_fields,
    })
}
