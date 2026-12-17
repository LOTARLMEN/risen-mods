//! Guild-only replacement for mounted AIZone/NavZone pairs.

use super::{Donor, Edit, Entry, Report, Result, SetChange, navigation, navigation_save};
use crate::value::Value;
use std::collections::BTreeMap;

pub(crate) const CLASS: &str = "gCAIZone_PS";
const ZONE: &str = "gCNavZone_PS";

pub(super) fn replace(
    entries: &mut [Entry],
    strings: &mut Vec<String>,
    names: &BTreeMap<String, usize>,
    edits: &[Edit],
    template: bool,
    mounted: bool,
    mut report: Report,
) -> Result<Report> {
    if template || !mounted {
        return Err(
            "AIZone Guild needs an existing mounted layer owner and project snapshot".into(),
        );
    }
    let [Edit::Replace(donor)] = edits else {
        return Err(
            "AIZone Guild requires one replacement without addition, removal or mixed edits".into(),
        );
    };
    if names.len() != 2 || !names.contains_key(CLASS) || !names.contains_key(ZONE) {
        return Err("AIZone Guild requires exactly the AIZone and NavZone owner pair".into());
    }
    navigation::check_navigation_schema(&entries[names[ZONE]].object, strings)?;
    let entry = &mut entries[names[CLASS]];
    let before = entry.bytes(false);
    let Donor {
        entry: donor,
        strings: donor_strings,
        ..
    } = donor;
    let original = navigation::check_navigation_schema(&entry.object, strings)?;
    let proposed = navigation::check_navigation_schema(&donor.object, donor_strings)?;
    if original.values[1..] != proposed.values[1..] {
        return Err("AIZone Group and SecurityLevelFunc must be preserved".into());
    }
    for value in [&original.values[0], &proposed.values[0]] {
        if !matches!(
            value,
            Value::Enum {
                value: 0 | 1 | 4 | 5 | 6,
                ..
            }
        ) {
            return Err("AIZone Guild is outside the reviewed stock values".into());
        }
    }
    entry.object.body.as_mut().unwrap().props.list[0]
        .set_typed(strings, &proposed.values[0], None)
        .map_err(|error| error.to_string())?;
    let after = entry.bytes(false);
    if before != after {
        report.changes.push(SetChange {
            class_name: CLASS.into(),
            type_id: original.type_id,
            before: Some(before),
            after: Some(after),
        });
    }
    report.navigation_policy = Some(navigation_save::SavePolicy::new(
        navigation_save::Profile::Guild,
        entries,
        strings,
    ));
    Ok(report)
}

#[cfg(test)]
#[path = "aizone_tests.rs"]
mod tests;
