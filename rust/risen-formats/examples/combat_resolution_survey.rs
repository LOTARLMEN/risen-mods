//! Read-only census of gCCombatSystem_PS name resolution against the mounted combat library:
//! CombatSpecies -> lower-cased species key, Active/PassiveFightAI -> that species' FightAI list
//! (case-insensitive, as gCCombatSystem_PS::GetCurrentFightAI). Never approves edits.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::combat_system::{self, CombatLibrary},
    props::PropertyObject,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct Species {
    title: String,
    styles: usize,
    moves: usize,
    fight_ais: Vec<String>,
}

#[derive(Default, Serialize)]
struct Survey {
    species: BTreeMap<String, Species>,
    sets: usize,
    species_resolution: Counts,
    fight_ai_resolution: Counts,
    owners_by_species: BTreeMap<String, Counts>,
    unresolved: BTreeMap<String, Vec<String>>,
    name_check: Counts,
}

fn string_prop(o: &PropertyObject, strings: &[String], name: &str) -> Option<String> {
    let p = o.body.as_ref()?.props.get(strings, name)?;
    match p.typed(strings).ok()? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("combat_resolution_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let library = CombatLibrary::load(&vfs)?;
    let mut s = Survey {
        species: library
            .iter()
            .map(|(key, sp)| {
                let species = Species {
                    title: sp.title.clone(),
                    styles: sp.styles.len(),
                    moves: sp.moves,
                    fight_ais: sp.fight_ais.clone(),
                };
                (key.clone(), species)
            })
            .collect(),
        ..Survey::default()
    };
    for (path, d) in census::documents(&vfs)? {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if !classes.iter().any(|c| c == combat_system::CLASS) {
                continue;
            }
            s.sets += 1;
            let sample = format!("{path}#{at}");
            let o = d.object(at, combat_system::CLASS);
            let name = |field| string_prop(&o, strings, field).ok_or("CombatSystem string field");
            let owner = if classes.iter().any(|c| c == "gCNPC_PS") {
                "NPC"
            } else if classes.iter().any(|c| c == "gCItem_PS") {
                "Item"
            } else {
                "other"
            };
            let species_name = name("CombatSpecies")?;
            let found = library.get(&species_name);
            let resolution = match (species_name.is_empty(), found) {
                (true, _) => "empty",
                (false, Some(_)) if s.species.contains_key(&species_name) => "exact key",
                (false, Some(_)) => "lower-cased key",
                (false, None) => "unresolved",
            };
            bump(&mut s.species_resolution, format!("{owner} {resolution}"));
            bump(
                s.owners_by_species.entry(species_name.clone()).or_default(),
                owner,
            );
            if found.is_none() {
                s.unresolved
                    .entry(format!("species {species_name:?} ({owner})"))
                    .or_default()
                    .push(sample.clone());
            }
            let mut resolves = found.is_some();
            for field in ["ActiveFightAI", "PassiveFightAI"] {
                let ai = name(field)?;
                let result = match found {
                    _ if ai.is_empty() => "empty (current style default)",
                    None => "species unresolved",
                    Some(sp) if sp.has_fight_ai(&ai) => "resolved",
                    Some(_) => "not in species list",
                };
                bump(&mut s.fight_ai_resolution, format!("{field} {result}"));
                if result == "not in species list" {
                    resolves = false;
                    s.unresolved
                        .entry(format!("{field} {ai:?} in {species_name}"))
                        .or_default()
                        .push(sample.clone());
                }
            }
            // The library policy check must accept exactly the sets resolved above.
            let checked = combat_system::check_combat_names(&o, strings, &library);
            assert_eq!(checked.is_ok(), resolves, "{sample}: {checked:?}");
            bump(
                &mut s.name_check,
                if resolves { "accepted" } else { "refused" },
            );
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", &path)?)?,
            d.bytes(),
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
