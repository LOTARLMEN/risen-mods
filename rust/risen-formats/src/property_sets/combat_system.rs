//! gCCombatSystem_PS read-only schema. See notes/gameplay-combat-system-review.md.
use crate::props::{ClassData, PropertyObject};

pub type Result<T> = std::result::Result<T, String>;
pub const CLASS: &str = "gCCombatSystem_PS";

/// Native StaticConstructor order (tools/check-gameplay-combat-system.py).
pub const FIELDS: &[(&str, &str)] = &[
    ("CombatSpecies", "bCString"),
    ("ActiveFightAI", "bCString"),
    ("PassiveFightAI", "bCString"),
    (
        "FightAIMode",
        "bTPropertyContainer<enum gECombatFightAIMode>",
    ),
    ("ActiveAttacker", "eCEntityProxy"),
    ("FightVoice", "bCString"),
];
/// Inherited eCEntityPropertySet wire: u16 2 and RenderingEnabled=1, as in every stock set.
/// Native also reads a cleared bit or a byte-less v1, but neither occurs; keep them unreviewed.
pub const CLASS_DATA: [u8; 3] = [2, 0, 1];

/// Exact v1 list and base payload, with every typed value validated. Does not resolve the
/// species against compiled_combatspecies.bin, constrain names/enum values or approve edits.
pub fn check_combat_system_schema(object: &PropertyObject, strings: &[String]) -> Result<()> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(CLASS) {
        return Err(format!("{CLASS}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{CLASS}: unreviewed object/property header"));
    }
    if b.class_version != 1 || !matches!(&b.data, ClassData::Raw(raw) if raw == &CLASS_DATA) {
        return Err(format!("{CLASS}: unreviewed class version/data"));
    }
    if b.props.list.len() != FIELDS.len()
        || !b.props.list.iter().zip(FIELDS).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
    {
        return Err(format!("{CLASS}: unreviewed property list/type/version"));
    }
    for p in &b.props.list {
        p.typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {}: {e}", strings[p.name.0 as usize]))?;
    }
    super::validate_object(object, strings)
}

#[cfg(test)]
#[path = "combat_system_tests.rs"]
mod tests;
