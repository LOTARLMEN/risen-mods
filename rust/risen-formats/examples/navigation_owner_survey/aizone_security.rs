//! Inspect exact AIZone security callback references and check the replacement guard.
use super::{Counts, aizone, bump};
use crate::census::Document;
use risen_formats::{
    property_sets::navigation::check_navigation_schema, references::Index, value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const FIELD: &str = "SecurityLevelFunc";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    absent: Counts,
    callbacks: BTreeMap<String, Vec<Owner>>,
    refusals: BTreeMap<&'static str, Refusal>,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    peers: Vec<String>,
    selected_worlds: Vec<String>,
}

#[derive(Serialize)]
struct Refusal {
    owner: String,
    before: Option<String>,
    proposed: Option<String>,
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
            if !peers.iter().any(|class| class == aizone::CLASS) {
                continue;
            }
            peers.sort();
            let zone = doc.object(at, aizone::CLASS);
            let schema = check_navigation_schema(&zone, doc.strings())?;
            let [_, _, Value::StringProxy(callback)] = schema.values.as_slice() else {
                return Err(format!("{source}#{at}: unexpected AIZone callback frame").into());
            };
            let ordinary = peers == [aizone::CLASS, aizone::NAV_ZONE];
            let portal_room = peers.iter().any(|class| class == "eCPortalRoom_PS");
            if let Some(name) = callback {
                report
                    .callbacks
                    .entry(name.clone())
                    .or_default()
                    .push(Owner {
                        source: source.clone(),
                        entity: at,
                        peers,
                        selected_worlds: memberships
                            .into_iter()
                            .flatten()
                            .filter_map(|world| {
                                world.strip_suffix("/selectedtrue").map(str::to_owned)
                            })
                            .collect(),
                    });
            } else {
                bump(
                    &mut report.absent,
                    format!("{}/{}", doc.kind(), peers.join(",")),
                );
            }
            let Document::Layer(layer) = doc else {
                continue;
            };
            let alternatives: &[(&str, Option<&str>)] = match callback.as_deref() {
                None if ordinary => &[("ordinary absent to registered", Some("SL_Public"))],
                Some("SL_None") => &[("historical unresolved to registered", Some("SL_Public"))],
                Some("SL_Watched") if portal_room => &[
                    ("room registered to absent", None),
                    ("room registered to another registered", Some("SL_Public")),
                    ("room registered to wrong case", Some("SL_watched")),
                ],
                _ => continue,
            };
            for &(label, proposed) in alternatives {
                if report.refusals.contains_key(label) {
                    continue;
                }
                let proposed = proposed.map(str::to_owned);
                let reason = aizone::check_layer_refusal(
                    layer,
                    at,
                    FIELD,
                    &Value::StringProxy(proposed.clone()),
                    source,
                    refs,
                    vfs,
                )?;
                report.refusals.insert(
                    label,
                    Refusal {
                        owner: format!("{source}#{at}"),
                        before: callback.clone(),
                        proposed,
                        reason,
                    },
                );
            }
        }
    }
    if report.refusals.len() != 5 {
        return Err(format!(
            "only {} of 5 mounted callback probes found",
            report.refusals.len()
        )
        .into());
    }
    Ok(report)
}
