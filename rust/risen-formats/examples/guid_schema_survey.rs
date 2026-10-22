//! Read-only survey for OpenSpec 3.1: reference coverage gaps and template proxies by field.
use risen_formats::{references, vfs::GameVfs};
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("guid_schema_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut gaps: BTreeMap<(String, String), usize> = BTreeMap::new();
    for g in refs.gaps() {
        let field: String = g.source.field.split('/').filter(|c| !c.starts_with('[')).collect::<Vec<_>>().join("/");
        let kind = if g.source.document.ends_with(".tple") { "tple" } else { "lrent" };
        *gaps.entry((format!("{kind}: {}", g.reason), field)).or_default() += 1;
    }
    let mut templ: BTreeMap<(String, String), usize> = BTreeMap::new();
    for r in refs.references() {
        if r.target.namespace == references::Namespace::Template {
            let field: String = r.source.field.split('/').filter(|c| !c.starts_with('[')).collect::<Vec<_>>().join("/");
            let kind = if r.source.document.ends_with(".tple") { "tple" } else { "lrent" };
            *templ.entry((kind.into(), field)).or_default() += 1;
        }
    }
    println!("gaps total {}", refs.gaps().len());
    for ((r, f), n) in &gaps { println!("GAP {n:6} {r} | {f}"); }
    println!("template-namespace references {}", templ.values().sum::<usize>());
    for ((k, f), n) in &templ { println!("TPL {n:6} {k} | {f}"); }
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    for r in refs.unresolved() {
        let field: Vec<_> = r.source.field.split('/').filter(|c| !c.starts_with("entities[") && !c.starts_with("sets[")).collect();
        let field = field.join("/");
        let field: String = field.split(['[', ']']).enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| p).collect();
        let kind = if r.source.document.ends_with(".tple") { "tple" } else { "lrent" };
        *missing.entry(format!("{kind} {:?} {field}", r.target.namespace)).or_default() += 1;
    }
    println!("unresolved references {}", missing.values().sum::<usize>());
    for (f, n) in &missing { println!("MISSING {n:6} {f}"); }
    Ok(())
}
