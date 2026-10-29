//! Read-only step 3a evidence for WaterZone value rules: stock materials, OnContact scripts
//! (checked against Script_Game by tools/check-gameplay-waterzone-domain.py --stock) and emitter
//! templates, whose R5 GUIDs must resolve by name in the mounted templates. Stock values outside
//! the R2–R5 domains are reported, never repaired.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{property_sets::water_zone, vfs::GameVfs};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Report {
    files: usize,
    sets: usize,
    stock_materials: BTreeSet<String>,
    stock_contact_scripts: BTreeSet<String>,
    /// R5 constant name -> mounted template "name path" with that GUID.
    emitter_templates: BTreeMap<String, String>,
    /// "field value" -> count for stock values the rules would refuse as new values.
    outside_domain: Counts,
    depth_range: Counts,
}
fn bump(counts: &mut Counts, key: String) {
    *counts.entry(key).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("water_zone_value_domain GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut templates = BTreeMap::new();
    for (path, d) in &docs {
        if let Document::Template(t) = d {
            for at in d.owners() {
                let e = &t.entities[at];
                let name = d.strings()[e.name.0 as usize].clone();
                templates.insert(e.id.guid, format!("{name} {path}"));
            }
        }
    }
    let mut r = Report {
        files: docs.len(),
        ..Report::default()
    };
    for (name, guid) in water_zone::EMITTER_TEMPLATES {
        let found = templates
            .get(&guid)
            .ok_or(format!("{name}: GUID not mounted"))?;
        if found.split(' ').next() != Some(name) {
            return Err(format!("{name}: GUID resolves to {found}").into());
        }
        r.emitter_templates.insert(name.into(), found.clone());
    }
    for (_, d) in &docs {
        for at in d.owners() {
            if !d.classes(at).iter().any(|c| c == water_zone::CLASS) {
                continue;
            }
            let v =
                water_zone::check_water_zone_schema(&d.object(at, water_zone::CLASS), d.strings())?;
            r.sets += 1;
            bump(&mut r.depth_range, v.depth_range.to_string());
            // The typed decode already refuses nonfinite floats.
            if v.depth_range <= 0.0 {
                bump(
                    &mut r.outside_domain,
                    format!("DepthRange {}", v.depth_range),
                );
            }
            if !water_zone::ALLOWED_MATERIALS.contains(&v.effect_material.as_str()) {
                bump(
                    &mut r.outside_domain,
                    format!("EffectMaterial {}", v.effect_material),
                );
            }
            r.stock_materials.insert(v.effect_material);
            if let Some(script) = v.on_contact {
                if !water_zone::ALLOWED_CONTACT_SCRIPTS.contains(&script.as_str()) {
                    bump(&mut r.outside_domain, format!("OnContact {script}"));
                }
                r.stock_contact_scripts.insert(script);
            }
            if let Some(id) = v.emitter_template {
                let stock = id.extra == 0
                    && water_zone::EMITTER_TEMPLATES
                        .iter()
                        .any(|(_, g)| *g == id.guid);
                if !stock || !templates.contains_key(&id.guid) {
                    bump(
                        &mut r.outside_domain,
                        format!(
                            "EmitterTemplate {}",
                            risen_formats::props::format_guid(&id.guid, true)
                        ),
                    );
                }
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
