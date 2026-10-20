//! Read-only registration audit of effective mounted project documents.
use risen_formats::{
    registry::{FileKind, Index, Resolution},
    vfs::GameVfs,
};
use serde_json::json;
use std::collections::BTreeMap;

fn main() {
    let game = std::env::args().nth(1).expect("registry_check GAME");
    let vfs = GameVfs::open(&game).unwrap();
    let graph = Index::from_vfs(&vfs).unwrap();
    let mut files = BTreeMap::<String, usize>::new();
    for file in graph.files() {
        *files.entry(format!("{:?}", file.kind)).or_default() += 1;
    }
    let mut edge_kinds = BTreeMap::<String, usize>::new();
    for edge in graph.registrations() {
        *edge_kinds.entry(format!("{:?}", edge.kind)).or_default() += 1;
    }
    let worlds: Vec<_> = graph
        .files()
        .filter(|f| f.kind == FileKind::World)
        .map(|file| match graph.world_view(&file.path) {
            Ok(view) => json!({"world":file.path,"view":view}),
            Err(error) => json!({"world":file.path,"error":error}),
        })
        .collect();
    for edge in graph.registrations() {
        if let Resolution::Unique(path) = &edge.resolution {
            assert!(
                graph
                    .incoming(path)
                    .unwrap()
                    .iter()
                    .any(|r| std::ptr::eq(*r, edge))
            );
        }
    }
    // Differential path lookup against the shared mounted VFS, including full and short paths.
    let mut lookups = 0usize;
    for file in graph.files() {
        for spec in [&file.path, file.path.rsplit('/').next().unwrap()] {
            let hits = vfs.find_candidates("data/common/projects", spec).unwrap();
            let expected: Vec<_> = hits.iter().map(|e| e.path.to_ascii_lowercase()).collect();
            match graph.resolve(file.kind, spec) {
                Resolution::Unique(path) => assert_eq!(expected, vec![path]),
                Resolution::Ambiguous(paths) => assert_eq!(expected, paths),
                other => panic!("{spec}: {other:?}"),
            }
            lookups += 1;
        }
    }
    graph.verify_vfs(&GameVfs::open(&game).unwrap()).unwrap();
    println!("{}",serde_json::to_string_pretty(&json!({
        "files_byte_identical":graph.files().count(),"file_kinds":files,
        "registrations":graph.registrations().len(),"registration_kinds":edge_kinds,
        "differential_vfs_lookups":lookups,
        "unresolved_required":graph.unresolved().count(),"unresolved":graph.unresolved().collect::<Vec<_>>(),
        "coverage_gaps":graph.gaps(),"worlds":worlds,
        "fresh_vfs_baselines_match":true,"game_files_written":false
    })).unwrap());
}
