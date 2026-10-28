//! Strict read-only inspection of the observed gCSkills_PS v1/v4 project payloads.
//! Native evidence: tools/check-gameplay-skills*.py. Replacements follow the narrow rule table
//! of OpenSpec 2.2b step 3 (NPC owners, changed words only); presence changes are refused.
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

/// Retained actor systems only; none becomes editable through this profile.
pub const PEERS: &[&str] = super::character_movement::PEERS;
/// Changed words of indices without a positive native max stay far below 32-bit overflow
/// of base+modifier sums and HP/MP arithmetic; xp_next(2930) no longer fits the native i32.
pub const VALUE_CAP: i32 = 1_000_000;
pub const LEVEL_CAP: i32 = 2929;

/// The step 3a rule table (notes/gameplay-skills-review.md). Only changed words are judged:
/// authored LV 0, -1 protections and Stat_HP <= 0 owners stay valid while left untouched.
pub fn check_skills_values(before: &[i32; SKILL_COUNT], after: &[i32; SKILL_COUNT]) -> Result<()> {
    let changed = |i: usize| before[i] != after[i];
    for (i, &(min, max)) in NATIVE_RANGES.iter().enumerate() {
        let value = after[i];
        if !changed(i) {
            continue;
        }
        if value < 0 || value < min {
            return Err(format!(
                "{CLASS}: skill {i} value {value} is below the allowed minimum"
            ));
        }
        let cap = if max > 0 {
            max
        } else if i == STAT_LV {
            LEVEL_CAP
        } else {
            VALUE_CAP
        };
        if value > cap {
            return Err(format!("{CLASS}: skill {i} value {value} exceeds {cap}"));
        }
    }
    if (changed(ATRIB_HP) || changed(STAT_HP))
        && (after[STAT_HP] < 1 || after[ATRIB_HP] > after[STAT_HP])
    {
        return Err(format!(
            "{CLASS}: HP edits require Stat_HP >= 1 and current HP <= Stat_HP"
        ));
    }
    if (changed(ATRIB_MP) || changed(STAT_MP)) && after[ATRIB_MP] > after[STAT_MP] {
        return Err(format!("{CLASS}: MP edits require current MP <= Stat_MP"));
    }
    if (changed(STAT_LV) || changed(STAT_XP))
        && (after[STAT_LV] < 1 || i64::from(after[STAT_XP]) >= xp_next(after[STAT_LV]))
    {
        return Err(format!(
            "{CLASS}: level edits require LV >= 1 and XP below the next level threshold"
        ));
    }
    Ok(())
}

fn raw_mut(object: &mut PropertyObject) -> &mut Vec<u8> {
    match &mut object.body.as_mut().expect("checked Skills body").data {
        ClassData::Raw(raw) => raw,
        _ => unreachable!("checked raw Skills payload"),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    before_values: [i32; SKILL_COUNT],
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self> {
        // Presence is refused by policy (user decision 2026-10-28): six Game.dll paths use the
        // type86 lookup without a local null test (tools/check-gameplay-skills-consumers.py).
        let before = before.ok_or_else(|| format!("{CLASS}: adding Skills is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing Skills is refused"))?;
        let old = check_skills_schema(&before.object, strings)?;
        let new = check_skills_schema(&after.object, strings)?;
        if old.version != new.version {
            return Err(format!("{CLASS}: replacement changes the class version"));
        }
        // Only the 34 words may differ; wrappers, headers and magic stay the recipient's bytes.
        let mut retained = after.clone();
        let ClassData::Raw(original) = &before.object.body.as_ref().unwrap().data else {
            unreachable!("checked raw Skills payload")
        };
        *raw_mut(&mut retained.object) = original.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        check_skills_values(&old.base_values, &new.base_values)?;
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
            before_values: old.base_values,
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
            .ok_or_else(|| format!("{CLASS}: final save removes Skills"))?;
        let data = check_skills_schema(object, &strings)?;
        check_skills_values(&self.before_values, &data.base_values)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
