//! Inspect authored circle arrays and project them through the stored owner pose.
use super::{
    Counts, Document, bump,
    circle_obstacles::{CLASS, probe},
};
use risen_formats::{
    bounds::collider::owner_scale,
    lrent::{PropertyId, transform_vector},
    references::Index,
    value::{ArrayElement, Value},
    vfs::GameVfs,
    xnav::CollisionCircle,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    counts: BTreeMap<String, Counts>,
    default_radius: BTreeMap<String, Counts>,
    invalid_geometry: Counts,
    projective_owner_matrices: usize,
    refusals: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
pub(super) struct Cached {
    matched_owners: usize,
    unsupported_projections: usize,
    different_array_counts: BTreeMap<String, String>,
    different_types: usize,
    projected_offsets: Comparison,
    scaled_radii: Comparison,
    owner_y: Comparison,
}

#[derive(Default, Serialize)]
pub(super) struct Comparison {
    scalars: usize,
    bit_matches: usize,
    differences_up_to_centimeter: usize,
    differences_over_centimeter: usize,
    nonfinite: usize,
    max_delta_cm: f64,
    max_delta_owner: Option<String>,
}

pub(super) struct Projection {
    offsets: Vec<[f32; 3]>,
    radii: Vec<f32>,
    owner_y: f32,
    obstacle_type: u32,
}

// SharedBase SetTransformed takes a separate path when the last column is non-affine.
pub(super) fn project_point(point: [f32; 3], matrix: &[f32; 16], affine: bool) -> [f32; 3] {
    let vector = transform_vector(point, matrix);
    let translated = std::array::from_fn(|axis| vector[axis] + matrix[12 + axis]);
    if affine {
        return translated;
    }
    let [x, y, z] = point;
    let w = x * matrix[3] + y * matrix[7] + z * matrix[11] + matrix[15];
    if w.abs() < f32::from_bits(0x3727c5ac) {
        return [0.; 3];
    }
    let inverse = 1. / w;
    translated.map(|component| component * inverse)
}

impl Report {
    pub(super) fn inspect(
        &mut self,
        source: &str,
        doc: &Document,
        at: usize,
        values: &[Value],
        refs: &Index,
        vfs: &mut GameVfs,
    ) -> Result<Option<Projection>> {
        let [
            Value::Bool(_),
            Value::Integer(count),
            Value::Float(default_radius),
            Value::Array(offsets),
            Value::Array(radii),
            Value::Enum {
                value: obstacle_type,
                ..
            },
            Value::Array(_zone_proxies),
        ] = values
        else {
            return Err(format!("{source}#{at}: unexpected collision-circle schema values").into());
        };
        let shape = format!(
            "count {count}/offsets {}/radii {}",
            offsets.len(),
            radii.len()
        );
        bump(self.counts.entry(doc.kind().into()).or_default(), shape);
        let defaults = self.default_radius.entry(doc.kind().into()).or_default();
        bump(defaults, format!("{:08x}", default_radius.to_bits()));
        if *count != offsets.len() as i64 || offsets.len() != radii.len() {
            bump(&mut self.invalid_geometry, "inconsistent counts");
        }
        let local = offsets
            .iter()
            .map(|el| match &el.value {
                Value::Vector3(point) => Ok(*point),
                _ => Err("unexpected collision-circle offset type"),
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let local_radii = radii
            .iter()
            .map(|el| match el.value {
                Value::Float(radius) => Ok(radius),
                _ => Err("unexpected collision-circle radius type"),
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if local.iter().flatten().any(|value| !value.is_finite()) {
            bump(&mut self.invalid_geometry, "nonfinite offsets");
        }
        if local_radii
            .iter()
            .any(|radius| !radius.is_finite() || *radius <= 0.)
        {
            bump(&mut self.invalid_geometry, "nonpositive or nonfinite radii");
        }
        if (1..=2).contains(count) && *count == offsets.len() as i64 && offsets.len() == radii.len()
        {
            let prefix = format!("{}/count {count}", doc.kind());
            if !self.refusals.contains_key(&format!("{prefix}/count only")) {
                for (label, edits) in replacement_probes(*count, *default_radius, offsets, radii) {
                    self.refusals.insert(
                        format!("{prefix}/{label}"),
                        probe(source, doc, at, CLASS, &edits, refs, vfs)?,
                    );
                }
            }
        }
        let Document::Layer(layer) = doc else {
            return Ok(None);
        };
        let matrix = &layer.entities()[at].world_matrix;
        if !matrix.iter().all(|value| value.is_finite()) {
            bump(&mut self.invalid_geometry, "nonfinite owner matrix");
            return Ok(None);
        }
        let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
        self.projective_owner_matrices += usize::from(!affine);
        let Ok(scale) = owner_scale(matrix) else {
            bump(&mut self.invalid_geometry, "unusable owner scale");
            return Ok(None);
        };
        let offsets = local
            .into_iter()
            .map(|point| project_point(point, matrix, affine))
            .collect();
        Ok(Some(Projection {
            offsets,
            radii: local_radii
                .into_iter()
                .map(|radius| radius * scale)
                .collect(),
            owner_y: matrix[13],
            obstacle_type: *obstacle_type,
        }))
    }
}

fn replacement_probes(
    count: i64,
    default_radius: f32,
    offsets: &[ArrayElement],
    radii: &[ArrayElement],
) -> [(&'static str, Vec<(&'static str, Value)>); 7] {
    let alternate_count = 3 - count;
    let mut resized_offsets = offsets.to_vec();
    let mut resized_radii = radii.to_vec();
    if count == 1 {
        let mut offset = offsets[0].clone();
        offset.value = Value::Vector3([200., 0., 0.]);
        resized_offsets.push(offset);
        resized_radii.push(radii[0].clone());
    } else {
        resized_offsets.truncate(1);
        resized_radii.truncate(1);
    }
    let mut moved_offsets = offsets.to_vec();
    let Value::Vector3(position) = &mut moved_offsets[0].value else {
        unreachable!()
    };
    position[0] += 25.;
    let mut changed_radii = radii.to_vec();
    let Value::Float(radius) = &mut changed_radii[0].value else {
        unreachable!()
    };
    *radius += 25.;
    let resized_count = ("CircleCount", Value::Integer(alternate_count));
    let resized_offsets = ("Offset", Value::Array(resized_offsets));
    let resized_radii = ("Radius", Value::Array(resized_radii));
    [
        ("count only", vec![resized_count.clone()]),
        ("offset count only", vec![resized_offsets.clone()]),
        ("radius count only", vec![resized_radii.clone()]),
        (
            "paired resize",
            vec![resized_count, resized_offsets, resized_radii],
        ),
        (
            "default radius only",
            vec![("DefaultRadius", Value::Float(default_radius + 25.))],
        ),
        ("move offset", vec![("Offset", Value::Array(moved_offsets))]),
        (
            "change radius",
            vec![("Radius", Value::Array(changed_radii))],
        ),
    ]
}

impl Cached {
    pub(super) fn compare(
        &mut self,
        id: PropertyId,
        projected: Option<&Projection>,
        cached: &CollisionCircle,
    ) {
        self.matched_owners += 1;
        let Some(projected) = projected else {
            self.unsupported_projections += 1;
            return;
        };
        self.different_types += usize::from(projected.obstacle_type != cached.obstacle_type);
        self.owner_y.add(id, projected.owner_y, cached.world_y);
        if projected.offsets.len() != cached.world_offsets.len()
            || projected.radii.len() != cached.radii.len()
        {
            self.different_array_counts.insert(
                format!("{} / {}", id.text(), id.extra),
                format!(
                    "authored {}/{} cached {}/{}",
                    projected.offsets.len(),
                    projected.radii.len(),
                    cached.world_offsets.len(),
                    cached.radii.len(),
                ),
            );
            return;
        }
        for (&expected, &stored) in projected
            .offsets
            .iter()
            .flatten()
            .zip(cached.world_offsets.iter().flatten())
        {
            self.projected_offsets.add(id, expected, stored);
        }
        for (&expected, &stored) in projected.radii.iter().zip(&cached.radii) {
            self.scaled_radii.add(id, expected, stored);
        }
    }
}

impl Comparison {
    pub(super) fn add(&mut self, id: PropertyId, expected: f32, stored: f32) {
        self.scalars += 1;
        if !expected.is_finite() || !stored.is_finite() {
            self.nonfinite += 1;
        } else if expected.to_bits() == stored.to_bits() {
            self.bit_matches += 1;
        } else {
            let delta = (f64::from(expected) - f64::from(stored)).abs();
            if delta <= 1. {
                self.differences_up_to_centimeter += 1;
            } else {
                self.differences_over_centimeter += 1;
            }
            if delta > self.max_delta_cm {
                self.max_delta_cm = delta;
                self.max_delta_owner = Some(format!("{} / {}", id.text(), id.extra));
            }
        }
    }
}
