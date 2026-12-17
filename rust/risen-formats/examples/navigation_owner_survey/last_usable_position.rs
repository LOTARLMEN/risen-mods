//! Compare the last usable position with authored coordinates and the recorded area role.
use super::{
    Counts, bump,
    routines::{NAVIGATION, probe, saved_owner, visit_saved_navigation},
    start_position::{Position, compare, state},
    state_proxies::{State, authored_state, saved_state},
};
use crate::census::Document;
use risen_formats::{references::Index, value::Value, vfs::GameVfs};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

const FIELD: &str = "LastUseableNavigationPosition";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Authored>,
    saves: BTreeMap<String, Saved>,
    refusals: BTreeMap<String, String>,
}

#[derive(Default, Serialize)]
struct Census {
    position_by_area_role: BTreeMap<String, Counts>,
}

impl Census {
    fn add(&mut self, navigation: &State, refs: &Index) {
        let area = self
            .position_by_area_role
            .entry(navigation.last_role(refs))
            .or_default();
        bump(area, state(navigation.last_position));
    }
}

#[derive(Default, Serialize)]
struct Authored {
    census: Census,
    compared_to_owner_position: Counts,
    mismatch_samples: BTreeMap<String, Sample>,
}

#[derive(Default, Serialize)]
struct Saved {
    world: String,
    census: Census,
    owners: Counts,
    compared_to_authored_by_area_role: BTreeMap<String, Counts>,
    compared_to_mounted_world_position: Counts,
}

#[derive(Serialize)]
struct Sample {
    owner: String,
    stored_bits: [u32; 3],
    owner_position_bits: [u32; 3],
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    directory: &Path,
) -> Result<Report> {
    let mut report = Report::default();
    let mut mounted = BTreeMap::<_, (Position, Position)>::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == NAVIGATION) {
                continue;
            }
            let navigation = authored_state(doc, at)?;
            let stored = navigation.last_position;
            let owner_position = match doc {
                Document::Layer(layer) => layer.entities()[at].position(),
                Document::Template(template) => template.entities[at].position,
            };
            let row = report.authored.entry(doc.kind().into()).or_default();
            row.census.add(&navigation, refs);
            let comparison = compare(stored, owner_position);
            bump(&mut row.compared_to_owner_position, comparison);
            if comparison != "same bits" {
                row.mismatch_samples
                    .entry(comparison.into())
                    .or_insert_with(|| Sample {
                        owner: format!("{source}#{at}"),
                        stored_bits: stored.map(f32::to_bits),
                        owner_position_bits: owner_position.map(f32::to_bits),
                    });
            }
            let Document::Layer(layer) = doc else {
                continue;
            };
            mounted.insert((source.to_ascii_lowercase(), at), (stored, owner_position));
            let [x, y, z] = owner_position;
            for (label, position) in [
                ("offset the owner position", [x + 100.0, y, z]),
                ("clear the position", [0.0; 3]),
            ] {
                if stored != position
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
        let navigation = saved_state(set)?;
        row.census.add(&navigation, refs);
        if let Some(node) = saved_owner(record, refs, &mut row.owners) {
            if let Some(&(authored, owner_position)) =
                mounted.get(&(node.document.clone(), node.entity))
            {
                bump(&mut row.owners, "matched owners");
                let comparison = row
                    .compared_to_authored_by_area_role
                    .entry(navigation.last_role(refs))
                    .or_default();
                bump(comparison, compare(navigation.last_position, authored));
                bump(
                    &mut row.compared_to_mounted_world_position,
                    compare(navigation.last_position, owner_position),
                );
            } else {
                bump(&mut row.owners, "owner without authored Navigation");
            }
        }
        Ok(())
    })?;
    Ok(report)
}
