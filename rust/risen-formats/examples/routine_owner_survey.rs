//! Read-only ownership evidence for ScriptRoutine; co-occurrence is not a construction/edit policy.
//! `Routine` is the start script (DetectDailyRoutineTask calls it when registered); the daily
//! routines are gCNavigation_PS `Routines` (gSRoutine array, index CurrentRoutine), so the survey
//! records both per owner.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{props::PropertyObject, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASS: &str = "gCScriptRoutine_PS";
type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct Owner {
    document: String,
    entity: usize,
    name: String,
    routine: String,
    navigation_routine: String,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    routine_owners: usize,
    owner_kinds: Counts,
    peer_signatures: Counts,
    npc_without_routine: Vec<String>,
    routine_by_kind: Counts,
    routine_by_navigation: Counts,
    other_owners: Vec<Owner>,
    player_like_owners: Vec<Owner>,
    non_default_owners: Vec<Owner>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn property(o: &PropertyObject, strings: &[String], name: &str) -> Result<String, String> {
    let b = o.body.as_ref().ok_or("empty set")?;
    match b
        .props
        .list
        .iter()
        .find(|p| strings[p.name.0 as usize] == name)
    {
        Some(p) => Ok(format!(
            "{:?}",
            p.typed(strings).map_err(|e| e.to_string())?
        )),
        None => Ok("absent".into()),
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("routine_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            let has = |class: &str| classes.iter().any(|c| c == class);
            let name_ref = match d {
                Document::Layer(l) => l.entities()[at].name,
                Document::Template(t) => t.entities[at].name,
            };
            let name = strings
                .get(name_ref.0 as usize)
                .ok_or("invalid owner name")?
                .clone();
            if !has(CLASS) {
                if has("gCNPC_PS") {
                    s.npc_without_routine.push(format!("{path}#{at} {name}"));
                }
                continue;
            }
            s.routine_owners += 1;
            let kind = if has("gCNPC_PS") { "NPC" } else { "other" };
            bump(&mut s.owner_kinds, format!("{}/{kind}", d.kind()));
            let mut sorted = classes.clone();
            sorted.sort();
            bump(&mut s.peer_signatures, sorted.join(","));
            let routine = property(&d.object(at, CLASS), strings, "Routine")?;
            let navigation_routine = if has("gCNavigation_PS") {
                let navigation = d.object(at, "gCNavigation_PS");
                let routines = property(&navigation, strings, "Routines")?;
                // Debug shows each element's name twice in a row.
                let mut names: Vec<&str> = routines
                    .split("name: \"")
                    .skip(1)
                    .filter_map(|rest| rest.split('"').next())
                    .collect();
                names.dedup();
                format!(
                    "routines=[{}] current={}",
                    names.join(","),
                    property(&navigation, strings, "CurrentRoutine")?
                )
            } else {
                "no Navigation".into()
            };
            bump(&mut s.routine_by_kind, format!("{kind} / {routine}"));
            let navigation_kind = navigation_routine
                .split(" current")
                .next()
                .unwrap_or_default();
            bump(
                &mut s.routine_by_navigation,
                format!("{routine} / navigation {navigation_kind}"),
            );
            let row = || Owner {
                document: path.clone(),
                entity: at,
                name: name.clone(),
                routine: routine.clone(),
                navigation_routine: navigation_routine.clone(),
            };
            if kind == "other" {
                s.other_owners.push(row());
            }
            if name.starts_with("PC_") {
                s.player_like_owners.push(row());
            }
            if routine != "StringProxy(Some(\"ContinueRoutine\"))" {
                s.non_default_owners.push(row());
            }
        }
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(
            fresh.read(fresh.find("data/common", path)?)?,
            d.bytes(),
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
