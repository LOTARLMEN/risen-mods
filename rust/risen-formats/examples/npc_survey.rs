//! Read-only NPC layouts, values, references and peers across the effective mounted corpus.
use risen_formats::{
    lrent::Lrent,
    property_sets::npc::check_npc_schema,
    props::{ClassData, PropertyObject},
    references,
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
    legacy_enum_fields: Counts,
    headers: Counts,
    layouts: Counts,
    layout_versions: BTreeMap<String, Counts>,
    class_data: Counts,
    values: BTreeMap<String, Counts>,
    references: Counts,
    owner_save: Counts,
    peers: Counts,
    samples: BTreeMap<String, String>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}

fn inspect(
    s: &mut Survey,
    refs: &references::Index,
    o: &PropertyObject,
    strings: &[String],
    at: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let b = o.body.as_ref().ok_or("empty NPC")?;
    match check_npc_schema(o, strings) {
        Ok(data) => {
            bump(&mut s.schema, format!("valid: {:?}", data.layout));
            for field in data.legacy_enum_fields {
                bump(&mut s.legacy_enum_fields, field);
            }
        }
        Err(e) => {
            s.samples.entry(format!("schema {e}")).or_insert(at.into());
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
        return Err("nonraw NPC".into());
    };
    bump(
        &mut s.class_data,
        raw.iter().map(|v| format!("{v:02x}")).collect::<String>(),
    );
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
    bump(
        s.layout_versions.entry(layout.clone()).or_default(),
        b.class_version.to_string(),
    );
    bump(&mut s.layouts, layout);
    for p in &b.props.list {
        let name = &strings[p.name.0 as usize];
        let value = p.typed(strings)?;
        let text = match value {
            Value::EntityProxy(Some(id)) => {
                let place = match refs.resolve(references::Key {
                    namespace: references::Namespace::Entity,
                    guid: id.guid,
                }) {
                    references::Resolution::Missing => "missing".into(),
                    references::Resolution::Ambiguous(_) => "ambiguous".into(),
                    references::Resolution::Unique(n) => n.classes.join("+"),
                };
                bump(&mut s.references, format!("{name}: {place}"));
                s.samples
                    .entry(format!("reference {name}: {place}"))
                    .or_insert(at.into());
                format!("Some({place})")
            }
            Value::Float(value) => format!("{value}"),
            Value::Bool(_) => format!("raw {:?}", p.value),
            v => format!("{v:?}"),
        };
        bump(s.values.entry(name.clone()).or_default(), text);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("npc_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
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
            for npc in sets.iter().filter(|o| o.class(&strings) == "gCNPC_PS") {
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
                inspect(&mut s, &refs, npc, &strings, &format!("{}#{i}", entry.path))?;
            }
        }
        assert_eq!(vfs.read(entry)?, bytes, "input changed: {}", entry.path);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    if s.schema.keys().any(|k| k.starts_with("refused:")) {
        return Err("NPC schema refusals; inspect survey JSON".into());
    }
    Ok(())
}
