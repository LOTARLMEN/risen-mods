//! Check authored arena status, saved-owner flags and read-only planner policy.
use crate::census::Document;
use risen_formats::{
    property_sets::{Edit, navigation::check_navigation_schema},
    references::{Index, Key, Namespace, TemplateChain},
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const ARENA: &str = "gCArena_PS";
const STATUS: &str = "Status";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    owners: Vec<Owner>,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    status: u32,
    saved_owner_flag: Option<u8>,
    selected_worlds: Vec<String>,
    creator: TemplateChain,
    refusals: BTreeMap<&'static str, String>,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == ARENA) {
                continue;
            }
            let (namespace, id, saved_owner_flag) = match doc {
                Document::Layer(layer) => {
                    let owner = &layer.entities()[at];
                    (Namespace::Entity, owner.id, owner.save_game_relevant)
                }
                Document::Template(template) => {
                    (Namespace::Template, template.entities[at].id, None)
                }
            };
            let creator = refs.authored_template_chain(Key {
                namespace,
                guid: id.guid,
            })?;
            let object = doc.object(at, ARENA);
            let data = check_navigation_schema(&object, doc.strings())?;
            let [
                Value::Enum {
                    name,
                    value: status,
                },
            ] = data.values.as_slice()
            else {
                return Err(format!("{source}#{at}: unexpected arena status frame").into());
            };
            if name != "gEArenaStatus" || *status != 0 {
                return Err(format!(
                    "{source}#{at}: unexpected stock arena status {name}={status}"
                )
                .into());
            }
            let donor = doc.donor(at, ARENA)?;
            let running = running_donor(doc, at, name)?;
            let without = doc.without(at, ARENA);
            let mut refusals = BTreeMap::new();
            for (operation, target, edit, project) in [
                (
                    "replace with Running",
                    doc,
                    Edit::Replace(running),
                    Some((refs, source.as_str())),
                ),
                (
                    "remove",
                    doc,
                    Edit::Remove(ARENA.into()),
                    Some((refs, source.as_str())),
                ),
                ("add to owner copy", &without, Edit::Add(donor), None),
            ] {
                let reason = match target.plan(at, &[edit], vfs, project) {
                    Err(reason)
                        if reason
                            .ends_with("gCArena_PS: structural dependency policy not reviewed") =>
                    {
                        reason
                    }
                    Err(reason) => {
                        return Err(format!(
                            "{source}#{at}: {operation} refused unexpectedly: {reason}"
                        )
                        .into());
                    }
                    Ok(_) => {
                        return Err(format!("{source}#{at}: planner accepted {operation}").into());
                    }
                };
                refusals.insert(operation, reason);
            }
            report.owners.push(Owner {
                source: source.clone(),
                entity: at,
                status: *status,
                saved_owner_flag,
                selected_worlds: worlds
                    .get(&source.to_ascii_lowercase())
                    .into_iter()
                    .flatten()
                    .filter_map(|world| world.strip_suffix("/selectedtrue").map(str::to_owned))
                    .collect(),
                creator,
                refusals,
            });
        }
    }
    Ok(report)
}

fn running_donor(
    doc: &Document,
    at: usize,
    name: &str,
) -> Result<risen_formats::property_sets::Donor> {
    let mut changed = doc.clone();
    let mut strings = changed.strings().to_vec();
    let objects: Vec<_> = match &mut changed {
        Document::Layer(layer) => layer.context_mut().unwrap().entities[at]
            .property_sets
            .iter_mut()
            .map(|set| &mut set.object)
            .collect(),
        Document::Template(template) => template.entities[at]
            .sets
            .iter_mut()
            .map(|set| &mut set.object)
            .collect(),
    };
    let arena = objects
        .into_iter()
        .find(|object| object.class(&strings) == ARENA)
        .ok_or("missing arena set for status probe")?;
    arena.set_typed(
        &mut strings,
        STATUS,
        &Value::Enum {
            name: name.to_owned(),
            value: 1,
        },
        None,
    )?;
    match &mut changed {
        Document::Layer(layer) => layer.archive.strings = strings,
        Document::Template(template) => template.archive.strings = strings,
    }
    Ok(changed.donor(at, ARENA)?)
}
