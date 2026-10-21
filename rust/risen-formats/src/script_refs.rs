//! Literal names in executable scripts and compiled libraries (dialogs, quests, ...).
//! Rev.2045 scripts and compiled infos/quests address entities by name, never by GUID:
//! no project GUID occurs in these files. Only complete literal strings are indexed:
//! script modules give NUL-terminated ASCII strings of their non-executable sections,
//! compiled libraries their GENOMFLE string tables. Names built at runtime ("%s_%d",
//! concatenation) are not covered. Matching is case-insensitive (conservative).
use crate::{
    archive::Archive,
    vfs::{GameVfs, VfsEntry},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub type Result<T> = std::result::Result<T, String>;

pub const SCRIPTS: &str = "bin/scripts";
pub const LIBRARY: &str = "data/compiled/library";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum SourceKind {
    /// `bin/scripts/*.dll`: string literals of compiled script code.
    ScriptModule,
    /// `data/compiled/library/compiled_*.bin`: infos, quests, achievements, music, ...
    CompiledLibrary,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub path: String,
    pub kind: SourceKind,
    pub strings: usize,
}

#[derive(Default)]
pub struct ScriptNames {
    sources: Vec<Source>,
    /// Lowercase literal -> indices into `sources`.
    names: BTreeMap<String, BTreeSet<usize>>,
}

const IMAGE_SCN_MEM_EXECUTE: u32 = 0x2000_0000;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Raw data of every non-executable section; malformed headers are an error, not "no strings".
fn data_sections(pe: &[u8]) -> Option<Vec<&[u8]>> {
    if pe.get(..2)? != b"MZ" {
        return None;
    }
    let nt = u32_at(pe, 0x3c)? as usize;
    if pe.get(nt..nt + 4)? != b"PE\0\0" {
        return None;
    }
    let count = u16_at(pe, nt + 6)? as usize;
    let optional = u16_at(pe, nt + 20)? as usize;
    let table = nt + 24 + optional;
    let mut out = Vec::new();
    for i in 0..count {
        let h = table + i * 40;
        let size = u32_at(pe, h + 16)? as usize;
        let offset = u32_at(pe, h + 20)? as usize;
        if u32_at(pe, h + 36)? & IMAGE_SCN_MEM_EXECUTE == 0 && size != 0 {
            out.push(pe.get(offset..offset.checked_add(size)?)?);
        }
    }
    Some(out)
}

/// NUL-terminated printable ASCII runs that start at a section start or after a NUL.
fn literals(section: &[u8]) -> impl Iterator<Item = &str> {
    section
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty() && s.iter().all(|&b| (0x20..0x7f).contains(&b)))
        .map(|s| std::str::from_utf8(s).unwrap())
}

impl ScriptNames {
    /// Every mounted script module and compiled library of the game.
    pub fn mounted(vfs: &GameVfs) -> Result<Self> {
        let mut out = Self::default();
        let mut add = |e: &VfsEntry, kind| -> Result<()> {
            let bytes = vfs.read(e).map_err(|err| format!("{}: {err}", e.path))?;
            out.add(&e.path, kind, &bytes)
        };
        for e in vfs.files(SCRIPTS, ".dll") {
            add(e, SourceKind::ScriptModule)?;
        }
        for e in vfs.files(LIBRARY, ".bin") {
            let name = e.path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
            if name.starts_with("compiled_") {
                add(e, SourceKind::CompiledLibrary)?;
            }
        }
        Ok(out)
    }

    /// Fails closed: an unreadable source would otherwise hide its names.
    pub fn add(&mut self, path: &str, kind: SourceKind, bytes: &[u8]) -> Result<()> {
        let strings: Vec<String> = match kind {
            SourceKind::ScriptModule => data_sections(bytes)
                .ok_or_else(|| format!("{path}: not a readable PE script module"))?
                .into_iter()
                .flat_map(literals)
                .map(str::to_owned)
                .collect(),
            SourceKind::CompiledLibrary => {
                Archive::read(bytes)
                    .map_err(|e| format!("{path}: compiled library string table: {e}"))?
                    .strings
            },
        };
        let index = self.sources.len();
        self.sources.push(Source {
            path: path.to_owned(),
            kind,
            strings: strings.len(),
        });
        for s in strings.into_iter().filter(|s| !s.is_empty()) {
            self.names.entry(s.to_lowercase()).or_default().insert(index);
        }
        Ok(())
    }

    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    /// Sources that contain `name` as a complete literal, ignoring case.
    pub fn mentions(&self, name: &str) -> Vec<&Source> {
        self.names
            .get(&name.to_lowercase())
            .into_iter()
            .flatten()
            .map(|&i| &self.sources[i])
            .collect()
    }
}
