//! Read-only CharacterMovement wire/value/owner census of effective mounted inputs.
use risen_formats::{
    lrent::Lrent,
    property_sets::{
        character_movement::check_character_movement_schema, interaction_script_names,
    },
    props::{ClassData, PropertyObject},
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;
type DocumentOwners = (Vec<String>, Vec<Vec<PropertyObject>>, Vec<String>);
#[derive(Default, Serialize)]
struct Survey {
    class: String,
    files: usize,
    sets: usize,
    layer_sets: usize,
    template_sets: usize,
    schema: Counts,
    typed_noops: usize,
    headers: Counts,
    layouts: Counts,
    class_data: Counts,
    values: BTreeMap<String, Counts>,
    bool_encodings: BTreeMap<String, Counts>,
    owner_save: Counts,
    peers: Counts,
    peer_groups: Counts,
    interaction_scripts: BTreeMap<String, Counts>,
    samples: BTreeMap<String, String>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn inspect(
    s: &mut Survey,
    o: &PropertyObject,
    strings: &[String],
    at: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    bump(
        &mut s.schema,
        match check_character_movement_schema(o, strings) {
            Ok(layout) => format!("valid: {layout:?}"),
            Err(e) => format!("refused: {e}"),
        },
    );
    let b = o.body.as_ref().ok_or("empty CharacterMovement")?;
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
        return Err("nonraw CharacterMovement".into());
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
        bump(s.values.entry(name.clone()).or_default(), format!("{v:?}"));
        if strings[p.ty.0 as usize] == "bool" {
            bump(
                s.bool_encodings.entry(name.clone()).or_default(),
                format!("{:02x?}", p.value),
            );
        }
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("character_movement_survey GAME")?;
    let class = "gCCharacterMovement_PS".to_string();
    let vfs = GameVfs::open(&game)?;
    let mut s = Survey {
        class: class.clone(),
        ..Survey::default()
    };
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let layer = entry.path.to_ascii_lowercase().ends_with(".lrent");
        let (strings, owners, saves): DocumentOwners = if layer {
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
            for object in sets.iter().filter(|o| o.class(&strings) == class.as_str()) {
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
                inspect(&mut s, object, &strings, &format!("{}#{i}", entry.path))?;
            }
        }
        assert_eq!(vfs.read(entry)?, bytes, "input changed: {}", entry.path);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    if s.sets == 0 || s.schema.keys().any(|k| k.starts_with("refused:")) {
        return Err(
            "missing CharacterMovement sets or schema refusals; inspect survey JSON".into(),
        );
    }
    Ok(())
}
