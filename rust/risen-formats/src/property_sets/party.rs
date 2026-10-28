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

#[cfg(test)]
#[path = "party_tests.rs"]
mod tests;
