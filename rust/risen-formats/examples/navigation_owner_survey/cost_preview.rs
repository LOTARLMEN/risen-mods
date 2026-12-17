//! Independent raw-wire verification of planned XNAV cost fields.

use risen_formats::{
    archive::Archive,
    xnav::{AreaGraph, Grid},
};
use std::collections::{BTreeMap, BTreeSet};

const EDGE_SIZE: usize = 12;
const ARRAY_HEADER_SIZE: usize = 5;
const ARCHIVE_HEADER_SIZE: usize = 14;

fn offsets(graph: &AreaGraph<'_>, bytes: &[u8]) -> Result<Vec<Vec<usize>>, String> {
    let mut end = bytes.len() - graph.remaining_graph().len();
    let mut rows = Vec::with_capacity(graph.nodes().len());
    for edges in graph.adjacency().iter().rev() {
        let size = ARRAY_HEADER_SIZE + EDGE_SIZE * edges.len();
        let start = end.checked_sub(size).ok_or("truncated adjacency row")?;
        if bytes[start] != 1
            || bytes[start + 1..start + ARRAY_HEADER_SIZE] != (edges.len() as u32).to_le_bytes()
        {
            return Err("adjacency count does not match the original wire".into());
        }
        let mut offsets = Vec::with_capacity(edges.len());
        for (at, edge) in edges.iter().enumerate() {
            let offset = start + ARRAY_HEADER_SIZE + EDGE_SIZE * at;
            if bytes[offset..offset + 4] != edge.cost.to_bits().to_le_bytes()
                || bytes[offset + 4] != u8::from(edge.through_path)
                || bytes[offset + 5..offset + 8] != edge.padding
                || bytes[offset + 8..offset + 12] != edge.target.to_le_bytes()
            {
                return Err("adjacency edge does not match the original wire".into());
            }
            offsets.push(offset);
        }
        rows.push(offsets);
        end = start;
    }
    rows.reverse();
    Ok(rows)
}

pub(super) fn verify(
    archive: &Archive,
    graph_bytes: &[u8],
    graph: &AreaGraph<'_>,
    changes: &BTreeMap<(usize, usize), u32>,
) -> Result<usize, Box<dyn std::error::Error>> {
    if !archive.body.ends_with(graph_bytes) || !graph.remaining_graph().is_empty() {
        return Err("cost preview requires a complete graph at the end of the cache body".into());
    }
    let graph_start = archive.body.len() - graph_bytes.len();
    let offsets = offsets(graph, graph_bytes)?;
    let mut fields = BTreeMap::new();
    for (&(row, slot), &cost) in changes {
        let offset = *offsets
            .get(row)
            .and_then(|slots| slots.get(slot))
            .ok_or("cost field is out of range")?;
        if fields.insert(graph_start + offset, cost).is_some() {
            return Err("duplicate archive cost field offset".into());
        }
    }

    let mut preview = archive.clone();
    for (&offset, &cost) in &fields {
        preview.body[offset..offset + 4].copy_from_slice(&cost.to_le_bytes());
    }
    let bytes = preview.write();
    let original = archive.write();
    let field_bytes: BTreeSet<_> = fields
        .keys()
        .flat_map(|&offset| {
            let offset = ARCHIVE_HEADER_SIZE + offset;
            offset..offset + 4
        })
        .collect();
    if bytes.len() != original.len() || field_bytes.len() != changes.len() * 4 {
        return Err("cost field positions overlap or change the archive size".into());
    }
    let mut changed_offsets = BTreeSet::new();
    for (offset, (a, b)) in bytes.iter().zip(&original).enumerate() {
        if a != b {
            changed_offsets.insert(offset);
        }
    }
    if !changed_offsets.is_subset(&field_bytes) {
        return Err("cost preview changed bytes outside the planned fields".into());
    }

    let readback = Archive::read(&bytes)?;
    let grid = Grid::read(&readback)?;
    let geometry = grid.geometry()?;
    let zones = geometry.zone_topology()?;
    let circles = zones.circle_clusters()?;
    let paths = circles.path_topology()?;
    let interactions = paths.interaction_bindings()?;
    let helpers = interactions.helper_test_results()?;
    let after = helpers.area_graph()?;
    if after.reconstructed_graph() != helpers.remaining_graph()
        || after
            .adjacency()
            .iter()
            .map(Vec::len)
            .ne(graph.adjacency().iter().map(Vec::len))
    {
        return Err("updated graph did not round trip with its original edge counts".into());
    }
    for (row, edges) in after.adjacency().iter().enumerate() {
        for (slot, edge) in edges.iter().enumerate() {
            let original = graph.adjacency()[row][slot].cost.to_bits();
            let expected = changes.get(&(row, slot)).map_or(original, |&cost| cost);
            if edge.cost.to_bits() != expected {
                return Err(
                    format!("unexpected cost after readback at node {row}, edge {slot}").into(),
                );
            }
        }
    }
    for &offset in fields.keys() {
        preview.body[offset..offset + 4].copy_from_slice(&archive.body[offset..offset + 4]);
    }
    if preview.write() != original {
        return Err("restoring the reviewed cost fields changed unrelated bytes".into());
    }
    Ok(changed_offsets.len())
}
