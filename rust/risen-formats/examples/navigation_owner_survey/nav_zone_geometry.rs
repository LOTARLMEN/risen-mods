//! Inspect the vertex-derived world height bands and compiled NavZone transitions.
use super::{Counts, Document, bump, circle_obstacles::probe, circle_shapes::project_point};
use risen_formats::{
    archive::Archive, lrent::PropertyId, property_sets::navigation::check_navigation_schema,
    references::Index, value::Value, vfs::GameVfs, xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNavZone_PS";
const FLAGS: [&str; 3] = ["LinkInnerArea", "LinkInnerTopArea", "LinkInnerBottomArea"];
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_shapes: BTreeMap<String, Counts>,
    authored_height_profiles: BTreeMap<String, Counts>,
    refusals: BTreeMap<String, String>,
    zones: BTreeMap<String, Zone>,
    caches: BTreeMap<String, Cached>,
}

#[derive(Serialize)]
struct Zone {
    point_bits: Vec<[u32; 3]>,
    matrix_bits: [u32; 16],
    vertex_height_bits: Vec<u32>,
    bands: Bands,
    tolerance_bits: [u32; 2],
    flags: [bool; 3],
    probes: Vec<Sample>,
}

#[derive(Serialize)]
struct Bands {
    average_bits: u32,
    lower_bits: u32,
    upper_bits: u32,
}

#[derive(Serialize)]
struct Sample {
    height_bits: u32,
    difference_bits: u32,
    inside: bool,
    priority: bool,
}

#[derive(Default, Serialize)]
struct Cached {
    zones: usize,
    transitions: Vec<Transition>,
    height_flags: Counts,
}

#[derive(Serialize)]
struct Transition {
    zone: String,
    position_bits: [u32; 3],
    sample: Sample,
}

fn id_key(id: PropertyId) -> String {
    format!("{} / {}", id.text(), id.extra)
}

fn classify(y: f32, bands: &Bands, [inner, top, bottom]: [bool; 3]) -> Sample {
    let lower = f32::from_bits(bands.lower_bits);
    let upper = f32::from_bits(bands.upper_bits);
    let (difference, inside, priority) = if y > upper {
        (y - upper, false, top)
    } else if y < lower {
        (y - lower, false, bottom)
    } else {
        (0., true, inner)
    };
    Sample {
        height_bits: y.to_bits(),
        difference_bits: difference.to_bits(),
        inside,
        priority,
    }
}

impl Zone {
    fn new(
        points: &[[f32; 3]],
        matrix: [f32; 16],
        tolerances: [f32; 2],
        flags: [bool; 3],
    ) -> Result<Self> {
        let [top, bottom] = tolerances;
        let affine = [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.];
        let heights: Vec<_> = points
            .iter()
            .map(|&point| project_point(point, &matrix, affine)[1])
            .collect();
        if heights.len() < 3 || heights.iter().any(|value| !value.is_finite()) {
            return Err("NavZone needs three finite projected heights".into());
        }
        let (mut min, mut max, mut total) = (heights[0], heights[0], heights[0]);
        for &height in &heights[1..] {
            min = height.min(min);
            max = height.max(max);
            total += height;
        }
        let average = total / heights.len() as f32;
        let lower = (average - (average - min)) - bottom;
        let upper = (average + (max - average)) + top;
        if [average, lower, upper]
            .iter()
            .any(|value| !value.is_finite())
        {
            return Err("nonfinite projected NavZone height band".into());
        }
        let bands = Bands {
            average_bits: average.to_bits(),
            lower_bits: lower.to_bits(),
            upper_bits: upper.to_bits(),
        };
        let probes = [
            lower.min(upper) - 1.,
            lower,
            average,
            upper,
            upper.max(lower) + 1.,
        ]
        .into_iter()
        .map(|y| classify(y, &bands, flags))
        .collect();
        Ok(Self {
            point_bits: points.iter().map(|point| point.map(f32::to_bits)).collect(),
            matrix_bits: matrix.map(f32::to_bits),
            vertex_height_bits: heights.into_iter().map(f32::to_bits).collect(),
            bands,
            tolerance_bits: tolerances.map(f32::to_bits),
            flags,
            probes,
        })
    }
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|name| name == CLASS) {
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [
                Value::Array(stakes),
                Value::Float(radius),
                Value::Vector3(center),
                Value::Bool(ccw),
                Value::Float(_),
                Value::Float(top),
                Value::Float(bottom),
                Value::Bool(inner),
                Value::Bool(above),
                Value::Bool(below),
                Value::Enum { .. },
            ] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{at}: invalid NavZone fields").into());
            };
            let points: Vec<_> = stakes
                .iter()
                .map(|stake| match stake.value {
                    Value::Vector3(point) if point.iter().all(|v| v.is_finite()) => Ok(point),
                    _ => Err("invalid NavZone point"),
                })
                .collect::<std::result::Result<_, _>>()?;
            if !top.is_finite() || !bottom.is_finite() {
                return Err(format!("{source}#{at}: invalid NavZone tolerances").into());
            }
            let flags = [*inner, *above, *below];
            let kind = doc.kind();
            bump(
                report.authored_shapes.entry(kind.into()).or_default(),
                points.len().to_string(),
            );
            bump(
                report
                    .authored_height_profiles
                    .entry(kind.into())
                    .or_default(),
                format!("{top}/{bottom}/{inner}/{above}/{below}"),
            );
            if let Some(&[x, y, z]) = points.first()
                && !report.refusals.contains_key(&format!("{kind}/Point"))
            {
                let mut moved = stakes.clone();
                moved[0].value = Value::Vector3([x + 25., y, z]);
                let [x, y, z] = *center;
                let fields = [
                    ("Point", Value::Array(moved)),
                    ("Radius", Value::Float(radius + 25.)),
                    ("RadiusOffset", Value::Vector3([x + 25., y, z])),
                    ("ZoneIsCCW", Value::Bool(!ccw)),
                    ("TopToleranz", Value::Float(top + 25.)),
                    ("BottomToleranz", Value::Float(bottom + 25.)),
                ]
                .into_iter()
                .chain(FLAGS.into_iter().zip(flags.map(|flag| Value::Bool(!flag))));
                for (field, value) in fields {
                    let reason = probe(source, doc, at, CLASS, &[(field, value)], refs, vfs)?;
                    report.refusals.insert(format!("{kind}/{field}"), reason);
                }
            }
            if let Document::Layer(layer) = doc {
                let owner = &layer.entities()[at];
                let zone = Zone::new(&points, owner.world_matrix, [*top, *bottom], flags)
                    .map_err(|error| format!("{source}#{at}: {error}"))?;
                if report.zones.insert(id_key(owner.id), zone).is_some() {
                    return Err(format!("{source}#{at}: duplicate NavZone owner").into());
                }
            }
        }
    }
    Ok(report)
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
        let graph = helpers.area_graph()?;
        if !graph.remaining_graph().is_empty()
            || graph.reconstructed_graph() != helpers.remaining_graph()
        {
            return Err(format!("{path}: NavZone graph did not round-trip").into());
        }
        let mut cached = Cached::default();
        let mut nodes = BTreeSet::new();
        for area in graph.areas().iter().filter(|area| !area.is_path) {
            let id = area.entity.id.ok_or("compiled NavZone has no ID")?;
            let key = id_key(id);
            let zone = self
                .zones
                .get(&key)
                .ok_or("compiled NavZone has no exact mounted owner")?;
            cached.zones += 1;
            for &index in &area.nodes {
                let node = &graph.nodes()[index as usize];
                if node.zone.id != Some(id) || !nodes.insert(index) {
                    return Err(format!("{path}: inconsistent zone incidence at {index}").into());
                }
                let sample = classify(node.position[1], &zone.bands, zone.flags);
                bump(
                    &mut cached.height_flags,
                    format!("inside={}/priority={}", sample.inside, sample.priority),
                );
                cached.transitions.push(Transition {
                    zone: key.clone(),
                    position_bits: node.position.map(f32::to_bits),
                    sample,
                });
            }
        }
        if nodes.len() != graph.nodes().len() {
            return Err(format!("{path}: incomplete NavZone graph coverage").into());
        }
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn height_band_uses_the_priority_flag_for_each_side() {
        let bands = Bands {
            average_bits: 15_f32.to_bits(),
            lower_bits: 10_f32.to_bits(),
            upper_bits: 20_f32.to_bits(),
        };
        for (height, difference, inside, priority_index) in [
            (9_f32, -1_f32, false, 2),
            (10., 0., true, 0),
            (20., 0., true, 0),
            (21., 1., false, 1),
        ] {
            for flag in 0..3 {
                let mut flags = [false; 3];
                flags[flag] = true;
                let sample = classify(height, &bands, flags);
                assert_eq!(sample.difference_bits, difference.to_bits());
                assert_eq!(sample.inside, inside);
                assert_eq!(sample.priority, flag == priority_index);
            }
        }
    }
}
