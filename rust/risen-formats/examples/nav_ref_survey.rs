//! Read-only survey for OpenSpec 3.1b: navigation references - resolved vs missing, distinct missing
//! targets and the classes of resolved targets, per field.
use risen_formats::{references, vfs::GameVfs};
use std::collections::{BTreeMap, BTreeSet};
const FIELDS: &[&str] = &["gCNavigation_PS", "gCNegZone_PS", "gCPrefPath_PS", "gCNavPath_PS", "gCWaterZone_PS/properties:Emitter"];
#[derive(Default)]
struct Stat {
    total: usize,
    missing: usize,
    missing_targets: BTreeSet<[u8; 16]>,
    resolved_classes: BTreeMap<String, usize>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("nav_ref_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut stats: BTreeMap<String, Stat> = BTreeMap::new();
    let mut all_missing: BTreeSet<[u8; 16]> = BTreeSet::new();
    for r in refs.references() {
        let field: Vec<_> = r.source.field.split('/').filter(|c| !c.starts_with("entities[") && !c.starts_with("sets[")).collect();
        let field = field.join("/");
        let field: String = field.split(['[', ']']).enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| p).collect();
        if !FIELDS.iter().any(|f| field.contains(f)) {
            continue;
        }
        let kind = if r.source.document.ends_with(".tple") { "tple" } else { "lrent" };
        let s = stats.entry(format!("{kind} {field}")).or_default();
        s.total += 1;
        match refs.resolve(r.target) {
            references::Resolution::Unique(node) => {
                let class = node.classes.iter().find(|c| c.contains("Zone") || c.contains("Path") || c.contains("Point"))
                    .or(node.classes.last()).cloned().unwrap_or_default();
                *s.resolved_classes.entry(class).or_default() += 1;
            }
            _ => {
                s.missing += 1;
                s.missing_targets.insert(r.target.guid);
                all_missing.insert(r.target.guid);
            }
        }
    }
    for (f, s) in &stats {
        println!("{f}: total {} missing {} distinct-missing {} resolved {:?}", s.total, s.missing, s.missing_targets.len(), s.resolved_classes);
    }
    let mut per_target: BTreeMap<[u8; 16], BTreeMap<String, usize>> = BTreeMap::new();
    for r in refs.unresolved() {
        if all_missing.contains(&r.target.guid) {
            let field = r.source.field.rsplit(['/', ':']).next().unwrap_or_default().to_string();
            *per_target.entry(r.target.guid).or_default().entry(field).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = per_target.iter().map(|(g, f)| (f.values().sum::<usize>(), g, f)).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    for (n, g, f) in ranked.iter().take(15) {
        let hex: String = g.iter().map(|b| format!("{b:02x}")).collect();
        println!("MISSING {n:5} {hex} {f:?}");
    }
    let tolerated = refs.unresolved().filter(|r| references::Index::runtime_tolerates_missing(r)).count();
    println!("unresolved {} of which runtime-tolerated navigation fields {tolerated}", refs.unresolved().count());
    println!("distinct missing targets over all fields {}", all_missing.len());
    let zero = [0u8; 16];
    println!("zero GUID among missing: {}", all_missing.contains(&zero));
    Ok(())
}
