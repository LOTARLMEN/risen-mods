//! In-memory self-derived movement candidates, NOT approved property-set operations.
//! Two experimental scale factors are probes, not numeric edit domains or runtime proof.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    bin_io::Writer,
    property_sets::character_movement::{MovementLayout, check_character_movement_schema},
    props::PropertyObject,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASS: &str = "gCCharacterMovement_PS";
const SPEEDS: &[&str] = &["ForwardSpeedMax", "StrafeSpeedMax", "BackwardSpeedMax"];

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: usize,
    historical_owners_skipped: usize,
    current_owners: usize,
    candidate_sets: usize,
    changed_fields: usize,
    changed_documents: usize,
    zero_components_preserved: usize,
    tuples: BTreeMap<String, usize>,
    scope: String,
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}
fn candidate(
    o: &PropertyObject,
    strings: &[String],
    factor: f32,
) -> Result<PropertyObject, String> {
    if check_character_movement_schema(o, strings)? != MovementLayout::Current {
        return Err("historical layout: no candidate construction".into());
    }
    for name in ["FallVelocity", "LastFallVelocity"] {
        if !matches!(o.typed(strings, name), Ok(Value::Float(v)) if v.to_bits() == 0) {
            return Err(format!("nonfresh {name}"));
        }
    }
    if o.typed(strings, "DoHeightCorrection").ok() != Some(Value::Bool(true))
        || ["DisableTranslation", "DisableRotation"]
            .iter()
            .any(|name| o.typed(strings, name).ok() != Some(Value::Bool(false)))
    {
        return Err("nonfresh movement flags".into());
    }
    let mut copy = o.clone();
    let mut pool = strings.to_vec();
    let mut count = 0;
    for p in &mut copy.body.as_mut().unwrap().props.list {
        if SPEEDS.contains(&strings[p.name.0 as usize].as_str()) {
            let Value::Float(v) = p.typed(strings).map_err(|e| e.to_string())? else {
                return Err("nonfloat speed".into());
            };
            if !v.is_finite() || v < 0.0 {
                return Err("not a nonnegative probe input".into());
            }
            p.set_typed(&mut pool, &Value::Float(v * factor), None)
                .map_err(|e| e.to_string())?;
            count += 1;
        }
    }
    assert_eq!(count, 3);
    assert_eq!(pool, strings);
    assert_eq!(
        check_character_movement_schema(&copy, strings)?,
        MovementLayout::Current
    );
    assert_ne!(bytes(o), bytes(&copy), "candidate must actually change");
    Ok(copy)
}
fn replace(d: &mut Document, at: usize, object: PropertyObject) {
    let strings = d.strings().to_vec();
    let slot = match d {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|p| p.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|p| p.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
    };
    *slot = object;
}
fn reread(d: &Document, input: &[u8]) -> Document {
    match d {
        Document::Layer(_) => Document::Layer(risen_formats::lrent::Lrent::read(input).unwrap()),
        Document::Template(_) => {
            Document::Template(risen_formats::tple::Tple::read(input).unwrap())
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("character_movement_donor_probe GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut report = Survey {
        scope: "In-memory construction only: clone each current/fresh owner's own movement set and multiply its three maxima by experimental 0.5/0.75. No cross-actor transfer, approved numeric domain, planner/final-save operation, legacy migration, presence transition or runtime compatibility is demonstrated. No files installed.".into(),
        ..Survey::default()
    };
    // The shared census helper verifies all input round trips. All experiments below
    // run on copies and their full serialized/reparsed documents, never installed paths.
    for (path, d) in census::documents(&vfs)? {
        let before = d.bytes();
        let mut current = Vec::new();
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            report.owners += 1;
            if check_character_movement_schema(&d.object(at, CLASS), d.strings())?
                == MovementLayout::Current
            {
                current.push(at);
                report.current_owners += 1;
            } else {
                report.historical_owners_skipped += 1;
            }
        }
        for factor in [0.5, 0.75] {
            if current.is_empty() {
                continue;
            }
            let mut copy = d.clone();
            for &at in &current {
                let own = d.object(at, CLASS);
                let proposed = candidate(&own, d.strings(), factor)?;
                let mut restored = proposed.clone();
                let mut tuple = Vec::new();
                for (old, new) in own
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .zip(&mut restored.body.as_mut().unwrap().props.list)
                {
                    let name = &d.strings()[old.name.0 as usize];
                    if SPEEDS.contains(&name.as_str()) {
                        report.changed_fields += usize::from(old.value != new.value);
                        report.zero_components_preserved +=
                            usize::from(old.value == [0, 0, 0, 0] && old.value == new.value);
                        tuple.push(format!(
                            "{name}:{:?}->{:?}",
                            old.typed(d.strings())?,
                            new.typed(d.strings())?
                        ));
                        new.value.clone_from(&old.value);
                    }
                }
                assert_eq!(
                    bytes(&restored),
                    bytes(&own),
                    "non-speed object bytes changed"
                );
                *report.tuples.entry(tuple.join(" ")).or_default() += 1;
                replace(&mut copy, at, proposed);
                report.candidate_sets += 1;
            }
            let encoded = copy.bytes();
            assert_ne!(encoded, before);
            let mut decoded = reread(&copy, &encoded);
            assert_eq!(decoded.bytes(), encoded);
            for &at in &current {
                assert_eq!(
                    bytes(&decoded.object(at, CLASS)),
                    bytes(&copy.object(at, CLASS))
                );
                replace(&mut decoded, at, d.object(at, CLASS));
            }
            // Whole-file equality after restoring only movement proves every retained
            // peer frame, outer wrapper, pose, creator, flag, hierarchy and string stayed.
            assert_eq!(decoded.bytes(), before, "unrelated document bytes changed");
            report.changed_documents += 1;
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", &path)?)?,
            before,
            "mounted input changed"
        );
        report.files += 1;
    }
    assert!(report.candidate_sets > 0);
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
