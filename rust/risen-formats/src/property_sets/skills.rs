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
