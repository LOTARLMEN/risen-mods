//! Read-only OpenSpec 3.2 helper: compare a loose LRENT override with the packed copy it hides
//! (entity GUIDs/names/classes and unresolved references of each copy).
use risen_formats::{lrent::Lrent, references, vfs::GameVfs};
use std::collections::BTreeMap;
fn entities(l: &Lrent) -> BTreeMap<String, String> {
    let strings = &l.archive.strings;
    l.entities()
        .iter()
        .map(|e| {
            let name = strings.get(e.name.0 as usize).cloned().unwrap_or_default();
            (format!("{:?}", e.id), format!("{name} {:?}", e.set_classes(strings)))
        })
        .collect()
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (game, path) = (args.next().ok_or("override_diff GAME PATH")?, args.next().ok_or("PATH")?);
    let vfs = GameVfs::open(&game)?;
    let entry = vfs.find("data/common/projects", &path)?;
    let loose = Lrent::read(&vfs.read(entry)?)?;
    let packed = Lrent::read(&vfs.read(vfs.revealed(entry).ok_or("no packed copy")?)?)?;
    let (a, b) = (entities(&loose), entities(&packed));
    println!("override {} entities, packed {}", a.len(), b.len());
    for (id, v) in &b {
        if !a.contains_key(id) {
            println!("ONLY PACKED {id} {v}");
        }
    }
    for (id, v) in &a {
        match b.get(id) {
            None => println!("ONLY OVERRIDE {id} {v}"),
            Some(p) if p != v => println!("CHANGED {id} {p} -> {v}"),
            _ => {}
        }
    }
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let file = path.rsplit('/').next().unwrap_or(&path).to_ascii_lowercase();
    for r in refs.unresolved().filter(|r| r.source.document.to_ascii_lowercase().ends_with(&file)) {
        let hex: String = r.target.guid.iter().map(|b| format!("{b:02x}")).collect();
        println!("MOUNTED UNRESOLVED {hex} {}", r.source.field);
    }
    Ok(())
}
