//! Network indices and cached intersection properties of navigation paths.

use super::{
    EntityProxy, InteractionBindings, Reader, Result, StrRef, Writer, array_count, read_array,
    read_set_proxy, write_array, write_count, write_set_proxy,
};

#[derive(Debug)]
pub struct PathIntersection {
    pub center: [f32; 3],
    pub margin1: [f32; 3],
    pub margin2: [f32; 3],
}

impl PathIntersection {
    pub(super) fn vectors(&self) -> [[f32; 3]; 3] {
        [self.center, self.margin1, self.margin2]
    }

    fn read(r: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            center: r.f32s()?,
            margin1: r.f32s()?,
            margin2: r.f32s()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.f32s(&self.center);
        w.f32s(&self.margin1);
        w.f32s(&self.margin2);
    }
}

#[derive(Debug)]
pub struct PathRecord {
    pub nav_test_result: u32,
    /// String-table index of the class in the property-set proxy, if present.
    pub class: Option<StrRef>,
    pub entity: EntityProxy,
    pub net_index: u32,
    pub zone_a: PathIntersection,
    pub zone_b: PathIntersection,
}

#[derive(Debug)]
pub struct PathTopology<'a> {
    paths: Vec<PathRecord>,
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> PathTopology<'a> {
    pub(super) fn read(graph: &'a [u8], strings: &'a [String]) -> Result<Self> {
        let mut r = Reader::new(graph);
        let test_results = read_array(&mut r, 4, |r| r.u32())?;
        if array_count(&mut r, 82)? != test_results.len() {
            return r.err("path test-result and topology counts differ");
        }
        let mut paths = Vec::with_capacity(test_results.len());
        for nav_test_result in test_results {
            let (class, entity) = read_set_proxy(&mut r, strings, &["gCNavPath_PS"])?;
            paths.push(PathRecord {
                nav_test_result,
                class,
                entity,
                net_index: r.u32()?,
                zone_a: PathIntersection::read(&mut r)?,
                zone_b: PathIntersection::read(&mut r)?,
            });
        }
        Ok(Self {
            paths,
            remaining_graph: r.bytes(r.remaining())?,
            strings,
        })
    }

    pub fn paths(&self) -> &[PathRecord] {
        &self.paths
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the ordered Interaction binding pairs after the path records.
    pub fn interaction_bindings(&self) -> Result<InteractionBindings<'a>> {
        InteractionBindings::read(self.remaining_graph, self.strings)
    }

    /// Reassemble the bytes after circle clusters for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        self.with_intersections(None)
    }

    pub(super) fn with_intersections(
        &self,
        replacement: Option<(usize, &[PathIntersection; 2])>,
    ) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.paths, |w, path| w.u32(path.nav_test_result));
        write_count(&mut w, self.paths.len());
        for (index, path) in self.paths.iter().enumerate() {
            write_set_proxy(&mut w, path.class, &path.entity);
            w.u32(path.net_index);
            let [zone_a, zone_b] = match replacement {
                Some((target, [zone_a, zone_b])) if target == index => [zone_a, zone_b],
                _ => [&path.zone_a, &path.zone_b],
            };
            zone_a.write(&mut w);
            zone_b.write(&mut w);
        }
        w.bytes(self.remaining_graph);
        w.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, Vec<String>, usize) {
        let strings = vec!["gCNavZone_PS".into(), "gCNavPath_PS".into()];
        let mut w = Writer::default();
        w.bytes(&[1, 2, 0, 0, 0]);
        w.u32(4);
        w.u32(1);
        w.bytes(&[1, 2, 0, 0, 0]);
        w.bytes(&[1, 0, 1, 1, 0, 1, 0, 1]);
        w.bytes(&[0x89; 16]);
        w.u32(29);
        w.u32(19);
        w.f32s(&[
            1., 2., 3., 4., 5., 6., 7., 8., 9., 10., 11., 12., 13., 14., 15., 16., -0.,
        ]);
        w.u32(0x7fc0_1234);
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        w.u32(u32::MAX);
        w.f32s(&[0.; 18]);
        let prefix = w.buf.len();
        w.bytes(&[0xf1, 0x00]);
        (w.buf, strings, prefix)
    }

    #[test]
    fn path_topology_preserves_test_order_and_intersection_bits() {
        let (bytes, strings, _) = fixture();
        let topology = PathTopology::read(&bytes, &strings).unwrap();
        let [path, empty] = topology.paths() else {
            panic!("expected two path records")
        };
        assert_eq!(path.nav_test_result, 4);
        assert_eq!(path.class, Some(StrRef(1)));
        assert_eq!(path.entity.id.unwrap().extra, 29);
        assert_eq!(path.net_index, 19);
        assert_eq!(path.zone_a.center, [1., 2., 3.]);
        assert_eq!(path.zone_a.margin1, [4., 5., 6.]);
        assert_eq!(path.zone_a.margin2, [7., 8., 9.]);
        assert_eq!(path.zone_b.center, [10., 11., 12.]);
        assert_eq!(path.zone_b.margin1, [13., 14., 15.]);
        assert_eq!(
            path.zone_b.margin2.map(f32::to_bits),
            [16.0_f32.to_bits(), 0x8000_0000, 0x7fc0_1234]
        );
        assert_eq!(empty.nav_test_result, 1);
        assert!(empty.class.is_none() && empty.entity.id.is_none());
        assert_eq!(empty.net_index, u32::MAX);
        assert_eq!(topology.remaining_graph(), &[0xf1, 0]);
        assert_eq!(topology.reconstructed_graph(), bytes);

        let replacement = [
            PathIntersection {
                center: [1., 2., 3.],
                margin1: [4.; 3],
                margin2: [5.; 3],
            },
            PathIntersection {
                center: [6.; 3],
                margin1: [7.; 3],
                margin2: [8.; 3],
            },
        ];
        let updated = topology.with_intersections(Some((1, &replacement)));
        let parsed = PathTopology::read(&updated, &strings).unwrap();
        assert_eq!(parsed.paths()[1].zone_a.center, replacement[0].center);
        assert_eq!(parsed.paths()[1].zone_b.margin2, replacement[1].margin2);
        let original = std::array::from_fn(|_| PathIntersection {
            center: [0.; 3],
            margin1: [0.; 3],
            margin2: [0.; 3],
        });
        assert_eq!(parsed.with_intersections(Some((1, &original))), bytes);
    }

    #[test]
    fn path_topology_refuses_bad_pair_counts_and_proxies() {
        let (bytes, strings, prefix) = fixture();
        for end in 0..prefix {
            assert!(
                PathTopology::read(&bytes[..end], &strings).is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (13, 0, "array marker"),
            (14, 1, "topology counts differ"),
            (18, 2, "property-set proxy version"),
            (21, 0, "proxy class"),
            (21, 2, "string index"),
            (25, 2, "entity proxy presence"),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let error = PathTopology::read(&bad, &strings).unwrap_err();
            assert!(
                error.msg.contains(expected),
                "unexpected error at {offset}: {error}"
            );
        }
    }
}
