//! Read-only gCLock_PS survey over the mounted corpus: class-data tails, field values, key targets.
use risen_formats::{
    lrent::Lrent, props::ClassData, references, tple::Tple, value::Value, vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
struct Survey {
    sets: usize,
    /// check_lock_schema results.
    schema: BTreeMap<String, usize>,
    inconsistent: Vec<String>,
    raw: BTreeMap<String, usize>,
    status: BTreeMap<String, usize>,
    difficulty: BTreeMap<String, usize>,
    script: BTreeMap<String, usize>,
    key: BTreeMap<String, usize>,
    key_target_classes: BTreeMap<String, usize>,
    owner_classes: BTreeMap<String, usize>,
    /// Difficulty with the 32-byte tail as eight u32 words.
    difficulty_tail: BTreeMap<String, usize>,
    samples: BTreeMap<String, String>,
    /// Interaction script values that name doors/chests/locks, split by Lock presence on the owner:
    /// "script | lock" or "script | no lock". Peer/removal review (notes/gameplay-lock-review.md).
    lock_scripts: BTreeMap<String, usize>,
    /// Layer SaveGameRelevant / template flag bytes of Lock owners (save envelope review).
    owner_save: BTreeMap<String, usize>,
}

/// Script values of the owner's Interaction root fields and nested gCInteraction accessors.
fn interaction_scripts(
    interaction: &risen_formats::props::PropertyObject,
    strings: &[String],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let body = interaction.body.as_ref().unwrap();
    let mut out = Vec::new();
    let mut add =
        |props: &risen_formats::props::Properties| -> Result<(), Box<dyn std::error::Error>> {
            for p in &props.list {
                let text = match p.typed(strings)? {
                    Value::String(text) | Value::StringProxy(Some(text)) => text,
                    _ => continue,
                };
                if !text.is_empty() {
                    out.push(format!("{}={text}", strings[p.name.0 as usize]));
                }
            }
            Ok(())
        };
    add(&body.props)?;
    let ClassData::Raw(raw) = &body.data else {
        return Ok(out);
    };
    let mut reader = risen_formats::bin_io::Reader::new(raw);
    reader.u16()?;
    for _ in 0..reader.u32()? {
        let nested = risen_formats::props::PropertyObject::read(&mut reader, strings)?;
        add(&nested.body.as_ref().unwrap().props)?;
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("lock_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut s = Survey::default();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let (strings, owners, saves): (
            Vec<String>,
            Vec<Vec<risen_formats::props::PropertyObject>>,
            Vec<String>,
        ) = if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            let l = Lrent::read(&bytes)?;
            assert_eq!(l.write(), bytes);
            let o = l
                .entities()
                .iter()
                .map(|e| e.property_sets.iter().map(|s| s.object.clone()).collect())
                .collect();
            let saves = l
                .entities()
                .iter()
                .map(|e| format!("layer SaveGameRelevant={:?}", e.save_game_relevant))
                .collect();
            (l.strings().to_vec(), o, saves)
        } else {
            let t = Tple::read(&bytes)?;
            assert_eq!(t.write(), bytes);
            let o = t
                .entities
                .iter()
                .map(|e| e.sets.iter().map(|s| s.object.clone()).collect())
                .collect();
            let saves = t
                .entities
                .iter()
                .map(|e| format!("template flags={:?}", e.flags))
                .collect();
            (t.strings().to_vec(), o, saves)
        };
        for (at, objects) in owners.iter().enumerate() {
            let has_lock = objects.iter().any(|o| o.class(&strings) == "gCLock_PS");
            if let Some(interaction) = objects
                .iter()
                .find(|o| o.class(&strings) == "gCInteraction_PS")
            {
                for script in interaction_scripts(interaction, &strings)? {
                    let lower = script.to_ascii_lowercase();
                    if ["door", "chest", "lock", "keyhole"]
                        .iter()
                        .any(|k| lower.contains(k))
                    {
                        let tag = if has_lock { "lock" } else { "no lock" };
                        *s.lock_scripts
                            .entry(format!("{script} | {tag}"))
                            .or_default() += 1;
                    }
                }
            }
            let Some(lock) = objects.iter().find(|o| o.class(&strings) == "gCLock_PS") else {
                continue;
            };
            s.sets += 1;
            *s.owner_save.entry(saves[at].clone()).or_default() += 1;
            let classes: Vec<_> = objects.iter().map(|o| o.class(&strings)).collect();
            *s.owner_classes.entry(classes.join(",")).or_default() += 1;
            let body = lock.body.as_ref().unwrap();
            let difficulty = body.props.typed(&strings, "Difficulty")?;
            let key = match risen_formats::property_sets::check_lock_schema(lock, &strings) {
                Ok(true) => "consistent".to_owned(),
                Ok(false) => {
                    s.inconsistent.push(format!("{}#{at}", entry.path));
                    "schema ok, combination inconsistent".to_owned()
                }
                Err(e) => format!("refused: {e}"),
            };
            *s.schema.entry(key).or_default() += 1;
            if let ClassData::Raw(raw) = &body.data {
                let words: Vec<String> = raw[2..]
                    .chunks(4)
                    .map(|c| u32::from_le_bytes(c.try_into().unwrap()).to_string())
                    .collect();
                *s.difficulty_tail
                    .entry(format!("{difficulty:?} | {}", words.join(" ")))
                    .or_default() += 1;
                let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
                s.samples
                    .entry(hex.clone())
                    .or_insert(format!("{}#{at}", entry.path));
                *s.raw.entry(hex).or_default() += 1;
            }
            for p in &body.props.list {
                let name = strings[p.name.0 as usize].as_str();
                let value = p.typed(&strings)?;
                let map = match name {
                    "Status" => &mut s.status,
                    "Difficulty" => &mut s.difficulty,
                    "OnLockStatusChanged" => &mut s.script,
                    "Key" => {
                        let target = match &value {
                            Value::EntityProxy(Some(id)) => {
                                match refs.require(references::Key {
                                    namespace: references::Namespace::Template,
                                    guid: id.guid,
                                }) {
                                    Ok(node) => {
                                        let mut c: Vec<_> = node.classes.iter().cloned().collect();
                                        c.sort();
                                        c.join(",")
                                    }
                                    Err(e) => format!("unresolved: {e}"),
                                }
                            }
                            other => format!("{other:?}"),
                        };
                        *s.key_target_classes.entry(target).or_default() += 1;
                        &mut s.key
                    }
                    _ => panic!("unexpected Lock field {name}"),
                };
                let text = match &value {
                    Value::EntityProxy(Some(_)) => "Some(template)".into(),
                    v => format!("{v:?}"),
                };
                *map.entry(text).or_default() += 1;
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
