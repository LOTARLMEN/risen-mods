//! Compare FreePoint results with their same-owner compiled Interaction bindings.
use super::{Counts, Document, bump, circle_obstacles::probe};
use risen_formats::{
    archive::Archive,
    lrent::PropertyId,
    property_sets::{Edit, navigation::check_navigation_schema, plan_layer_in_project},
    references::{Index, Key, Namespace},
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCAIHelper_FreePoint_PS";
const FIELD: &str = "NavTestResult";
const INTERACTION: &str = "gCInteraction_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_results: BTreeMap<String, Counts>,
    incoming_references: BTreeMap<String, Counts>,
    refusals: BTreeMap<String, String>,
    caches: BTreeMap<String, Cached>,
    #[serde(skip)]
    layer_points: BTreeMap<[u8; 16], Point>,
}

struct Point {
    id: PropertyId,
    result: u32,
    has_interaction: bool,
}

#[derive(Default, Serialize)]
struct Cached {
    result_and_area: BTreeMap<u32, Counts>,
    result_changes: Counts,
    interaction_rows: usize,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    let mut donor = None;
    let mut addition_sites = BTreeMap::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            let classes = doc.classes(at);
            let has_interaction = classes.iter().any(|class| class == INTERACTION);
            if !classes.iter().any(|class| class == CLASS) {
                if has_interaction {
                    addition_sites
                        .entry(doc.kind())
                        .or_insert((source, doc, at));
                }
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [Value::Enum { name, value }] = schema.values.as_slice() else {
                return Err(format!("{source}#{at}: unexpected FreePoint result frame").into());
            };
            bump(
                report
                    .authored_results
                    .entry(doc.kind().into())
                    .or_default(),
                value.to_string(),
            );
            if let Document::Layer(layer) = doc {
                let id = layer.entities()[at].id;
                let key = Key {
                    namespace: Namespace::Entity,
                    guid: id.guid,
                };
                let references = report
                    .incoming_references
                    .entry(doc.kind().into())
                    .or_default();
                for reference in refs.incoming(key) {
                    bump(references, reference.source.field.clone());
                }
                if report
                    .layer_points
                    .insert(
                        id.guid,
                        Point {
                            id,
                            result: *value,
                            has_interaction,
                        },
                    )
                    .is_some()
                {
                    return Err(format!("{source}#{at}: duplicate FreePoint ID").into());
                }
            }
            let peer = if has_interaction {
                "Interaction"
            } else {
                "no Interaction"
            };
            let profile = format!("{}/{peer}", doc.kind());
            let replacement = format!("{profile}/replace result");
            if let std::collections::btree_map::Entry::Vacant(entry) =
                report.refusals.entry(replacement)
            {
                let changed = Value::Enum {
                    name: name.clone(),
                    value: if *value == 12 { 0 } else { 12 },
                };
                entry.insert(probe(
                    source,
                    doc,
                    at,
                    CLASS,
                    &[(FIELD, changed)],
                    refs,
                    vfs,
                )?);
            }
            let removal = format!("{profile}/remove set");
            if let std::collections::btree_map::Entry::Vacant(entry) =
                report.refusals.entry(removal)
            {
                entry.insert(require_refusal(
                    source,
                    doc,
                    at,
                    Edit::Remove(CLASS.into()),
                    refs,
                    vfs,
                )?);
            }
            if donor.is_none() {
                donor = Some(doc.donor(at, CLASS)?);
            }
        }
    }
    let donor = donor.ok_or("no mounted FreePoint donor")?;
    for (kind, (source, doc, at)) in addition_sites {
        let reason = require_refusal(source, doc, at, Edit::Add(donor.clone()), refs, vfs)?;
        report
            .refusals
            .insert(format!("{kind}/Interaction/add set"), reason);
    }
    Ok(report)
}

fn require_refusal(
    source: &str,
    doc: &Document,
    at: usize,
    edit: Edit,
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<String> {
    let plan = match doc {
        Document::Layer(layer) => plan_layer_in_project(layer, at, &[edit], vfs, refs, source),
        Document::Template(_) => doc.plan(at, &[edit], vfs, Some((refs, source))),
    };
    let expected = format!("{CLASS}: structural dependency policy not reviewed");
    match plan {
        Err(reason) if reason.ends_with(&expected) => Ok(format!("{source}#{at}: {reason}")),
        Err(reason) => Err(format!("unexpected FreePoint presence refusal: {reason}").into()),
        Ok(_) => Err("planner accepted an unreviewed FreePoint presence change".into()),
    }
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
        let bindings = topology.interaction_bindings()?;
        let helpers = bindings.helper_test_results()?;
        if bindings.reconstructed_graph() != topology.remaining_graph()
            || helpers.reconstructed_graph() != bindings.remaining_graph()
        {
            return Err(
                format!("{path}: FreePoint or Interaction records do not round-trip").into(),
            );
        }
        let mut final_areas = BTreeMap::new();
        let mut report = Cached::default();
        for row in bindings.bindings() {
            let Some(id) = row.interaction.id else {
                continue;
            };
            if let Some(point) = self.layer_points.get(&id.guid) {
                if point.id != id || !point.has_interaction {
                    return Err(format!("{path}: unexpected FreePoint Interaction identity").into());
                }
                let area = match row.area.id {
                    None => "empty area",
                    Some(_) if row.area_is_path() => "path",
                    Some(_) => "zone",
                };
                final_areas.insert(id.guid, area);
                report.interaction_rows += 1;
            }
        }
        let mut seen = BTreeSet::new();
        for row in helpers.free_points() {
            let id = row.entity.id.ok_or("cached FreePoint ID missing")?;
            let point = self
                .layer_points
                .get(&id.guid)
                .ok_or("cached FreePoint owner missing")?;
            if point.id != id || !seen.insert(id.guid) {
                return Err(format!("{path}: mismatched or duplicate FreePoint ID").into());
            }
            let area = final_areas
                .get(&id.guid)
                .copied()
                .unwrap_or(if point.has_interaction {
                    "Interaction has no rows"
                } else {
                    "no Interaction"
                });
            bump(
                report
                    .result_and_area
                    .entry(row.nav_test_result)
                    .or_default(),
                area,
            );
            if point.result != row.nav_test_result {
                bump(
                    &mut report.result_changes,
                    format!("{} -> {}", point.result, row.nav_test_result),
                );
            }
        }
        if final_areas.keys().any(|id| !seen.contains(id)) {
            return Err(format!("{path}: Interaction owner missing its FreePoint result").into());
        }
        self.caches.insert(path.into(), report);
        Ok(())
    }
}
