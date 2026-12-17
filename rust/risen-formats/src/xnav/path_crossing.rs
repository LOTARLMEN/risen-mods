//! Endpoint crossings for a bound NavZone and its compiled exclusions.
use super::{
    NegativeZone, PathIntersection,
    cost_save::{affine, distance, project_point},
};
use crate::{document::Result, lrent::inverse_affine};

pub(super) struct ZoneCrossing {
    local: Vec<[f32; 2]>,
    world: Vec<[f32; 2]>,
    inverse: [f32; 16],
    exclusions: Vec<ExcludedContour>,
}

impl ZoneCrossing {
    pub(super) fn new(
        points: &[[f32; 3]],
        matrix: &[f32; 16],
        exclusions: &[&NegativeZone],
    ) -> Result<Self> {
        if points.len() < 3 || !affine(matrix) || !points.iter().flatten().all(|v| v.is_finite()) {
            return Err("NavZone crossing needs a finite polygon and affine matrix".into());
        }
        let local = points.iter().copied().map(horizontal).collect();
        let world: Vec<_> = points
            .iter()
            .map(|&point| horizontal(project_point(point, matrix)))
            .collect();
        if !world.iter().flatten().all(|v| v.is_finite()) {
            return Err("NavZone world polygon overflows".into());
        }
        Ok(Self {
            local,
            world,
            inverse: inverse_affine(matrix)?,
            exclusions: exclusions
                .iter()
                .map(|zone| ExcludedContour::new(zone))
                .collect::<Result<_>>()?,
        })
    }

    /// Preserve the winding and boundary rule used to choose the start of the stretch.
    fn strictly_contains(&self, [x, z]: [f32; 2]) -> bool {
        let position = horizontal(project_point([x, 0., z], &self.inverse));
        let unit = |vertex| {
            let offset = subtract(vertex, position);
            let length = dot(offset, offset).sqrt();
            if length > 0. && length.is_finite() {
                Some(offset.map(|component| component * length.recip()))
            } else {
                None
            }
        };
        let Some(mut previous) = unit(self.local[self.local.len() - 1]) else {
            return false;
        };
        let mut angle_sum = 0.;
        for &vertex in &self.local {
            let Some(current) = unit(vertex) else {
                return false;
            };
            let angle = dot(previous, current).clamp(-1., 1.).acos();
            if angle > std::f32::consts::PI - 0.001 {
                return false;
            }
            let cross_y = previous[1] * current[0] - previous[0] * current[1];
            angle_sum += if cross_y * cross_y != 0. && cross_y > 0. {
                -angle
            } else {
                angle
            };
            previous = current;
        }
        angle_sum.abs() > std::f32::consts::PI
    }

    fn crossing_distance(&self, original: [f32; 2], end: [f32; 2]) -> f32 {
        let direction = subtract(end, original);
        if short(direction) {
            return 0.;
        }
        let nudge = normalize_2d(direction).map(|component| -component * 0.5);
        let start = [1., -1.]
            .map(|sign| std::array::from_fn(|axis| original[axis] + sign * nudge[axis]))
            .into_iter()
            .find(|&point| self.strictly_contains(point))
            .unwrap_or(original);
        let vector = subtract(end, start);
        let remaining = dot(vector, vector).sqrt();
        crossing_parameters(&self.world, start, direction, vector)
            .into_iter()
            .flatten()
            .filter(|parameter| {
                let crossed = parameter * remaining;
                crossed >= 0. && remaining - crossed >= 0.1
            })
            .reduce(f32::min)
            .map_or(0., |parameter| parameter * remaining)
    }

    pub(super) fn intersection(
        &self,
        points: [[f32; 3]; 2],
        radii: [f32; 2],
        matrix: &[f32; 16],
    ) -> Result<PathIntersection> {
        if !affine(matrix)
            || !points.iter().flatten().all(|v| v.is_finite())
            || !radii.iter().all(|v| v.is_finite() && *v > 0.)
        {
            return Err("NavPath crossing needs finite points, radii and an affine matrix".into());
        }
        let inward = subtract(points[1], points[0]);
        if inward[0] == 0. && inward[2] == 0. {
            return Err("NavPath crossing needs a horizontal segment direction".into());
        }
        let mut vectors = [[0.; 3]; 3];
        for ([local_start, local_end], vector) in
            stretches(points, radii).into_iter().zip(&mut vectors)
        {
            let world_start = project_point(local_start, matrix);
            let world_end = project_point(local_end, matrix);
            let length = distance(world_end, world_start);
            if !length.is_finite() {
                return Err("NavPath crossing stretch overflows".into());
            }
            let cap = (length - 0.1).max(0.);
            let start = horizontal(world_start);
            let end = horizontal(world_end);
            let crossed = self
                .exclusions
                .iter()
                .filter(|zone| zone.passes_cylinder(start, end))
                .filter_map(|zone| zone.distance(start, end))
                .fold(self.crossing_distance(start, end), f32::min);
            *vector = if crossed >= cap {
                local_start
            } else {
                let offset = crossed - 1.5;
                let step = normalize_3d(subtract(local_end, local_start));
                add(local_start, step.map(|component| component * offset))
            };
        }
        let [center, margin1, margin2] = vectors;
        Ok(PathIntersection {
            center,
            margin1,
            margin2,
        })
    }

    #[cfg(test)]
    pub(super) fn exclusion_checks(
        &self,
        points: [[f32; 3]; 2],
        radii: [f32; 2],
        matrix: &[f32; 16],
    ) -> [usize; 3] {
        let mut counts = [0; 3];
        for stretch in stretches(points, radii) {
            let [start, end] = stretch.map(|point| horizontal(project_point(point, matrix)));
            for exclusion in &self.exclusions {
                counts[0] += 1;
                if exclusion.passes_cylinder(start, end) {
                    counts[1] += 1;
                    counts[2] += usize::from(exclusion.distance(start, end).is_some());
                }
            }
        }
        counts
    }
}

struct ExcludedContour {
    center: [f32; 2],
    radius: f32,
    polygon: Vec<[f32; 2]>,
}

impl ExcludedContour {
    fn new(zone: &NegativeZone) -> Result<Self> {
        let center = horizontal(zone.world_radius_offset);
        if !zone.radius.is_finite()
            || zone.radius <= 0.
            || !center.iter().all(|value| value.is_finite())
            || zone.world_points.len() < 3
            || !zone
                .world_points
                .iter()
                .flatten()
                .all(|value| value.is_finite())
        {
            return Err("compiled negative zone needs a finite contour and cylinder".into());
        }
        Ok(Self {
            center,
            radius: zone.radius,
            polygon: zone.world_points.iter().copied().map(horizontal).collect(),
        })
    }

    fn passes_cylinder(&self, start: [f32; 2], end: [f32; 2]) -> bool {
        let [dx, dz] = subtract(end, start);
        let [x, z] = subtract(start, self.center);
        let direction = [dx, dz];
        // SharedBase tests the perpendicular projection against 93% of the radius,
        // then checks both endpoints against the full radius.
        if !short(direction) {
            let normal = normalize_2d([-dx, dz]);
            let lateral = z * normal[0] + x * normal[1];
            if lateral.abs() < self.radius * 0.93 {
                let parameter = if dx == 0. {
                    ((normal[0] * lateral + self.center[1]) - start[1]) / dz
                } else {
                    ((normal[1] * lateral + self.center[0]) - start[0]) / dx
                };
                if (0. ..=1.).contains(&parameter) {
                    return true;
                }
            }
        }
        [start, end].into_iter().any(|point| {
            let offset = subtract(point, self.center);
            dot(offset, offset) < self.radius * self.radius
        })
    }

    fn distance(&self, start: [f32; 2], end: [f32; 2]) -> Option<f32> {
        let direction = subtract(end, start);
        if short(direction) {
            return None;
        }
        let parameter = crossing_parameters(&self.polygon, start, direction, direction)?
            .filter(|value| (0. ..1.).contains(value))
            .fold(1., f32::min);
        Some(parameter * dot(direction, direction).sqrt())
    }
}

fn stretches([start, end]: [[f32; 3]; 2], radii: [f32; 2]) -> [[[f32; 3]; 2]; 3] {
    let [x, y, z] = normalize_3d(subtract(end, start));
    let lateral = normalize_3d([y * 0. - z, z * 0. - x * 0., x - y * 0.]);
    let start_margin = lateral.map(|component| component * radii[0]);
    let end_margin = lateral.map(|component| component * radii[1]);
    [
        [start, end],
        [add(start, start_margin), add(end, end_margin)],
        [subtract(start, start_margin), subtract(end, end_margin)],
    ]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

fn horizontal([x, _, z]: [f32; 3]) -> [f32; 2] {
    [x, z]
}

fn subtract<const N: usize>(a: [f32; N], b: [f32; N]) -> [f32; N] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn dot([ax, az]: [f32; 2], [bx, bz]: [f32; 2]) -> f32 {
    ax * bx + az * bz
}

fn short(direction: [f32; 2]) -> bool {
    dot(direction, direction) <= f32::from_bits(0x3727c5ac)
}

fn normalize_2d(vector: [f32; 2]) -> [f32; 2] {
    let square = dot(vector, vector);
    if square == 0. {
        return vector;
    }
    let scale = square.sqrt().recip();
    vector.map(|component| component * scale)
}

fn normalize_3d(vector: [f32; 3]) -> [f32; 3] {
    let [x, y, z] = vector.map(f32::abs);
    // SharedBase uses the largest component as a divisor before computing the length.
    let (largest, first, second) = if y > x && y >= z {
        (1, 0, 2)
    } else if z > x {
        (2, 0, 1)
    } else {
        (0, 1, 2)
    };
    let divisor = vector[largest].abs();
    if divisor == 0. {
        return [1., 0., 0.];
    }
    let mut normal = vector.map(|component| component / divisor);
    let scale = (normal[first] * normal[first] + normal[second] * normal[second] + 1.)
        .sqrt()
        .recip();
    normal = normal.map(|component| component * scale);
    normal[largest] = scale.copysign(vector[largest]);
    normal
}

fn edge_parameter(a: [f32; 2], b: [f32; 2], start: [f32; 2], [vx, vz]: [f32; 2]) -> f32 {
    let [dx, dz] = subtract(b, a);
    let [x, z] = subtract(start, a);
    if dx == 0. {
        return if x == 0. { 0. } else { -x / vx };
    }
    if dz == 0. {
        return if z == 0. { 0. } else { -z / vz };
    }
    if x == 0. && z == 0. {
        return 0.;
    }
    (x / dx - z / dz) / (vz / dz - vx / dx)
}

fn crossing_parameters(
    polygon: &[[f32; 2]],
    start: [f32; 2],
    direction: [f32; 2],
    vector: [f32; 2],
) -> Option<impl Iterator<Item = f32> + '_> {
    let normal = normalize_2d([direction[1], -direction[0]]);
    let sides: Vec<_> = polygon
        .iter()
        .map(|&point| dot(subtract(point, start), normal))
        .collect();
    if !sides.iter().any(|&value| value < 0.) || !sides.iter().any(|&value| value > 0.) {
        return None;
    }
    let count = sides.len();
    Some((0..count).filter_map(move |right| {
        let left = (right + count - 1) % count;
        let (left_side, right_side) = (sides[left], sides[right]);
        if left_side * right_side < 0.
            || (right == 0 && right_side == 0. && left_side * sides[1] <= 0.)
        {
            Some(edge_parameter(polygon[left], polygon[right], start, vector))
        } else if right != 0
            && ((left_side == 0. && right_side * sides[(left + count - 1) % count] <= 0.)
                || (right_side == 0. && left_side * sides[(right + 1) % count] <= 0.))
        {
            Some(0.)
        } else {
            None
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::{ExcludedContour, NegativeZone, ZoneCrossing};
    use crate::lrent::{IDENTITY, PropertyId};

    #[test]
    fn selects_first_outer_crossing_and_preserves_zero_distance() {
        let zone = ZoneCrossing::new(
            &[
                [-10., 0., -10.],
                [10., 0., -10.],
                [10., 0., 10.],
                [-10., 0., 10.],
            ],
            &IDENTITY,
            &[],
        )
        .unwrap();
        for (start, end, expected) in [
            ([0., 0.], [20., 0.], 10.5),
            ([-10., 0.], [20., 0.], 19.5),
            ([0., 0.], [5., 0.], 0.),
            ([-12., 12.], [12., 12.], 0.),
        ] {
            assert_eq!(zone.crossing_distance(start, end), expected);
        }
        let clipped = zone
            .intersection([[0., 0., 0.], [20., 0., 0.]], [1., 2.], &IDENTITY)
            .unwrap();
        assert_eq!(clipped.center, [9., 0., 0.]);
    }

    #[test]
    fn clips_at_a_linked_exclusion_after_cylinder_and_endpoint_checks() {
        let id = PropertyId {
            guid: [1; 16],
            extra: 0,
        };
        let exclusion = NegativeZone {
            nav_test_result: 0,
            world_points: vec![[4., 0., -2.], [8., 0., -2.], [8., 0., 2.], [4., 0., 2.]],
            radius: 3.,
            world_radius_offset: [6., 0., 0.],
            counterclockwise: true,
            zone_id: id,
            entity_id: PropertyId {
                guid: [2; 16],
                extra: 0,
            },
        };
        let contour = ExcludedContour::new(&exclusion).unwrap();
        assert!(contour.passes_cylinder([6., -20.], [6., 20.]));
        assert!(contour.passes_cylinder([8.9, 0.], [20., 0.]));
        assert!(!contour.passes_cylinder([9., 0.], [20., 0.]));
        assert!(!contour.passes_cylinder([0., 2.9], [20., 2.9]));

        let zone = ZoneCrossing::new(
            &[
                [-10., 0., -10.],
                [10., 0., -10.],
                [10., 0., 10.],
                [-10., 0., 10.],
            ],
            &IDENTITY,
            &[&exclusion],
        )
        .unwrap();
        let clipped = zone
            .intersection([[0., 0., 0.], [20., 0., 0.]], [1., 1.], &IDENTITY)
            .unwrap();
        assert_eq!(
            clipped.vectors(),
            [[2.5, 0., 0.], [2.5, 0., 1.], [2.5, 0., -1.]]
        );
    }
}
