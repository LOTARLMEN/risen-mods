use super::{Counts, bump};
use risen_formats::{
    lrent::{EntityProxy, PropertyId},
    references::{Index, Key, Namespace, Node, Resolution},
    xnav::{Grid, InteractionBindings, PathTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const INTERACTION: &str = "gCInteraction_PS";

#[derive(Default, Serialize)]
pub(super) struct Report {
    inspected_bytes_after_path_topology: usize,
    remaining_graph_bytes: usize,
    rows: usize,
    row_shapes: Counts,
    owner_resolutions: Counts,
    resolved_owners_with_writer_exclusions: usize,
    area_resolutions: Counts,
    area_grid_membership: Counts,
    distinct_owners: usize,
    row_counts_per_owner: Counts,
    rows_changing_previous_binding: usize,
    longest_identical_run: usize,
    longest_run_ending_at_row: usize,
    final_bindings: Counts,
    selected_owners_outside_cache: Counts,
    final_empty_area_owners: Vec<String>,
}

fn eligible(node: &Node) -> bool {
    !node
        .classes
        .iter()
        .any(|class| matches!(class.as_str(), "gCNavigation_PS" | "gCItem_PS"))
}

fn resolve<'a>(
    index: &'a Index,
    proxy: &EntityProxy,
    class: Option<&str>,
    selected: &impl Fn(&Node) -> bool,
) -> (&'static str, Option<&'a Node>) {
    let Some(id) = proxy.id else {
        return ("empty entity proxy", None);
    };
    let Some(class) = class else {
        return ("missing class", None);
    };
    match index.resolve(Key {
        namespace: Namespace::Entity,
        guid: id.guid,
    }) {
        Resolution::Missing => ("missing target", None),
        Resolution::Ambiguous(_) => ("ambiguous target", None),
        Resolution::Unique(node) if !node.classes.iter().any(|candidate| candidate == class) => {
            ("wrong class", None)
        }
        Resolution::Unique(node) if selected(node) => ("selected world owner", Some(node)),
        Resolution::Unique(_) => ("owner outside selected world", None),
    }
}

pub(super) fn report(
    bindings: &InteractionBindings<'_>,
    paths: &PathTopology<'_>,
    grid: &Grid<'_>,
    strings: &[String],
    index: &Index,
    world: &str,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Report {
    let selected = |node: &Node| {
        worlds
            .get(&node.document)
            .is_some_and(|memberships| memberships.contains(world))
    };
    let cells = grid.columns().iter().flatten();
    let grid_zones: BTreeSet<_> = cells
        .clone()
        .flat_map(|cell| &cell.zones)
        .filter_map(|proxy| proxy.id.map(|id| id.guid))
        .collect();
    let grid_paths: BTreeSet<_> = cells
        .flat_map(|cell| &cell.paths)
        .filter_map(|proxy| proxy.id.map(|id| id.guid))
        .collect();
    let mut report = Report {
        inspected_bytes_after_path_topology: paths.remaining_graph().len()
            - bindings.remaining_graph().len(),
        remaining_graph_bytes: bindings.remaining_graph().len(),
        rows: bindings.bindings().len(),
        ..Report::default()
    };
    let mut owner_rows = BTreeMap::<_, usize>::new();
    let mut previous_row = None;
    let mut run = 0;
    let mut cached_bindings = BTreeMap::<[u8; 16], (Option<&str>, Option<PropertyId>)>::new();
    let mut final_bindings = BTreeMap::new();
    for (at, binding) in bindings.bindings().iter().enumerate() {
        let owner_class = binding
            .interaction_class
            .map(|r| strings[r.0 as usize].as_str());
        let target_class = binding.area_class.map(|r| strings[r.0 as usize].as_str());
        let row = (
            owner_class,
            binding.interaction.id,
            target_class,
            binding.area.id,
        );
        run = if previous_row == Some(row) {
            run + 1
        } else {
            1
        };
        previous_row = Some(row);
        if run > report.longest_identical_run {
            report.longest_identical_run = run;
            report.longest_run_ending_at_row = at;
        }
        bump(
            &mut report.row_shapes,
            format!(
                "{}/{}:{}-{}",
                owner_class.unwrap_or("empty"),
                target_class.unwrap_or("empty"),
                binding.interaction.id.is_some(),
                binding.area.id.is_some()
            ),
        );
        if let Some(id) = binding.interaction.id {
            *owner_rows.entry(id.guid).or_default() += 1;
            let target = (target_class, binding.area.id);
            if cached_bindings
                .insert(id.guid, target)
                .is_some_and(|old| old != target)
            {
                report.rows_changing_previous_binding += 1;
            }
        }
        let (owner_status, owner) = resolve(index, &binding.interaction, owner_class, &selected);
        bump(&mut report.owner_resolutions, owner_status);
        let (area_status, area) = resolve(index, &binding.area, target_class, &selected);
        bump(&mut report.area_resolutions, area_status);
        if let (Some(class), Some(id)) = (target_class, binding.area.id) {
            let ids = if binding.area_is_path() {
                &grid_paths
            } else {
                &grid_zones
            };
            let status = if ids.contains(&id.guid) {
                "in grid"
            } else {
                "outside grid"
            };
            bump(
                &mut report.area_grid_membership,
                format!("{class}/{status}"),
            );
        }
        if let Some(owner) = owner {
            report.resolved_owners_with_writer_exclusions += usize::from(!eligible(owner));
            final_bindings.insert(owner.key.guid, (owner, target_class, binding.area.id, area));
        }
    }
    report.distinct_owners = owner_rows.len();
    for rows in owner_rows.values() {
        bump(&mut report.row_counts_per_owner, rows.to_string());
    }
    for (owner, class, id, area) in final_bindings.into_values() {
        let kind = match (class, id, area) {
            (Some(class), Some(_), Some(_)) => class,
            (Some("gCNavPath_PS"), None, _) => "empty area, path flag set",
            (_, None, _) => "empty area, path flag unset",
            _ => "area unavailable in selected world with cached class",
        };
        bump(&mut report.final_bindings, kind);
        if id.is_none() {
            report.final_empty_area_owners.push(format!(
                "{}#{} {}",
                owner.document, owner.entity, owner.name
            ));
        }
    }
    report.final_empty_area_owners.sort();
    for owner in index.nodes().filter(|node| {
        selected(node)
            && node.key.namespace == Namespace::Entity
            && node.classes.iter().any(|class| class == INTERACTION)
            && !owner_rows.contains_key(&node.key.guid)
    }) {
        let status = if eligible(owner) {
            "eligible"
        } else {
            "writer exclusion"
        };
        bump(&mut report.selected_owners_outside_cache, status);
    }
    report
}
