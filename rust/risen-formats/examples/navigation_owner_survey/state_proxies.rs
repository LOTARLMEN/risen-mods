//! Compare persistent Navigation proxy values and mounted target roles.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe, saved_owner, visit_saved_navigation},
};
use crate::census::Document;
use risen_formats::{
    bin_io::Reader,
    lrent::PropertyId,
    property_sets::navigation::check_navigation_schema,
    references::{Index, Key, Namespace, Resolution},
    savegame::{SavedReferenceKind, SavedSet},
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const FIELDS: [&str; 4] = [
    "CurrentDestinationPointProxy",
    "CurrentZoneEntityProxy",
    "LastZoneEntityProxy",
    "LastUseableNavigationZoneProxy",
];
const SAVED_FIELDS: [&str; 4] = [
    "navigation/field_70",
    "navigation/field_80",
    "navigation/field_90",
    "navigation/field_b0",
];
const PATH_FLAG: &str = "LastUseableNavigationZoneIsPath";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Worlds = BTreeMap<String, BTreeSet<String>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Census>,
    saves: BTreeMap<String, Saved>,
    refusal_samples: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct Census {
    sets: usize,
    fields: BTreeMap<&'static str, Counts>,
    unresolved_ids: BTreeMap<&'static str, Counts>,
    last_area_kind: Counts,
}

#[derive(Default, Serialize)]
struct Saved {
    state: Census,
    owners: Counts,
    compared: BTreeMap<&'static str, Counts>,
}

pub(super) struct State {
    proxies: [Option<PropertyId>; 4],
    last_is_path: bool,
    pub(super) last_position: [f32; 3],
}

fn target_key(id: PropertyId) -> Key {
    Key {
        namespace: Namespace::Entity,
        guid: id.guid,
    }
}

fn role(id: Option<PropertyId>, index: &Index) -> &'static str {
    let Some(id) = id else { return "absent" };
    if id.guid == [0; 16] {
        return "present zero GUID";
    }
    let node = match index.resolve(target_key(id)) {
        Resolution::Unique(node) => node,
        Resolution::Missing => return "missing",
        Resolution::Ambiguous(_) => return "ambiguous",
    };
    let has = |class| node.classes.iter().any(|name| name == class);
    if has("gCNavPath_PS") {
        "path"
    } else if has("gCNavZone_PS") {
        "zone"
    } else if has("gCAIHelper_FreePoint_PS") {
        "free point"
    } else if has("gCInteraction_PS") {
        "interaction"
    } else {
        "other entity"
    }
}

impl Census {
    fn count(&mut self, state: &State, refs: &Index) {
        self.sets += 1;
        for (field, id) in FIELDS.into_iter().zip(state.proxies) {
            let kind = role(id, refs);
            bump(self.fields.entry(field).or_default(), kind);
            if kind == "missing"
                && let Some(id) = id
            {
                bump(
                    self.unresolved_ids.entry(field).or_default(),
                    format!("{}/{}", id.text(), id.extra),
                );
            }
        }
        bump(&mut self.last_area_kind, state.last_role(refs));
    }
}

impl State {
    pub(super) fn last_role(&self, refs: &Index) -> String {
        let expected = if self.last_is_path { "path" } else { "zone" };
        format!("flag {expected}/{}", role(self.proxies[3], refs))
    }
}

pub(super) fn authored_state(doc: &Document, at: usize) -> Result<State> {
    let object = doc.object(at, NAVIGATION);
    let schema = check_navigation_schema(&object, doc.strings())?;
    let list = &object
        .body
        .as_ref()
        .ok_or("Navigation body missing")?
        .props
        .list;
    let value = |name| {
        list.iter()
            .zip(&schema.values)
            .find(|(p, _)| doc.strings()[p.name.0 as usize] == name)
            .map(|(_, value)| value)
            .ok_or("Navigation state field missing")
    };
    let mut proxies = [None; 4];
    for (field, proxy) in FIELDS.into_iter().zip(&mut proxies) {
        let Value::EntityProxy(id) = value(field)? else {
            return Err(format!("unexpected authored value for {field}").into());
        };
        *proxy = *id;
    }
    let Value::Bool(last_is_path) = value(PATH_FLAG)? else {
        return Err("unexpected authored last area path flag".into());
    };
    let Value::Vector3(last_position) = value("LastUseableNavigationPosition")? else {
        return Err("unexpected authored last usable position".into());
    };
    Ok(State {
        proxies,
        last_is_path: *last_is_path,
        last_position: *last_position,
    })
}

pub(super) fn saved_state(set: &SavedSet<'_>) -> Result<State> {
    let scan = set.references()?;
    let mut proxies = [None; 4];
    let origin = set.range().start + 7;
    let mut flag = None;
    for (field, proxy) in SAVED_FIELDS.into_iter().zip(&mut proxies) {
        let saved = scan
            .references
            .iter()
            .find(|r| r.field == field)
            .ok_or("Navigation save proxy missing")?;
        if saved.kind != SavedReferenceKind::Entity {
            return Err(format!("unexpected saved value for {field}").into());
        }
        if let Some(extra) = saved.extra {
            let start = saved.range.start - origin + 3;
            let guid = set
                .payload
                .get(start..start + 16)
                .ok_or("saved Navigation proxy GUID is truncated")?
                .try_into()?;
            *proxy = Some(PropertyId { guid, extra });
        }
        if field == SAVED_FIELDS[3] {
            flag = set.payload.get(saved.range.end - origin).copied();
        }
    }
    let last_is_path = match flag {
        Some(0) => false,
        Some(1) => true,
        _ => return Err("missing or invalid saved Navigation last area path flag".into()),
    };
    let position = scan
        .opaque_ranges
        .iter()
        .find(|range| range.field == "navigation/vector_a0" && range.range.len() == 12)
        .ok_or("saved Navigation last usable position is missing")?;
    let bytes = &set.payload[position.range.start - origin..position.range.end - origin];
    Ok(State {
        proxies,
        last_is_path,
        last_position: Reader::new(bytes).f32s()?,
    })
}

fn compare(before: &State, after: &State, counts: &mut BTreeMap<&'static str, Counts>) {
    for ((field, from), to) in FIELDS.into_iter().zip(before.proxies).zip(after.proxies) {
        let status = match (from, to) {
            _ if from == to => "same value",
            (None, Some(to)) if to.guid == [0; 16] => "stored zero GUID",
            (None, Some(_)) => "populated",
            (Some(_), None) => "cleared",
            (Some(from), Some(to)) if from.guid == to.guid => "changed ID metadata",
            _ => "different GUID",
        };
        bump(counts.entry(field).or_default(), status);
    }
    bump(
        counts.entry(PATH_FLAG).or_default(),
        if before.last_is_path == after.last_is_path {
            "same value"
        } else {
            "different value"
        },
    );
}

fn find_target(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &Worlds,
    selected: &BTreeSet<String>,
    class: &str,
) -> Option<PropertyId> {
    for (source, doc) in docs {
        let Document::Layer(layer) = doc else {
            continue;
        };
        if !worlds
            .get(&source.to_ascii_lowercase())
            .is_some_and(|worlds| {
                worlds
                    .intersection(selected)
                    .any(|world| world.ends_with("/selectedtrue"))
            })
        {
            continue;
        }
        for at in doc.owners() {
            let id = layer.entities()[at].id;
            if doc.classes(at).iter().any(|name| name == class)
                && matches!(refs.resolve(target_key(id)), Resolution::Unique(_))
            {
                return Some(id);
            }
        }
    }
    None
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &Worlds,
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
            let state = authored_state(doc, at)?;
            report
                .authored
                .entry(doc.kind().into())
                .or_default()
                .count(&state, refs);
            let Document::Layer(layer) = doc else {
                continue;
            };
            let source_key = source.to_ascii_lowercase();
            if report.refusal_samples.is_empty()
                && let Some(selected) = worlds.get(&source_key)
                && let Some(point) = find_target(docs, refs, worlds, selected, "gCInteraction_PS")
                && let Some(zone) = find_target(docs, refs, worlds, selected, "gCNavZone_PS")
            {
                for ((field, previous), id) in FIELDS
                    .into_iter()
                    .zip(state.proxies)
                    .zip([point, zone, zone, zone])
                {
                    let proposed = (previous != Some(id)).then_some(id);
                    let refusal = probe(
                        source,
                        layer,
                        at,
                        field,
                        &Value::EntityProxy(proposed),
                        refs,
                        vfs,
                    )?;
                    report.refusal_samples.insert(field.into(), refusal);
                }
                let refusal = probe(
                    source,
                    layer,
                    at,
                    PATH_FLAG,
                    &Value::Bool(!state.last_is_path),
                    refs,
                    vfs,
                )?;
                report.refusal_samples.insert(PATH_FLAG.into(), refusal);
            }
            mounted.insert((source_key, at), state);
        }
    }
    if report.refusal_samples.len() != 5 {
        return Err("missing mounted Navigation state replacement probes".into());
    }
    report.saves = visit_saved_navigation(directory, |_, record, set, row: &mut Saved| {
        let state = saved_state(set)?;
        row.state.count(&state, refs);
        if let Some(node) = saved_owner(record, refs, &mut row.owners) {
            if let Some(before) = mounted.get(&(node.document.clone(), node.entity)) {
                bump(&mut row.owners, "matched owners");
                compare(before, &state, &mut row.compared);
            } else {
                bump(&mut row.owners, "owner without authored Navigation");
            }
        }
        Ok(())
    })?;
    Ok(report)
}
