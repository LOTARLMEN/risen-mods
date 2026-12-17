//! Ordered Interaction bindings written by the compiled navigation map.

use super::{
    EntityProxy, HelperTestResults, Reader, Result, StrRef, Writer, read_array, read_set_proxy,
    write_array, write_set_proxy,
};

const PATH: &str = "gCNavPath_PS";

#[derive(Debug)]
pub struct InteractionBinding {
    /// String-table index of the Interaction property-set class, if present.
    pub interaction_class: Option<StrRef>,
    pub interaction: EntityProxy,
    /// String-table index of the cached area property-set class, if present.
    pub area_class: Option<StrRef>,
    pub area: EntityProxy,
    area_is_path: bool,
}

impl InteractionBinding {
    /// Flag the loader derives from the cached class when the Interaction resolves.
    /// The flag is independent of whether the area entity resolves.
    pub fn area_is_path(&self) -> bool {
        self.area_is_path
    }
}

#[derive(Debug)]
pub struct InteractionBindings<'a> {
    bindings: Vec<InteractionBinding>,
    remaining_graph: &'a [u8],
    strings: &'a [String],
}

impl<'a> InteractionBindings<'a> {
    pub(super) fn read(graph: &'a [u8], strings: &'a [String]) -> Result<Self> {
        let mut r = Reader::new(graph);
        let bindings = read_array(&mut r, 12, |r| {
            let (interaction_class, interaction) =
                read_set_proxy(r, strings, &["gCInteraction_PS"])?;
            let (area_class, area) = read_set_proxy(r, strings, &["gCNavZone_PS", PATH])?;
            let area_is_path =
                area_class.is_some_and(|class| strings[usize::from(class.0)] == PATH);
            Ok(InteractionBinding {
                interaction_class,
                interaction,
                area_class,
                area,
                area_is_path,
            })
        })?;
        Ok(Self {
            bindings,
            remaining_graph: r.bytes(r.remaining())?,
            strings,
        })
    }

    /// Keep every serialized row, including empty and repeated proxies.
    pub fn bindings(&self) -> &[InteractionBinding] {
        &self.bindings
    }

    pub fn remaining_graph(&self) -> &[u8] {
        self.remaining_graph
    }

    /// Inspect the FreePoint and NavOffset test results after the binding pairs.
    pub fn helper_test_results(&self) -> Result<HelperTestResults<'a>> {
        HelperTestResults::read(self.remaining_graph, self.strings)
    }

    /// Reassemble the bytes after the path topology for round-trip checks.
    pub fn reconstructed_graph(&self) -> Vec<u8> {
        let mut w = Writer::default();
        write_array(&mut w, &self.bindings, |w, binding| {
            write_set_proxy(w, binding.interaction_class, &binding.interaction);
            write_set_proxy(w, binding.area_class, &binding.area);
        });
        w.bytes(self.remaining_graph);
        w.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Vec<u8>, Vec<String>, usize) {
        let strings = ["gCInteraction_PS", "gCNavZone_PS", PATH]
            .map(str::to_owned)
            .to_vec();
        let mut w = Writer::default();
        w.bytes(&[1, 3, 0, 0, 0]);
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        w.bytes(&[1, 0, 0, 1, 0, 0]);
        for target_class in [1, 2] {
            w.bytes(&[1, 0, 1, 0, 0, 1, 0, 1]);
            w.bytes(&[0x42; 16]);
            w.u32(29);
            w.bytes(&[1, 0, 1, target_class, 0, 1, 0]);
            w.u8(u8::from(target_class == 1));
            if target_class == 1 {
                w.bytes(&[0x84; 16]);
                w.u32(91);
            }
        }
        let prefix = w.buf.len();
        w.bytes(&[0xf1, 0]);
        (w.buf, strings, prefix)
    }

    #[test]
    fn interaction_bindings_preserve_empty_and_repeated_rows_in_order() {
        let (bytes, strings, _) = fixture();
        let bindings = InteractionBindings::read(&bytes, &strings).unwrap();
        let [empty, zone, path] = bindings.bindings() else {
            panic!("expected three bindings")
        };
        assert!(empty.interaction_class.is_none() && empty.interaction.id.is_none());
        assert!(empty.area_class.is_none() && empty.area.id.is_none());
        assert_eq!(zone.interaction_class, Some(StrRef(0)));
        assert_eq!(zone.interaction.id.unwrap().extra, 29);
        assert_eq!(zone.interaction.id, path.interaction.id);
        assert_eq!(zone.area_class, Some(StrRef(1)));
        assert_eq!(zone.area.id.unwrap().extra, 91);
        assert!(!zone.area_is_path());
        assert_eq!(path.area_class, Some(StrRef(2)));
        assert!(path.area.id.is_none() && path.area_is_path());
        assert_eq!(bindings.remaining_graph(), &[0xf1, 0]);
        assert_eq!(bindings.reconstructed_graph(), bytes);
    }

    #[test]
    fn interaction_bindings_refuse_malformed_counts_and_proxies() {
        let (bytes, strings, prefix) = fixture();
        for end in 0..prefix {
            assert!(
                InteractionBindings::read(&bytes[..end], &strings).is_err(),
                "accepted truncation at {end}"
            );
        }
        for (offset, value, message) in [
            (0, 0, "array marker"),
            (4, 255, "array count"),
            (7, 2, "property-set proxy presence"),
            (14, 2, "entity proxy version"),
            (20, 1, "proxy class"),
            (20, 3, "string index"),
            (48, 0, "proxy class"),
            (52, 2, "entity proxy presence"),
        ] {
            let mut bad = bytes.clone();
            bad[offset] = value;
            let error = InteractionBindings::read(&bad, &strings).unwrap_err();
            assert!(error.msg.contains(message), "offset {offset}: {error}");
        }
    }
}
