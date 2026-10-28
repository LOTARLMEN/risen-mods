//! Read-only ownership evidence for Skills; co-occurrence is not a construction/edit policy.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{property_sets::skills, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Owner {
    document: String,
    entity: usize,
    name: String,
    classes: Vec<String>,
    save_envelope: String,
    base_values: Option<Vec<i32>>,
}
fn owner(path: &str, d: &Document, at: usize, with_values: bool) -> Result<Owner, String> {
    let (name, save_envelope) = match d {
        Document::Layer(l) => {
            let e = &l.entities()[at];
            (
                e.name,
                format!(
                    "SaveGameRelevant={:?}, geometry={}",
                    e.save_game_relevant, e.unknown_b3
                ),
            )
        }
        Document::Template(t) => (
            t.entities[at].name,
            format!("flags={:?}", t.entities[at].flags),
        ),
    };
    Ok(Owner {
        document: path.into(),
        entity: at,
        name: d
            .strings()
            .get(name.0 as usize)
            .ok_or("invalid owner name")?
            .clone(),
        classes: d.classes(at),
        save_envelope,
        base_values: if with_values {
            Some(
                skills::check_skills_schema(&d.object(at, skills::CLASS), d.strings())?
                    .base_values
                    .to_vec(),
            )
        } else {
            None
        },
    })
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    skills_owners: usize,
    owner_kinds: BTreeMap<String, usize>,
    peer_signatures: BTreeMap<String, usize>,
    actor_peers_without_skills: BTreeMap<String, Vec<Owner>>,
    item_owners: Vec<Owner>,
    zero_base_profiles: BTreeMap<String, usize>,
    nonpositive_authored_hp_max: usize,
    nonpositive_authored_hp_max_samples: Vec<Owner>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("skills_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        for at in d.owners() {
            let classes = d.classes(at);
            let has = |class: &str| classes.iter().any(|c| c == class);
            if !has(skills::CLASS) {
                for peer in [
                    "gCNPC_PS",
                    "gCCombatSystem_PS",
                    "gCCharacterMovement_PS",
                    "gCNavigation_PS",
                    "gCScriptRoutine_PS",
                    "gCParty_PS",
                ] {
                    if has(peer) {
                        s.actor_peers_without_skills
                            .entry(peer.into())
                            .or_default()
                            .push(owner(path, d, at, false)?);
                    }
                }
                continue;
            }
            s.skills_owners += 1;
            let kind = if has("gCNPC_PS") {
                "NPC"
            } else if has("gCItem_PS") {
                "Item"
            } else {
                "other"
            };
            *s.owner_kinds
                .entry(format!("{}/{kind}", d.kind()))
                .or_default() += 1;
            let mut sorted = classes.clone();
            sorted.sort();
            *s.peer_signatures.entry(sorted.join(",")).or_default() += 1;
            let data = skills::check_skills_schema(&d.object(at, skills::CLASS), d.strings())?;
            if data.base_values.iter().all(|v| *v == 0) {
                *s.zero_base_profiles.entry(kind.into()).or_default() += 1;
            }
            if has("gCNPC_PS") && data.base_values[5] <= 0 {
                s.nonpositive_authored_hp_max += 1;
                if s.nonpositive_authored_hp_max_samples.len() < 8 {
                    s.nonpositive_authored_hp_max_samples
                        .push(owner(path, d, at, true)?);
                }
            }
            if has("gCItem_PS") {
                s.item_owners.push(owner(path, d, at, true)?);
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
