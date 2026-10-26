//! Read-only presence/legacy diagnostics. Native-default projection never edits a document.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::character_movement::{MovementLayout, check_character_movement_schema},
    props::PropertyObject,
    vfs::GameVfs,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCCharacterMovement_PS";
// Same concrete systems surveyed in step 3a, not a claim of sufficient actor construction.
const ACTOR_PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCRigidBody_PS",
    "gCNPC_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCInventory_PS",
    "gCInteraction_PS",
    "gCDamage_PS",
    "gCEffect_PS",
];
type Counts = BTreeMap<String, usize>;
#[derive(Deserialize)]
struct Catalogue {
    fields: Vec<String>,
    profiles: Vec<Profile>,
}
#[derive(Deserialize)]
struct Profile {
    values: Vec<String>,
}
#[derive(Deserialize)]
struct Native {
    module_sha256: BTreeMap<String, String>,
    missing_field_defaults: BTreeMap<String, DefaultValue>,
}
#[derive(Deserialize)]
struct DefaultValue {
    #[serde(rename = "type")]
    ty: String,
    raw_le: String,
}
#[derive(Default, Serialize)]
struct Layout {
    owners: usize,
    missing_current_fields: BTreeMap<String, String>,
    unmapped_historical_values: BTreeMap<String, Counts>,
    shared_field_matches: Counts,
    initialized_profile_matches: Counts,
    samples: BTreeMap<String, String>,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    movement_owners: usize,
    layouts: BTreeMap<String, Layout>,
    owners_without_movement: usize,
    absent_actor_peer_counts: Counts,
    absent_with_all_thirteen_peers: Vec<String>,
    absent_with_npc: Vec<String>,
    native_module_sha256: BTreeMap<String, String>,
    scope: String,
}
fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}
fn hex(raw: &[u8]) -> String {
    raw.iter().map(|b| format!("{b:02x}")).collect()
}
// Matching keeps every common raw value. It never aliases/removes an old field, supplies
// a marginal numeric range or rewrites the original object. Unknown fields stay reported.
fn matches(
    values: &BTreeMap<String, String>,
    catalogue: &Catalogue,
    defaults: Option<&BTreeMap<String, DefaultValue>>,
) -> Vec<usize> {
    catalogue
        .profiles
        .iter()
        .enumerate()
        .filter_map(|(i, profile)| {
            let equal =
                catalogue
                    .fields
                    .iter()
                    .zip(&profile.values)
                    .all(|(field, raw)| match values.get(field) {
                        Some(value) => value == raw,
                        None => defaults.is_none_or(|d| {
                            d.get(field)
                                .is_some_and(|v| v.ty == "float" && v.raw_le == *raw)
                        }),
                    });
            equal.then_some(i)
        })
        .collect()
}
fn inspect(
    survey: &mut Survey,
    object: &PropertyObject,
    strings: &[String],
    at: &str,
    catalogue: &Catalogue,
    native: &Native,
) -> Result<(), String> {
    let layout = check_character_movement_schema(object, strings)?;
    let values: BTreeMap<_, _> = object
        .body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .map(|p| (strings[p.name.0 as usize].clone(), hex(&p.value)))
        .collect();
    let shared = matches(&values, catalogue, None);
    let initialized = matches(&values, catalogue, Some(&native.missing_field_defaults));
    // Complete current sets must also agree with the production donor catalogue.
    if layout == MovementLayout::Current {
        risen_formats::property_sets::character_movement::validate_character_movement_donor(
            object, strings,
        )?;
        assert_eq!(shared, initialized);
        assert_eq!(initialized.len(), 1);
    }
    let entry = survey.layouts.entry(format!("{layout:?}")).or_default();
    entry.owners += 1;
    for field in catalogue.fields.iter().filter(|f| !values.contains_key(*f)) {
        let default = native
            .missing_field_defaults
            .get(field)
            .ok_or_else(|| format!("no pinned native default for {field}"))?;
        entry
            .missing_current_fields
            .insert(field.clone(), default.raw_le.clone());
    }
    for (field, value) in values.iter().filter(|(f, _)| !catalogue.fields.contains(f)) {
        bump(
            entry
                .unmapped_historical_values
                .entry(field.clone())
                .or_default(),
            value,
        );
    }
    bump(&mut entry.shared_field_matches, shared.len().to_string());
    bump(
        &mut entry.initialized_profile_matches,
        initialized.len().to_string(),
    );
    entry
        .samples
        .entry(format!(
            "shared={} initialized={}",
            shared.len(),
            initialized.len()
        ))
        .or_insert(at.into());
    survey.movement_owners += 1;
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("character_movement_transition_survey GAME NATIVE_JSON")?;
    let native: Native = serde_json::from_slice(&std::fs::read(
        std::env::args().nth(2).ok_or("missing native report")?,
    )?)?;
    let catalogue: Catalogue = serde_json::from_str(include_str!(
        "../data/character-movement-profiles-rev2045.json"
    ))?;
    assert_eq!(catalogue.fields.len(), 58);
    assert_eq!(catalogue.profiles.len(), 22);
    assert!(
        catalogue
            .profiles
            .iter()
            .all(|p| p.values.len() == catalogue.fields.len())
    );
    let mut survey = Survey {
        native_module_sha256: native.module_sha256.clone(),
        scope: "Read-only missing-set census and exact common-field/native-initialized projections against 22 complete profiles. Projections do not remove AniVelocityInertia, append fields, authorize migrations/add/remove, or prove runtime compatibility. Thirteen peers are a diagnostic co-occurrence filter, not sufficient actor construction.".into(),
        ..Survey::default()
    };
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    for (path, document) in &docs {
        for at in document.owners() {
            let classes: BTreeSet<_> = document.classes(at).into_iter().collect();
            let location = format!("{path}#{at}");
            if classes.contains(CLASS) {
                inspect(
                    &mut survey,
                    &document.object(at, CLASS),
                    document.strings(),
                    &location,
                    &catalogue,
                    &native,
                )?;
            } else {
                survey.owners_without_movement += 1;
                let n = ACTOR_PEERS.iter().filter(|p| classes.contains(**p)).count();
                bump(&mut survey.absent_actor_peer_counts, n.to_string());
                if n == ACTOR_PEERS.len() {
                    survey.absent_with_all_thirteen_peers.push(location.clone());
                }
                if classes.contains("gCNPC_PS") {
                    survey.absent_with_npc.push(location);
                }
            }
        }
        // Reparse once more and read the mounted source again; this example has no write path.
        match document {
            census::Document::Layer(l) => assert_eq!(
                risen_formats::lrent::Lrent::read(&l.write())?.write(),
                l.write()
            ),
            census::Document::Template(t) => assert_eq!(
                risen_formats::tple::Tple::read(&t.write())?.write(),
                t.write()
            ),
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, document.bytes());
        survey.files += 1;
    }
    assert!(survey.movement_owners > 0);
    println!("{}", serde_json::to_string_pretty(&survey)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection_distinguishes_missing_defaults_from_common_raw_bits_and_unmapped_fields() {
        let c = Catalogue {
            fields: vec!["Speed".into(), "Missing".into()],
            profiles: vec![
                Profile {
                    values: vec!["0000803f".into(), "0000403f".into()],
                },
                Profile {
                    values: vec!["0000803f".into(), "0000803f".into()],
                },
            ],
        };
        let defaults = BTreeMap::from([(
            "Missing".into(),
            DefaultValue {
                ty: "float".into(),
                raw_le: "0000403f".into(),
            },
        )]);
        let mut values = BTreeMap::from([
            ("Speed".into(), "0000803f".into()),
            ("AniVelocityInertia".into(), "0000803f".into()),
        ]);
        let original = values.clone();
        assert_eq!(matches(&values, &c, None), vec![0, 1]);
        assert_eq!(matches(&values, &c, Some(&defaults)), vec![0]);
        assert!(matches(&values, &c, Some(&BTreeMap::new())).is_empty());
        assert_eq!(values, original); // Projection never drops the unmapped historical field.
        values.insert("Missing".into(), "0000803f".into());
        assert_eq!(matches(&values, &c, Some(&defaults)), vec![1]); // Explicit bytes win over defaults.
        values.insert("Speed".into(), "00000080".into());
        assert!(matches(&values, &c, Some(&defaults)).is_empty()); // No float normalization.
    }
}
