//! Strict read-only system-owner schemas. Native evidence: check-gameplay-system-owners.py.
//! Decoding resolves no scripts/sectors. Clock planning/guards are implemented separately in clock.rs.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};
pub const CLOCK: &str = "gCClock_PS";
pub const GAME_SCRIPT: &str = "gCGameScript_PS";
pub const PERSISTENCE: &str = "gCSectorPersistence_PS";
pub const CLASSES: [&str; 3] = [CLOCK, GAME_SCRIPT, PERSISTENCE];
/// Exactly the native registrations. The exported TriggerStartHour/TriggerEndHour are not registered.
pub const CLOCK_FIELDS: &[(&str, &str)] = &[
    ("SecondsPlayed", "long"),
    ("DaysPlayed", "long"),
    ("Year", "long"),
    ("Day", "long"),
    ("Hour", "long"),
    ("Minute", "long"),
    ("Second", "long"),
    ("Factor", "float"),
];
pub const SCRIPT_FIELDS: &[(&str, &str)] = &[
    ("OnGameInit", "eCScriptProxyScript"),
    ("OnGameStart", "eCScriptProxyScript"),
    ("OnGameEnd", "eCScriptProxyScript"),
    ("OnGameProcess", "eCScriptProxyScript"),
    ("OnGamePauseStart", "eCScriptProxyScript"),
    ("OnGamePauseProcess", "eCScriptProxyScript"),
    ("OnGamePauseEnd", "eCScriptProxyScript"),
];
#[derive(Debug, Clone)]
pub struct SystemOwnerData {
    /// Values in the exact schema order. No runtime range or script domain is inferred.
    pub values: Vec<Value>,
    /// Persistence uses the existing registry decoder, including its duplicate-name rule.
    pub sectors: Vec<(String, bool)>,
}
pub fn check_system_owner_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<SystemOwnerData, String> {
    let b = object
        .body
        .as_ref()
        .ok_or("system owner: empty property set")?;
    let class = strings
        .get(b.class.0 as usize)
        .ok_or("system owner: invalid class index")?
        .as_str();
    let bad = |what: &str| format!("{class}: unreviewed {what}");
    let (version, fields): (u16, &[(&str, &str)]) = match class {
        CLOCK => (74, CLOCK_FIELDS),
        GAME_SCRIPT => (1, SCRIPT_FIELDS),
        PERSISTENCE => (1, &[]),
        _ => return Err(bad("system owner class")),
    };
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
        || b.class_version != version
    {
        return Err(bad("object/property header or class version"));
    }
    if b.props.list.len() != fields.len()
        || !b.props.list.iter().zip(fields).all(|(p, &(name, ty))| {
            strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(ty)
                && p.version == 30
        })
    {
        return Err(bad("property list/type/version"));
    }
    let ClassData::Raw(raw) = &b.data else {
        return Err(bad("class data kind"));
    };
    let sectors = if class == PERSISTENCE {
        crate::registry::decode_sector_persistence(raw, strings)
            .map_err(|e| format!("{class}: {e}"))?
            .into_iter()
            .map(|(name, enabled)| (strings[name.0 as usize].clone(), enabled))
            .collect()
    } else {
        if raw != &version.to_le_bytes() {
            return Err(bad("class data version/payload"));
        }
        Vec::new()
    };
    let values = b
        .props
        .list
        .iter()
        .map(|p| p.typed(strings).map_err(|e| format!("{class}: {e}")))
        .collect::<Result<_, _>>()?;
    // The generic donor walker intentionally refuses persistence class data: sector names
    // need the registry's world policy. Read-only inspection uses that strict decoder above
    // and does not relax the donor/transfer refusal.
    if class != PERSISTENCE {
        super::validate_object(object, strings)?;
    }
    Ok(SystemOwnerData { values, sectors })
}

/// Accepted Clock value policy R2/R3. This validates values/metadata only: existing-set,
/// world-owner/registry and final-save constraints still need their own planner/guards.
pub fn check_clock_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
) -> Result<Vec<&'static str>, String> {
    if before.class(strings) != CLOCK || after.class(strings) != CLOCK {
        return Err(format!("{CLOCK}: wrong class for initial-time replacement"));
    }
    check_system_owner_schema(before, strings)?;
    let new = check_system_owner_schema(after, strings)?;
    // All three final time fields must be in the accepted initial-time domain.
    for (index, max) in [(4, 23), (5, 59), (6, 59)] {
        if !matches!(new.values[index], Value::Integer(v) if (0..=max).contains(&v)) {
            return Err(format!(
                "{CLOCK}: {} must be in 0..={max}",
                CLOCK_FIELDS[index].0
            ));
        }
    }
    let old_props = &before.body.as_ref().unwrap().props.list;
    let new_props = &after.body.as_ref().unwrap().props.list;
    let mut changed = Vec::new();
    for (index, (a, b)) in old_props.iter().zip(new_props).enumerate() {
        let field = CLOCK_FIELDS[index].0;
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!(
                "{CLOCK}: {field} property metadata must stay byte-exact"
            ));
        }
        if a.value == b.value {
            continue;
        }
        if !matches!(field, "Hour" | "Minute" | "Second") {
            return Err(format!(
                "{CLOCK}: {field} is frozen by the initial-time policy"
            ));
        }
        changed.push(field);
    }
    Ok(changed)
}

#[cfg(test)]
#[path = "system_owner_tests.rs"]
mod tests;
