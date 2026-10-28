//! Read-only census of Skills raw base values; observations do not define edit domains.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{enums, property_sets::skills, props::ClassData, vfs::GameVfs};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    sets: usize,
    valid: usize,
    decoded_words: usize,
    exact_payload_reconstructions: usize,
    version_pairs: BTreeMap<String, usize>,
    owner_kinds: BTreeMap<String, usize>,
    schema_refusals: BTreeMap<String, usize>,
    distinct_base_profiles: usize,
    negative_values: usize,
    values: BTreeMap<String, BTreeMap<i32, usize>>,
    negative_samples: BTreeMap<String, String>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("skills_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut survey = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    let mut profiles = BTreeSet::new();
    let labels = enums::schema("gESkill").ok_or("missing gESkill schema")?;
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == skills::CLASS))
        {
            survey.sets += 1;
            let classes = d.classes(at);
            let kind = if classes.iter().any(|c| c == "gCNPC_PS") {
                "NPC"
            } else if classes.iter().any(|c| c == "gCItem_PS") {
                "Item"
            } else {
                "other"
            };
            *survey
                .owner_kinds
                .entry(format!("{}/{kind}", d.kind()))
                .or_default() += 1;
            let object = d.object(at, skills::CLASS);
            let body = object.body.as_ref().ok_or("empty Skills set")?;
            let ClassData::Raw(raw) = &body.data else {
                return Err("non-raw Skills payload".into());
            };
            let version = raw
                .get(..2)
                .map(|v| u16::from_le_bytes(v.try_into().unwrap()));
            *survey
                .version_pairs
                .entry(format!("{}/{version:?}", body.class_version))
                .or_default() += 1;
            let data = match skills::check_skills_schema(&object, d.strings()) {
                Ok(data) => data,
                Err(e) => {
                    *survey.schema_refusals.entry(e).or_default() += 1;
                    continue;
                }
            };
            survey.valid += 1;
            let mut reconstructed = data.version.to_le_bytes().to_vec();
            for (index, &value) in data.base_values.iter().enumerate() {
                reconstructed.extend(value.to_le_bytes());
                let name = &labels
                    .members()
                    .iter()
                    .find(|m| m.value == index as u32)
                    .ok_or("missing skill label")?
                    .name;
                *survey
                    .values
                    .entry(name.clone())
                    .or_default()
                    .entry(value)
                    .or_default() += 1;
                if value < 0 {
                    survey.negative_values += 1;
                    survey
                        .negative_samples
                        .entry(name.clone())
                        .or_insert(format!("{path}#{at}"));
                }
                survey.decoded_words += 1;
            }
            assert_eq!(&reconstructed, raw, "{path}#{at}");
            survey.exact_payload_reconstructions += 1;
            profiles.insert(data.base_values);
        }
    }
    survey.distinct_base_profiles = profiles.len();
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(
            fresh.read(fresh.find("data/common", path)?)?,
            d.bytes(),
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&survey)?);
    if survey.sets == 0 || !survey.schema_refusals.is_empty() {
        return Err("missing Skills sets or schema refusals; inspect the report".into());
    }
    Ok(())
}
