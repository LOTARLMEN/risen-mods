//! Inspect stored room and occluder links across the mounted documents.
#[path = "census/mod.rs"]
mod census;
#[path = "portal_registration_survey/mod.rs"]
mod registration;

use census::Document;
use risen_formats::{bounds::spatial, props::format_guid, vfs::GameVfs};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Write};

#[derive(Serialize)]
struct Target {
    path: String,
    entity: usize,
    cell: Option<&'static str>,
}

#[derive(Serialize)]
struct Cell<'a> {
    path: &'a str,
    entity: usize,
    guid: String,
    class: &'a str,
    version: u32,
    links: Vec<Link<'a>>,
}

#[derive(Serialize)]
struct Link<'a> {
    wire: String,
    version: u16,
    points: [[u32; 3]; 4],
    normal: [u32; 3],
    proxy_version: u16,
    proxy_flag: u8,
    target_guid: Option<String>,
    target_extra: Option<u32>,
    target_owners: &'a [Target],
    stored_box: Option<[u32; 6]>,
    stored_area: Option<u32>,
    point_box: Option<[u32; 6]>,
    point_area: Option<u32>,
    reversed_point_area: Option<u32>,
}

#[derive(Serialize)]
struct Report<'a> {
    scope: &'static str,
    exact_documents: usize,
    cells: Vec<Cell<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    registration: Option<registration::Report>,
}

fn link<'a>(
    value: &spatial::StoredPortalLink<'_>,
    targets: &'a BTreeMap<[u8; 16], Vec<Target>>,
) -> Link<'a> {
    let mut wire = String::with_capacity(value.wire.len() * 2);
    for byte in value.wire {
        write!(wire, "{byte:02x}").unwrap();
    }
    let mut reversed = value.points;
    reversed.reverse();
    Link {
        wire,
        version: value.version,
        points: value.points.map(|point| point.map(f32::to_bits)),
        normal: value.normal.map(f32::to_bits),
        proxy_version: value.proxy_version,
        proxy_flag: value.proxy_flag,
        target_guid: value.target.map(|id| id.text()),
        target_extra: value.target.map(|id| id.extra),
        target_owners: value
            .target
            .and_then(|id| targets.get(&id.guid))
            .map_or(&[], Vec::as_slice),
        stored_box: value.stored_box.map(|b| b.map(f32::to_bits)),
        stored_area: value.stored_area.map(f32::to_bits),
        point_box: spatial::portal_point_box(&value.points).map(|b| b.map(f32::to_bits)),
        point_area: spatial::portal_point_area(&value.points).map(f32::to_bits),
        reversed_point_area: spatial::portal_point_area(&reversed).map(f32::to_bits),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("portal_link_survey GAME [--registration-order]")?;
    let include_registration = args.next().as_deref() == Some("--registration-order");
    let vfs = GameVfs::open(game)?;
    let documents = census::documents(&vfs)?;
    let mut targets = BTreeMap::<_, Vec<Target>>::new();
    for (path, document) in &documents {
        let Document::Layer(layer) = document else {
            continue;
        };
        for (entity, owner) in layer.entities().iter().enumerate() {
            let cell = [spatial::ROOM, spatial::OCCLUDER]
                .into_iter()
                .find(|class| {
                    owner
                        .property_sets
                        .iter()
                        .any(|set| set.object.class(layer.strings()) == *class)
                });
            targets.entry(owner.id.guid).or_default().push(Target {
                path: path.clone(),
                entity,
                cell,
            });
        }
    }
    let mut cells = Vec::new();
    for (path, document) in &documents {
        if let Document::Layer(layer) = document {
            for (entity, owner) in layer.entities().iter().enumerate() {
                for set in &owner.property_sets {
                    let class = set.object.class(layer.strings());
                    if ![spatial::ROOM, spatial::OCCLUDER].contains(&class) {
                        continue;
                    }
                    let cell = spatial::stored_portal_cell(&set.object, layer.strings())
                        .map_err(|error| format!("{path}#{entity}/{class}: {error}"))?;
                    cells.push(Cell {
                        path,
                        entity,
                        guid: format_guid(&owner.id.guid, true),
                        class,
                        version: cell.version,
                        links: cell
                            .links
                            .iter()
                            .map(|value| link(value, &targets))
                            .collect(),
                    });
                }
            }
        }
        if let Document::Template(template) = document {
            assert!(
                template
                    .entities
                    .iter()
                    .all(|entity| entity.sets.iter().all(|set| {
                        ![spatial::ROOM, spatial::OCCLUDER]
                            .contains(&set.object.class(template.strings()))
                    })),
                "unexpected portal cell owner in template {path}"
            );
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", path)?)?,
            document.bytes(),
            "{path}"
        );
    }
    let registration = include_registration.then(|| registration::inspect(&cells)).transpose()?;
    let report = Report {
        scope: "Serialized links and mounted entity candidates. Target availability applies to these documents.",
        exact_documents: documents.len(),
        cells,
        registration,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
