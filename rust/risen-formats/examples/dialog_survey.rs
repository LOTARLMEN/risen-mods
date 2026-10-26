//! Read-only Dialog wire/value/owner census of effective mounted LRENT/TPLE inputs.
use risen_formats::{
    lrent::Lrent,
    property_sets::{dialog::check_dialog_schema, interaction_script_names},
    props::{ClassData, PropertyObject},
    tple::Tple,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    sets: usize,
    layer_sets: usize,
    template_sets: usize,
    schema: Counts,
    skill_entries: usize,
    typed_noops: usize,
    skills: Counts,
    headers: Counts,
    layouts: Counts,
    class_data: Counts,
    values: BTreeMap<String, Counts>,
    owner_save: Counts,
    peers: Counts,
    peer_groups: Counts,
    interaction_scripts: BTreeMap<String, Counts>,
    duplicate_skills: usize,
    samples: BTreeMap<String, String>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn show(v: &Value) -> String {
    match v {
        Value::Object(o) => format!(
            "{} v{} props_v{} data={:02x?} [{}]",
            o.type_name(),
            o.version(),
            o.properties_version(),
            o.class_data(),
            o.fields()
                .iter()
                .map(|f| format!(
                    "{}:{}:v{}={}",
                    f.name(),
                    f.type_name(),
                    f.version(),
                    show(f.value())
                ))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(|e| show(&e.value))
                .collect::<Vec<_>>()
                .join(",")
        ),
        v => format!("{v:?}"),
    }
}
fn inspect(
    s: &mut Survey,
    o: &PropertyObject,
    strings: &[String],
    at: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let b = o.body.as_ref().ok_or("empty Dialog")?;
    match check_dialog_schema(o, strings) {
        Ok(data) => {
            bump(&mut s.schema, format!("valid: {:?}", data.layout));
            s.skill_entries += data.teach_skills.len();
            let mut seen = std::collections::BTreeSet::new();
            if data.teach_skills.iter().any(|r| !seen.insert(r.skill)) {
                s.duplicate_skills += 1;
            }
            for skill in data.teach_skills {
                bump(&mut s.skills, format!("{skill:?}"));
            }
        }
        Err(e) => {
            bump(&mut s.schema, format!("refused: {e}"));
        }
    }
    bump(
        &mut s.headers,
        format!(
            "v{} u1={} u2={} u3={} u4={} class_v={} u5={} props_v={}",
            o.version,
            b.unknown1,
            b.unknown2,
            b.unknown3,
            b.unknown4,
            b.class_version,
            b.unknown5,
            b.props.version
        ),
    );
    let ClassData::Raw(raw) = &b.data else {
        return Err("nonraw Dialog".into());
    };
    bump(&mut s.class_data, format!("{raw:02x?}"));
    let layout = b
        .props
        .list
        .iter()
        .map(|p| {
            format!(
                "{}:{}:v{}",
                strings[p.name.0 as usize], strings[p.ty.0 as usize], p.version
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    s.samples.entry(layout.clone()).or_insert(at.into());
    bump(&mut s.layouts, layout);
    let mut pool = strings.to_vec();
    for p in &b.props.list {
        let name = &strings[p.name.0 as usize];
        let v = p.typed(strings)?;
        let mut copy = p.clone();
        assert!(!copy.set_typed(&mut pool, &v, None)?.changed);
        assert_eq!(copy.value, p.value);
        assert_eq!(pool, strings);
        s.typed_noops += 1;
        let text = if name == "TeachSkills" {
            show(&v)
        } else {
            match v {
                Value::Bool(_) => format!("raw {:?}", p.value),
                v => format!("{v:?}"),
            }
        };
        bump(s.values.entry(name.clone()).or_default(), text);
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("dialog_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut s = Survey::default();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let layer = entry.path.to_ascii_lowercase().ends_with(".lrent");
        let (strings, owners, saves): (Vec<String>, Vec<Vec<PropertyObject>>, Vec<String>) =
            if layer {
                let l = Lrent::read(&bytes)?;
                assert_eq!(l.write(), bytes);
                (
                    l.strings().to_vec(),
                    l.entities()
                        .iter()
                        .map(|e| e.property_sets.iter().map(|s| s.object.clone()).collect())
                        .collect(),
                    l.entities()
                        .iter()
                        .map(|e| format!("layer SaveGameRelevant={:?}", e.save_game_relevant))
                        .collect(),
                )
            } else {
                let t = Tple::read(&bytes)?;
                assert_eq!(t.write(), bytes);
                (
                    t.strings().to_vec(),
                    t.entities
                        .iter()
                        .map(|e| e.sets.iter().map(|s| s.object.clone()).collect())
                        .collect(),
                    t.entities
                        .iter()
                        .map(|e| format!("template flags={:?}", e.flags))
                        .collect(),
                )
            };
        s.files += 1;
        for (i, sets) in owners.iter().enumerate() {
            for dialog in sets.iter().filter(|o| o.class(&strings) == "gCDialog_PS") {
                s.sets += 1;
                if layer {
                    s.layer_sets += 1;
                } else {
                    s.template_sets += 1;
                }
                bump(&mut s.owner_save, saves[i].clone());
                for peer in sets {
                    bump(&mut s.peers, peer.class(&strings));
                }
                let mut classes = sets.iter().map(|o| o.class(&strings)).collect::<Vec<_>>();
                classes.sort_unstable();
                bump(&mut s.peer_groups, classes.join("+"));
                let category = if classes.contains(&"gCNPC_PS") {
                    "NPC"
                } else {
                    "non-NPC"
                };
                for interaction in sets
                    .iter()
                    .filter(|o| o.class(&strings) == "gCInteraction_PS")
                {
                    for script in interaction_script_names(interaction, &strings)? {
                        if !script.is_empty() {
                            bump(
                                s.interaction_scripts.entry(category.into()).or_default(),
                                script,
                            );
                        }
                    }
                }
                inspect(&mut s, dialog, &strings, &format!("{}#{i}", entry.path))?;
            }
        }
        assert_eq!(vfs.read(entry)?, bytes, "input changed: {}", entry.path);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    if s.schema.keys().any(|k| k.starts_with("refused:")) {
        return Err("Dialog schema refusals; inspect survey JSON".into());
    }
    Ok(())
}
