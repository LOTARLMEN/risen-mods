//! Cached navigation test results for FreePoint and NavOffset property sets.

use super::{
    AreaGraph, EntityProxy, Reader, Result, StrRef, Writer, read_array, read_set_proxy,
    write_array, write_set_proxy,
};

#[derive(Debug)]
pub struct HelperTestRecord {
    /// String-table index of the property-set class, if present.
    pub class: Option<StrRef>,
    pub entity: EntityProxy,
    pub nav_test_result: u32,
}

#[derive(Debug)]
pub struct HelperTestResults<'a> {
    free_points: Vec<HelperTestRecord>,
    nav_offsets: Vec<HelperTestRecord>,
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> HelperTestResults<'a> {
    pub(super) fn read(graph: &'a [u8], strings: &'a [String]) -> Result<Self> {
        let mut r = Reader::new(graph);
        let read_records = |r: &mut Reader<'_>, class| {
            read_array(r, 10, |r| {
                let (class, entity) = read_set_proxy(r, strings, &[class])?;
                Ok(HelperTestRecord {
                    class,
                    entity,
                    nav_test_result: r.u32()?,
                })
            })
        };
        let free_points = read_records(&mut r, "gCAIHelper_FreePoint_PS")?;
        let nav_offsets = read_records(&mut r, "gCNavOffset_PS")?;
        Ok(Self {
            free_points,
            nav_offsets,
            remaining_graph: r.bytes(r.remaining())?,
            strings,
        })
    }

    pub fn free_points(&self) -> &[HelperTestRecord] {
        &self.free_points
    }

    pub fn nav_offsets(&self) -> &[HelperTestRecord] {
        &self.nav_offsets
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the area graph after the helper test-result tables.
    pub fn area_graph(&self) -> Result<AreaGraph<'a>> {
        AreaGraph::read(self.remaining_graph, self.strings)
    }

    /// Reassemble the bytes after the Interaction binding pairs for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        let mut w = Writer::default();
        for records in [&self.free_points, &self.nav_offsets] {
            write_array(&mut w, records, |w, record| {
                write_set_proxy(w, record.class, &record.entity);
                w.u32(record.nav_test_result);
            });
        }
        w.bytes(self.remaining_graph);
        w.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, Vec<String>, usize) {
        let strings = vec!["gCNavOffset_PS".into(), "gCAIHelper_FreePoint_PS".into()];
        let mut w = Writer::default();
        w.bytes(&[1, 2, 0, 0, 0]);
        w.bytes(&[1, 0, 1, 1, 0, 1, 0, 1]);
        w.bytes(&[0x29; 16]);
        w.u32(7);
        w.u32(14);
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        w.u32(u32::MAX);
        w.bytes(&[1, 1, 0, 0, 0]);
        w.bytes(&[1, 0, 1, 0, 0, 1, 0, 1]);
        w.bytes(&[0x29; 16]);
        w.u32(3);
        w.u32(16);
        let prefix = w.buf.len();
        w.bytes(&[0x6c, 0]);
        (w.buf, strings, prefix)
    }

    #[test]
    fn helper_test_results_keep_raw_values_and_class_order() {
        let (bytes, strings, _) = fixture();
        let results = HelperTestResults::read(&bytes, &strings).unwrap();
        let [free_point, empty] = results.free_points() else {
            panic!("expected two free points")
        };
        let [offset] = results.nav_offsets() else {
            panic!("expected one navigation offset")
        };
        assert_eq!(free_point.class, Some(StrRef(1)));
        assert_eq!(free_point.entity.id.unwrap().extra, 7);
        assert_eq!(free_point.nav_test_result, 14);
        assert!(empty.class.is_none() && empty.entity.id.is_none());
        assert_eq!(empty.nav_test_result, u32::MAX);
        assert_eq!(offset.class, Some(StrRef(0)));
        assert_eq!(offset.entity.id.unwrap().extra, 3);
        assert_eq!(offset.nav_test_result, 16);
        assert_eq!(results.remaining_graph(), &[0x6c, 0]);
        assert_eq!(results.reconstructed_graph(), bytes);
    }

    #[test]
    fn helper_test_results_reject_invalid_frames() {
        let (bytes, strings, prefix) = fixture();
        for end in 0..prefix {
            assert!(
                HelperTestResults::read(&bytes[..end], &strings).is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, expected) in [
            (0, 0, "array marker"),
            (4, 255, "array count"),
            (8, 0, "proxy class"),
            (12, 2, "entity proxy presence"),
            (47, 0, "array marker"),
            (55, 1, "proxy class"),
            (55, 2, "string index"),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let error = HelperTestResults::read(&bad, &strings).unwrap_err();
            assert!(error.msg.contains(expected), "offset {offset}: {error}");
        }
    }
}
