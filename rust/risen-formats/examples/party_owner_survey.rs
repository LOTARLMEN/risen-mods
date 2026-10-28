//! Read-only ownership evidence for Party; co-occurrence is not a construction/edit policy.
//! Script_Game joins/dismisses through PSParty and toggles PSDialog PartyEnabled, so the
//! survey records Dialog PartyEnabled next to the Party values of the same owner.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{props::PropertyObject, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASS: &str = "gCParty_PS";
type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct Owner {
    document: String,
    entity: usize,
    name: String,
    party: String,
    party_enabled: String,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    party_owners: usize,
    owner_kinds: Counts,
    peer_signatures: Counts,
    npc_without_party: Vec<String>,
    party_without_dialog: usize,
    party_enabled: Counts,
    party_enabled_by_area: Counts,
    player_like_owners: Vec<Owner>,
    area_owners: Vec<Owner>,
    party_enabled_owners: Vec<Owner>,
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
    let game = std::env::args().nth(1).ok_or("party_owner_survey GAME")?;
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
                    s.npc_without_party.push(format!("{path}#{at} {name}"));
                }
                continue;
            }
            s.party_owners += 1;
            let kind = if has("gCNPC_PS") { "NPC" } else { "other" };
            bump(&mut s.owner_kinds, format!("{}/{kind}", d.kind()));
            let mut sorted = classes.clone();
            sorted.sort();
            bump(&mut s.peer_signatures, sorted.join(","));
            let party = d.object(at, CLASS);
            let area = property(&party, strings, "PartyArea")?;
            let party_text = format!(
                "type={} waiting={} autorejoin={} area={area}",
                property(&party, strings, "PartyMemberType")?,
                property(&party, strings, "Waiting")?,
                property(&party, strings, "AutoRejoin")?,
            );
            let party_enabled = if has("gCDialog_PS") {
                property(&d.object(at, "gCDialog_PS"), strings, "PartyEnabled")?
            } else {
                s.party_without_dialog += 1;
                "no Dialog".into()
            };
            bump(&mut s.party_enabled, party_enabled.clone());
            let area_kind = match area.as_str() {
                "String(\"\")" => "empty",
                "absent" => "absent",
                _ => "named",
            };
            bump(
                &mut s.party_enabled_by_area,
                format!("area {area_kind} / PartyEnabled {party_enabled}"),
            );
            let row = || Owner {
                document: path.clone(),
                entity: at,
                name: name.clone(),
                party: party_text.clone(),
                party_enabled: party_enabled.clone(),
            };
            if name.starts_with("PC_") {
                s.player_like_owners.push(row());
            }
            if area_kind == "named" {
                s.area_owners.push(row());
            }
            if party_enabled == "Bool(true)" {
                s.party_enabled_owners.push(row());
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
