//! Inspect project and saved Navigation history without changing wire data.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe, saved_owner, visit_saved_navigation},
};
use crate::census::Document;
use risen_formats::{
    archive::Archive,
    bin_io::Reader,
    property_sets::navigation::check_navigation_schema,
    references::Index,
    savegame::SavedSet,
    value::{ArrayElement, TrailElement, Value, VisitedNavCluster},
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const VISITED: &str = "VisitedNavClusters";
const BACK: &str = "BackTrail";
const LEGACY: &str = "Trail";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Networks = BTreeMap<u32, Counts>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Census>,
    saves: BTreeMap<String, Saved>,
    networks: BTreeMap<String, Networks>,
    refusal_samples: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct Census {
    sets: usize,
    arrays: BTreeMap<&'static str, Counts>,
    visited_indices: Counts,
    duplicate_visited_indices: usize,
    trail_modes: Counts,
    trail_markers: Counts,
}

#[derive(Default, Serialize)]
struct Saved {
    world: String,
    state: Census,
    owners: Counts,
    compared: BTreeMap<&'static str, Counts>,
    visited_cache_coverage: Counts,
}

#[derive(Default)]
struct State {
    legacy_count: Option<usize>,
    visited: Option<Vec<[u32; 4]>>,
    back: Option<Vec<TrailPose>>,
}

#[derive(PartialEq, Eq)]
struct TrailPose {
    pose_and_tag: [u32; 8],
    marker: u8,
}

impl State {
    fn count(&self, census: &mut Census) {
        census.sets += 1;
        for (name, count) in [
            (LEGACY, self.legacy_count),
            (VISITED, self.visited.as_ref().map(Vec::len)),
            (BACK, self.back.as_ref().map(Vec::len)),
        ] {
            let value = count.map_or_else(|| "field absent".to_owned(), |n| format!("count {n}"));
            bump(census.arrays.entry(name).or_default(), value);
        }
        let mut distinct = BTreeSet::new();
        for row in self.visited.iter().flatten() {
            if !distinct.insert(row[0]) {
                census.duplicate_visited_indices += 1;
            }
            bump(&mut census.visited_indices, (row[0] as i32).to_string());
        }
        for row in self.back.iter().flatten() {
            bump(
                &mut census.trail_modes,
                (row.pose_and_tag[7] as i32).to_string(),
            );
            bump(&mut census.trail_markers, row.marker.to_string());
        }
    }
}

fn words<const N: usize>(bytes: &[u8]) -> Result<[u32; N]> {
    let mut reader = Reader::new(bytes);
    let mut result = [0; N];
    for word in &mut result {
        *word = reader.u32()?;
    }
    if reader.remaining() != 0 {
        return Err("saved Navigation history record has extra bytes".into());
    }
    Ok(result)
}

fn saved_state(set: &SavedSet<'_>) -> Result<State> {
    let scan = set.references()?;
    let origin = set.range().start + 7;
    let mut visited = Vec::new();
    let mut back = Vec::new();
    for range in scan.opaque_ranges {
        let field = range.field.as_str();
        if field.starts_with("navigation/visited[") {
            let bytes = &set.payload[range.range.start - origin..range.range.end - origin];
            visited.push(words(bytes)?);
        } else if field.starts_with("navigation/trail[") {
            let end = range.range.end - origin;
            let bytes = &set.payload[range.range.start - origin..end];
            let marker = *set
                .payload
                .get(end)
                .ok_or("saved BackTrail marker missing")?;
            back.push(TrailPose {
                pose_and_tag: words(bytes)?,
                marker,
            });
        }
    }
    Ok(State {
        legacy_count: None,
        visited: Some(visited),
        back: Some(back),
    })
}

fn authored_visited(entries: &[ArrayElement]) -> Result<Vec<[u32; 4]>> {
    entries
        .iter()
        .map(|entry| {
            let Value::VisitedNavCluster(row) = &entry.value else {
                return Err("unexpected VisitedNavClusters entry".into());
            };
            let [x, y, z] = row.position.map(f32::to_bits);
            Ok([row.tag as u32, x, y, z])
        })
        .collect()
}

fn authored_back(entries: &[ArrayElement]) -> Result<Vec<TrailPose>> {
    entries
        .iter()
        .map(|entry| {
            let Value::TrailElement(row) = &entry.value else {
                return Err("unexpected BackTrail entry".into());
            };
            let [x, y, z] = row.position.map(f32::to_bits);
            let [a, b, c, d] = row.rotation.map(f32::to_bits);
            Ok(TrailPose {
                pose_and_tag: [x, y, z, a, b, c, d, row.tag as u32],
                marker: row.marker,
            })
        })
        .collect()
}

fn compare<T: PartialEq>(before: Option<&[T]>, after: Option<&[T]>) -> &'static str {
    match (before, after) {
        (None, _) => "authored field absent",
        (Some(a), Some(b)) if a == b => "same values",
        (Some([]), Some(_)) => "populated",
        (Some(_), Some([])) => "cleared",
        (Some(_), Some(_)) => "different values",
        (Some(_), None) => "saved field absent",
    }
}

fn read_networks(vfs: &GameVfs) -> Result<BTreeMap<String, Networks>> {
    let mut all = BTreeMap::new();
    for file in vfs.files("data/compiled/navigation", ".xnav") {
        let name = file
            .path
            .rsplit('/')
            .next()
            .ok_or("missing cache filename")?
            .to_ascii_lowercase();
        let world = name
            .strip_prefix("compiled_navigation_")
            .and_then(|name| name.strip_suffix(".xnav"))
            .ok_or("unexpected navigation cache name")?;
        let bytes = vfs.read(file)?;
        let archive = Archive::read(&bytes)?;
        let grid = Grid::read(&archive)?;
        let zones = grid.geometry()?.zone_topology()?;
        let paths = zones.circle_clusters()?.path_topology()?;
        let mut networks = Networks::new();
        for row in zones.zones() {
            bump(networks.entry(row.net_index).or_default(), "zones");
        }
        for row in paths.paths() {
            bump(networks.entry(row.net_index).or_default(), "paths");
        }
        if all.insert(world.to_owned(), networks).is_some() {
            return Err(format!("multiple effective navigation caches for {world}").into());
        }
    }
    Ok(all)
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    directory: &Path,
) -> Result<Report> {
    let mut report = Report {
        networks: read_networks(vfs)?,
        ..Report::default()
    };
    let mut mounted = BTreeMap::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let object = doc.object(at, NAVIGATION);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let body = object.body.as_ref().ok_or("Navigation body missing")?;
            let mut state = State::default();
            for (property, value) in body.props.list.iter().zip(schema.values) {
                let field = doc.strings()[property.name.0 as usize].as_str();
                if ![VISITED, BACK, LEGACY].contains(&field) {
                    continue;
                }
                let Value::Array(entries) = value else {
                    return Err(format!("expected array for {field}").into());
                };
                match field {
                    VISITED => state.visited = Some(authored_visited(&entries)?),
                    BACK => state.back = Some(authored_back(&entries)?),
                    _ => state.legacy_count = Some(entries.len()),
                }
                if let Document::Layer(layer) = doc
                    && let std::collections::btree_map::Entry::Vacant(probe_entry) =
                        report.refusal_samples.entry(field.into())
                {
                    let position = layer.entities()[at].position();
                    let rotation = [0.0, 0.0, 0.0, 1.0];
                    let element = match field {
                        VISITED => Value::VisitedNavCluster(VisitedNavCluster { tag: 0, position }),
                        BACK => Value::TrailElement(TrailElement {
                            position,
                            rotation,
                            tag: 6,
                            marker: 0,
                        }),
                        _ => Value::Motion { position, rotation },
                    };
                    let mut replacement = entries;
                    replacement.push(ArrayElement::new(element));
                    let reason = probe(
                        source,
                        layer,
                        at,
                        field,
                        &Value::Array(replacement),
                        refs,
                        vfs,
                    )?;
                    probe_entry.insert(reason);
                }
            }
            state.count(report.authored.entry(doc.kind().into()).or_default());
            if doc.is_layer() {
                mounted.insert((source.to_ascii_lowercase(), at), state);
            }
        }
    }
    if report.refusal_samples.len() != 3 {
        return Err("missing mounted Navigation trail replacement probes".into());
    }
    report.saves = visit_saved_navigation(directory, |world, record, set, row: &mut Saved| {
        if row.world.is_empty() {
            row.world = world.to_owned();
        }
        let state = saved_state(set)?;
        state.count(&mut row.state);
        let cache = report.networks.get(&world.to_ascii_lowercase());
        for visited in state.visited.iter().flatten() {
            let category = match cache {
                None => "no effective cache",
                Some(_) if (visited[0] as i32) < 0 => "negative index",
                Some(networks) if networks.contains_key(&visited[0]) => "index present in cache",
                Some(_) => "index absent from cache",
            };
            bump(&mut row.visited_cache_coverage, category);
        }
        if let Some(node) = saved_owner(record, refs, &mut row.owners) {
            if let Some(before) = mounted.get(&(node.document.clone(), node.entity)) {
                bump(&mut row.owners, "matched owners");
                bump(
                    row.compared.entry(VISITED).or_default(),
                    compare(before.visited.as_deref(), state.visited.as_deref()),
                );
                bump(
                    row.compared.entry(BACK).or_default(),
                    compare(before.back.as_deref(), state.back.as_deref()),
                );
            } else {
                bump(&mut row.owners, "owner without authored Navigation");
            }
        }
        Ok(())
    })?;
    Ok(report)
}
