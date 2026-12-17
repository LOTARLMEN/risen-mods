//! Area incidence, transition positions and weighted adjacency in XNAV v6.

use std::collections::BTreeMap;

use super::{
    EntityProxy, Reader, Result, StrRef, Writer, array_count, read_array, read_index,
    read_set_proxy, write_array, write_count, write_set_proxy,
};

const ZONE: &str = "gCNavZone_PS";
const PATH: &str = "gCNavPath_PS";

#[derive(Debug)]
pub struct GraphArea {
    pub class: Option<StrRef>,
    pub entity: EntityProxy,
    pub is_path: bool,
    pub nodes: Vec<u32>,
}

#[derive(Debug)]
pub struct GraphNode {
    pub position: [f32; 3],
    pub zone_class: Option<StrRef>,
    pub zone: EntityProxy,
    pub path_class: Option<StrRef>,
    pub path: EntityProxy,
}

#[derive(Debug)]
pub struct GraphEdge {
    pub cost: f32,
    /// True for a connection through a path, false for a connection within a zone.
    pub through_path: bool,
    /// Padding copied by the native writer as part of its 12-byte record.
    pub padding: [u8; 3],
    pub target: u32,
}

#[derive(Debug)]
pub struct AreaGraph<'a> {
    areas: Vec<GraphArea>,
    nodes: Vec<GraphNode>,
    adjacency: Vec<Vec<GraphEdge>>,
    remaining: &'a [u8],
}

fn read_flag(r: &mut Reader<'_>) -> Result<bool> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => r.err("invalid compiled area graph flag"),
    }
}

impl<'a> AreaGraph<'a> {
    pub(super) fn read(graph: &'a [u8], strings: &[String]) -> Result<Self> {
        let mut r = Reader::new(graph);
        let areas = read_array(&mut r, 12, |r| {
            let (class, entity) = read_set_proxy(r, strings, &[ZONE, PATH])?;
            let is_path = read_flag(r)?;
            let expected = if is_path { PATH } else { ZONE };
            if class.is_some_and(|class| strings[usize::from(class.0)] != expected) {
                return r.err("compiled area graph class and path flag disagree");
            }
            let nodes = read_array(r, 4, |r| r.u32())?;
            Ok(GraphArea {
                class,
                entity,
                is_path,
                nodes,
            })
        })?;
        let nodes = read_array(&mut r, 24, |r| {
            let position = r.f32s()?;
            let (zone_class, zone) = read_set_proxy(r, strings, &[ZONE])?;
            let (path_class, path) = read_set_proxy(r, strings, &[PATH])?;
            Ok(GraphNode {
                position,
                zone_class,
                zone,
                path_class,
                path,
            })
        })?;
        if let Some(&index) = areas
            .iter()
            .flat_map(|area| &area.nodes)
            .find(|&&index| index as usize >= nodes.len())
        {
            return r.err(format!(
                "compiled area graph node index {index} out of range for {} records",
                nodes.len()
            ));
        }
        if array_count(&mut r, 5)? != nodes.len() {
            return r.err("compiled area graph node and adjacency counts differ");
        }
        let adjacency = (0..nodes.len())
            .map(|_| {
                read_array(&mut r, 12, |r| {
                    Ok(GraphEdge {
                        cost: r.f32()?,
                        through_path: read_flag(r)?,
                        padding: r.array()?,
                        target: read_index(r, nodes.len(), "compiled area graph edge target")?,
                    })
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            areas,
            nodes,
            adjacency,
            remaining: r.bytes(r.remaining())?,
        })
    }

    pub fn areas(&self) -> &[GraphArea] {
        &self.areas
    }

    pub fn nodes(&self) -> &[GraphNode] {
        &self.nodes
    }

    /// The adjacency list at each index belongs to the node at the same index.
    pub fn adjacency(&self) -> &[Vec<GraphEdge>] {
        &self.adjacency
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining
    }

    pub fn reconstructed_graph(&self) -> Vec<u8> {
        self.encode(|_, node| node.position, |_, _, edge| edge.cost)
    }

    pub(super) fn with_costs(&self, costs: &BTreeMap<(usize, usize), f32>) -> Vec<u8> {
        self.with_transitions(&BTreeMap::new(), costs)
    }

    pub(super) fn with_transitions(
        &self,
        positions: &BTreeMap<usize, [f32; 3]>,
        costs: &BTreeMap<(usize, usize), f32>,
    ) -> Vec<u8> {
        self.encode(
            |index, node| positions.get(&index).copied().unwrap_or(node.position),
            |row, slot, edge| costs.get(&(row, slot)).copied().unwrap_or(edge.cost),
        )
    }

    fn encode(
        &self,
        position: impl Fn(usize, &GraphNode) -> [f32; 3],
        cost: impl Fn(usize, usize, &GraphEdge) -> f32,
    ) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.areas, |w, area| {
            write_set_proxy(w, area.class, &area.entity);
            w.u8(u8::from(area.is_path));
            write_array(w, &area.nodes, |w, index| w.u32(*index));
        });
        write_count(&mut w, self.nodes.len());
        for (index, node) in self.nodes.iter().enumerate() {
            w.f32s(&position(index, node));
            write_set_proxy(&mut w, node.zone_class, &node.zone);
            write_set_proxy(&mut w, node.path_class, &node.path);
        }
        write_count(&mut w, self.adjacency.len());
        for (row, edges) in self.adjacency.iter().enumerate() {
            write_count(&mut w, edges.len());
            for (slot, edge) in edges.iter().enumerate() {
                w.f32(cost(row, slot, edge));
                w.u8(u8::from(edge.through_path));
                w.bytes(&edge.padding);
                w.u32(edge.target);
            }
        }
        w.bytes(self.remaining);
        w.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, Vec<String>, usize) {
        let strings = vec![ZONE.into(), PATH.into()];
        let mut w = Writer::default();
        w.bytes(&[1, 1, 0, 0, 0, 1, 0, 1, 1, 0, 1, 0, 0, 1]);
        w.bytes(&[1, 1, 0, 0, 0]);
        w.u32(0);
        w.bytes(&[1, 1, 0, 0, 0]);
        w.u32(0x8000_0000);
        w.u32(0x7fc0_1234);
        w.f32(7.0);
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        w.bytes(&[1, 0, 1, 1, 0, 1, 0, 1]);
        w.bytes(&[0x42; 16]);
        w.u32(11);
        w.bytes(&[1, 1, 0, 0, 0, 1, 1, 0, 0, 0]);
        w.u32(0x7fc0_5678);
        w.bytes(&[1, 0xff, 0xce, 0]);
        w.u32(0);
        let prefix = w.buf.len();
        w.bytes(&[0xa4, 0]);
        (w.buf, strings, prefix)
    }

    #[test]
    fn area_graph_preserves_float_bits_proxy_metadata_and_edge_padding() {
        let (bytes, strings, _) = fixture();
        let graph = AreaGraph::read(&bytes, &strings).unwrap();
        assert!(graph.areas()[0].is_path);
        assert_eq!(graph.areas()[0].nodes, [0]);
        let node = &graph.nodes()[0];
        assert_eq!(
            &node.position.map(f32::to_bits)[..2],
            &[0x8000_0000, 0x7fc0_1234]
        );
        assert!(node.zone.id.is_none());
        assert_eq!(node.path.id.unwrap().extra, 11);
        let edge = &graph.adjacency()[0][0];
        assert_eq!(edge.cost.to_bits(), 0x7fc0_5678);
        assert!(edge.through_path);
        assert_eq!(edge.padding, [0xff, 0xce, 0]);
        assert_eq!(graph.remaining_graph(), &[0xa4, 0]);
        assert_eq!(graph.reconstructed_graph(), bytes);

        let position = [10., 20., 30.];
        let updated = graph.with_transitions(&BTreeMap::from([(0, position)]), &BTreeMap::new());
        let parsed = AreaGraph::read(&updated, &strings).unwrap();
        assert_eq!(parsed.nodes()[0].position, position);
        assert_eq!(
            parsed.with_transitions(&BTreeMap::from([(0, node.position)]), &BTreeMap::new()),
            bytes
        );
    }

    #[test]
    fn area_graph_refuses_malformed_flags_indices_and_adjacency_count() {
        let (bytes, strings, prefix) = fixture();
        for end in 0..prefix {
            assert!(
                AreaGraph::read(&bytes[..end], &strings).is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (13, 2, "area graph flag"),
            (13, 0, "class and path flag disagree"),
            (19, 1, "node index 1 out of range"),
            (75, 0, "node and adjacency counts differ"),
            (88, 2, "area graph flag"),
            (92, 1, "edge target index 1 out of range"),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let error = AreaGraph::read(&bad, &strings).unwrap_err();
            assert!(error.msg.contains(expected), "offset {offset}: {error}");
        }
    }
}
