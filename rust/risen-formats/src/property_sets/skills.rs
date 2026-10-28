//! Strict read-only inspection of the observed gCSkills_PS v1/v4 project payloads.
//! Native evidence: tools/check-gameplay-skills.py; this does not enable donor operations.
use crate::props::{ClassData, PropertyObject};

pub const CLASS: &str = "gCSkills_PS";
pub const SKILL_COUNT: usize = 34;
pub const CLASS_DATA_BYTES: usize = 2 + SKILL_COUNT * 4;
pub type Result<T> = std::result::Result<T, String>;

/// Authored base values in native gESkill index order (0..33). The separate runtime
/// modifier array is not serialized in project documents. Signed values remain readable;
/// neither corpus observations nor this schema establish an allowed edit range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillsData {
    pub version: u16,
    pub base_values: [i32; SKILL_COUNT],
}

/// Native gESkill indices whose values are coupled to other words.
pub const ATRIB_HP: usize = 0;
pub const ATRIB_MP: usize = 1;
pub const STAT_LV: usize = 2;
pub const STAT_XP: usize = 3;
pub const STAT_LP: usize = 4;
pub const STAT_HP: usize = 5;
pub const STAT_MP: usize = 6;
pub const PROTECTIONS: std::ops::RangeInclusive<usize> = 10..=15;

/// Native `ms_arrSkillInfos` (min, max) per gESkill index, from the Game.dll static
/// initializer (+0x478900, entry +0 min / +4 max). A max <= 0 means GetSkillValue applies
/// neither clamp; current HP/MP and XP use GetSkillMaxValue instead of these maxima.
/// Mods such as No Limits patch these maxima at runtime; this is the unmodified table.
#[rustfmt::skip]
pub const NATIVE_RANGES: [(i32, i32); SKILL_COUNT] = [
    (0, -1), (0, -1), (1, -1), (0, -1), (0, -1), (0, -1), (0, -1),
    (0, 200), (0, 200), (0, 200),
    (-1, -1), (-1, -1), (-1, -1), (-1, -1), (-1, -1), (-1, -1),
    (0, 10), (0, 10), (0, 10), (0, 10), (0, 10),
    (0, 4), (0, 10), (0, 10), (0, 10),
    (0, 3), (0, 1), (0, 3), (0, 3), (0, 1), (0, 1), (0, 3), (0, 1), (0, 1),
];

/// XP that triggers the next level-up: Script_Game `GetXPNext` and native
/// GetSkillMaxValue(XP) both compute trunc(250 * (level + 1) * (level + 2)) in single floats.
pub fn xp_next(level: i32) -> i64 {
    ((level as f32 + 2.0) * 0.5 * 500.0 * (level as f32 + 1.0)) as i64
}

/// Exact observed object headers, empty ordinary property list, and matching outer/payload
/// versions 1 or 4 with 34 little-endian longs. Native also reads versions 2/3 with a discarded
/// 35th word, but no corpus example exists: those layouts remain outside this strict schema.
/// The object and its unknown/unreviewed bytes are never changed, including on refusal.
pub fn check_skills_schema(object: &PropertyObject, strings: &[String]) -> Result<SkillsData> {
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
    if !body.props.list.is_empty() {
        return Err(format!("{CLASS}: ordinary property list must be empty"));
    }
    if !matches!(body.class_version, 1 | 4) {
        return Err(format!(
            "{CLASS}: unreviewed class version {}",
            body.class_version
        ));
    }
    let ClassData::Raw(raw) = &body.data else {
        return Err(format!("{CLASS}: expected raw class data"));
    };
    if raw.len() != CLASS_DATA_BYTES {
        return Err(format!(
            "{CLASS}: expected {CLASS_DATA_BYTES} class-data bytes, got {}",
            raw.len()
        ));
    }
    let version = u16::from_le_bytes(raw[..2].try_into().unwrap());
    if version != body.class_version {
        return Err(format!(
            "{CLASS}: unreviewed outer/payload version pair {}/{version}",
            body.class_version
        ));
    }
    super::validate_object(object, strings)?;
    Ok(SkillsData {
        version,
        base_values: std::array::from_fn(|i| {
            i32::from_le_bytes(raw[2 + i * 4..6 + i * 4].try_into().unwrap())
        }),
    })
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
