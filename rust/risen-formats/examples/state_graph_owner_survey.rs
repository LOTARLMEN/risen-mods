//! Read-only owner survey for the gCStateGraph_PS edit policy (notes/gameplay-stategraph-review.md):
//! peers of the owners, Interaction scripts that name states (Script_Game PSStateGraph consumers
//! from tools/check-gameplay-stategraph.py) against the owner's own states, TriggerState targets
//! and incoming references to owners.
use risen_formats::{
    lrent::Lrent,
    property_sets::{
        interaction_script_names,
        state_graph::{check_state_graph_schema, validate_state_graph_donor},
    },
    props::PropertyObject,
    references::{self, Key, Namespace},
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Survey {
    owners: usize,
    /// Classes next to a StateGraph, by owner count.
    peers: Counts,
    /// "script: verdict" for every Interaction naming a consumer script (with or without a graph).
    scripts: BTreeMap<String, Counts>,
    /// TriggerState targets (by index or all): target graph and state name.
    trigger_state_targets: Counts,
    /// Owners by incoming reference source field.
    incoming: Counts,
    incoming_owners: usize,
    /// Owners referenced by entity name.
    incoming_name_owners: usize,
    /// validate_state_graph_donor result per stock set.
    donor_policy: Counts,
    /// Graphs with PlayAni actions, by eCMover_PS presence.
    play_ani: Counts,
    /// Entity names looked up by the consumers (Entity::GetEntity): owner kind.
    script_entity_names: Counts,
    /// Script-looked-up names of StateGraph owners.
    script_named_owners: BTreeMap<String, String>,
    samples: BTreeMap<String, String>,
}

fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}

struct Owner {
    place: String,
    key: Key,
    strings: Vec<String>,
    sets: Vec<PropertyObject>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("state_graph_owner_survey GAME CONSUMERS_JSON")?;
    let consumers: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(
        std::env::args().nth(2).ok_or("consumers.json")?,
    )?)?;
    // Script -> every state name it uses (any PSStateGraph method).
    let mut names_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (script, methods) in consumers["script_game_consumers"].as_object().unwrap() {
        let set = names_of.entry(script.clone()).or_default();
        for names in methods.as_object().unwrap().values() {
            for n in names.as_array().unwrap() {
                if let Some(n) = n.as_str().filter(|n| !n.is_empty()) {
                    set.insert(n.to_owned());
                }
            }
        }
    }
    let looked_up: BTreeSet<String> = consumers["entity_names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap().to_owned())
        .collect();
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut owners = Vec::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            let l = Lrent::read(&bytes)?;
            for (at, e) in l.entities().iter().enumerate() {
                owners.push(Owner {
                    place: format!("{}#{at}", entry.path),
                    key: Key {
                        namespace: Namespace::Entity,
                        guid: e.id.guid,
                    },
                    strings: l.strings().to_vec(),
                    sets: e.property_sets.iter().map(|s| s.object.clone()).collect(),
                });
            }
        } else {
            let t = Tple::read(&bytes)?;
            for (at, e) in t.entities.iter().enumerate() {
                owners.push(Owner {
                    place: format!("{}#{at}", entry.path),
                    key: Key {
                        namespace: Namespace::Template,
                        guid: e.id.guid,
                    },
                    strings: t.strings().to_vec(),
                    sets: e.sets.iter().map(|s| s.object.clone()).collect(),
                });
            }
        }
    }
    // Graph state names by entity GUID (layer entities and templates share the Entity lookup).
    let mut graphs: BTreeMap<[u8; 16], BTreeSet<String>> = BTreeMap::new();
    for o in &owners {
        if let Some(g) = o
            .sets
            .iter()
            .find(|s| s.class(&o.strings) == "gCStateGraph_PS")
        {
            let data = check_state_graph_schema(g, &o.strings)?;
            graphs.insert(
                o.key.guid,
                data.states.into_iter().map(|s| s.name).collect(),
            );
        }
    }
    let mut s = Survey::default();
    for o in &owners {
        let classes: Vec<&str> = o.sets.iter().map(|s| s.class(&o.strings)).collect();
        let graph = o
            .sets
            .iter()
            .find(|s| s.class(&o.strings) == "gCStateGraph_PS");
        let own: BTreeSet<String> = graphs.get(&o.key.guid).cloned().unwrap_or_default();
        if let Some(i) = o
            .sets
            .iter()
            .find(|s| s.class(&o.strings) == "gCInteraction_PS")
        {
            for script in interaction_script_names(i, &o.strings)? {
                let Some(needed) = names_of.get(&script) else {
                    continue;
                };
                let verdict = if graph.is_none() {
                    "no StateGraph"
                } else if needed.is_subset(&own) {
                    "all names"
                } else if needed.iter().any(|n| own.contains(n)) {
                    "some names"
                } else {
                    "no names"
                };
                bump(s.scripts.entry(script.clone()).or_default(), verdict);
                s.samples
                    .entry(format!("{script}: {verdict}"))
                    .or_insert_with(|| o.place.clone());
            }
        }
        let Some(graph) = graph else { continue };
        s.owners += 1;
        for c in classes.iter().filter(|c| **c != "gCStateGraph_PS") {
            bump(&mut s.peers, *c);
        }
        let data = check_state_graph_schema(graph, &o.strings)?;
        let verdict = match validate_state_graph_donor(graph, &o.strings) {
            Ok(_) => "donor".to_owned(),
            Err(e) => e,
        };
        bump(&mut s.donor_policy, verdict);
        if data.plays_animations() {
            bump(
                &mut s.play_ani,
                if classes.contains(&"eCMover_PS") {
                    "with eCMover_PS"
                } else {
                    "without eCMover_PS"
                },
            );
            if !classes.contains(&"eCMover_PS") {
                s.samples
                    .entry("play ani without mover".into())
                    .or_insert_with(|| o.place.clone());
            }
        }
        for action in data
            .actions()
            .filter(|a| a.class == "gCStateGraphActionTriggerState")
        {
            let name = action.state_name.clone().unwrap_or_default();
            let index = action.target_index.unwrap_or(-1);
            let targets: Vec<_> = if index < 0 {
                data.trigger_targets.iter().collect()
            } else {
                data.trigger_targets
                    .get(index as usize)
                    .into_iter()
                    .collect()
            };
            if targets.is_empty() {
                bump(&mut s.trigger_state_targets, "no target");
            }
            for target in targets {
                let verdict = match target {
                    None => "null target",
                    Some(guid) => match graphs.get(guid) {
                        None if matches!(
                            refs.resolve(Key {
                                namespace: Namespace::Entity,
                                guid: *guid
                            }),
                            references::Resolution::Unique(_)
                        ) =>
                        {
                            "target without StateGraph"
                        }
                        None => "missing/ambiguous target",
                        Some(names) if name.is_empty() => {
                            let _ = names;
                            "empty name"
                        }
                        Some(names) if names.contains(&name) => "names a target state",
                        Some(_) => "names no target state",
                    },
                };
                bump(&mut s.trigger_state_targets, verdict);
                s.samples
                    .entry(format!("trigger state: {verdict}"))
                    .or_insert_with(|| o.place.clone());
            }
        }
        let mut referenced = false;
        for r in refs.incoming(o.key) {
            referenced = true;
            let field: String = r
                .source
                .field
                .split('/')
                .filter(|p| !p.starts_with('['))
                .collect::<Vec<_>>()
                .join("/");
            bump(&mut s.incoming, field);
        }
        s.incoming_owners += usize::from(referenced);
        s.incoming_name_owners += usize::from(refs.incoming_names(o.key).next().is_some());
    }
    for name in &looked_up {
        let kind = match refs.resolve_name(name) {
            references::Resolution::Unique(node) if graphs.contains_key(&node.key.guid) => {
                s.script_named_owners
                    .insert(name.clone(), node.document.clone());
                "StateGraph owner"
            }
            references::Resolution::Unique(_) => "entity without StateGraph",
            references::Resolution::Ambiguous(nodes) => {
                if nodes.iter().any(|n| graphs.contains_key(&n.key.guid)) {
                    s.script_named_owners
                        .insert(name.clone(), "ambiguous".into());
                }
                "ambiguous"
            }
            references::Resolution::Missing => "missing",
        };
        bump(&mut s.script_entity_names, kind);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
