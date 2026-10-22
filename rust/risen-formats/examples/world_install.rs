//! Install a fresh `create_world_with_persistence` world (`--environment`: `create_world_with_environment`, lit), listed in Projects.prj, into GAME.
//! Without --apply only reviews the plan (full mounted save guards, no writes).
//! `--transfer SECTOR` (repeatable) moves a Testlevel_Plane sector (hero/camera: Testlevel_Plane_Intern_01)
//! into the new world in the same transaction; Testlevel_Plane loses it until restore.
//! Restore with `risen document-restore <printed backup>`.
use risen_formats::{
    references,
    registry::{FileKind, Index, WorldDonors},
    vfs::GameVfs,
};
use serde_json::json;
use std::{collections::BTreeSet, path::PathBuf};
const PROJECTS: &str = "data/common/projects";
const LAYER: &str = "data/common/projects/testlevel/_testkram/testlevel_kurt_01.lrent";
const SECTOR: &str = "data/common/projects/testlevel/_dyn/testlevel_events.sec";
const TRANSFER_FROM: &str = "data/common/projects/testlevel_plane/testlevel_plane.wrl";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "world_install GAME NAME [--environment] [--transfer SECTOR]... [--apply]";
    let game = PathBuf::from(args.next().ok_or(usage)?);
    let name = args.next().ok_or(usage)?;
    let (mut apply, mut environment, mut transfers) = (false, false, Vec::new());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--apply" => apply = true,
            "--environment" => environment = true,
            "--transfer" => transfers.push(args.next().ok_or(usage)?),
            _ => return Err(usage.into()),
        }
    }
    let vfs = GameVfs::open(&game)?;
    let graph = Index::from_vfs(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, PROJECTS)?;
    // Persistence donor: the stock World's SysDyn layer (reviewed profile, see persistence_donor_check).
    let world = graph
        .files()
        .find(|f| f.kind == FileKind::World && f.path.to_ascii_lowercase().ends_with("/world.wrl"))
        .ok_or("stock World.wrl not found")?
        .path
        .clone();
    let view = graph.world_view(&world)?;
    let layers: BTreeSet<_> = view
        .sectors
        .iter()
        .flat_map(|s| &s.layers)
        .filter_map(|e| e.resolution.require().ok())
        .collect();
    let donor = graph
        .sector_persistence()
        .iter()
        .find(|e| layers.contains(e.layer.as_str()))
        .ok_or("world has no persistence donor")?
        .layer
        .clone();
    let create = if environment { Index::create_world_with_environment } else { Index::create_world_with_persistence };
    let mut edit = create(
        &graph,
        &name,
        WorldDonors {
            world: &world,
            sector: SECTOR,
            layer: LAYER,
        },
        None,
        &donor,
    )?;
    for sector in &transfers {
        // The new world has no local list (wrldatasc), so no explicit local selection.
        let moved = edit.preview()?.transfer_sector(sector, TRANSFER_FROM, &name, true, None)?;
        edit.then(moved)?;
    }
    edit.list_world(&vfs, &name)?;
    let plan = edit.save(&vfs, &refs)?;
    let files: Vec<_> = plan
        .files()
        .iter()
        .map(|f| {
            json!({"path":f.path,"before":f.before.as_ref().map(Vec::len),
            "after":f.after.as_ref().map(Vec::len)})
        })
        .collect();
    let backup = if apply {
        let report = plan.apply()?;
        let after = GameVfs::open(&game)?;
        let index = Index::from_vfs(&after)?;
        let fresh = index.world_view(&name)?;
        let list = risen_formats::project_list::ProjectList::read(
            &after.read(after.find(PROJECTS, "Projects.prj")?)?,
        )?;
        if list.world_names().last() != Some(&name.as_str()) || fresh.sectors.len() != 2 + transfers.len() {
            return Err("readback after install does not match the plan".into());
        }
        report.backup
    } else {
        None
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"name":name,"world_donor":world,
        "persistence_donor":donor,"environment":environment,"transferred_from":TRANSFER_FROM,"transfers":transfers,"files":files,"applied":apply,"backup":backup}))?
    );
    Ok(())
}
