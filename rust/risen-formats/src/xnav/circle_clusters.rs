//! Area-keyed collision-circle adjacency in the compiled navigation cache.

use super::{
    PathTopology, PropertyId, Reader, Result, Writer, read_array, read_index, read_indices,
    write_array,
};

#[derive(Debug)]
pub struct CircleClusterRecord {
    pub circle_index: u32,
    pub groups: Vec<CircleClusterGroup>,
}

#[derive(Debug)]
pub struct CircleClusterGroup {
    pub area_id: PropertyId,
    pub neighbor_indices: Vec<u32>,
}

#[derive(Debug)]
pub struct CircleClusters<'a> {
    records: Vec<CircleClusterRecord>,
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> CircleClusters<'a> {
    pub(super) fn read(
        graph: &'a [u8],
        circle_count: usize,
        strings: &'a [String],
    ) -> Result<Self> {
        let mut r = Reader::new(graph);
        let records = read_array(&mut r, 9, |r| {
            Ok(CircleClusterRecord {
                circle_index: read_index(r, circle_count, "cluster circle")?,
                groups: read_array(r, 25, |r| {
                    Ok(CircleClusterGroup {
                        area_id: PropertyId::read(r)?,
                        neighbor_indices: read_indices(r, circle_count, "cluster neighbor")?,
                    })
                })?,
            })
        })?;
        Ok(Self {
            records,
            remaining_graph: r.bytes(r.remaining())?,
            strings,
        })
    }

    pub fn records(&self) -> &[CircleClusterRecord] {
        &self.records
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the navigation path records that follow the circle clusters.
    pub fn path_topology(&self) -> Result<PathTopology<'a>> {
        PathTopology::read(self.remaining_graph, self.strings)
    }

    /// Reassemble the bytes after zone topology for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.records, |w, record| {
            w.u32(record.circle_index);
            write_array(w, &record.groups, |w, group| {
                group.area_id.write(w);
                write_array(w, &group.neighbor_indices, |w, index| w.u32(*index));
            });
        });
        w.bytes(self.remaining_graph);
        w.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, usize) {
        let mut w = Writer::default();
        w.bytes(&[1, 2, 0, 0, 0]);
        w.u32(3);
        w.bytes(&[1, 2, 0, 0, 0]);
        w.bytes(&[0x12; 16]);
        w.u32(17);
        w.bytes(&[1, 3, 0, 0, 0]);
        for index in [2, 1, 2] {
            w.u32(index);
        }
        w.bytes(&[0x54; 16]);
        w.u32(5);
        w.bytes(&[1, 0, 0, 0, 0]);
        w.u32(0);
        w.bytes(&[1, 0, 0, 0, 0]);
        let prefix = w.buf.len();
        w.bytes(&[0xda, 0x70]);
        (w.buf, prefix)
    }

    #[test]
    fn circle_clusters_preserve_sparse_records_and_ordered_neighbors() {
        let (bytes, _) = fixture();
        let clusters = CircleClusters::read(&bytes, 4, &[]).unwrap();
        let [first, second] = clusters.records() else {
            panic!("expected two circle records");
        };
        assert_eq!((first.circle_index, second.circle_index), (3, 0));
        assert!(second.groups.is_empty());
        assert_eq!(
            first.groups[0].area_id,
            PropertyId {
                guid: [0x12; 16],
                extra: 17
            }
        );
        assert_eq!(first.groups[0].neighbor_indices, [2, 1, 2]);
        assert_eq!(first.groups[1].area_id.guid, [0x54; 16]);
        assert!(first.groups[1].neighbor_indices.is_empty());
        assert_eq!(clusters.remaining_graph(), &[0xda, 0x70]);
        assert_eq!(clusters.reconstructed_graph(), bytes);
    }

    #[test]
    fn circle_clusters_reject_bad_framing_and_indices() {
        let (bytes, prefix) = fixture();
        for end in 0..prefix {
            assert!(
                CircleClusters::read(&bytes[..end], 4, &[]).is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (4, 0xff, "array count"),
            (5, 4, "cluster circle index"),
            (9, 2, "array marker"),
            (34, 0, "array marker"),
            (39, 4, "cluster neighbor index"),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let error = CircleClusters::read(&bad, 4, &[]).unwrap_err();
            assert!(
                error.msg.contains(expected),
                "unexpected error at {offset}: {error}"
            );
        }
    }
}
