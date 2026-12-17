//! Replay mesh requests and boundaries on supplied slot states and mounted headers.

#[path = "census/mod.rs"]
mod census;
#[path = "mesh_assignment_survey/mod.rs"]
mod mesh_assignment_survey;
#[path = "mesh_cache_survey/mod.rs"]
mod mesh_cache_survey;
#[path = "mesh_inline_cache_survey/mod.rs"]
mod mesh_inline_cache_survey;

use risen_formats::{
    bounds::{
        mesh_lod::{
            MeshLods, MeshPrefetchInput, MeshPrefetchRequest, MeshResourceSlot, compiled_mesh_name,
            is_lod_name, preview_mesh_boundary, preview_mesh_prefetch,
        },
        string_value,
    },
    lrent::EMPTY_BOX,
    props::PropertyObject,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Serialize)]
struct Slot {
    state: u32,
    has_cache: bool,
    bounds: [u32; 6],
}

impl From<MeshResourceSlot> for Slot {
    fn from(slot: MeshResourceSlot) -> Self {
        Self {
            state: slot.state,
            has_cache: slot.has_cache,
            bounds: slot.boundary.map(f32::to_bits),
        }
    }
}

#[derive(Serialize)]
struct Query {
    center: Option<[u32; 3]>,
    position: [u32; 3],
    suppressed: bool,
    level_count: u8,
    ranges: [u32; 3],
    result: Result<Option<Selection>, &'static str>,
}

#[derive(Serialize)]
struct Selection {
    squared_distance: u32,
    slot: usize,
    request: &'static str,
}

#[derive(Serialize)]
struct Case {
    location: String,
    slots: [Option<Slot>; 4],
    bounds: Result<[u32; 6], &'static str>,
    queries: Vec<Query>,
}

#[derive(Default, Serialize)]
struct Report {
    exact_documents: usize,
    mounted_owners: usize,
    checked_chains: usize,
    range_inputs: BTreeMap<&'static str, usize>,
    farthest_state_zero_changes_bounds: usize,
    mounted: Vec<Case>,
    fixtures: Vec<Case>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_cycles: Option<Vec<mesh_cache_survey::Cycle>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assignments: Option<mesh_assignment_survey::Assignments>,
}

fn record(
    location: impl Into<String>,
    slots: &[Option<MeshResourceSlot>; 4],
    queries: impl IntoIterator<Item = MeshPrefetchInput>,
) -> Case {
    Case {
        location: location.into(),
        slots: slots.map(|slot| slot.map(Slot::from)),
        bounds: preview_mesh_boundary(slots).map(|b| b.map(f32::to_bits)),
        queries: queries
            .into_iter()
            .map(|input| Query {
                center: input.owner_center.map(|c| c.map(f32::to_bits)),
                position: input.query_position.map(f32::to_bits),
                suppressed: input.suppressed,
                level_count: input.level_count,
                ranges: input.ranges.map(f32::to_bits),
                result: preview_mesh_prefetch(input, slots).map(|maybe| {
                    maybe.map(|v| Selection {
                        squared_distance: v.squared_distance.to_bits(),
                        slot: v.slot,
                        request: match v.request {
                            MeshPrefetchRequest::MissingResource => "missing_resource",
                            MeshPrefetchRequest::MissingCache => "missing_cache",
                            MeshPrefetchRequest::Submit => "submit",
                        },
                    })
                }),
            })
            .collect(),
    }
}

fn authored_ranges(object: &PropertyObject, strings: &[String], count: u8) -> Option<[f32; 3]> {
    let props = &object.body.as_ref()?.props;
    let mut ranges = [0.0; 3];
    for (index, range) in ranges
        .iter_mut()
        .take(usize::from(count.saturating_sub(1)))
        .enumerate()
    {
        let Value::Float(value) = props
            .typed(strings, &format!("LevelOfDetailRange{index}"))
            .ok()?
        else {
            return None;
        };
        if !value.is_finite() {
            return None;
        }
        *range = value;
    }
    Some(ranges)
}

fn query(level_count: u8, ranges: [f32; 3], position: [f32; 3]) -> MeshPrefetchInput {
    MeshPrefetchInput {
        suppressed: false,
        owner_center: Some([0.0; 3]),
        query_position: position,
        level_count,
        ranges,
    }
}

fn resource(state: u32, has_cache: bool, boundary: [f32; 6]) -> Option<MeshResourceSlot> {
    Some(MeshResourceSlot {
        state,
        has_cache,
        boundary,
    })
}

fn fixtures() -> Vec<Case> {
    let near = [-0.0, -1.0, -1.0, 1.0, 1.0, 1.0];
    let far = [0.0, -2.0, -2.0, 3.0, 3.0, 3.0];
    let ready = resource(1, true, near);
    let ignored = resource(0, true, [f32::NAN; 6]);
    let distant = resource(3, false, far);
    let bad = resource(2, true, [1.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
    let base = query(4, [5.0, 10.0, 20.0], [3.0, 4.0, 0.0]);
    vec![
        record(
            "gaps_and_equal_thresholds",
            &[ready, None, ignored, distant],
            [
                base,
                query(4, base.ranges, [5.01, 0.0, 0.0]),
                query(4, base.ranges, [10.01, 0.0, 0.0]),
                query(4, base.ranges, [20.0, 0.0, 0.0]),
                query(4, base.ranges, [20.01, 0.0, 0.0]),
                query(3, [20.0, 5.0, 0.0], [6.0, 0.0, 0.0]),
                query(2, [-5.0, f32::NAN, f32::NAN], [5.0, 0.0, 0.0]),
                query(4, base.ranges, [f32::MAX, 0.0, 0.0]),
                MeshPrefetchInput {
                    owner_center: Some([4098.0, 3.0, 4.0]),
                    ..query(4, base.ranges, [2.0, 2.0, 3.0])
                },
            ],
        ),
        record(
            "zero_levels_and_extra_slots",
            &[None, None, ready, distant],
            [
                query(0, [f32::NAN; 3], [0.0; 3]),
                query(1, [f32::NAN; 3], [0.0; 3]),
            ],
        ),
        record(
            "gated_and_empty",
            &[ignored, None, resource(1, false, EMPTY_BOX), None],
            [
                MeshPrefetchInput {
                    suppressed: true,
                    ..query(9, [f32::NAN; 3], [f32::NAN; 3])
                },
                MeshPrefetchInput {
                    owner_center: None,
                    ..base
                },
                base,
            ],
        ),
        record(
            "invalid_inputs",
            &[ready, bad, None, None],
            [
                query(5, base.ranges, [0.0; 3]),
                query(1, base.ranges, [f32::NAN; 3]),
                query(2, [f32::INFINITY, 0.0, 0.0], [0.0; 3]),
            ],
        ),
    ]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args
        .next()
        .ok_or("mesh_resource_state_survey GAME [--cache-transitions | --mesh-assignment | --inline-cache]")?;
    let option = args.next();
    if !matches!(
        option.as_deref(),
        None | Some("--cache-transitions" | "--mesh-assignment" | "--inline-cache")
    ) {
        return Err("unknown mesh resource survey option".into());
    }
    if args.next().is_some() {
        return Err("unexpected mesh resource survey argument".into());
    }
    let vfs = GameVfs::open(game)?;
    let documents = census::documents(&vfs)?;
    if option.as_deref() == Some("--inline-cache") {
        let report = mesh_inline_cache_survey::compare(&vfs, &documents)?;
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    let mut report = Report {
        exact_documents: documents.len(),
        fixtures: fixtures(),
        cache_cycles: (option.as_deref() == Some("--cache-transitions")).then(Vec::new),
        assignments: (option.as_deref() == Some("--mesh-assignment"))
            .then(mesh_assignment_survey::Assignments::new),
        ..Report::default()
    };
    let mut proofs = BTreeMap::<String, MeshLods>::new();
    for (path, document) in documents {
        for at in document.owners() {
            let classes = document.classes(at);
            if !classes.iter().any(|class| class == "eCMesh_PS") {
                continue;
            }
            let object = document.object(at, "eCMesh_PS");
            let Some(file) = string_value(&object, document.strings(), "MeshFileName") else {
                continue;
            };
            if !is_lod_name(file) {
                continue;
            }

            report.mounted_owners += 1;
            let key = compiled_mesh_name(file).to_ascii_lowercase();
            let proof = match proofs.entry(key) {
                std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(vfs.mesh_lods(file)?.ok_or("missing reviewed LOD chain")?)
                }
            };
            let count = u8::try_from(proof.sources().len())?;
            let mut slots = [None; 4];
            for (index, bounds) in proof.level_boundaries().enumerate() {
                slots[index] = resource(1, true, bounds);
            }
            let ranges = authored_ranges(&object, document.strings(), count);
            let kind = if count <= 1 {
                "no_threshold_needed"
            } else if ranges.is_some() {
                "authored_thresholds"
            } else {
                "missing_or_unreviewed_threshold"
            };
            *report.range_inputs.entry(kind).or_default() += 1;
            let queries = ranges.into_iter().flat_map(|ranges| {
                [0.0, 5000.0, 10000.0, 50000.0].map(|x| query(count, ranges, [x, 0.0, 0.0]))
            });
            let location = format!("{path}#{at}");
            let full = record(&location, &slots, queries);
            assert_eq!(
                full.bounds?,
                proof.local_box().map(f32::to_bits),
                "{location}"
            );
            report.mounted.push(full);

            if let Some(cycles) = &mut report.cache_cycles {
                cycles.push(mesh_cache_survey::replay(
                    location.clone(),
                    slots,
                    usize::from(count - 1),
                )?);
            }
            if let Some(assignments) = &mut report.assignments {
                assignments.record(file, &location, slots, &document, at, &classes)?;
            }
            if count > 1 {
                slots[usize::from(count - 1)].as_mut().unwrap().state = 0;
                let dormant = record(format!("{location}/state_zero"), &slots, []);
                if dormant.bounds? != proof.local_box().map(f32::to_bits) {
                    report.farthest_state_zero_changes_bounds += 1;
                }
                report.mounted.push(dormant);
            }
        }
    }
    report.checked_chains = proofs.len();
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
