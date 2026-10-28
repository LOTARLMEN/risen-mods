//! Strict read-only inspection of the observed gCParty_PS project payloads.
//! Native evidence: tools/check-gameplay-party.py, notes/gameplay-party-review.md.
//! No edit profile is enabled by schema acceptance.
use crate::{
    lrent::PropertyId,
    props::{ClassData, PropertyObject},
};

pub const CLASS: &str = "gCParty_PS";
pub type Result<T> = std::result::Result<T, String>;

/// Native StaticConstructor order; PartyName/IsLeader are accessor properties.
pub const CURRENT_FIELDS: &[(&str, &str)] = &[
    (
        "PartyMemberType",
        "bTPropertyContainer<enum gEPartyMemberType>",
    ),
    ("Waiting", "bool"),
    ("AutoRejoin", "bool"),
    ("PartyArea", "bCString"),
];
/// v3 sets saved before AutoRejoin existed (45 corpus sets).
pub const CURRENT_FIELDS_NO_REJOIN: &[(&str, &str)] = &[
    (
        "PartyMemberType",
        "bTPropertyContainer<enum gEPartyMemberType>",
    ),
    ("Waiting", "bool"),
    ("PartyArea", "bCString"),
];
/// v1 test sets: PartyLeaderEntity is not a Rev.2045 property.
pub const LEGACY_V1_FIELDS: &[(&str, &str)] = &[
    ("PartyLeaderEntity", "eCEntityProxy"),
    (
        "PartyMemberType",
        "bTPropertyContainer<enum gEPartyMemberType>",
    ),
    ("Waiting", "bool"),
];
/// The v2 test set: accessor properties stored as ordinary ones.
pub const LEGACY_V2_FIELDS: &[(&str, &str)] = &[
    ("PartyName", "bCString"),
    ("IsLeader", "bool"),
    (
        "PartyMemberType",
        "bTPropertyContainer<enum gEPartyMemberType>",
    ),
    ("Waiting", "bool"),
];
/// v1 payload of every v1 corpus set: u16 1, u8 1, empty member list.
pub const LEGACY_V1_DATA: [u8; 7] = [1, 0, 1, 0, 0, 0, 0];
pub const LEGACY_V2_DATA: [u8; 2] = [2, 0];
pub const CURRENT_DATA_BYTES: usize = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyLayout {
    Current,
    CurrentWithoutAutoRejoin,
    LegacyV1,
    LegacyV2,
}

/// v3 class data: native OnRead joins `name` via gCPartyAdmin::QueryParty(name, owner) when it
/// is nonempty, and IsLeader=1 makes the owner the leader. `owner` is written from GetEntity().
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyMember {
    pub name: String,
    pub is_leader: bool,
    pub owner: PropertyId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyData {
    pub version: u16,
    pub layout: PartyLayout,
    /// Only v3; v1/v2 carry no membership the native reader keeps.
    pub member: Option<PartyMember>,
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

/// Exact observed headers, property lists and class data per version, with every typed value
/// validated. Native also reads nonempty v1 member lists, v0 and v>3, but none occurs: those stay
/// outside this schema. Does not check the owner proxy against its entity (see
/// [`check_owner_proxy`]) or approve edits.
pub fn check_party_schema(object: &PropertyObject, strings: &[String]) -> Result<PartyData> {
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
    let ClassData::Raw(raw) = &body.data else {
        return Err(format!("{CLASS}: expected raw class data"));
    };
    let (layout, member) = match body.class_version {
        1 if same_fields(object, strings, LEGACY_V1_FIELDS) && raw[..] == LEGACY_V1_DATA => {
            (PartyLayout::LegacyV1, None)
        }
        2 if same_fields(object, strings, LEGACY_V2_FIELDS) && raw[..] == LEGACY_V2_DATA => {
            (PartyLayout::LegacyV2, None)
        }
        3 => {
            let layout = if same_fields(object, strings, CURRENT_FIELDS) {
                PartyLayout::Current
            } else if same_fields(object, strings, CURRENT_FIELDS_NO_REJOIN) {
                PartyLayout::CurrentWithoutAutoRejoin
            } else {
                return Err(format!("{CLASS}: unreviewed property list/type/version"));
            };
            (layout, Some(member(raw, strings)?))
        }
        version => {
            return Err(format!(
                "{CLASS}: unreviewed class version {version} or legacy layout"
            ))
        }
    };
    for p in &body.props.list {
        p.typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {}: {e}", strings[p.name.0 as usize]))?;
    }
    super::validate_object(object, strings)?;
    Ok(PartyData {
        version: body.class_version,
        layout,
        member,
    })
}

fn member(raw: &[u8], strings: &[String]) -> Result<PartyMember> {
    if raw.len() != CURRENT_DATA_BYTES || raw[..2] != [3, 0] {
        return Err(format!("{CLASS}: unreviewed v3 class data"));
    }
    let name = strings
        .get(u16::from_le_bytes([raw[2], raw[3]]) as usize)
        .ok_or_else(|| format!("{CLASS}: party name index out of range"))?;
    let is_leader = match raw[4] {
        0 => false,
        1 => true,
        _ => return Err(format!("{CLASS}: IsLeader is not 0/1")),
    };
    // OnWrite always has an entity; an absent or other-version proxy is not reviewed.
    if raw[5..8] != [1, 0, 1] {
        return Err(format!("{CLASS}: unreviewed owner proxy header"));
    }
    Ok(PartyMember {
        name: name.clone(),
        is_leader,
        owner: PropertyId {
            guid: raw[8..24].try_into().unwrap(),
            extra: u32::from_le_bytes(raw[24..28].try_into().unwrap()),
        },
    })
}

/// The v3 proxy is the owner itself in every corpus set: QueryParty would otherwise register a
/// different entity as member. Copying the payload to another owner therefore needs a rebind.
pub fn check_owner_proxy(data: &PartyData, owner: &PropertyId) -> Result<()> {
    match &data.member {
        Some(m) if m.owner != *owner => {
            Err(format!("{CLASS}: owner proxy is not the owning entity"))
        }
        _ => Ok(()),
    }
}

/// Retained actor systems only; none becomes editable through this profile.
pub const PEERS: &[&str] = super::character_movement::PEERS;
/// eCArea_StringProperty_PS names PartyArea is matched against (Engine
/// eCAreaAdmin::IsInAreaWithProperty, case-sensitive); see tools/check-gameplay-party-domain.py.
pub const AREA_CLASS: &str = "eCArea_StringProperty_PS";
pub const MEMBER_TYPES: u32 = 7;

fn edited_fields(object: &PropertyObject, strings: &[String]) -> Result<Vec<(String, Vec<u8>)>> {
    Ok(object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?
        .props
        .list
        .iter()
        .map(|p| (strings[p.name.0 as usize].clone(), p.value.clone()))
        .collect())
}

fn party_area(object: &PropertyObject, strings: &[String]) -> Result<Option<String>> {
    let list = &object.body.as_ref().unwrap().props.list;
    match list
        .iter()
        .find(|p| strings[p.name.0 as usize] == "PartyArea")
        .map(|p| p.typed(strings))
    {
        Some(Ok(crate::value::Value::String(area))) => Ok(Some(area)),
        None => Ok(None),
        _ => Err(format!("{CLASS}: PartyArea is not a string")),
    }
}

/// Step 3a rules R2–R5 (tasks.md 2.2c): same current v3 layout, class data byte-exact (name,
/// IsLeader, owner proxy), PartyMemberType 0..6 with the container header kept, bools 0/1.
/// Only changed fields are judged. Returns the new PartyArea when it changed to a nonempty
/// name; R6 (an existing area) needs the project index, see [`check_area_name`].
pub fn check_party_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<Option<String>> {
    let old = check_party_schema(before, strings)?;
    let new = check_party_schema(after, strings)?;
    if old.version != 3
        || !matches!(
            old.layout,
            PartyLayout::Current | PartyLayout::CurrentWithoutAutoRejoin
        )
    {
        return Err(format!("{CLASS}: legacy layouts are not editable"));
    }
    if old.layout != new.layout {
        return Err(format!("{CLASS}: replacement changes the property list"));
    }
    let raw = |o: &PropertyObject| match &o.body.as_ref().unwrap().data {
        ClassData::Raw(raw) => raw.clone(),
        _ => unreachable!("checked raw Party payload"),
    };
    if raw(before) != raw(after) {
        return Err(format!(
            "{CLASS}: party name, IsLeader and owner proxy are not editable"
        ));
    }
    for ((name, old), (_, new)) in edited_fields(before, strings)?
        .into_iter()
        .zip(edited_fields(after, strings)?)
    {
        if old == new {
            continue;
        }
        match name.as_str() {
            "PartyMemberType" => {
                let valid = new.len() == 6
                    && new[..2] == old[..2]
                    && u32::from_le_bytes(new[2..6].try_into().unwrap()) < MEMBER_TYPES;
                if !valid {
                    return Err(format!(
                        "{CLASS}: PartyMemberType must be 0..6 with the container header kept"
                    ));
                }
            }
            "Waiting" | "AutoRejoin" => {
                if new != [0] && new != [1] {
                    return Err(format!("{CLASS}: {name} must be the byte 0 or 1"));
                }
            }
            "PartyArea" => {}
            _ => unreachable!("checked Party property list"),
        }
    }
    let area = party_area(after, strings)?;
    Ok(area.filter(|a| {
        !a.is_empty() && party_area(before, strings).ok().flatten().as_ref() != Some(a)
    }))
}

/// R6: a nonempty PartyArea outside every area silences the NPC (IS_2_Running_NotAllowedPartyArea).
pub fn check_area_name(area: &str, names: &std::collections::BTreeSet<String>) -> Result<()> {
    if names.contains(area) {
        Ok(())
    } else {
        Err(format!(
            "{CLASS}: PartyArea {area:?} is not an {AREA_CLASS} name of the project (case-sensitive)"
        ))
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    before: PropertyObject,
    /// Changed nonempty PartyArea, checked against the project areas in bind_owner.
    area: Option<String>,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self> {
        // Presence is refused by policy (user decision 2026-10-28): a moved v3 payload names its
        // donor as member, and Script/Script_Game consumers expect the set on NPCs.
        let before = before.ok_or_else(|| format!("{CLASS}: adding Party is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing Party is refused"))?;
        let area = check_party_values(&before.object, &after.object, strings)?;
        // Only the four property values may differ; wrappers and headers stay the recipient's.
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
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
            area,
        })
    }
    fn check(
        &self,
        objects: &[PropertyObject],
        strings: &[String],
        index: &crate::references::Index,
    ) -> Result<()> {
        let object = objects
            .iter()
            .find(|o| o.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: final save removes Party"))?;
        if let Some(area) = check_party_values(&self.before, object, strings)? {
            check_area_name(&area, &index.area_property_names()?)?;
        }
        Ok(())
    }
    /// Plan time: the project snapshot is required, so R6 is judged here and again at final save.
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        if let Some(area) = &self.area {
            check_area_name(area, &index.area_property_names()?)?;
        }
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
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
        self.check(&objects, &strings, index)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "party_tests.rs"]
mod tests;
