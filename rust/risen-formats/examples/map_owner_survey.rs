//! Read-only ownership evidence for MapInfo/Map: owner groups, marker name resolution and map
//! bounds. Decodes through the strict step 1 schemas; co-occurrence is not an edit policy.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{property_sets::map, vfs::GameVfs};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct MapOwner {
    document: String,
    name: String,
    title: String,
    image: String,
    can_use: Option<String>,
    priority: i64,
    markers: Vec<Option<String>>,
    /// Signs of BottomRight - TopLeft; CalcMarkerData divides by both without a zero guard.
    width: f32,
    height: f32,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    info_owners: usize,
    info_groups: Counts,
    info_by_project: Counts,
    info_npc_owners: Vec<String>,
    info_template_owners: Vec<String>,
    hero_named: Vec<String>,
    map_owners: Vec<MapOwner>,
    marker_names: BTreeMap<String, usize>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("map_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    let mut names = BTreeMap::<String, usize>::new();
    let mut markers = BTreeSet::new();
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            let has = |class: &str| classes.iter().any(|c| c == class);
            let name_ref = match d {
                Document::Layer(l) => l.entities()[at].name,
                Document::Template(t) => t.entities[at].name,
            };
            let name = strings
                .get(name_ref.0 as usize)
                .ok_or("invalid owner name")?
                .clone();
            *names.entry(name.clone()).or_default() += 1;
            let at_name = format!("{path}#{at} {name}");
            if name.eq_ignore_ascii_case("PC_Hero") {
                s.hero_named.push(format!(
                    "{at_name} [{}] map_info={}",
                    d.kind(),
                    has(map::INFO_CLASS)
                ));
            }
            if has(map::INFO_CLASS) {
                s.info_owners += 1;
                let v = map::check_map_info_schema(&d.object(at, map::INFO_CLASS), strings)?;
                let kind = if has("gCNPC_PS") {
                    "NPC"
                } else if has("gCAIHelper_FreePoint_PS") {
                    "FreePoint"
                } else {
                    "other"
                };
                bump(
                    &mut s.info_groups,
                    format!(
                        "{kind} {} image={} tooltip={:?} rotation={}",
                        d.kind(),
                        v.map_image,
                        v.tool_tip,
                        v.calc_rotation
                    ),
                );
                let project = path.split('/').nth(3).unwrap_or(path).to_string();
                bump(&mut s.info_by_project, format!("{kind} {project}"));
                if kind == "NPC" {
                    s.info_npc_owners.push(at_name.clone());
                }
                if !d.is_layer() {
                    s.info_template_owners.push(at_name.clone());
                }
            }
            if has(map::CLASS) {
                let v = map::check_map_schema(&d.object(at, map::CLASS), strings)?;
                for m in &v.markers {
                    markers.insert(m.entity.clone().unwrap_or_default());
                }
                s.map_owners.push(MapOwner {
                    document: format!("{path}#{at}"),
                    name,
                    title: v.title,
                    image: v.image,
                    can_use: v.can_use,
                    priority: v.priority,
                    markers: v.markers.into_iter().map(|m| m.entity).collect(),
                    width: v.bottom_right[0] - v.top_left[0],
                    height: v.bottom_right[1] - v.top_left[1],
                });
            }
        }
    }
    for marker in markers {
        let count = names.get(&marker).copied().unwrap_or(0);
        s.marker_names.insert(marker, count);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
