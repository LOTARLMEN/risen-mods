//! Read-only census of Skills value-domain rule candidates (OpenSpec 2.2b step 3a):
//! native min/max table, XP/level relation and current-vs-max HP/MP pairs per owner kind.
//! Authored violations are reported, never repaired; this does not enable edits.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    enums,
    property_sets::skills::{
        self, xp_next, ATRIB_HP, ATRIB_MP, NATIVE_RANGES, STAT_HP, STAT_LV, STAT_MP, STAT_XP,
    },
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
struct Rule {
    sets: usize,
    by_owner: BTreeMap<String, usize>,
    sample: Option<String>,
}

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    sets: usize,
    owners: BTreeMap<String, usize>,
    rules: BTreeMap<String, Rule>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("skills_domain_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let labels = enums::schema("gESkill").ok_or("missing gESkill schema")?;
    let name = |index: usize| {
        labels
            .members()
            .iter()
            .find(|m| m.value == index as u32)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| index.to_string())
    };
    let mut survey = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == skills::CLASS))
        {
            let classes = d.classes(at);
            let kind = if classes.iter().any(|c| c == "gCNPC_PS") {
                "NPC"
            } else if classes.iter().any(|c| c == "gCItem_PS") {
                "Item"
            } else {
                "other"
            };
            let owner = format!("{}/{kind}", d.kind());
            let data = skills::check_skills_schema(&d.object(at, skills::CLASS), d.strings())?;
            let v = data.base_values;
            survey.sets += 1;
            *survey.owners.entry(owner.clone()).or_default() += 1;
            let mut hits = Vec::new();
            for (index, &(min, max)) in NATIVE_RANGES.iter().enumerate() {
                if v[index] < min {
                    hits.push(format!("below native min: {}", name(index)));
                }
                if max > 0 && v[index] > max {
                    hits.push(format!("above native max: {}", name(index)));
                }
                if v[index] < 0 {
                    hits.push(format!("negative: {}", name(index)));
                }
            }
            if i64::from(v[STAT_XP]) >= xp_next(v[STAT_LV]) {
                hits.push("XP >= GetXPNext(LV)".into());
            }
            for (current, max) in [(ATRIB_HP, STAT_HP), (ATRIB_MP, STAT_MP)] {
                if v[max] <= 0 {
                    hits.push(format!("{} <= 0", name(max)));
                    if v[current] > 0 {
                        hits.push(format!("{} > 0 with {} <= 0", name(current), name(max)));
                    }
                } else if v[current] > v[max] {
                    hits.push(format!("{} > {}", name(current), name(max)));
                }
                if v[current] < v[max] {
                    hits.push(format!("{} < {}", name(current), name(max)));
                }
            }
            if v[STAT_LV] > 0 && v[STAT_HP] != v[STAT_LV] * 30 {
                hits.push("Stat_HP != LV*30 (SetSkillsToLevel convention)".into());
            }
            for hit in hits {
                let rule = survey.rules.entry(hit).or_default();
                rule.sets += 1;
                *rule.by_owner.entry(owner.clone()).or_default() += 1;
                rule.sample.get_or_insert_with(|| format!("{path}#{at}"));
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
    println!("{}", serde_json::to_string_pretty(&survey)?);
    Ok(())
}
