//! Read-only step 3a evidence for MapInfo/Map value rules: the mounted localisation catalogue and
//! whether every stock MapImage/ToolTip/Title/CanUse/bounds/Priority value is inside the R2–R3
//! domains. Stock values outside them are reported, never repaired.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{loc::LocCatalogue, property_sets::map, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Report {
    files: usize,
    loc_tables: Vec<String>,
    loc_keys: usize,
    info_sets: usize,
    map_sets: usize,
    /// "field value" -> count for values the R2–R3 rules would refuse as new values.
    outside_domain: Counts,
    /// "field value" -> count for accepted nonempty loc keys and CanUse names.
    resolved: Counts,
}
fn bump(counts: &mut Counts, key: String) {
    *counts.entry(key).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("map_value_domain GAME")?;
    let vfs = GameVfs::open(&game)?;
    let loc = LocCatalogue::load(&vfs)?;
    let docs = census::documents(&vfs)?;
    let mut r = Report {
        files: docs.len(),
        loc_tables: loc.tables().to_vec(),
        loc_keys: loc.len(),
        ..Report::default()
    };
    for (_, d) in &docs {
        let strings = d.strings();
        for at in d.owners() {
            let classes = d.classes(at);
            if classes.iter().any(|c| c == map::INFO_CLASS) {
                r.info_sets += 1;
                let v = map::check_map_info_schema(&d.object(at, map::INFO_CLASS), strings)?;
                if !map::MAP_IMAGES.contains(&v.map_image.as_str()) {
                    bump(&mut r.outside_domain, format!("MapImage {}", v.map_image));
                }
                if !v.tool_tip.is_empty() {
                    let bucket = if loc.contains(&v.tool_tip) { &mut r.resolved } else { &mut r.outside_domain };
                    bump(bucket, format!("ToolTip {}", v.tool_tip));
                }
            }
            if classes.iter().any(|c| c == map::CLASS) {
                r.map_sets += 1;
                let v = map::check_map_schema(&d.object(at, map::CLASS), strings)?;
                let bucket = if loc.contains(&v.title) { &mut r.resolved } else { &mut r.outside_domain };
                bump(bucket, format!("Title {}", v.title));
                if let Some(name) = v.can_use {
                    let ok = map::ALLOWED_CAN_USE.contains(&name.as_str());
                    bump(if ok { &mut r.resolved } else { &mut r.outside_domain }, format!("CanUse {name}"));
                }
                let (w, h) = (v.bottom_right[0] - v.top_left[0], v.bottom_right[1] - v.top_left[1]);
                if !(w > 0.0 && h < 0.0) {
                    bump(&mut r.outside_domain, format!("bounds {w}x{h}"));
                }
                if !(0..=i64::from(i32::MAX)).contains(&v.priority) {
                    bump(&mut r.outside_domain, format!("Priority {}", v.priority));
                }
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
