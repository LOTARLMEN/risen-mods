//! Inspect the authored and saved Navigation StartPosition with exact float bits.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe, saved_owner, visit_saved_navigation},
};
use crate::census::Document;
use risen_formats::{
    bin_io::Reader, property_sets::navigation::check_navigation_schema, references::Index,
    savegame::SavedSet, value::Value, vfs::GameVfs,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

const FIELD: &str = "StartPosition";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub(super) type Position = [f32; 3];

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Authored>,
    saves: BTreeMap<String, Saved>,
    refusals: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct Authored {
    states: Counts,
    compared_to_owner_position: Counts,
}

#[derive(Default, Serialize)]
struct Saved {
    world: String,
    states: Counts,
    owners: Counts,
    compared_to_authored: Counts,
    compared_to_mounted_world_position: Counts,
    samples: BTreeMap<String, Sample>,
}

#[derive(Serialize)]
struct Sample {
    owner: String,
    authored_bits: [u32; 3],
    saved_bits: [u32; 3],
    mounted_world_bits: [u32; 3],
}

pub(super) fn state(position: Position) -> &'static str {
    if position.map(f32::to_bits) == [0; 3] {
        "positive zero"
    } else if position == [0.0; 3] {
        "signed zero"
    } else if position.into_iter().all(f32::is_finite) {
        "finite nonzero"
    } else {
        "nonfinite"
    }
}

pub(super) fn compare(first: Position, second: Position) -> &'static str {
    if first.map(f32::to_bits) == second.map(f32::to_bits) {
        "same bits"
    } else if first == second {
        "same values with different bits"
    } else {
        "different values"
    }
}

fn authored_position(doc: &Document, at: usize) -> Result<Position> {
    let object = doc.object(at, NAVIGATION);
    let schema = check_navigation_schema(&object, doc.strings())?;
    let body = object.body.as_ref().ok_or("Navigation body missing")?;
    let Some((_, Value::Vector3(position))) = body
        .props
        .list
        .iter()
        .zip(schema.values)
        .find(|(property, _)| doc.strings()[property.name.0 as usize] == FIELD)
    else {
        return Err("unexpected authored StartPosition field".into());
    };
    Ok(position)
}

fn saved_position(set: &SavedSet<'_>) -> Result<Position> {
    let scan = set.references()?;
    let origin = set.range().start + 7;
    let vector_and_index = origin + 2..origin + 18;
    if !scan
        .opaque_ranges
        .iter()
        .any(|range| range.field == "navigation/position_tag" && range.range == vector_and_index)
    {
        return Err("saved Navigation position and routine index frame missing".into());
    }
    let bytes = set
        .payload
        .get(2..14)
        .ok_or("truncated saved StartPosition")?;
    Ok(Reader::new(bytes).f32s()?)
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    directory: &Path,
) -> Result<Report> {
    let mut report = Report::default();
    let mut mounted = BTreeMap::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let start = authored_position(doc, at)?;
            let owner_position = match doc {
                Document::Layer(layer) => layer.entities()[at].position(),
                Document::Template(template) => template.entities[at].position,
            };
            let census = report.authored.entry(doc.kind().into()).or_default();
            bump(&mut census.states, state(start));
            bump(
                &mut census.compared_to_owner_position,
                compare(start, owner_position),
            );
            let Document::Layer(layer) = doc else {
                continue;
            };
            mounted.insert((source.to_ascii_lowercase(), at), (start, owner_position));
            for (label, position) in [
                ("use mounted world position", owner_position),
                ("use another finite position", [100.0, 0.0, 0.0]),
                ("clear stored position", [0.0; 3]),
            ] {
                if compare(start, position) == "different values"
                    && position.into_iter().all(f32::is_finite)
                    && let std::collections::btree_map::Entry::Vacant(entry) =
                        report.refusals.entry(label.into())
                {
                    entry.insert(probe(
                        source,
                        layer,
                        at,
                        FIELD,
                        &Value::Vector3(position),
                        refs,
                        vfs,
                    )?);
                }
            }
        }
    }
    report.saves = visit_saved_navigation(directory, |world, record, set, row: &mut Saved| {
        row.world = world.to_owned();
        let saved = saved_position(set)?;
        bump(&mut row.states, state(saved));
        if let Some(node) = saved_owner(record, refs, &mut row.owners) {
            if let Some(&(authored, owner_position)) =
                mounted.get(&(node.document.clone(), node.entity))
            {
                bump(&mut row.owners, "matched owners");
                let against_authored = compare(saved, authored);
                let against_world = compare(saved, owner_position);
                bump(&mut row.compared_to_authored, against_authored);
                bump(&mut row.compared_to_mounted_world_position, against_world);
                let sample = format!("{} / {against_authored} / {against_world}", state(saved));
                row.samples.entry(sample).or_insert_with(|| Sample {
                    owner: format!("{}#{} {}", node.document, node.entity, node.name),
                    authored_bits: authored.map(f32::to_bits),
                    saved_bits: saved.map(f32::to_bits),
                    mounted_world_bits: owner_position.map(f32::to_bits),
                });
            } else {
                bump(&mut row.owners, "owner without authored Navigation");
            }
        }
        Ok(())
    })?;
    Ok(report)
}
