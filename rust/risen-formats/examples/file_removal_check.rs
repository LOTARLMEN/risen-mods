//! Read-only audit of physical project-file removal on the full mounted snapshot: every loose
//! project override gets a delete/revert dry-save. Plans are never applied.
use risen_formats::{
    references,
    registry::{EditPlan, Index},
    vfs::{GameVfs, Source},
};
use serde_json::json;

fn main() {
    let game = std::env::args().nth(1).expect("file_removal_check GAME");
    let vfs = GameVfs::open(&game).unwrap();
    let graph = Index::from_vfs(&vfs).unwrap();
    let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    assert!(graph.gaps().is_empty(), "{:?}", graph.gaps());
    let dry = |plan: Result<EditPlan, String>| -> serde_json::Value {
        match plan.and_then(|p| {
            let removed: Vec<_> = p.removals().map(|(f, r)| json!([f, r])).collect();
            let written: Vec<_> = p.changes().keys().cloned().collect();
            p.save(&vfs, &refs)
                .map(|plan| json!({"ok":true,"removed":removed,"written":written,
                    "files":plan.files().len()}))
                .map_err(|e| e.to_string())
        }) {
            Ok(v) => v,
            Err(e) => json!({"ok":false,"error":e}),
        }
    };
    let mut files = Vec::new();
    for file in graph.files() {
        let entry = vfs.find("data/common/projects", &file.path).unwrap();
        if !matches!(entry.source, Source::Loose(_)) {
            continue;
        }
        let packed = vfs.revealed(entry).is_some();
        let result = if packed {
            dry(graph.revert_override(&vfs, &file.path))
        } else {
            dry(graph.delete_file(&vfs, &file.path))
        };
        // The other operation must always refuse.
        let other = if packed {
            graph.delete_file(&vfs, &file.path)
        } else {
            graph.revert_override(&vfs, &file.path)
        };
        assert!(other.is_err());
        files.push(json!({"path":file.path,"packed_copy":packed,"result":result}));
    }
    // Removing a whole own test sector: unregister, then delete its SEC and layer.
    let mut composed = Vec::new();
    for name in ["RisenMods_NewLayer_Test", "RisenMods_Assets_Test"] {
        let plan = (|| -> Result<EditPlan, String> {
            let mut edit = graph.unregister_sector("World", name)?;
            for file in [format!("{name}.sec"), format!("{name}.lrent")] {
                let next = edit.preview()?.delete_file(&vfs, &file)?;
                edit.then(next)?;
            }
            Ok(edit)
        })();
        composed.push(json!({"sector":name,"result":dry(plan)}));
    }
    let loose = files.len();
    let ok = files.iter().filter(|f| f["result"]["ok"] == true).count();
    let out = json!({"game":game,"documents":graph.files().count(),"loose_overrides":loose,
        "dry_save_ok":ok,"files":files,"composed_sector_removal":composed});
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
}
