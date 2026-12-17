//! Read-only World_MCP/PhysicsScene registration census; no donor eligibility is inferred.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    lrent::Creator,
    property_sets::physics_scene as ps,
    registry::{FileKind, Index, Resolution},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
struct Binding {
    world: String,
    sector: String,
    selected: bool,
    system_sector: bool,
    startup_enabled: Option<bool>,
    sector_saved: Option<bool>,
}
#[derive(Serialize)]
struct Owner {
    path: String,
    entity: usize,
    name: String,
    scene_present: bool,
    peers: Vec<String>,
    bindings: Vec<Binding>,
    enabled: u8,
    saved: Option<u8>,
    creator: String,
    children: usize,
    values: Vec<String>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    scene_sets: usize,
    world_mcp_owners: usize,
    world_mcp_without_scene: usize,
    registry_gaps: usize,
    worlds: BTreeMap<String, BTreeSet<String>>,
    owners: Vec<Owner>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("physics_scene_owner_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let index = Index::from_vfs(&vfs)?;
    let views = index
        .files()
        .filter(|n| n.kind == FileKind::World)
        .map(|n| index.world_view(&n.path))
        .collect::<Result<Vec<_>, _>>()?;
    let docs = census::documents(&vfs)?;
    let mut report = Report {
        files: docs.len(),
        registry_gaps: index.gaps().len(),
        worlds: views
            .iter()
            .map(|v| (v.world.clone(), BTreeSet::new()))
            .collect(),
        ..Report::default()
    };
    for (path, doc) in &docs {
        let Document::Layer(layer) = doc else {
            // Do not silently omit a future template PhysicsScene.
            assert!(!doc
                .owners()
                .any(|at| doc.classes(at).iter().any(|c| c == ps::CLASS)));
            continue;
        };
        for at in doc.owners() {
            let e = &layer.entities()[at];
            let name = &doc.strings()[e.name.0 as usize];
            let peers = doc.classes(at);
            let count = peers.iter().filter(|c| c.as_str() == ps::CLASS).count();
            if name != "World_MCP" && count == 0 {
                continue;
            }
            assert!(count <= 1, "duplicate PhysicsScene {path}#{at}");
            report.scene_sets += count;
            report.world_mcp_owners += usize::from(name == "World_MCP");
            report.world_mcp_without_scene += usize::from(name == "World_MCP" && count == 0);
            let values = if count == 1 {
                ps::check_physics_scene_schema(&doc.object(at, ps::CLASS), doc.strings())?
                    .values
                    .iter()
                    .map(|v| format!("{v:?}"))
                    .collect()
            } else {
                Vec::new()
            };
            let mut bindings = Vec::new();
            for view in &views {
                for sector in &view.sectors {
                    for edge in &sector.layers {
                        if !matches!(&edge.resolution, Resolution::Unique(p) if p.eq_ignore_ascii_case(path))
                        {
                            continue;
                        }
                        if name == "World_MCP" {
                            report
                                .worlds
                                .get_mut(&view.world)
                                .unwrap()
                                .insert(format!("{path}#{at}"));
                        }
                        let source = sector.sector.require()?;
                        bindings.push(Binding {
                            world: view.world.clone(),
                            sector: source.to_owned(),
                            selected: sector.selected_by_world,
                            system_sector: index
                                .spelling(source)
                                .rsplit('/')
                                .next()
                                .unwrap()
                                .contains("SysDyn"),
                            startup_enabled: sector.sector_startup_enabled,
                            sector_saved: sector.sector_save_game_relevant,
                        });
                    }
                }
            }
            let creator = match &e.creator {
                Creator::Proxy(p) => format!("proxy v{} {:?}", p.version, p.id),
                Creator::Old { id, .. } => format!("old {id:?}"),
            };
            report.owners.push(Owner {
                path: path.clone(),
                entity: at,
                name: name.clone(),
                scene_present: count == 1,
                peers,
                bindings,
                enabled: e.enabled,
                saved: e.save_game_relevant,
                creator,
                children: layer.context().unwrap().children(at).len(),
                values,
            });
        }
    }
    index.verify_vfs(&vfs)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
