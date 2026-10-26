//! Strict Dialog schema and constrained donor policy. Evidence: notes/gameplay-dialog-review.md.
//! Historical TradeCategory remains raw and is never converted into a modifier.
use crate::{
    props::{ClassData, PropertyObject},
    value::{ObjectValue, Value},
};

pub type Result<T> = std::result::Result<T, String>;
type Field = (&'static str, &'static str);

/// Presence transitions around these character systems are not reviewed. Dialog-only
/// replacements may retain them unchanged; adding Dialog is not actor construction.
pub const CHARACTER_PEERS: &[&str] = &[
    "gCNPC_PS",
    "eCAnimation_PS",
    "gCCharacterMovement_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCDynamicCollisionCircle_PS",
    "gCEffect_PS",
    "gCFocus_PS",
    "gCMapInfo_PS",
];

// Initial edit policy: only stock-observed skill/range triples, not an invented universal
// skill cap. The census verifies that this table exactly matches the mounted observations.
pub const TEACH_RANGES: &[(u32, i32, i32)] = &[
    (1, 0, 2000),
    (4, 0, 200),
    (5, 0, 2000),
    (6, 0, 2000),
    (7, 0, 100),
    (7, 0, 200),
    (8, 0, 60),
    (8, 0, 100),
    (8, 0, 200),
    (9, 0, 200),
    (16, 0, 4),
    (16, 0, 7),
    (16, 0, 10),
    (17, 0, 7),
    (17, 0, 10),
    (18, 0, 4),
    (18, 0, 7),
    (18, 0, 10),
    (18, 4, 7),
    (19, 0, 4),
    (19, 0, 7),
    (19, 0, 10),
    (20, 0, 4),
    (20, 0, 7),
    (20, 0, 10),
    (21, 0, 3),
    (21, 0, 4),
    (22, 0, 10),
    (23, 0, 10),
    (24, 0, 10),
    (25, 0, 3),
    (26, 0, 1),
    (27, 0, 2),
    (27, 0, 3),
    (28, 0, 1),
    (28, 0, 2),
    (28, 0, 3),
    (29, 0, 1),
    (30, 0, 1),
    (31, 0, 1),
    (31, 0, 3),
    (31, 1, 2),
    (32, 0, 1),
    (33, 0, 1),
];

fn value(o: &PropertyObject, strings: &[String], name: &str) -> Result<Value> {
    o.typed(strings, name).map_err(|e| e.to_string())
}
fn enabled(o: &PropertyObject, strings: &[String], name: &str) -> Result<bool> {
    match value(o, strings, name)? {
        Value::Bool(b) => Ok(b),
        _ => Err(format!("gCDialog_PS: invalid {name}")),
    }
}
fn fresh_state(o: &PropertyObject, strings: &[String]) -> Result<()> {
    if !matches!(value(o, strings, "EndDialogTimestamp")?, Value::Float(n) if n == 0.0) {
        return Err("gCDialog_PS: EndDialogTimestamp must be zero".into());
    }
    for name in [
        "TalkedToPlayer",
        "PickedPocket",
        "TradeEnabled",
        "MobEnabled",
        "SlaveryEnabled",
    ] {
        if enabled(o, strings, name)? {
            return Err(format!("gCDialog_PS: {name} must be false"));
        }
    }
    Ok(())
}
fn bindings(o: &PropertyObject, strings: &[String]) -> Result<[bool; 3]> {
    Ok([
        enabled(o, strings, "PartyEnabled")?,
        enabled(o, strings, "MobEnabled")?,
        enabled(o, strings, "SlaveryEnabled")?,
    ])
}

/// Only the current native field list, stock coefficients and reviewed skill/range triples.
/// Trade/Mob/Slavery are false in authored stock data; runtime state is not an edit donor.
pub fn validate_dialog_donor(o: &PropertyObject, strings: &[String]) -> Result<DialogData> {
    let data = check_dialog_schema(o, strings)?;
    if data.layout != DialogLayout::Current {
        return Err("gCDialog_PS: donor needs the current property list".into());
    }
    fresh_state(o, strings)?;
    if !matches!(value(o, strings, "SaleModifier")?, Value::Float(n) if [0.2,0.3,1.0].contains(&n))
        || value(o, strings, "PurchaseModifier")? != Value::Float(1.0)
    {
        return Err("gCDialog_PS: unreviewed trade modifier".into());
    }
    let mut skills = std::collections::BTreeSet::new();
    for r in &data.teach_skills {
        if !crate::enums::schema("gESkill")
            .is_some_and(|s| s.status(r.skill) == crate::enums::EnumStatus::Known)
            || !TEACH_RANGES.contains(&(r.skill, r.min, r.max))
            || !skills.insert(r.skill)
        {
            return Err("gCDialog_PS: unreviewed or duplicate teaching range".into());
        }
    }
    Ok(data)
}

pub(super) fn validate_change(
    before: Option<&super::Entry>,
    entries: &[super::Entry],
    strings: &[String],
) -> Result<()> {
    let after = entries
        .iter()
        .find(|e| e.object.class(strings) == "gCDialog_PS");
    if let Some(before) = before {
        check_dialog_schema(&before.object, strings)?;
        fresh_state(&before.object, strings)?;
        if let Some(after) = after
            && bindings(&before.object, strings)? != bindings(&after.object, strings)?
        {
            return Err(
                "gCDialog_PS: replacement changes retained Party/Mob/Slavery bindings".into(),
            );
        }
    }
    let objects = entries.iter().map(|e| e.object.clone()).collect::<Vec<_>>();
    validate_owner(&objects, strings, before.is_none() || after.is_none())
}
fn validate_owner(
    objects: &[PropertyObject],
    strings: &[String],
    presence_change: bool,
) -> Result<()> {
    let mut classes = std::collections::BTreeSet::new();
    if objects.iter().any(|o| !classes.insert(o.class(strings))) {
        return Err("gCDialog_PS: duplicate final property-set class".into());
    }
    let get = |c: &str| objects.iter().find(|o| o.class(strings) == c);
    let interaction = get("gCInteraction_PS").ok_or("gCDialog_PS: requires gCInteraction_PS")?;
    if presence_change {
        if let Some(peer) = objects
            .iter()
            .map(|o| o.class(strings))
            .find(|c| CHARACTER_PEERS.contains(c))
        {
            return Err(format!(
                "gCDialog_PS: add/remove with character peer {peer} is not reviewed"
            ));
        }
        if super::interaction_script_names(interaction, strings)?
            .iter()
            .any(|s| !s.is_empty())
        {
            return Err("gCDialog_PS: add/remove requires a scriptless Interaction".into());
        }
    }
    if let Some(o) = get("gCDialog_PS") {
        let data = validate_dialog_donor(o, strings)?;
        if (enabled(o, strings, "TeachEnabled")?
            || !data.teach_skills.is_empty()
            || bindings(o, strings)?.into_iter().any(|b| b))
            && get("gCNPC_PS").is_none()
        {
            return Err(
                "gCDialog_PS: teaching/party capabilities require an existing gCNPC_PS".into(),
            );
        }
        if get("gCNPC_PS").is_some() && get("gCInventory_PS").is_none() {
            return Err("gCDialog_PS: NPC owner requires gCInventory_PS".into());
        }
    }
    Ok(())
}

/// Rechecked against the final composed document, including late value/script/flag edits.
#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    present: bool,
    presence_change: bool,
    added: bool,
    bindings: Option<[bool; 3]>,
    peers: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
}
fn peer_bytes<'a>(
    objects: impl IntoIterator<Item = &'a PropertyObject>,
    strings: &[String],
) -> Vec<Vec<u8>> {
    objects
        .into_iter()
        .filter_map(|o| {
            if o.class(strings) == "gCDialog_PS" {
                return None;
            }
            let mut w = crate::bin_io::Writer::default();
            o.write(&mut w);
            Some(w.buf)
        })
        .collect()
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        removed: bool,
    ) -> Result<Self> {
        let added = before.is_none();
        Ok(Self {
            present: !removed,
            presence_change: added || removed,
            added,
            bindings: before.map(|e| bindings(&e.object, strings)).transpose()?,
            peers: peer_bytes(entries.iter().map(|e| &e.object), strings),
            strings: strings.into(),
        })
    }
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let node = index.require(key)?;
        let (objects, strings, envelope, _) = index.authored_owner(key)?;
        let after = objects.iter().find(|o| o.class(&strings) == "gCDialog_PS");
        if after.is_some() != self.present {
            return Err("gCDialog_PS: final presence differs from the structural edit".into());
        }
        if self.presence_change && !node.name.is_empty() {
            return Err(
                "gCDialog_PS: named owner may be addressed by native Info/quest scripts".into(),
            );
        }
        validate_owner(&objects, &strings, self.presence_change)?;
        if !strings.starts_with(&self.strings) || peer_bytes(&objects, &strings) != self.peers {
            return Err(
                "gCDialog_PS: final save changes a retained peer or its string bindings".into(),
            );
        }
        if let (Some(expected), Some(after)) = (self.bindings, after)
            && bindings(after, &strings)? != expected
        {
            return Err(
                "gCDialog_PS: final save changes retained Party/Mob/Slavery bindings".into(),
            );
        }
        if self.added && !envelope {
            return Err(
                "gCDialog_PS: addition needs the reviewed save-relevant owner envelope".into(),
            );
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogLayout {
    Current,
    LegacyTradeCategory,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeachSkill {
    /// Raw gESkill value; a readable value is not necessarily a selectable edit donor.
    pub skill: u32,
    pub min: i32,
    pub max: i32,
}
#[derive(Debug, Clone)]
pub struct DialogData {
    pub layout: DialogLayout,
    pub teach_skills: Vec<TeachSkill>,
}
const CURRENT: &[Field] = &[
    ("EndDialogTimestamp", "float"),
    ("SaleModifier", "float"),
    ("PurchaseModifier", "float"),
    ("TradeEnabled", "bool"),
    ("TeachEnabled", "bool"),
    ("TeachSkills", "bTObjArray<class gCSkillRange>"),
    ("TalkedToPlayer", "bool"),
    ("PartyEnabled", "bool"),
    ("MobEnabled", "bool"),
    ("SlaveryEnabled", "bool"),
    ("PickedPocket", "bool"),
];
const LEGACY: &[Field] = &[
    ("TalkedToPlayer", "bool"),
    ("EndDialogTimestamp", "float"),
    ("TradeEnabled", "bool"),
    ("TradeCategory", "bTPropertyContainer<enum gETradeCategory>"),
    ("TeachEnabled", "bool"),
    ("TeachSkills", "bTObjArray<class gCSkillRange>"),
    ("PartyEnabled", "bool"),
    ("MobEnabled", "bool"),
    ("SlaveryEnabled", "bool"),
    ("PickedPocket", "bool"),
];
const RANGE: &[Field] = &[
    ("MinValue", "long"),
    ("MaxValue", "long"),
    ("Skill", "bTPropertyContainer<enum gESkill>"),
];
fn skill_range(o: &ObjectValue) -> Result<TeachSkill> {
    if o.type_name() != "gCSkillRange"
        || o.version() != 201
        || o.properties_version() != 201
        || o.class_data() != [201, 0]
        || o.fields().len() != RANGE.len()
        || !o
            .fields()
            .iter()
            .zip(RANGE)
            .all(|(f, (name, ty))| f.name() == *name && f.type_name() == *ty && f.version() == 30)
    {
        return Err("gCDialog_PS: unreviewed gCSkillRange header/property list/class data".into());
    }
    let integer = |name: &str| -> Result<i32> {
        match o.get(name).map_err(|e| e.to_string())? {
            Value::Integer(n) => {
                i32::try_from(*n).map_err(|_| format!("gCSkillRange: {name} exceeds i32"))
            }
            _ => Err(format!("gCSkillRange: invalid {name}")),
        }
    };
    let Value::Enum { name, value: skill } = o.get("Skill").map_err(|e| e.to_string())? else {
        return Err("gCSkillRange: invalid Skill".into());
    };
    if name != "gESkill" {
        return Err("gCSkillRange: wrong Skill enum".into());
    }
    Ok(TeachSkill {
        skill: *skill,
        min: integer("MinValue")?,
        max: integer("MaxValue")?,
    })
}

/// Exact two corpus field lists, version/header, typed encodings and embedded skill ranges.
/// Historical enum numbers remain raw; bounds/owner/script/save policies are separate.
pub fn check_dialog_schema(object: &PropertyObject, strings: &[String]) -> Result<DialogData> {
    let b = object
        .body
        .as_ref()
        .ok_or("gCDialog_PS: empty property set")?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some("gCDialog_PS") {
        return Err("gCDialog_PS: wrong class".into());
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err("gCDialog_PS: unreviewed object/property header".into());
    }
    if b.class_version != 1 || !matches!(&b.data, ClassData::Raw(raw) if raw == &[1, 0]) {
        return Err("gCDialog_PS: unreviewed class version/data".into());
    }
    let layout = [
        (DialogLayout::Current, CURRENT),
        (DialogLayout::LegacyTradeCategory, LEGACY),
    ]
    .into_iter()
    .find(|(_, fields)| {
        b.props.list.len() == fields.len()
            && b.props.list.iter().zip(*fields).all(|(p, (name, ty))| {
                p.version == 30
                    && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                    && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
            })
    })
    .map(|(layout, _)| layout)
    .ok_or("gCDialog_PS: unreviewed property list")?;
    super::validate_object(object, strings)?;
    let Value::Array(skills) = object
        .typed(strings, "TeachSkills")
        .map_err(|e| e.to_string())?
    else {
        return Err("gCDialog_PS: invalid TeachSkills".into());
    };
    let teach_skills = skills
        .iter()
        .map(|s| match &s.value {
            Value::Object(o) => skill_range(o),
            _ => Err("gCDialog_PS: TeachSkills entry is not gCSkillRange".into()),
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(DialogData {
        layout,
        teach_skills,
    })
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
mod tests;
