use super::{Counts, Document, bump};
use risen_formats::{
    property_sets::navigation,
    references::{Index, Key, Namespace, Node, Resolution},
    value::Value,
    xnav::{HelperTestRecord, HelperTestResults},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub(super) struct Report {
    inspected_bytes_after_interaction_bindings: usize,
    remaining_graph_bytes: usize,
    free_points: ClassReport,
    nav_offsets: ClassReport,
}

#[derive(Default, Serialize)]
struct ClassReport {
    rows: usize,
    distinct_ids: usize,
    cached_results: Counts,
    owner_resolutions: Counts,
    authored_results: Counts,
    result_changes: Counts,
    changed_owners: Vec<String>,
    selected_owners_outside_cache: Vec<String>,
}

fn location(node: &Node) -> String {
    format!("{}#{} {}", node.document, node.entity, node.name)
}

pub(super) fn report(
    results: &HelperTestResults<'_>,
    graph_bytes: usize,
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    docs: &[(String, Document)],
) -> Result<Report, Box<dyn std::error::Error>> {
    let selected = |node: &Node| {
        worlds
            .get(&node.document)
            .is_some_and(|memberships| memberships.contains(world))
    };
    let docs: BTreeMap<_, _> = docs
        .iter()
        .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
        .collect();
    let class_report =
        |records: &[HelperTestRecord], class: &str| -> Result<_, Box<dyn std::error::Error>> {
            let mut report = ClassReport {
                rows: records.len(),
                ..ClassReport::default()
            };
            let has_class = |node: &Node| node.classes.iter().any(|name| name == class);
            let mut ids = BTreeSet::new();
            for record in records {
                let cached = record.nav_test_result;
                bump(&mut report.cached_results, cached.to_string());
                let Some(id) = record.entity.id else {
                    bump(&mut report.owner_resolutions, "empty entity proxy");
                    continue;
                };
                ids.insert(id.guid);
                if record.class.is_none() {
                    bump(&mut report.owner_resolutions, "missing class");
                    continue;
                }
                let node = match index.resolve(Key {
                    namespace: Namespace::Entity,
                    guid: id.guid,
                }) {
                    Resolution::Unique(node) if has_class(node) && selected(node) => node,
                    outcome => {
                        let status = match outcome {
                            Resolution::Missing => "missing target",
                            Resolution::Ambiguous(_) => "ambiguous target",
                            Resolution::Unique(node) if !has_class(node) => "wrong class",
                            Resolution::Unique(_) => "owner outside selected world",
                        };
                        bump(&mut report.owner_resolutions, status);
                        continue;
                    }
                };
                bump(&mut report.owner_resolutions, "selected world owner");
                let document = docs[&node.document];
                let object = document.object(node.entity, class);
                let schema = navigation::check_navigation_schema(&object, document.strings())?;
                let value = object
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .zip(schema.values)
                    .find(|(prop, _)| document.strings()[prop.name.0 as usize] == "NavTestResult");
                let Some((
                    _,
                    Value::Enum {
                        value: authored, ..
                    },
                )) = value
                else {
                    return Err(format!("{class} has no reviewed NavTestResult").into());
                };
                bump(&mut report.authored_results, authored.to_string());
                if authored != cached {
                    bump(
                        &mut report.result_changes,
                        format!("{authored} -> {cached}"),
                    );
                    report
                        .changed_owners
                        .push(format!("{}: {authored} -> {cached}", location(node)));
                }
            }
            report.distinct_ids = ids.len();
            report.selected_owners_outside_cache = index
                .nodes()
                .filter(|node| {
                    node.key.namespace == Namespace::Entity
                        && selected(node)
                        && has_class(node)
                        && !ids.contains(&node.key.guid)
                })
                .map(location)
                .collect();
            report.selected_owners_outside_cache.sort();
            Ok(report)
        };
    Ok(Report {
        inspected_bytes_after_interaction_bindings: graph_bytes - results.remaining_graph().len(),
        remaining_graph_bytes: results.remaining_graph().len(),
        free_points: class_report(results.free_points(), "gCAIHelper_FreePoint_PS")?,
        nav_offsets: class_report(results.nav_offsets(), "gCNavOffset_PS")?,
    })
}
