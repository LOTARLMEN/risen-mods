use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use risen_formats::bounds::spatial::{PortalCellOrder, PortalDispatch};
use serde::Serialize;

use super::Cell;

#[derive(Serialize)]
pub(super) struct Report {
    archive_order_cases: Vec<ArchiveCase>,
    lifecycle: Vec<Step>,
    fixture_cases: Vec<FixtureCase>,
}

#[derive(Serialize)]
struct ArchiveCase {
    inputs: Vec<usize>,
    forward: Outcome,
    reverse: Outcome,
}

#[derive(Serialize)]
struct FixtureCase {
    inputs: Vec<usize>,
    output: Outcome,
}

#[derive(Serialize)]
struct Outcome {
    visits: usize,
    requests: Vec<(usize, Option<usize>)>,
    diagnostic: Vec<usize>,
}

#[derive(Serialize)]
struct Step {
    action: &'static str,
    cell: usize,
    removed: Option<bool>,
    order: Vec<usize>,
}

pub(super) fn inspect(cells: &[Cell<'_>]) -> Result<Report, String> {
    let by_guid: BTreeMap<_, _> = cells
        .iter()
        .enumerate()
        .map(|(index, cell)| (cell.guid.as_str(), index))
        .collect();
    if by_guid.len() != cells.len() || cells.len() < 4 {
        return Err("unexpected portal registration survey identities".into());
    }
    let mut forward = PortalCellOrder::default();
    let mut reverse = PortalCellOrder::default();
    for index in 0..cells.len() {
        forward.register(index);
        reverse.register(cells.len() - 1 - index);
    }
    let mut selections = BTreeSet::new();
    for (source, cell) in cells.iter().enumerate() {
        for link in &cell.links {
            if let Some(guid) = &link.target_guid {
                let target = *by_guid
                    .get(guid.as_str())
                    .ok_or("missing survey target cell")?;
                let mut pair = vec![source, target];
                pair.sort_unstable();
                selections.insert(pair);
            } else {
                selections.insert(vec![source]);
            }
        }
    }
    let archive_order_cases = selections
        .into_iter()
        .map(|inputs| {
            let forward = dispatch(&forward, &inputs);
            let reverse = dispatch(&reverse, &inputs);
            ArchiveCase {
                inputs,
                forward,
                reverse,
            }
        })
        .collect();
    let mut registry = PortalCellOrder::default();
    let mut lifecycle = Vec::new();
    for (register, cell) in [
        (true, 3),
        (true, 1),
        (true, 3),
        (true, 2),
        (false, 3),
        (false, 4),
        (false, 1),
        (true, 1),
        (true, 3),
    ] {
        let removed = if register {
            registry.register(cell);
            None
        } else {
            Some(registry.unregister(cell))
        };
        lifecycle.push(Step {
            action: if register { "register" } else { "unregister" },
            cell,
            removed,
            order: registry.cells().to_vec(),
        });
    }
    let fixture_cases = [
        vec![],
        vec![1],
        vec![1, 2],
        vec![3],
        vec![1, 3],
        vec![1, 2, 3],
    ]
    .into_iter()
    .map(|inputs| {
        let output = dispatch(&registry, &inputs);
        FixtureCase { inputs, output }
    })
    .collect();
    Ok(Report {
        archive_order_cases,
        lifecycle,
        fixture_cases,
    })
}

fn dispatch(registry: &PortalCellOrder<usize>, inputs: &[usize]) -> Outcome {
    let mut visits = 0;
    let dispatch = registry
        .dispatch(|cell| {
            visits += 1;
            Ok::<_, Infallible>(inputs.contains(&cell))
        })
        .unwrap();
    let (requests, diagnostic) = match dispatch {
        PortalDispatch::NoHits => (Vec::new(), Vec::new()),
        PortalDispatch::Outdoor(request) => (vec![(request.source, request.target)], Vec::new()),
        PortalDispatch::Reciprocal(requests) => (
            requests
                .map(|request| (request.source, request.target))
                .to_vec(),
            Vec::new(),
        ),
        PortalDispatch::TooMany(hits) => (Vec::new(), hits),
    };
    Outcome {
        visits,
        requests,
        diagnostic,
    }
}
