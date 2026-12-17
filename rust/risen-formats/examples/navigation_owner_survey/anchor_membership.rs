//! Inspect authored direct-child candidates and compare their compiled area rows.
use super::{Counts, bump, cache_world};
use crate::census::Document;
use risen_formats::{
    archive::Archive,
    lrent::PropertyId,
    property_sets::{Edit, navigation::check_navigation_schema, plan_layer_in_project},
    references::{Index, Key, Location, Namespace, Resolution},
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const ANCHOR: &str = "gCAnchor_PS";
const INTERACTION: &str = "gCInteraction_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(PartialEq, Eq)]
pub(super) enum Detail {
    Membership,
    Values,
    Type,
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    owners: Vec<Owner>,
    refusal_samples: BTreeMap<String, Refusals>,
    caches: BTreeMap<String, Cache>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    value_refusals: BTreeMap<&'static str, ValueRefusal>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor_type: Option<TypeReport>,
}

#[derive(Default, Serialize)]
struct TypeReport {
    routine_points: Vec<RoutinePoint>,
    refusals: BTreeMap<u32, ValueRefusal>,
}

#[derive(Serialize)]
struct RoutinePoint {
    source: Location,
    source_worlds: Vec<String>,
    anchor: String,
    anchor_type: u32,
    anchor_worlds: Vec<String>,
    target: usize,
    target_guid: String,
    target_is_interaction: bool,
    target_metadata: u32,
    proxy_metadata: u32,
    resolution: &'static str,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
    anchor_type: u32,
    max_users: i64,
    patrol_index: i64,
    selected_worlds: Vec<String>,
    interactions: Vec<Member>,
    #[serde(skip)]
    id: PropertyId,
}

#[derive(Serialize)]
struct Member {
    entity: usize,
    name: String,
    depth: usize,
    peers: Vec<String>,
    guid: String,
    metadata: u32,
    #[serde(skip)]
    id: PropertyId,
}

#[derive(Serialize)]
struct Refusals {
    owner: String,
    removal: String,
    addition: String,
}

#[derive(Serialize)]
struct ValueRefusal {
    owner: String,
    field: &'static str,
    before: i64,
    proposed: i64,
    reason: String,
}

#[derive(Default, Serialize)]
struct Cache {
    owners_selected: usize,
    interaction_owners: Counts,
    area_rows: Counts,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
    detail: Detail,
) -> Result<Report> {
    let mut report = Report::default();
    if detail == Detail::Type {
        report.anchor_type = Some(TypeReport::default());
    }
    for (source, doc) in docs {
        let selected_worlds = selected_worlds(worlds, source);
        for at in doc.owners() {
            let mut peers = doc.classes(at);
            if !peers.iter().any(|class| class == ANCHOR) {
                continue;
            }
            let object = doc.object(at, ANCHOR);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [
                Value::Enum {
                    value: anchor_type, ..
                },
                Value::Integer(max_users),
                Value::Integer(patrol_index),
            ] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{at} has an unexpected Anchor frame").into());
            };
            let (id, name, interactions) = match doc {
                Document::Layer(layer) => {
                    let context = layer.context().ok_or("an Anchor needs a dynamic context")?;
                    let owner = &context.entities[at];
                    let mut interactions = Vec::new();
                    for member in context.checked_subtree(at)?.into_iter().skip(1) {
                        let mut classes = doc.classes(member);
                        if !classes.iter().any(|class| class == INTERACTION) {
                            continue;
                        }
                        let mut depth = 1;
                        let mut parent = context.parent(member).unwrap();
                        while parent != at
                            && !doc.classes(parent).iter().any(|class| class == ANCHOR)
                        {
                            parent = context.parent(parent).unwrap();
                            depth += 1;
                        }
                        if parent != at {
                            continue;
                        }
                        let entity = &context.entities[member];
                        classes.sort();
                        interactions.push(Member {
                            entity: member,
                            name: doc.strings()[entity.name.0 as usize].clone(),
                            depth,
                            peers: classes,
                            guid: entity.id.text(),
                            metadata: entity.id.extra,
                            id: entity.id,
                        });
                    }
                    (owner.id, owner.name, interactions)
                }
                Document::Template(template) => {
                    let owner = &template.entities[at];
                    (owner.id, owner.name, Vec::new())
                }
            };
            peers.sort();
            let has_direct = interactions.iter().any(|member| member.depth == 1);
            let profile = format!("{}/{}/direct={has_direct}", doc.kind(), peers.join(","));
            if let std::collections::btree_map::Entry::Vacant(entry) =
                report.refusal_samples.entry(profile)
            {
                let donor = doc.donor(at, ANCHOR)?;
                let removal = require_refusal(doc.plan(
                    at,
                    &[Edit::Remove(ANCHOR.into())],
                    vfs,
                    Some((refs, source)),
                ))?;
                let without = doc.without(at, ANCHOR);
                let addition = require_refusal(without.plan(at, &[Edit::Add(donor)], vfs, None))?;
                entry.insert(Refusals {
                    owner: format!("{source}#{at}"),
                    removal,
                    addition,
                });
            }
            let owner = Owner {
                source: source.clone(),
                entity: at,
                name: doc.strings()[name.0 as usize].clone(),
                peers,
                anchor_type: *anchor_type,
                max_users: *max_users,
                patrol_index: *patrol_index,
                selected_worlds: selected_worlds.clone(),
                interactions,
                id,
            };
            if detail == Detail::Values && doc.is_layer() {
                report.check_value_refusals(&owner, doc, refs, vfs)?;
            }
            if let Some(types) = &mut report.anchor_type {
                let namespace = if doc.is_layer() {
                    Namespace::Entity
                } else {
                    Namespace::Template
                };
                types.collect_points(&owner, namespace, refs, worlds);
                types.check_refusal(&owner, doc, refs, vfs)?;
            }
            report.owners.push(owner);
        }
    }
    if detail == Detail::Values && report.value_refusals.len() != 4 {
        return Err(format!(
            "only {} of 4 Anchor value probes found",
            report.value_refusals.len()
        )
        .into());
    }
    if let Some(types) = &report.anchor_type
        && types.refusals.len() != 4
    {
        return Err("expected a replacement probe for each stock AnchorType".into());
    }
    Ok(report)
}

fn selected_worlds(worlds: &BTreeMap<String, BTreeSet<String>>, source: &str) -> Vec<String> {
    worlds
        .get(&source.to_ascii_lowercase())
        .into_iter()
        .flatten()
        .filter(|world| world.ends_with("/selectedtrue"))
        .cloned()
        .collect()
}

impl TypeReport {
    fn collect_points(
        &mut self,
        owner: &Owner,
        namespace: Namespace,
        refs: &Index,
        worlds: &BTreeMap<String, BTreeSet<String>>,
    ) {
        let targets = std::iter::once((
            owner.entity,
            owner.id,
            owner.peers.iter().any(|class| class == INTERACTION),
        ))
        .chain(
            owner
                .interactions
                .iter()
                .filter(|member| member.depth == 1)
                .map(|member| (member.entity, member.id, true)),
        );
        for (entity, id, interaction) in targets {
            for reference in refs.incoming(Key {
                namespace,
                guid: id.guid,
            }) {
                let Some((_, property)) = reference
                    .source
                    .field
                    .split_once("/gCNavigation_PS/properties[")
                else {
                    continue;
                };
                let Some((_, field)) = property.split_once("]:Routines/") else {
                    continue;
                };
                if !field.starts_with('[') {
                    continue;
                }
                let resolution = match refs.resolve(reference.target) {
                    Resolution::Unique(node)
                        if node.document.eq_ignore_ascii_case(&owner.source)
                            && node.entity == entity =>
                    {
                        "unique"
                    }
                    Resolution::Unique(_) => "different owner",
                    Resolution::Missing => "missing",
                    Resolution::Ambiguous(_) => "ambiguous",
                };
                self.routine_points.push(RoutinePoint {
                    source: reference.source.clone(),
                    source_worlds: selected_worlds(worlds, &reference.source.document),
                    anchor: format!("{}#{}", owner.source, owner.entity),
                    anchor_type: owner.anchor_type,
                    anchor_worlds: owner.selected_worlds.clone(),
                    target: entity,
                    target_guid: id.text(),
                    target_is_interaction: interaction,
                    target_metadata: id.extra,
                    proxy_metadata: reference.extra,
                    resolution,
                });
            }
        }
    }

    fn check_refusal(
        &mut self,
        owner: &Owner,
        doc: &Document,
        refs: &Index,
        vfs: &mut GameVfs,
    ) -> Result<()> {
        let proposed = match owner.anchor_type {
            0 => 1,
            1 | 2 | 3 => 0,
            value => return Err(format!("unexpected stock AnchorType {value}").into()),
        };
        if let std::collections::btree_map::Entry::Vacant(entry) =
            self.refusals.entry(owner.anchor_type)
        {
            let value = Value::Enum {
                name: "gEAnchorType".into(),
                value: proposed,
            };
            let reason = probe_replacement(owner, doc, refs, vfs, "AnchorType", &value)?;
            entry.insert(ValueRefusal {
                owner: format!("{}#{}", owner.source, owner.entity),
                field: "AnchorType",
                before: i64::from(owner.anchor_type),
                proposed: i64::from(proposed),
                reason,
            });
        }
        Ok(())
    }
}

fn probe_replacement(
    owner: &Owner,
    doc: &Document,
    refs: &Index,
    vfs: &mut GameVfs,
    field: &str,
    value: &Value,
) -> Result<String> {
    let mut copy = doc.clone();
    let mut strings = copy.strings().to_vec();
    let object = match &mut copy {
        Document::Layer(layer) => layer.context_mut().unwrap().entities[owner.entity]
            .property_sets
            .iter_mut()
            .map(|set| &mut set.object)
            .find(|object| object.class(&strings) == ANCHOR),
        Document::Template(template) => template.entities[owner.entity]
            .sets
            .iter_mut()
            .map(|set| &mut set.object)
            .find(|object| object.class(&strings) == ANCHOR),
    }
    .ok_or("missing Anchor in value probe")?;
    if !object.set_typed(&mut strings, field, value, None)?.changed {
        return Err(format!("{field} probe kept the original value").into());
    }
    match &mut copy {
        Document::Layer(layer) => layer.archive.strings = strings,
        Document::Template(template) => template.archive.strings = strings,
    }
    let edit = Edit::Replace(copy.donor(owner.entity, ANCHOR)?);
    match doc {
        Document::Layer(layer) => require_refusal(plan_layer_in_project(
            layer,
            owner.entity,
            &[edit],
            vfs,
            refs,
            &owner.source,
        )),
        Document::Template(_) => {
            require_refusal(doc.plan(owner.entity, &[edit], vfs, Some((refs, &owner.source))))
        }
    }
}

fn require_refusal(
    plan: risen_formats::property_sets::Result<risen_formats::property_sets::Plan>,
) -> Result<String> {
    match plan {
        Err(reason)
            if reason.ends_with("gCAnchor_PS: structural dependency policy not reviewed") =>
        {
            Ok(reason)
        }
        Err(reason) => Err(format!("unexpected Anchor refusal: {reason}").into()),
        Ok(_) => Err("planner accepted an unreviewed Anchor edit".into()),
    }
}

impl Report {
    fn check_value_refusals(
        &mut self,
        owner: &Owner,
        doc: &Document,
        refs: &Index,
        vfs: &mut GameVfs,
    ) -> Result<()> {
        let slots = owner
            .interactions
            .iter()
            .filter(|member| member.depth == 1)
            .count() as i64;
        let mut probes = Vec::new();
        if owner.max_users == 0 && slots > 1 {
            probes.push(("replace automatic capacity", "MaxUsers", 0, 1));
        }
        if owner.max_users > 0 && owner.max_users < slots {
            probes.push(("clear explicit capacity", "MaxUsers", owner.max_users, 0));
        }
        if owner.anchor_type == 2 && owner.patrol_index == 0 {
            probes.push(("change patrol start", "PatrolIndex", 0, 1));
        }
        if owner.anchor_type == 2 && owner.patrol_index > 0 {
            probes.push((
                "move patrol point to start",
                "PatrolIndex",
                owner.patrol_index,
                0,
            ));
        }
        for (profile, field, before, proposed) in probes {
            let std::collections::btree_map::Entry::Vacant(entry) =
                self.value_refusals.entry(profile)
            else {
                continue;
            };
            let reason =
                probe_replacement(owner, doc, refs, vfs, field, &Value::Integer(proposed))?;
            entry.insert(ValueRefusal {
                owner: format!("{}#{}", owner.source, owner.entity),
                field,
                before,
                proposed,
                reason,
            });
        }
        Ok(())
    }

    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let world = cache_world(path)?;
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let paths = grid
            .geometry()?
            .zone_topology()?
            .circle_clusters()?
            .path_topology()?;
        let bindings = paths.interaction_bindings()?;
        assert_eq!(bindings.reconstructed_graph(), paths.remaining_graph());
        let mut by_guid: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for row in bindings.bindings() {
            if let Some(id) = row.interaction.id {
                by_guid.entry(id.guid).or_default().push(row);
            }
        }
        let mut cache = Cache::default();
        for owner in self
            .owners
            .iter()
            .filter(|owner| owner.selected_worlds.contains(&world))
        {
            cache.owners_selected += 1;
            for member in &owner.interactions {
                let kind = if member.depth == 1 {
                    "direct"
                } else {
                    "nested"
                };
                let rows = by_guid.get(&member.id.guid);
                bump(
                    &mut cache.interaction_owners,
                    format!("{kind}/{} rows", rows.map_or(0, Vec::len)),
                );
                for row in rows.into_iter().flatten() {
                    if row.interaction.id != Some(member.id) {
                        return Err(format!(
                            "{path}: incorrect Interaction property ID for {}",
                            member.guid
                        )
                        .into());
                    }
                    let area = match row.area.id {
                        None => "empty area",
                        Some(id) if id == owner.id => "area is Anchor owner",
                        Some(_) if row.area_is_path() => "different path",
                        Some(_) => "different zone",
                    };
                    bump(&mut cache.area_rows, format!("{kind}/{area}"));
                }
            }
        }
        self.caches.insert(path.to_owned(), cache);
        Ok(())
    }
}
