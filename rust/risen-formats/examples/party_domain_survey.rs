//! Read-only value-domain evidence for Party edits; observations do not define the edit domain.
//! PartyArea is matched case-sensitively against eCArea_StringProperty_PS PropertyNameList
//! (Engine eCAreaAdmin::IsInAreaWithProperty); a nonempty unmatched area blocks NPC infos.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{value::Value, vfs::GameVfs};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCParty_PS";
const AREA: &str = "eCArea_StringProperty_PS";
type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    area_sets: usize,
    area_names: BTreeMap<String, BTreeSet<String>>,
    area_name_shapes: Counts,
    party_sets: usize,
    raw_values: BTreeMap<String, Counts>,
    party_area_match: Counts,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("party_domain_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    let mut areas = Vec::new();
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if classes.iter().any(|c| c == AREA) {
                s.area_sets += 1;
                let o = d.object(at, AREA);
                let b = o.body.as_ref().ok_or("empty area set")?;
                for p in &b.props.list {
                    if strings[p.name.0 as usize] != "PropertyNameList" {
                        continue;
                    }
                    let Value::Array(items) = p.typed(strings)? else {
                        return Err("PropertyNameList is not an array".into());
                    };
                    bump(&mut s.area_name_shapes, format!("{} names", items.len()));
                    for item in items {
                        let Value::String(name) = &item.value else {
                            return Err(format!("non-string area name {:?}", item.value).into());
                        };
                        s.area_names
                            .entry(name.clone())
                            .or_default()
                            .insert(path.clone());
                    }
                }
            }
            if classes.iter().any(|c| c == CLASS) {
                s.party_sets += 1;
                let o = d.object(at, CLASS);
                let b = o.body.as_ref().ok_or("empty Party set")?;
                for p in &b.props.list {
                    let name = strings[p.name.0 as usize].clone();
                    let text = match p.typed(strings)? {
                        Value::String(text) => {
                            if name == "PartyArea" {
                                areas.push(text.clone());
                            }
                            format!("{text:?}")
                        }
                        _ => format!("raw {:02x?}", p.value),
                    };
                    bump(s.raw_values.entry(name).or_default(), text);
                }
            }
        }
    }
    for area in areas {
        let key = if area.is_empty() {
            "empty".to_string()
        } else if s.area_names.contains_key(&area) {
            format!("{area} exact")
        } else if s.area_names.keys().any(|n| n.eq_ignore_ascii_case(&area)) {
            format!("{area} case-only")
        } else {
            format!("{area} missing")
        };
        bump(&mut s.party_area_match, key);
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
