//! Read-only wire/value/owner census of one gameplay set class in effective mounted inputs.
//! Counts a class's strict schema results once one exists (see `schema`); never approves edits.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::{
        combat_system, effect, map, party, physics_scene, projectile, rigid_body, script_routine,
        skills, water_zone,
    },
    props::{ClassData, PropertyObject},
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Survey {
    class: String,
    files: usize,
    sets: usize,
    layer_sets: usize,
    template_sets: usize,
    typed_noops: usize,
    schema: Counts,
    headers: Counts,
    class_data: Counts,
    layouts: Counts,
    values: BTreeMap<String, Counts>,
    peers: Counts,
    owner_kinds: Counts,
    samples: BTreeMap<String, String>,
}
type Schema = fn(&PropertyObject, &[String]) -> Result<(), String>;
/// Strict read-only schemas reviewed so far; classes without one are surveyed only.
fn schema(class: &str) -> Option<Schema> {
    match class {
        combat_system::CLASS => Some(combat_system::check_combat_system_schema),
        effect::CLASS => Some(|o, strings| effect::check_effect_schema(o, strings).map(|_| ())),
        map::INFO_CLASS => Some(|o, strings| map::check_map_info_schema(o, strings).map(|_| ())),
        map::CLASS => Some(|o, strings| map::check_map_schema(o, strings).map(|_| ())),
        skills::CLASS => Some(|o, strings| skills::check_skills_schema(o, strings).map(|_| ())),
        party::CLASS => Some(|o, strings| party::check_party_schema(o, strings).map(|_| ())),
        projectile::CLASS => {
            Some(|o, strings| projectile::check_projectile_schema(o, strings).map(|_| ()))
        }
        script_routine::CLASS => {
            Some(|o, strings| script_routine::check_script_routine_schema(o, strings).map(|_| ()))
        }
        water_zone::CLASS => {
            Some(|o, strings| water_zone::check_water_zone_schema(o, strings).map(|_| ()))
        }
        rigid_body::CLASS => {
            Some(|o, strings| rigid_body::check_rigid_body_schema(o, strings).map(|_| ()))
        }
        physics_scene::CLASS => {
            Some(|o, strings| physics_scene::check_physics_scene_schema(o, strings).map(|_| ()))
        }
        _ => None,
    }
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(game), Some(class)) = (args.next(), args.next()) else {
        return Err("gameplay_set_survey GAME CLASS".into());
    };
    let vfs = risen_formats::vfs::GameVfs::open(&game)?;
    let mut s = Survey {
        class: class.clone(),
        ..Survey::default()
    };
    for (path, d) in census::documents(&vfs)? {
        s.files += 1;
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if !classes.contains(&class) {
                continue;
            }
            let sample = format!("{path}#{at}");
            s.sets += 1;
            if d.is_layer() {
                s.layer_sets += 1;
            } else {
                s.template_sets += 1;
            }
            for peer in classes.iter().filter(|c| **c != class) {
                bump(&mut s.peers, peer.clone());
            }
            bump(
                &mut s.owner_kinds,
                if classes.iter().any(|c| c == "gCNPC_PS") {
                    "NPC"
                } else if classes.iter().any(|c| c == "gCItem_PS") {
                    "Item"
                } else {
                    "other"
                },
            );
            let o = d.object(at, &class);
            if let Some(schema) = schema(&class) {
                bump(
                    &mut s.schema,
                    match schema(&o, strings) {
                        Ok(()) => "valid".to_string(),
                        Err(e) => format!("refused: {e}"),
                    },
                );
            }
            let b = o.body.as_ref().ok_or("empty property set")?;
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
            let data = match &b.data {
                ClassData::Raw(raw) if raw.len() <= 16 => format!("{raw:02x?}"),
                ClassData::Raw(raw) => format!("raw {} bytes", raw.len()),
                other => format!("{:?}", std::mem::discriminant(other)),
            };
            s.samples
                .entry(format!("data {data}"))
                .or_insert(sample.clone());
            bump(&mut s.class_data, data);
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
            s.samples.entry(layout.clone()).or_insert(sample.clone());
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
                let mut text = format!("{v:?}");
                text.truncate(160);
                bump(s.values.entry(name.clone()).or_default(), text);
            }
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", &path)?)?,
            d.bytes(),
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    if s.sets == 0 || s.schema.keys().any(|k| k.starts_with("refused:")) {
        return Err(format!("no {class} sets or schema refusals; inspect survey JSON").into());
    }
    Ok(())
}
