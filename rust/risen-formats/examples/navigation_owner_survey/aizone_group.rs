//! Compare mounted AIZone and NPC Group values without changing their spelling.
use super::{Counts, aizone, bump};
use crate::census::Document;
use risen_formats::{
    property_sets::{navigation::check_navigation_schema, npc::check_npc_schema},
    references::Index,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const NPC: &str = "gCNPC_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Groups = BTreeMap<String, Group>;

#[derive(Default, Serialize)]
struct Group {
    owners: Counts,
    selected_worlds: Counts,
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    aizone: Groups,
    npc: Groups,
    npc_without_group: Counts,
    refusals: BTreeMap<String, Refusal>,
}

#[derive(Serialize)]
struct Refusal {
    owner: String,
    before: String,
    proposed: String,
    reason: String,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        let memberships = worlds.get(&source.to_ascii_lowercase());
        for at in doc.owners() {
            let mut peers = doc.classes(at);
            peers.sort();
            let record = |groups: &mut Groups, name: &str| {
                let group = groups.entry(name.to_owned()).or_default();
                bump(
                    &mut group.owners,
                    format!("{}/{}", doc.kind(), peers.join(",")),
                );
                for world in memberships
                    .into_iter()
                    .flatten()
                    .filter(|w| w.ends_with("/selectedtrue"))
                {
                    bump(
                        &mut group.selected_worlds,
                        world.trim_end_matches("/selectedtrue"),
                    );
                }
            };
            if peers.iter().any(|class| class == NPC) {
                let object = doc.object(at, NPC);
                check_npc_schema(&object, doc.strings())?;
                let has_group = object
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .any(|prop| doc.strings()[prop.name.0 as usize] == "Group");
                if has_group {
                    let Value::String(group) = object.typed(doc.strings(), "Group")? else {
                        return Err(format!("{source}#{at} has a non-string NPC Group").into());
                    };
                    record(&mut report.npc, &group);
                } else {
                    bump(&mut report.npc_without_group, doc.kind());
                }
            }
            if !peers.iter().any(|class| class == aizone::CLASS) {
                continue;
            }
            let object = doc.object(at, aizone::CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [_, Value::String(group), _] = schema.values.as_slice() else {
                return Err(format!("{source}#{at} has an unexpected AIZone schema").into());
            };
            record(&mut report.aizone, group);
            let Document::Layer(layer) = doc else {
                continue;
            };
            let alternatives: &[(&str, &str)] = if group.is_empty() {
                &[("empty to populated", "AIZoneGroupSurvey")]
            } else {
                &[
                    ("populated to empty", ""),
                    ("populated to another", "AIZoneGroupSurvey"),
                ]
            };
            for (transition, proposed) in alternatives {
                let label = format!("{}/{transition}", peers.join(","));
                if report.refusals.contains_key(&label) || group == proposed {
                    continue;
                }
                let reason = aizone::check_layer_refusal(
                    layer,
                    at,
                    "Group",
                    &Value::String((*proposed).to_owned()),
                    source,
                    refs,
                    vfs,
                )?;
                report.refusals.insert(
                    label,
                    Refusal {
                        owner: format!("{source}#{at}"),
                        before: group.clone(),
                        proposed: (*proposed).to_owned(),
                        reason,
                    },
                );
            }
        }
    }
    if !report
        .refusals
        .contains_key("gCAIZone_PS,gCNavZone_PS/empty to populated")
        || !report
            .refusals
            .values()
            .any(|sample| !sample.before.is_empty())
    {
        return Err("missing a mounted AIZone Group replacement probe".into());
    }
    Ok(report)
}
