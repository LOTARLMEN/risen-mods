//! Read-only census of gCCombatSystem_PS name resolution against the mounted combat library:
//! CombatSpecies -> lower-cased species key, Active/PassiveFightAI -> that species' FightAI list
//! (case-insensitive, as gCCombatSystem_PS::GetCurrentFightAI). Never approves edits.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    archive::Archive,
    bin_io::Reader,
    property_sets::combat_system,
    props::{ClassData, PropertyObject},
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
}

fn string_prop(o: &PropertyObject, strings: &[String], name: &str) -> Option<String> {
    let p = o.body.as_ref()?.props.get(strings, name)?;
    match p.value[..] {
        [a, b] if strings[p.ty.0 as usize] == "bCString" => {
            Some(strings[u16::from_le_bytes([a, b]) as usize].clone())
        }
        _ => None,
    }
}

/// Species documents keyed like gCCombatAdmin: lower-cased file title without `.xcs`.
fn library(vfs: &GameVfs) -> Result<BTreeMap<String, Species>, Box<dyn std::error::Error>> {
    let entry = vfs.find("data/compiled/library", "compiled_combatspecies.bin")?;
    let archive = Archive::read(&vfs.read(entry)?)?;
    let strings = &archive.strings;
    let mut r = Reader::new(&archive.body);
    if r.bytes(4)? != b"V001" || r.u8()? != 1 {
        return Err("unexpected species archive header".into());
    }
    let n = r.u32()? as usize;
    let mut titles = Vec::new();
    for _ in 0..n {
        r.bytes(8)?;
        titles.push(strings[r.u16()? as usize].clone());
    }
    let mut out = BTreeMap::new();
    for title in titles {
        let o = PropertyObject::read(&mut r, strings)?;
        if o.class(strings) != "gCCombatSpecies" {
            return Err(format!("{title}: not a species").into());
        }
        let Some(ClassData::Raw(data)) = o.body.as_ref().map(|b| &b.data) else {
            return Err(format!("{title}: species class data").into());
        };
        // gCCombatSpecies::OnRead: u16 version, then styles, moves and FightAIs (u32 + objects).
        let mut c = Reader::new(data);
        c.u16()?;
        let mut lists = Vec::new();
        for _ in 0..3 {
            let count = c.u32()?;
            let mut names = Vec::new();
            for _ in 0..count {
                let item = PropertyObject::read(&mut c, strings)?;
                names.push(string_prop(&item, strings, "Name").ok_or("unnamed combat object")?);
            }
            lists.push(names);
        }
        if c.remaining() != 0 {
            return Err(format!("{title}: {} class bytes left", c.remaining()).into());
        }
        let stem = title.strip_suffix(".xcs").ok_or("species title without .xcs")?;
        let species = Species {
            title: title.clone(),
            styles: lists[0].len(),
            moves: lists[1].len(),
            fight_ais: lists.pop().unwrap(),
        };
        if out.insert(stem.to_lowercase(), species).is_some() {
            return Err(format!("duplicate species key {stem}").into());
        }
    }
    if r.remaining() != 0 {
        return Err("species archive has trailing bytes".into());
    }
    Ok(out)
}

fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("combat_resolution_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut s = Survey {
        species: library(&vfs)?,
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
            let found = s.species.get(&species_name.to_lowercase());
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
            for field in ["ActiveFightAI", "PassiveFightAI"] {
                let ai = name(field)?;
                let result = match found {
                    _ if ai.is_empty() => "empty (current style default)",
                    None => "species unresolved",
                    Some(sp) if sp.fight_ais.iter().any(|a| a.eq_ignore_ascii_case(&ai)) => {
                        "resolved"
                    }
                    Some(_) => "not in species list",
                };
                bump(&mut s.fight_ai_resolution, format!("{field} {result}"));
                if result == "not in species list" {
                    s.unresolved
                        .entry(format!("{field} {ai:?} in {species_name}"))
                        .or_default()
                        .push(sample.clone());
                }
            }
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
