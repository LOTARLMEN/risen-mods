//! Compare mounted NavHelper link fields, creator values and compiled Interaction rows.
use super::{Counts, bump, cache_world};
use crate::census::Document;
use risen_formats::{
    archive::Archive,
    lrent::PropertyId,
    property_sets::{Edit, navigation::check_navigation_schema, plan_layer_in_project},
    references::{Index, Key, Namespace, Resolution, TemplateChainEnd},
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNavHelper_PS";
const DOOR: &str = "gCDoor_PS";
const INTERACTION: &str = "gCInteraction_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    owners: Vec<Owner>,
    refusal_samples: BTreeMap<&'static str, String>,
    caches: BTreeMap<String, Cache>,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    name: String,
    guid: String,
    metadata: u32,
    peers: Vec<String>,
    selected_worlds: Vec<String>,
    creator: Option<String>,
    first: Link,
    second: Link,
    #[serde(skip)]
    id: Option<PropertyId>,
}

#[derive(Serialize)]
struct Link {
    proxy_version: u16,
    target_guid: Option<String>,
    target_metadata: Option<u32>,
    resolution: &'static str,
    target: Option<Target>,
    matches_creator: Option<bool>,
}

#[derive(Serialize)]
struct Target {
    source: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
    metadata_matches: bool,
    selected_worlds: Vec<String>,
    same_layer: bool,
    child_of_owner: bool,
    world_position: Option<[f32; 3]>,
}

#[derive(Default, Serialize)]
struct Cache {
    owners: Counts,
    interaction_rows: Counts,
    areas_by_owner_guid: BTreeMap<String, Vec<CachedArea>>,
    nav_helper_class_in_strings: bool,
}

#[derive(Serialize)]
struct CachedArea {
    kind: &'static str,
    guid: Option<String>,
    metadata: Option<u32>,
}

fn memberships(worlds: &BTreeMap<String, BTreeSet<String>>, path: &str) -> Vec<String> {
    worlds
        .get(&path.to_ascii_lowercase())
        .into_iter()
        .flatten()
        .filter(|world| world.ends_with("/selectedtrue"))
        .cloned()
        .collect()
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let documents: BTreeMap<_, _> = docs
        .iter()
        .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
        .collect();
    let mut report = Report::default();
    let mut linked_door = None;
    let mut template = None;
    let mut door_without_helper = None;
    for (source, doc) in docs {
        for entity in doc.owners() {
            let mut peers = doc.classes(entity);
            if !peers.iter().any(|peer| peer == CLASS) {
                if doc.is_layer() && peers.iter().any(|peer| peer == DOOR) {
                    door_without_helper.get_or_insert((source, doc, entity));
                }
                continue;
            }
            let (id, name, namespace) = match doc {
                Document::Layer(layer) => {
                    let owner = &layer.entities()[entity];
                    (owner.id, owner.name, Namespace::Entity)
                }
                Document::Template(template) => {
                    let owner = &template.entities[entity];
                    (owner.id, owner.name, Namespace::Template)
                }
            };
            let chain = refs.authored_template_chain(Key {
                namespace,
                guid: id.guid,
            })?;
            let creator = match chain.end {
                TemplateChainEnd::Direct(node) if !chain.links.is_empty() => Some(node),
                TemplateChainEnd::Direct(_) | TemplateChainEnd::NoCreator => None,
                end => {
                    return Err(format!("{source}#{entity} has unresolved creator {end:?}").into());
                }
            };
            let creator_object = creator
                .as_ref()
                .filter(|node| node.classes.iter().any(|class| class == CLASS))
                .map(|node| documents[&node.document].object(node.entity, CLASS));
            let object = doc.object(entity, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [Value::EntityProxy(first), Value::EntityProxy(second)] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{entity} has unexpected NavHelper fields").into());
            };
            let properties = &object.body.as_ref().unwrap().props.list;
            let inspect_link = |field: usize, id: Option<PropertyId>| -> Result<Link> {
                let bytes = &properties[field].value;
                let (resolution, target) = match id.map(|id| {
                    refs.resolve(Key {
                        namespace: Namespace::Entity,
                        guid: id.guid,
                    })
                }) {
                    None => ("empty", None),
                    Some(Resolution::Missing) => ("missing", None),
                    Some(Resolution::Ambiguous(_)) => ("ambiguous", None),
                    Some(Resolution::Unique(node)) => {
                        let target_doc = documents[&node.document];
                        let same_layer =
                            doc.is_layer() && source.eq_ignore_ascii_case(&node.document);
                        let (target_id, parent, world_position) = match target_doc {
                            Document::Layer(layer) => {
                                let target = &layer.entities()[node.entity];
                                let m = &target.world_matrix;
                                (
                                    target.id,
                                    layer.context().unwrap().parent(node.entity),
                                    Some([m[12], m[13], m[14]]),
                                )
                            }
                            Document::Template(template) => {
                                (template.entities[node.entity].id, None, None)
                            }
                        };
                        let mut peers = node.classes.clone();
                        peers.sort();
                        let target = Target {
                            source: node.document.clone(),
                            entity: node.entity,
                            name: node.name.clone(),
                            peers,
                            metadata_matches: id == Some(target_id),
                            selected_worlds: memberships(worlds, &node.document),
                            same_layer,
                            child_of_owner: same_layer && parent == Some(entity),
                            world_position,
                        };
                        ("resolved", Some(target))
                    }
                };
                Ok(Link {
                    proxy_version: u16::from_le_bytes(bytes[..2].try_into()?),
                    target_guid: id.map(|id| id.text()),
                    target_metadata: id.map(|id| id.extra),
                    resolution,
                    target,
                    matches_creator: creator_object.as_ref().map(|object| {
                        object.body.as_ref().unwrap().props.list[field].value == *bytes
                    }),
                })
            };
            let first_link = inspect_link(0, *first)?;
            let second_link = inspect_link(1, *second)?;
            if doc.is_layer()
                && first_link
                    .target
                    .as_ref()
                    .is_some_and(|target| target.same_layer)
            {
                linked_door.get_or_insert((source, doc, entity, first.unwrap()));
            }
            if !doc.is_layer() {
                template.get_or_insert((source, doc, entity));
            }
            peers.sort();
            report.owners.push(Owner {
                source: source.clone(),
                entity,
                name: doc.strings()[name.0 as usize].clone(),
                guid: id.text(),
                metadata: id.extra,
                peers,
                selected_worlds: memberships(worlds, source),
                creator: creator.map(|node| format!("{}#{}", node.document, node.entity)),
                first: first_link,
                second: second_link,
                id: doc.is_layer().then_some(id),
            });
        }
    }
    let (source, doc, entity, marker) =
        linked_door.ok_or("no layer NavHelper with a local marker")?;
    let stock_donor = doc.donor(entity, CLASS)?;
    let Document::Layer(layer) = doc else {
        unreachable!()
    };
    let set = doc
        .classes(entity)
        .iter()
        .position(|class| class == CLASS)
        .unwrap();
    let alternate = |field: usize, value: Option<PropertyId>| -> Result<Edit> {
        let mut donor = layer.clone();
        let mut strings = layer.strings().to_vec();
        let property = &mut donor.context_mut().unwrap().entities[entity].property_sets[set]
            .object
            .body
            .as_mut()
            .unwrap()
            .props
            .list[field];
        let change = property.set_typed(&mut strings, &Value::EntityProxy(value), None)?;
        assert_ne!(change.before_bytes, change.after_bytes);
        assert_eq!(strings, layer.strings());
        Ok(Edit::Replace(
            risen_formats::property_sets::Donor::from_layer(&donor, entity, CLASS)?,
        ))
    };
    for (label, edit) in [
        ("clear first link", alternate(0, None)?),
        ("populate second link", alternate(1, Some(marker))?),
        ("remove layer set", Edit::Remove(CLASS.into())),
    ] {
        require_refusal(plan_layer_in_project(
            layer,
            entity,
            &[edit],
            vfs,
            refs,
            source,
        ))?;
        report
            .refusal_samples
            .insert(label, format!("{source}#{entity}"));
    }
    let (source, doc, entity) = template.ok_or("no NavHelper template")?;
    require_refusal(doc.plan(entity, &[Edit::Remove(CLASS.into())], vfs, None))?;
    report
        .refusal_samples
        .insert("remove template set", format!("{source}#{entity}"));

    let (source, doc, entity) = door_without_helper.ok_or("no layer door without NavHelper")?;
    let Document::Layer(layer) = doc else {
        unreachable!()
    };
    require_refusal(plan_layer_in_project(
        layer,
        entity,
        &[Edit::Add(stock_donor)],
        vfs,
        refs,
        source,
    ))?;
    report
        .refusal_samples
        .insert("add layer set", format!("{source}#{entity}"));
    Ok(report)
}

fn require_refusal(
    plan: risen_formats::property_sets::Result<risen_formats::property_sets::Plan>,
) -> Result<()> {
    match plan {
        Err(reason) if reason == format!("{CLASS}: structural dependency policy not reviewed") => {
            Ok(())
        }
        Err(reason) => Err(format!("unexpected NavHelper refusal: {reason}").into()),
        Ok(_) => Err("unsupported NavHelper edit produced a plan".into()),
    }
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let world = cache_world(path)?;
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let geometry = grid.geometry()?;
        let zones = geometry.zone_topology()?;
        let clusters = zones.circle_clusters()?;
        let paths = clusters.path_topology()?;
        let bindings = paths.interaction_bindings()?;
        assert_eq!(bindings.reconstructed_graph(), paths.remaining_graph());
        let mut cache = Cache {
            nav_helper_class_in_strings: archive.strings.iter().any(|class| class == CLASS),
            ..Cache::default()
        };
        for owner in self
            .owners
            .iter()
            .filter(|owner| owner.selected_worlds.contains(&world))
        {
            let Some(id) = owner.id else { continue };
            let mut areas = Vec::new();
            for row in bindings
                .bindings()
                .iter()
                .filter(|row| row.interaction.id == Some(id))
            {
                let kind = match row.area.id {
                    None => "empty area",
                    Some(_) if row.area_is_path() => "path",
                    Some(_) => "zone",
                };
                bump(&mut cache.interaction_rows, kind);
                areas.push(CachedArea {
                    kind,
                    guid: row.area.id.map(|id| id.text()),
                    metadata: row.area.id.map(|id| id.extra),
                });
            }
            let profile = if owner.peers.iter().any(|class| class == INTERACTION) {
                "with Interaction"
            } else {
                "without Interaction"
            };
            bump(
                &mut cache.owners,
                format!("{profile}/{} exact rows", areas.len()),
            );
            if !areas.is_empty() {
                cache.areas_by_owner_guid.insert(owner.guid.clone(), areas);
            }
        }
        self.caches.insert(path.to_owned(), cache);
        Ok(())
    }
}
