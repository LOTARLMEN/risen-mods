//! Read-only native eCDocArchive name catalogue; sequence bodies remain opaque.
use super::Result;
use crate::{archive::Archive, bin_io::Reader, props::PropertyObject, vfs::GameVfs};
use std::collections::BTreeMap;

pub const LIBRARY_SCOPE: &str = "data/compiled/library";
pub const LIBRARY_FILE: &str = "compiled_effects.bin";

/// Lowercase extensionless file titles, like eCDocObject::GetFileKey. ASCII only: non-ASCII
/// native locale folding has not been reviewed. A key match is not a command/dependency review.
#[derive(Debug, Clone)]
pub struct EffectLibrary {
    titles: BTreeMap<String, String>,
}
impl EffectLibrary {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let archive = Archive::read(bytes).map_err(|e| format!("effect library: {e}"))?;
        let mut r = Reader::new(&archive.body);
        let err = |e: crate::bin_io::ParseError| format!("effect library: {e}");
        if r.bytes(5).map_err(err)? != b"V001\x01" {
            return Err("effect library: unexpected archive header".into());
        }
        let count = r.u32().map_err(err)? as usize;
        if count > r.remaining() / 10 {
            return Err("effect library: document count exceeds title table".into());
        }
        let mut ordered = Vec::with_capacity(count);
        for _ in 0..count {
            r.bytes(8).map_err(err)?;
            let index = r.u16().map_err(err)? as usize;
            ordered.push(
                archive
                    .strings
                    .get(index)
                    .ok_or("effect library: invalid title index")?
                    .clone(),
            );
        }
        let mut titles = BTreeMap::new();
        for title in ordered {
            let object = PropertyObject::read(&mut r, &archive.strings).map_err(err)?;
            if object.class(&archive.strings) != "gCEffectCommandSequence2" {
                return Err(format!(
                    "effect library: {title:?} is not a gCEffectCommandSequence2"
                ));
            }
            if !title.is_ascii() {
                return Err(format!("effect library: non-ASCII title {title:?}"));
            }
            let lower = title.to_ascii_lowercase();
            let key = lower
                .strip_suffix(".xeff")
                .ok_or_else(|| format!("effect library: title {title:?} without .xeff"))?;
            if key.is_empty() || key.contains(['/', '\\', '\0']) {
                return Err(format!("effect library: invalid title {title:?}"));
            }
            if titles.insert(key.to_owned(), title.clone()).is_some() {
                return Err(format!("effect library: duplicate key {title:?}"));
            }
        }
        if r.remaining() != 0 {
            return Err("effect library: trailing archive body bytes".into());
        }
        Ok(Self { titles })
    }
    pub fn load(vfs: &GameVfs) -> Result<Self> {
        let entry = vfs
            .find(LIBRARY_SCOPE, LIBRARY_FILE)
            .map_err(|e| e.to_string())?;
        Self::parse(&vfs.read(entry).map_err(|e| e.to_string())?)
    }
    /// Case-insensitive ASCII key; deliberately no trimming or extension stripping at lookup.
    pub fn contains(&self, name: &str) -> bool {
        name.is_ascii() && self.titles.contains_key(&name.to_ascii_lowercase())
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.titles.iter()
    }
}
