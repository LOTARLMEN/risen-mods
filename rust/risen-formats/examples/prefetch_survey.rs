//! Replay the spatial prefetch decision using mounted snapshots and explicit handles.

#[path = "census/mod.rs"]
mod census;

use risen_formats::{
    bounds::hierarchy::{
        PrefetchInput, PrefetchRegistration, PrefetchUpdate, preview_prefetch_update,
    },
    lrent::DynamicEntity,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
struct Report {
    files: usize,
    layers: usize,
    entities: usize,
    archive_cases: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, Case>,
    samples: Vec<Case>,
    fixtures: Vec<Case>,
}

#[derive(Clone, Serialize)]
struct Case {
    location: String,
    enabled: bool,
    world_node_valid: bool,
    node: [u32; 4],
    cache_in_range: u32,
    view_range: u32,
    default_cache_in_range: u32,
    actions: [Action; 3],
}

#[derive(Clone, Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Action {
    Retain,
    Remove,
    Add {
        sphere: [u32; 4],
        warn: bool,
    },
    Refresh {
        sphere: [u32; 4],
        warn: bool,
        scene: Option<[u32; 4]>,
    },
    Refused {
        error: &'static str,
    },
}

fn inspect(location: String, input: PrefetchInput) -> Case {
    use PrefetchRegistration::{Absent, Registered};
    let actions = [
        Absent,
        Registered {
            has_scene_entry: false,
        },
        Registered {
            has_scene_entry: true,
        },
    ]
    .map(
        |registration| match preview_prefetch_update(input, registration) {
            Ok(PrefetchUpdate::Retain) => Action::Retain,
            Ok(PrefetchUpdate::Remove) => Action::Remove,
            Ok(PrefetchUpdate::Add(prefetch)) => Action::Add {
                sphere: prefetch.sphere.map(f32::to_bits),
                warn: prefetch.warns_below_view_range,
            },
            Ok(PrefetchUpdate::Refresh {
                prefetch,
                scene_sphere,
            }) => Action::Refresh {
                sphere: prefetch.sphere.map(f32::to_bits),
                warn: prefetch.warns_below_view_range,
                scene: scene_sphere.map(|sphere| sphere.map(f32::to_bits)),
            },
            Err(error) => Action::Refused { error },
        },
    );
    Case {
        location,
        enabled: input.enabled,
        world_node_valid: input.world_node_valid,
        node: input.world_node_sphere.map(f32::to_bits),
        cache_in_range: input.cache_in_range.to_bits(),
        view_range: input.view_range.to_bits(),
        default_cache_in_range: input.default_cache_in_range.to_bits(),
        actions,
    }
}

fn archive_input(entity: &DynamicEntity) -> Option<PrefetchInput> {
    let [_, flag @ 0..=1, _] = entity.flags_4000_8000_10000? else {
        return None;
    };
    Some(PrefetchInput {
        enabled: entity.enabled & 1 != 0,
        world_node_valid: flag == 1,
        world_node_sphere: entity.world_sphere,
        cache_in_range: entity.cache_in_range.unwrap_or(0.0),
        view_range: entity.render_alpha_view_range.map_or(0.0, |pair| pair[1]),
        // Constructor value, supplied for each replay. The live admin can change it.
        default_cache_in_range: 10_000.0,
    })
}

fn fixtures() -> Vec<Case> {
    let input = PrefetchInput {
        enabled: true,
        world_node_valid: true,
        world_node_sphere: [3.0, -0.0, 2.0, 1.0],
        cache_in_range: 0.0,
        view_range: 0.0,
        default_cache_in_range: 100.0,
    };
    [
        ("default", input),
        (
            "negative_cache_and_view",
            PrefetchInput {
                cache_in_range: -2.0,
                view_range: -1.0,
                ..input
            },
        ),
        (
            "view_expansion",
            PrefetchInput {
                cache_in_range: -0.0,
                view_range: 7.0,
                ..input
            },
        ),
        (
            "exact_override_and_warning",
            PrefetchInput {
                cache_in_range: 2.0,
                view_range: 7.0,
                ..input
            },
        ),
        (
            "equal_ranges",
            PrefetchInput {
                cache_in_range: 3.0,
                view_range: 3.0,
                ..input
            },
        ),
        (
            "disabled",
            PrefetchInput {
                enabled: false,
                cache_in_range: f32::NAN,
                ..input
            },
        ),
        (
            "invalid_node",
            PrefetchInput {
                world_node_valid: false,
                ..input
            },
        ),
        (
            "nonfinite_range",
            PrefetchInput {
                view_range: f32::INFINITY,
                ..input
            },
        ),
        (
            "nonfinite_scene",
            PrefetchInput {
                cache_in_range: 2.0,
                world_node_sphere: [f32::INFINITY, -0.0, 2.0, 1.0],
                ..input
            },
        ),
        (
            "overflow",
            PrefetchInput {
                world_node_sphere: [f32::MAX, -0.0, 2.0, 1.0],
                default_cache_in_range: f32::MAX,
                ..input
            },
        ),
    ]
    .into_iter()
    .map(|(name, input)| inspect(name.into(), input))
    .collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("prefetch_survey GAME")?;
    let vfs = GameVfs::open(game)?;
    let files = census::documents(&vfs)?;
    let mut report = Report {
        files: files.len(),
        fixtures: fixtures(),
        ..Report::default()
    };
    for (path, document) in &files {
        let census::Document::Layer(layer) = document else {
            continue;
        };
        report.layers += 1;
        for (index, entity) in layer.entities().iter().enumerate() {
            report.entities += 1;
            let Some(input) = archive_input(entity) else {
                *report.archive_cases.entry("missing_flag").or_default() += 1;
                continue;
            };
            let case = inspect(format!("{path}#{index}"), input);
            let kind = match case.actions[0] {
                Action::Retain if !input.enabled => "disabled",
                Action::Retain => "invalid_node",
                Action::Add { warn: true, .. } => "override_warning",
                Action::Add { .. } if input.cache_in_range > 0.0 => "override",
                Action::Add { .. } if input.view_range > 0.0 => "node_plus_view",
                Action::Add { .. } => "node_plus_default",
                Action::Refused { .. } => "refused",
                Action::Remove | Action::Refresh { .. } => unreachable!("no registration"),
            };
            *report.archive_cases.entry(kind).or_default() += 1;
            report.examples.entry(kind).or_insert_with(|| case.clone());
            if report.entities.is_multiple_of(97) {
                report.samples.push(case);
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
