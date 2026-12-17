//! Mounted observations and reversible, in-memory checks for NavPath's target flag.
use super::{Counts, bump};
use crate::census::Document;
use risen_formats::{
    archive::Archive,
    lrent::{Lrent, PropertyId},
    property_sets::navigation::check_navigation_schema,
    references::{Index, Key, Namespace, TemplateChainEnd},
    tple::Tple,
    value::Value,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNavPath_PS";
const FLAG: &str = "OnlyPlayerAsTarget";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    owners: Counts,
    changed_documents: usize,
    reversed_flag_bytes: usize,
    restricted_owners: Vec<Owner>,
    historical_owners: Vec<Owner>,
    caches: BTreeMap<String, Cache>,
    #[serde(skip)]
    layer_paths: BTreeMap<[u8; 16], (PropertyId, &'static str)>,
}

#[derive(Serialize)]
struct Owner {
    source: String,
    entity: usize,
    name: String,
    peers: Vec<String>,
    selected_worlds: Vec<String>,
    terminal_template: Option<String>,
}

#[derive(Serialize)]
struct Cache {
    grid: Counts,
    topology: Counts,
    graph: Counts,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        let mut edits = Vec::new();
        for entity in doc.owners() {
            let mut peers = doc.classes(entity);
            let Some(set) = peers.iter().position(|name| name == CLASS) else {
                continue;
            };
            if peers.iter().skip(set + 1).any(|name| name == CLASS) {
                return Err(format!("{source}#{entity} has multiple NavPath sets").into());
            }
            let object = doc.object(entity, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let fields = &object.body.as_ref().unwrap().props.list;
            let field = fields
                .iter()
                .position(|p| doc.strings()[p.name.0 as usize] == FLAG);
            let state = match (schema.wire_version, field) {
                (42, None) => "v42 absent",
                (43, Some(field)) => {
                    let Value::Bool(value) = schema.values[field] else {
                        return Err(format!("{source}#{entity} has a non-boolean flag").into());
                    };
                    edits.push(Toggle {
                        entity,
                        set,
                        field,
                        old: value,
                    });
                    if value { "v43 true" } else { "v43 false" }
                }
                _ => return Err(format!("{source}#{entity} has an unexpected flag frame").into()),
            };
            bump(&mut report.owners, format!("{}/{state}", doc.kind()));
            let (id, name, namespace) = match doc {
                Document::Layer(l) => {
                    let owner = &l.entities()[entity];
                    if report
                        .layer_paths
                        .insert(owner.id.guid, (owner.id, state))
                        .is_some()
                    {
                        return Err(
                            format!("{source}#{entity} has a duplicate layer path GUID").into()
                        );
                    }
                    (owner.id, owner.name, Namespace::Entity)
                }
                Document::Template(t) => {
                    let owner = &t.entities[entity];
                    (owner.id, owner.name, Namespace::Template)
                }
            };
            if state != "v43 false" {
                peers.sort();
                let chain = refs.authored_template_chain(Key {
                    namespace,
                    guid: id.guid,
                })?;
                let terminal_template = match chain.end {
                    TemplateChainEnd::Direct(node) => Some(node.document),
                    _ => None,
                };
                let owner = Owner {
                    source: source.clone(),
                    entity,
                    name: doc.strings()[name.0 as usize].clone(),
                    peers,
                    selected_worlds: worlds
                        .get(&source.to_ascii_lowercase())
                        .into_iter()
                        .flatten()
                        .filter(|world| world.ends_with("/selectedtrue"))
                        .cloned()
                        .collect(),
                    terminal_template,
                };
                if field.is_some() {
                    report.restricted_owners.push(owner);
                } else {
                    report.historical_owners.push(owner);
                }
            }
        }
        if !edits.is_empty() {
            verify_toggles(source, doc, &edits)?;
            report.changed_documents += 1;
            report.reversed_flag_bytes += edits.len();
        }
    }
    Ok(report)
}

struct Toggle {
    entity: usize,
    set: usize,
    field: usize,
    old: bool,
}

fn toggle(doc: &mut Document, edits: &[Toggle], reverse: bool) -> Result<()> {
    let mut strings = doc.strings().to_vec();
    for &Toggle {
        entity,
        set,
        field,
        old,
    } in edits
    {
        let object = match doc {
            Document::Layer(l) => {
                &mut l.context_mut().unwrap().entities[entity].property_sets[set].object
            }
            Document::Template(t) => &mut t.entities[entity].sets[set].object,
        };
        let property = &mut object.body.as_mut().unwrap().props.list[field];
        let before = old ^ reverse;
        if property.typed(&strings)? != Value::Bool(before) {
            return Err("NavPath flag did not round-trip".into());
        }
        property.set_typed(&mut strings, &Value::Bool(!before), None)?;
    }
    if strings != doc.strings() {
        return Err("NavPath flag toggle changed the string table".into());
    }
    Ok(())
}

fn verify_toggles(source: &str, doc: &Document, edits: &[Toggle]) -> Result<()> {
    let before = doc.bytes();
    let mut changed = doc.clone();
    toggle(&mut changed, edits, false)?;
    let after = changed.bytes();
    let mut differences = 0;
    for (&a, &b) in before.iter().zip(&after) {
        if a != b {
            if a ^ b != 1 || a > 1 || b > 1 {
                return Err(format!("{source} changed outside boolean bytes").into());
            }
            differences += 1;
        }
    }
    if before.len() != after.len() || differences != edits.len() {
        return Err(format!("{source} changed length or unexpected number of bytes").into());
    }
    let mut reopened = match doc {
        Document::Layer(_) => Document::Layer(Lrent::read(&after)?),
        Document::Template(_) => Document::Template(Tple::read(&after)?),
    };
    toggle(&mut reopened, edits, true)?;
    if reopened.bytes() != before {
        return Err(format!("{source} did not reverse exactly").into());
    }
    Ok(())
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let topology = grid
            .geometry()?
            .zone_topology()?
            .circle_clusters()?
            .path_topology()?;
        let helpers = topology.interaction_bindings()?.helper_test_results()?;
        let graph = helpers.area_graph()?;
        if archive.write() != bytes
            || !graph.remaining_graph().is_empty()
            || graph.reconstructed_graph() != helpers.remaining_graph()
        {
            return Err(format!("{path} does not round-trip exactly").into());
        }
        let grid_paths = grid
            .columns()
            .iter()
            .flatten()
            .flat_map(|cell| &cell.paths)
            .map(|p| p.id);
        let topology_paths = topology.paths().iter().map(|row| row.entity.id);
        let graph_paths = graph
            .areas()
            .iter()
            .filter(|area| area.is_path)
            .map(|area| area.entity.id);
        let tally = |ids: Vec<Option<PropertyId>>| -> Result<_> {
            let mut seen = BTreeSet::new();
            let mut counts = Counts::new();
            for id in ids {
                let id = id.ok_or("empty path property ID")?;
                let Some(&(mounted, state)) = self.layer_paths.get(&id.guid) else {
                    return Err(format!("{path} refers to a missing mounted path").into());
                };
                if mounted != id {
                    return Err(format!("{path} has a different path property ID").into());
                }
                if seen.insert(id.guid) {
                    bump(&mut counts, state);
                }
            }
            Ok((seen, counts))
        };
        let (grid_ids, grid) = tally(grid_paths.collect())?;
        let (topology_ids, topology) = tally(topology_paths.collect())?;
        let (graph_ids, graph) = tally(graph_paths.collect())?;
        if grid_ids != topology_ids || grid_ids != graph_ids {
            return Err(format!("{path} has different grid, topology and graph path sets").into());
        }
        self.caches.insert(
            path.into(),
            Cache {
                grid,
                topology,
                graph,
            },
        );
        Ok(())
    }
}
