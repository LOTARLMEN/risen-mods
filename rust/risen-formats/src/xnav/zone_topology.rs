//! Cached zone fields and ordered indices into the compiled geometry lists.

use super::{
    CircleClusters, EntityProxy, Reader, Result, StrRef, Writer, array_count, read_array,
    read_indices, read_set_proxy, write_array, write_set_proxy,
};

#[derive(Debug)]
pub struct ZoneLinks {
    pub nav_test_result: u32,
    /// String-table index of the class in the property-set proxy, if present.
    pub class: Option<StrRef>,
    pub entity: EntityProxy,
    pub net_index: u32,
    pub negative_zones: Vec<u32>,
    pub collision_circles: Vec<u32>,
    pub preferred_paths: Vec<u32>,
}

#[derive(Debug)]
pub struct ZoneTopology<'a> {
    zones: Vec<ZoneLinks>,
    remaining_graph: &'a [u8],
    circle_count: usize,
    strings: &'a [String],
}

impl<'a> ZoneTopology<'a> {
    pub(super) fn read(
        graph: &'a [u8],
        strings: &'a [String],
        [negative_count, circle_count, preferred_count]: [usize; 3],
    ) -> Result<Self> {
        let mut r = Reader::new(graph);
        let test_results = read_array(&mut r, 4, |r| r.u32())?;
        if array_count(&mut r, 25)? != test_results.len() {
            return r.err("zone test-result and topology counts differ");
        }
        let mut zones = Vec::with_capacity(test_results.len());
        for nav_test_result in test_results {
            let (class, entity) = read_set_proxy(&mut r, strings, &["gCNavZone_PS"])?;
            let net_index = r.u32()?;
            zones.push(ZoneLinks {
                nav_test_result,
                class,
                entity,
                net_index,
                negative_zones: read_indices(&mut r, negative_count, "negative-zone topology")?,
                collision_circles: read_indices(&mut r, circle_count, "collision-circle topology")?,
                preferred_paths: read_indices(&mut r, preferred_count, "preferred-path topology")?,
            });
        }
        Ok(Self {
            zones,
            remaining_graph: r.bytes(r.remaining())?,
            circle_count,
            strings,
        })
    }

    pub fn zones(&self) -> &[ZoneLinks] {
        &self.zones
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the per-area circle lists using the decoded geometry's index range.
    pub fn circle_clusters(&self) -> Result<CircleClusters<'a>> {
        CircleClusters::read(self.remaining_graph, self.circle_count, self.strings)
    }

    /// Reassemble the bytes after the geometry arrays for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.zones, |w, zone| w.u32(zone.nav_test_result));
        write_array(&mut w, &self.zones, |w, zone| {
            write_set_proxy(w, zone.class, &zone.entity);
            w.u32(zone.net_index);
            for indices in [
                &zone.negative_zones,
                &zone.collision_circles,
                &zone.preferred_paths,
            ] {
                write_array(w, indices, |w, index| w.u32(*index));
            }
        });
        w.bytes(self.remaining_graph);
        w.buf
    }
}
