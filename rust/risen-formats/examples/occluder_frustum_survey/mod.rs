use std::collections::BTreeMap;

use risen_formats::bounds::spatial::{OccluderPortalOpening, occluder_frustum_hit};
use serde::Serialize;

use super::{OccluderInput, Opening, axis_box};

#[derive(Serialize)]
pub(super) struct Reciprocal {
    opening: Opening,
    area: u32,
}

pub(super) fn reciprocal_report(result: OccluderPortalOpening) -> Reciprocal {
    let o = result.opening;
    Reciprocal {
        opening: Opening {
            face: o.face,
            source_triangle: o.source_triangle,
            normal: o.normal.map(f32::to_bits),
            corners: o.corners.map(|p| p.map(f32::to_bits)),
        },
        area: result.area.to_bits(),
    }
}

#[derive(Serialize)]
pub(super) struct Occluder {
    pub(super) owner_box: [u32; 6],
    pub(super) positions: Vec<[u32; 3]>,
    pub(super) triangles: Vec<[usize; 3]>,
    cases: BTreeMap<String, Sample>,
}

#[derive(Serialize)]
struct Sample {
    planes: [[u32; 4]; 6],
    triangle: Option<usize>,
}

pub(super) fn inspect(input: &OccluderInput, bounds: [f32; 6]) -> Result<Occluder, String> {
    let positions: Vec<_> = input
        .stored_positions
        .iter()
        .map(|p| p.map(f32::from_bits))
        .collect();
    let triangles: Vec<_> = input.stored_triangles.iter().map(|t| t.vertices).collect();
    let [x, y, z, max_x, max_y, max_z] = bounds;
    let lo = [x, y, z];
    let hi = [max_x, max_y, max_z];
    let extent: [f32; 3] = std::array::from_fn(|i| hi[i] - lo[i]);
    let inner_lo = std::array::from_fn(|i| lo[i] + 0.25 * extent[i]);
    let inner_hi = std::array::from_fn(|i| hi[i] - 0.25 * extent[i]);
    let mut cases = BTreeMap::from([
        (
            "whole".into(),
            axis_box(lo.map(|v| v - 1.), hi.map(|v| v + 1.)),
        ),
        ("inner".into(), axis_box(inner_lo, inner_hi)),
        (
            "outside".into(),
            axis_box([max_x + 1., y, z], [max_x + 2., max_y, max_z]),
        ),
    ]);
    for axis in 0..3 {
        let mut from = inner_lo;
        from[axis] = lo[axis] - 1.;
        cases.insert(format!("face-{}", axis * 2), axis_box(from, inner_hi));
        let mut to = inner_hi;
        to[axis] = hi[axis] + 1.;
        cases.insert(format!("face-{}", axis * 2 + 1), axis_box(inner_lo, to));
    }
    let [cx, cy, _] = std::array::from_fn(|i| lo[i] + extent[i] * 0.5);
    let radius = 0.25 * (extent[0] + extent[1]);
    let nx = 0.8 * cx + 0.6 * cy;
    let ny = -0.6 * cx + 0.8 * cy;
    cases.insert(
        "oblique".into(),
        [
            [0.8, 0.6, 0., radius - nx],
            [-0.8, -0.6, 0., radius + nx],
            [-0.6, 0.8, 0., radius - ny],
            [0.6, -0.8, 0., radius + ny],
            [0., 0., 1., -inner_lo[2]],
            [0., 0., -1., inner_hi[2]],
        ],
    );
    let cases = cases
        .into_iter()
        .map(|(name, planes)| {
            let triangle =
                occluder_frustum_hit(false, Some(bounds), &positions, &triangles, &planes)?;
            Ok((
                name,
                Sample {
                    planes: planes.map(|p| p.map(f32::to_bits)),
                    triangle,
                },
            ))
        })
        .collect::<Result<_, String>>()?;
    Ok(Occluder {
        owner_box: bounds.map(f32::to_bits),
        positions: input.stored_positions.clone(),
        triangles,
        cases,
    })
}
