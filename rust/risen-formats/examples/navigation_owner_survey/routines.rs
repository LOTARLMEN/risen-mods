//! Compare authored and saved Navigation routine lists without applying either state.
use super::{Counts, bump};
use crate::census::Document;
use risen_formats::{
    bin_io::Reader,
    lrent::{Lrent, PropertyId},
    property_sets::{Donor, Edit, navigation::check_navigation_schema, plan_layer_in_project},
    references::{Index, Key, Namespace, Node, Resolution},
    savegame::{EntityPayload, EntityRecord, SaveGame, SavedReferenceKind, SavedSet},
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(super) const NAVIGATION: &str = "gCNavigation_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Point = Option<(String, u32)>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Counts>,
    saves: BTreeMap<String, SavedReport>,
    refusal_samples: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct SavedReport {
    navigation: Counts,
    mounted_comparisons: Counts,
    samples: BTreeMap<String, Difference>,
}

#[derive(Serialize)]
struct Difference {
    owner: String,
    guid: String,
    authored_index: i32,
    saved_index: i32,
    authored_names: Vec<String>,
    saved_names: Vec<String>,
}

#[derive(PartialEq, Eq)]
struct Routine {
    name: String,
    points: [Point; 3],
}

struct State {
    index: i32,
    routines: Vec<Routine>,
}

impl State {
    fn active(&self) -> Option<&Routine> {
        self.routines.get(usize::try_from(self.index).ok()?)
    }

    fn count(&self, counts: &mut Counts) {
        bump(counts, "sets");
        *counts.entry("routines".into()).or_default() += self.routines.len();
        if self.routines.is_empty() {
            bump(counts, "empty list");
        }
        let names: BTreeSet<_> = self.routines.iter().map(|row| &row.name).collect();
        if names.len() != self.routines.len() {
            bump(counts, "duplicate names");
        }
        if self.routines.len() > 1 {
            bump(counts, "multiple routines");
        }
        let Some(active) = self.active() else {
            bump(counts, format!("out of bounds index {}", self.index));
            return;
        };
        bump(counts, format!("active index {}", self.index));
        let first = self.routines.iter().position(|row| row.name == active.name);
        if first != usize::try_from(self.index).ok() {
            bump(counts, "active index is a later exact-name match");
        }
    }
}

fn point(id: Option<PropertyId>) -> Point {
    id.map(|id| (id.text(), id.extra))
}

fn authored_state(index: &Value, list: &Value) -> Result<State> {
    let (Value::Integer(index), Value::Array(entries)) = (index, list) else {
        return Err("unexpected typed Navigation routine fields".into());
    };
    let mut routines = Vec::with_capacity(entries.len());
    for entry in entries {
        let Value::Routine(row) = &entry.value else {
            return Err("unexpected Navigation routine element".into());
        };
        routines.push(Routine {
            name: row.name.clone(),
            points: [row.working_point, row.relaxing_point, row.sleeping_point].map(point),
        });
    }
    Ok(State {
        index: i32::try_from(*index)?,
        routines,
    })
}

fn saved_state(set: &SavedSet<'_>) -> Result<State> {
    // The existing scanner validates v40 and the complete payload, including the array,
    // routine versions, proxies and trailing state. Read the scalar it reports as opaque.
    let scan = set.references()?;
    let mut header = Reader::new(set.payload);
    header.bytes(14)?;
    let index = header.i32()?;
    header.u8()?;
    let count = usize::try_from(header.u32()?)?;
    let routine_fields = scan
        .references
        .get(
            ..count
                .checked_mul(4)
                .ok_or("saved routine field count overflow")?,
        )
        .ok_or("saved Navigation routine fields missing")?;
    let mut routines = Vec::with_capacity(count);
    for (i, fields) in routine_fields.chunks_exact(4).enumerate() {
        let [name, points @ ..] = fields else {
            unreachable!()
        };
        let prefix = format!("navigation/routines[{i}]");
        if name.field != format!("{prefix}/name") || name.kind != SavedReferenceKind::Text {
            return Err("unexpected saved routine name field".into());
        }
        let mut ids = [None, None, None];
        for (j, (id, field)) in ids.iter_mut().zip(points).enumerate() {
            if field.field != format!("{prefix}/points[{j}]")
                || field.kind != SavedReferenceKind::Entity
                || field.value.is_some() != field.extra.is_some()
            {
                return Err("unexpected saved routine point field".into());
            }
            *id = field.value.clone().zip(field.extra);
        }
        routines.push(Routine {
            name: name.value.clone().ok_or("missing saved routine name")?,
            points: ids,
        });
    }
    Ok(State { index, routines })
}

fn compare(
    authored: &State,
    saved: &State,
    owner: String,
    id: PropertyId,
    report: &mut SavedReport,
) {
    bump(&mut report.mounted_comparisons, "matched owners");
    if authored.index != saved.index {
        bump(&mut report.mounted_comparisons, "different index");
    }
    let active_name = |state: &State| state.active().map(|row| row.name.clone());
    if active_name(authored) != active_name(saved) {
        bump(&mut report.mounted_comparisons, "different active name");
    }
    if authored.active() != saved.active() {
        bump(&mut report.mounted_comparisons, "different active routine");
    }
    if authored.routines == saved.routines {
        bump(&mut report.mounted_comparisons, "identical ordered list");
        return;
    }
    let names = |state: &State| {
        state
            .routines
            .iter()
            .map(|row| row.name.clone())
            .collect::<Vec<_>>()
    };
    let authored_names = names(authored);
    let saved_names = names(saved);
    let difference = if authored_names == saved_names {
        "different point IDs"
    } else {
        "different ordered names"
    };
    bump(&mut report.mounted_comparisons, difference);
    report
        .samples
        .entry(difference.into())
        .or_insert(Difference {
            owner,
            guid: id.text(),
            authored_index: authored.index,
            saved_index: saved.index,
            authored_names,
            saved_names,
        });
}

pub(super) fn probe(
    source: &str,
    layer: &Lrent,
    at: usize,
    field: &str,
    value: &Value,
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<String> {
    let mut copy = layer.clone();
    let mut strings = layer.strings().to_vec();
    let set = copy
        .context_mut()
        .ok_or("missing Navigation context")?
        .entities[at]
        .property_sets
        .iter_mut()
        .find(|set| set.object.class(&strings) == NAVIGATION)
        .ok_or("missing Navigation donor")?;
    if !set
        .object
        .set_typed(&mut strings, field, value, None)?
        .changed
    {
        return Err(format!("Navigation {field} probe kept the original value").into());
    }
    copy.archive.strings = strings;
    let edit = Edit::Replace(Donor::from_layer(&copy, at, NAVIGATION)?);
    let reason = match plan_layer_in_project(layer, at, &[edit], vfs, refs, source) {
        Err(reason)
            if reason.ends_with("gCNavigation_PS: structural dependency policy not reviewed") =>
        {
            reason
        }
        Err(reason) => {
            return Err(format!("unexpected Navigation {field} refusal: {reason}").into());
        }
        Ok(_) => {
            return Err(format!("planner accepted an unreviewed Navigation {field} change").into());
        }
    };
    Ok(format!("{source}#{at}: {reason}"))
}

fn collect_probes(
    source: &str,
    layer: &Lrent,
    at: usize,
    state: &State,
    value: &Value,
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<BTreeMap<String, String>> {
    let Value::Array(entries) = value else {
        return Err("expected a Navigation routine list".into());
    };
    let mut renamed = entries.clone();
    let Value::Routine(row) = &mut renamed[0].value else {
        return Err("expected a Navigation routine".into());
    };
    row.name = "NavigationRoutineProbe".into();
    let mut reordered = entries.clone();
    reordered.swap(0, 1);
    let alternate = i64::from(state.index == 0);
    [
        ("index", "CurrentRoutine", Value::Integer(alternate)),
        ("name", "Routines", Value::Array(renamed)),
        ("order", "Routines", Value::Array(reordered)),
    ]
    .into_iter()
    .map(|(label, field, value)| {
        Ok((
            label.into(),
            probe(source, layer, at, field, &value, refs, vfs)?,
        ))
    })
    .collect()
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    directory: &Path,
) -> Result<Report> {
    let mut report = Report::default();
    let mut mounted = BTreeMap::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let object = doc.object(at, NAVIGATION);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let value = |name| {
                object
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .zip(&schema.values)
                    .find(|(p, _)| doc.strings()[p.name.0 as usize] == name)
                    .map(|(_, value)| value)
                    .ok_or("Navigation field missing")
            };
            let list = value("Routines")?;
            let state = authored_state(value("CurrentRoutine")?, list)?;
            state.count(report.authored.entry(doc.kind().into()).or_default());
            let Document::Layer(layer) = doc else {
                continue;
            };
            if report.refusal_samples.is_empty()
                && state.active().is_some()
                && state.routines.len() > 1
                && state.routines[0].name != state.routines[1].name
            {
                report.refusal_samples =
                    collect_probes(source, layer, at, &state, list, refs, vfs)?;
            }
            let id = layer.entities()[at].id;
            mounted.insert((source.to_ascii_lowercase(), at), (id, state));
        }
    }
    if report.refusal_samples.len() != 3 {
        return Err("missing mounted Navigation replacement probes".into());
    }
    report.saves = visit_saved_navigation(directory, |_, record, set, row: &mut SavedReport| {
        let state = saved_state(set)?;
        state.count(&mut row.navigation);
        if let Some(node) = saved_owner(record, refs, &mut row.mounted_comparisons) {
            if let Some((id, authored)) = mounted.get(&(node.document.clone(), node.entity)) {
                if *id != record.id {
                    bump(&mut row.mounted_comparisons, "owner ID metadata differs");
                }
                compare(
                    authored,
                    &state,
                    format!("{}#{}", node.document, node.entity),
                    record.id,
                    row,
                );
            } else {
                bump(
                    &mut row.mounted_comparisons,
                    "owner without authored Navigation",
                );
            }
        }
        Ok(())
    })?;
    Ok(report)
}

pub(super) fn saved_owner<'a>(
    record: &EntityRecord<'_>,
    refs: &'a Index,
    counts: &mut Counts,
) -> Option<&'a Node> {
    if !record.native_savegame_entity {
        bump(counts, "spawned record");
        return None;
    }
    let key = Key {
        namespace: Namespace::Entity,
        guid: record.id.guid,
    };
    match refs.resolve(key) {
        Resolution::Unique(node) => Some(node),
        Resolution::Missing => {
            bump(counts, "missing owner");
            None
        }
        Resolution::Ambiguous(_) => {
            bump(counts, "ambiguous owner");
            None
        }
    }
}

pub(super) fn visit_saved_navigation<T: Default>(
    directory: &Path,
    mut visit: impl FnMut(&str, &EntityRecord<'_>, &SavedSet<'_>, &mut T) -> Result<()>,
) -> Result<BTreeMap<String, T>> {
    visit_saved_entities(directory, |world, record, payload, row| {
        if let Some(payload) = payload {
            for set in payload.sets.iter().filter(|set| set.type_id == 5) {
                visit(world, record, set, row)?;
            }
        }
        Ok(())
    })
}

pub(super) fn visit_saved_entities<T: Default>(
    directory: &Path,
    mut visit: impl FnMut(&str, &EntityRecord<'_>, Option<&EntityPayload<'_>>, &mut T) -> Result<()>,
) -> Result<BTreeMap<String, T>> {
    let mut paths: Vec<PathBuf> = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    paths.retain(|path| {
        path.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("save"))
    });
    paths.sort();
    if paths.is_empty() {
        return Err("no saves in the selected directory".into());
    }
    let mut rows = BTreeMap::new();
    for path in paths {
        let bytes = fs::read(&path)?;
        let save = SaveGame::read(&bytes)?;
        let mut row = T::default();
        for layer in save.layers() {
            for record in save
                .entity_records(&layer.filename)?
                .ok_or("missing saved layer")?
            {
                let payload = record.decode_payload()?;
                visit(
                    &save.metadata().world_name,
                    &record,
                    payload.as_ref(),
                    &mut row,
                )?;
            }
        }
        if bytes != fs::read(&path)? {
            return Err(format!("save changed while reading: {}", path.display()).into());
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("invalid saved filename")?;
        rows.insert(name.into(), row);
    }
    Ok(rows)
}
