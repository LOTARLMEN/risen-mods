use super::{Result, project_point};
use risen_formats::value::Value;
use serde::Serialize;
use std::collections::BTreeMap;

pub(super) const FIELDS: [&str; 6] = [
    "TopToleranz",
    "BottomToleranz",
    "LinkInnerArea",
    "LinkInnerTopArea",
    "LinkInnerBottomArea",
    "UnlimitedHeight",
];

#[derive(Clone, Copy, Serialize)]
pub(super) struct Settings {
    tolerances: [f32; 2],
    flags: [bool; 4],
}

impl Settings {
    pub(super) fn read(fields: &BTreeMap<&str, Value>) -> Result<Self> {
        let [top, bottom, inner, upper, lower, unlimited] = FIELDS.map(|field| &fields[field]);
        let (
            Value::Float(top),
            Value::Float(bottom),
            Value::Bool(inner),
            Value::Bool(upper),
            Value::Bool(lower),
            Value::Bool(unlimited),
        ) = (top, bottom, inner, upper, lower, unlimited)
        else {
            return Err("invalid NavPath height settings".into());
        };
        if !top.is_finite() || !bottom.is_finite() {
            return Err("nonfinite NavPath tolerances".into());
        }
        Ok(Self {
            tolerances: [*top, *bottom],
            flags: [*inner, *upper, *lower, *unlimited],
        })
    }

    pub(super) fn profile(self) -> String {
        format!(
            "{:08x?}/{:?}",
            self.tolerances.map(f32::to_bits),
            self.flags
        )
    }
}

#[derive(Serialize)]
pub(super) struct Path {
    settings: Settings,
    matrix_bits: [u32; 16],
    local_point_bits: Vec<[u32; 3]>,
    vertex_height_bits: Vec<u32>,
    band_bits: [u32; 2],
    segment_probes: Vec<[bool; 4]>,
}

impl Path {
    pub(super) fn new(settings: Settings, points: &[[f32; 3]], matrix: [f32; 16]) -> Result<Self> {
        let [top, bottom] = settings.tolerances;
        let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
        let heights: Vec<_> = points
            .iter()
            .map(|&p| project_point(p, &matrix, affine)[1])
            .collect();
        let mut total = heights[0];
        let (mut smallest, mut largest) = (total, total);
        for &height in &heights[1..] {
            total += height;
            smallest = height.min(smallest);
            largest = height.max(largest);
        }
        let mean = total / heights.len() as f32;
        let band = [
            mean - (mean - smallest) - bottom,
            (largest - mean) + mean + top,
        ];
        if heights.iter().chain(&band).any(|y| !y.is_finite()) {
            return Err("nonfinite projected NavPath height band".into());
        }
        let segment_probes = points
            .windows(2)
            .map(|pair| {
                let (a, b) = (pair[0][1], pair[1][1]);
                let (lower, upper) = (a.min(b) - bottom, a.max(b) + top);
                [lower.min(upper) - 1., lower, upper, lower.max(upper) + 1.]
                    .map(|y| segment_accepts(y, lower, upper, settings.flags))
            })
            .collect();
        Ok(Self {
            settings,
            matrix_bits: matrix.map(f32::to_bits),
            local_point_bits: points.iter().map(|p| p.map(f32::to_bits)).collect(),
            vertex_height_bits: heights.into_iter().map(f32::to_bits).collect(),
            band_bits: band.map(f32::to_bits),
            segment_probes,
        })
    }

    pub(super) fn classify(&self, y: f32) -> [bool; 2] {
        let [lower, upper] = self.band_bits.map(f32::from_bits);
        classify_height(y, lower, upper, self.settings.flags)
    }
}

fn classify_height(
    y: f32,
    lower: f32,
    upper: f32,
    [inner, top, bottom, _]: [bool; 4],
) -> [bool; 2] {
    if y > upper {
        [false, top]
    } else if y < lower {
        [false, bottom]
    } else {
        [true, inner]
    }
}

fn segment_accepts(y: f32, lower: f32, upper: f32, flags: [bool; 4]) -> bool {
    let [inside, priority] = classify_height(y, lower, upper, flags);
    inside || priority || flags[0]
}

#[cfg(test)]
mod tests {
    use super::{classify_height, segment_accepts};

    #[test]
    fn path_height_distinguishes_world_priority_from_segment_acceptance() {
        for (flags, priority, accepted) in [
            (
                [false, false, false, false],
                [false; 4],
                [false, true, true, false],
            ),
            (
                [false, false, false, true],
                [false; 4],
                [false, true, true, false],
            ),
            (
                [true, false, false, false],
                [false, true, true, false],
                [true; 4],
            ),
            (
                [false, true, false, false],
                [false, false, false, true],
                [false, true, true, true],
            ),
            (
                [false, false, true, false],
                [true, false, false, false],
                [true, true, true, false],
            ),
        ] {
            let heights = [-1., 0., 10., 11.];
            let expected_inside = [false, true, true, false];
            for (index, y) in heights.into_iter().enumerate() {
                assert_eq!(
                    classify_height(y, 0., 10., flags),
                    [expected_inside[index], priority[index]]
                );
                assert_eq!(segment_accepts(y, 0., 10., flags), accepted[index]);
            }
        }
    }
}
