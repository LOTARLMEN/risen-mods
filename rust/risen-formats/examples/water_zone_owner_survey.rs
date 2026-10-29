//! Read-only ownership evidence for gCWaterZone_PS: owners, peer signatures, materials and their
//! `eff_env_<material>_*` effects, OnContact, EmitterTemplate/Emitter targets and sub-zone caches
//! compared with their CoveringPoint (native FillProperties derives every other member from the
//! points). Decodes through the strict step 1 schema; co-occurrence is not an edit policy.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    lrent::PropertyId,
    property_sets::{effect::EffectLibrary, water_zone},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
struct Owner {
    document: String,
    name: String,
    material: String,
    wade: bool,
    depth_range: f32,
    on_contact: Option<String>,
    emitter_template: Option<String>,
    emitter: Option<String>,
    sub_zones: usize,
    points: Vec<usize>,
}
#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: usize,
    signatures: Counts,
    materials: Counts,
    /// Mounted effect keys `eff_env_<material>_...` per stock material.
    material_effects: BTreeMap<String, Vec<String>>,
    /// material / OnContact / wade / EmitterTemplate target combinations.
    combinations: Counts,
    emitter_targets: Counts,
    sub_zones: usize,
    points_per_sub_zone: Counts,
    face_normal_y: Counts,
    /// MinX/MaxX/MinZ/MaxZ equal to the exact min/max of the points.
    extents_exact: Counts,
    /// RadiusOffset vs the point mean, SquareRadius vs the max 2D squared distance (relative).
    centre_within_1e3: Counts,
    square_radius_within_1e3: Counts,
    owner_list: Vec<Owner>,
}
fn bump(counts: &mut Counts, key: impl Into<String>) {
    *counts.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("water_zone_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let library = EffectLibrary::load(&vfs)?;
    let docs = census::documents(&vfs)?;
    // Entity and template GUIDs -> "kind name {classes}".
    let mut targets: BTreeMap<[u8; 16], String> = BTreeMap::new();
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let (id, name): (PropertyId, _) = match d {
                Document::Layer(l) => (l.entities()[at].id, l.entities()[at].name),
                Document::Template(t) => (t.entities[at].id, t.entities[at].name),
            };
            let name = strings.get(name.0 as usize).cloned().unwrap_or_default();
            let mut classes = d.classes(at);
            classes.sort();
            targets.insert(
                id.guid,
                format!("{} {name} {{{}}} {path}", d.kind(), classes.join(",")),
            );
        }
    }
    let resolve = |id: Option<PropertyId>| {
        id.map(|id| {
            targets.get(&id.guid).cloned().unwrap_or_else(|| {
                format!(
                    "missing {}",
                    risen_formats::props::format_guid(&id.guid, true)
                )
            })
        })
    };
    let mut s = Survey {
        files: docs.len(),
        ..Survey::default()
    };
    for (path, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if !classes.iter().any(|c| c == water_zone::CLASS) {
                continue;
            }
            let name_ref = match d {
                Document::Layer(l) => l.entities()[at].name,
                Document::Template(t) => t.entities[at].name,
            };
            let name = strings
                .get(name_ref.0 as usize)
                .ok_or("invalid owner name")?
                .clone();
            let v = water_zone::check_water_zone_schema(&d.object(at, water_zone::CLASS), strings)?;
            let mut peers: Vec<_> = classes
                .iter()
                .filter(|c| *c != water_zone::CLASS)
                .cloned()
                .collect();
            peers.sort();
            s.owners += 1;
            bump(&mut s.signatures, peers.join(","));
            bump(&mut s.materials, &v.effect_material);
            let template = resolve(v.emitter_template);
            let emitter = resolve(v.emitter);
            let short = |t: &Option<String>| {
                t.as_deref()
                    .map(|t| t.split(' ').take(2).collect::<Vec<_>>().join(" "))
                    .unwrap_or_else(|| "none".into())
            };
            bump(
                &mut s.combinations,
                format!(
                    "{} / {} / wade {} / {}",
                    v.effect_material,
                    v.on_contact.as_deref().unwrap_or("none"),
                    v.use_wade_movement,
                    short(&template)
                ),
            );
            bump(
                &mut s.emitter_targets,
                short(&emitter)
                    .split(' ')
                    .next()
                    .unwrap_or("none")
                    .to_string(),
            );
            let mut points = Vec::new();
            for z in &v.sub_zones {
                s.sub_zones += 1;
                points.push(z.covering_points.len());
                bump(
                    &mut s.points_per_sub_zone,
                    z.covering_points.len().to_string(),
                );
                bump(&mut s.face_normal_y, format!("{:.4}", z.face_normal[1]));
                let p = &z.covering_points;
                if p.is_empty() {
                    bump(&mut s.extents_exact, "no points");
                    continue;
                }
                let fold = |axis: usize, f: fn(f32, f32) -> f32| {
                    p.iter().map(|q| q[axis]).reduce(f).unwrap()
                };
                let exact = [
                    fold(0, f32::min),
                    fold(0, f32::max),
                    fold(2, f32::min),
                    fold(2, f32::max),
                ] == [z.min_x, z.max_x, z.min_z, z.max_z];
                bump(&mut s.extents_exact, exact.to_string());
                let n = p.len() as f64;
                let mean: Vec<f64> = (0..3)
                    .map(|a| p.iter().map(|q| q[a] as f64).sum::<f64>() / n)
                    .collect();
                let scale = 1.0 + mean.iter().map(|m| m.abs()).fold(0.0, f64::max);
                let centre =
                    (0..3).all(|a| (mean[a] - z.radius_offset[a] as f64).abs() <= 1e-3 * scale);
                bump(&mut s.centre_within_1e3, centre.to_string());
                let r = p
                    .iter()
                    .map(|q| {
                        let dx = q[0] as f64 - z.radius_offset[0] as f64;
                        let dz = q[2] as f64 - z.radius_offset[2] as f64;
                        dx * dx + dz * dz
                    })
                    .fold(0.0, f64::max);
                let radius = (r - z.square_radius as f64).abs() <= 1e-3 * (1.0 + r);
                bump(&mut s.square_radius_within_1e3, radius.to_string());
            }
            s.owner_list.push(Owner {
                document: format!("{path}#{at}"),
                name,
                material: v.effect_material,
                wade: v.use_wade_movement,
                depth_range: v.depth_range,
                on_contact: v.on_contact,
                emitter_template: template,
                emitter,
                sub_zones: v.sub_zones.len(),
                points,
            });
        }
    }
    for material in s.materials.keys() {
        let prefix = format!("eff_env_{material}_");
        let mut keys: Vec<_> = library
            .iter()
            .map(|(k, _)| k.clone())
            .filter(|k| k.starts_with(&prefix))
            .collect();
        keys.sort();
        s.material_effects.insert(material.clone(), keys);
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
