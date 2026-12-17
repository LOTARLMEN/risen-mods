//! Inspect authored guide modes and verify the complete saved Navigation frame.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe, saved_owner, visit_saved_navigation},
};
use crate::census::Document;
use risen_formats::{
    property_sets::navigation::check_navigation_schema, references::Index, value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

const FIELD: &str = "GuideWalkMode";
const DOMAIN: &str = "gEWalkMode";
const PEERS: [&str; 3] = ["gCCharacterMovement_PS", "gCScriptRoutine_PS", "gCParty_PS"];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_frames: BTreeMap<String, Counts>,
    absent_peers: BTreeMap<String, Counts>,
    saves: BTreeMap<String, Saved>,
    refusals: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct Saved {
    world: String,
    checked_v40_records: usize,
    owners: Counts,
    matched_authored_modes: Counts,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    directory: &Path,
) -> Result<Report> {
    let mut report = Report::default();
    let mut mounted = BTreeMap::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            let classes = doc.classes(at);
            if !classes.iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let object = doc.object(at, NAVIGATION);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let body = object.body.as_ref().ok_or("Navigation body missing")?;
            let Some((_, Value::Enum { name, value })) = body
                .props
                .list
                .iter()
                .zip(schema.values)
                .find(|(property, _)| doc.strings()[property.name.0 as usize] == FIELD)
                .filter(|(_, value)| matches!(value, Value::Enum { name, .. } if name == DOMAIN))
            else {
                return Err(format!("{source}#{at}: unexpected {FIELD} frame").into());
            };
            let frame = format!(
                "{}/{}/{}",
                doc.kind(),
                body.class_version,
                schema.wire_version
            );
            bump(
                report.authored_frames.entry(frame).or_default(),
                value.to_string(),
            );
            let missing = report.absent_peers.entry(doc.kind().into()).or_default();
            for class in PEERS {
                if !classes.iter().any(|peer| peer == class) {
                    bump(missing, class);
                }
            }
            let Document::Layer(layer) = doc else {
                continue;
            };
            mounted.insert((source.to_ascii_lowercase(), at), value);
            for proposed in (0..=3).filter(|proposed| *proposed != value) {
                let key = format!("{value} -> {proposed}");
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    report.refusals.entry(key)
                {
                    let replacement = Value::Enum {
                        name: name.clone(),
                        value: proposed,
                    };
                    entry.insert(probe(source, layer, at, FIELD, &replacement, refs, vfs)?);
                }
            }
        }
    }
    report.saves = visit_saved_navigation(directory, |world, record, set, row: &mut Saved| {
        row.world = world.to_owned();
        set.references()?;
        row.checked_v40_records += 1;
        if let Some(node) = saved_owner(record, refs, &mut row.owners) {
            if let Some(value) = mounted.get(&(node.document.clone(), node.entity)) {
                bump(&mut row.owners, "matched owners");
                bump(&mut row.matched_authored_modes, value.to_string());
            } else {
                bump(&mut row.owners, "owner without authored Navigation");
            }
        }
        Ok(())
    })?;
    Ok(report)
}
