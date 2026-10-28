//! Read-only catalogue of the localisation keys eCLocString can resolve (Rev.2045).
//!
//! eCLocAdmin2::ProcessPrefixes registers every `data/ini/loc.ini` section (`prefix`, `bin`) with
//! FFC CFXTableMap. eCLocString::ExistsID/GetText -> CFXLocString -> CFXTableMap::HasKey: a key
//! with `:` selects a table by prefix, any other key is searched in every registered table, and
//! CFXTable::FindRowIndex lowercases the key first. Pinned by tools/check-gameplay-map-domain.py.
//! Only ASCII keys without `:` are accepted: native Unicode lowercasing and the prefix form are not
//! reviewed. Text cells are not inspected; an existing key is not a review of its text.
use crate::{tab::Tab, vfs::GameVfs};
use std::collections::BTreeSet;

pub const CONFIG: &str = "data/ini/loc.ini";
pub const STRINGS_SCOPE: &str = "data/compiled/strings";
const BIN_PREFIX: &str = "#g3:/data/compiled/strings/";
pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct LocCatalogue {
    tables: Vec<String>,
    keys: BTreeSet<String>,
}
impl LocCatalogue {
    /// `bin` table file names of loc.ini in section order. Every section needs a unique nonempty
    /// prefix and a compiled `.tab` path; anything else is refused rather than guessed.
    pub fn parse_config(text: &str) -> Result<Vec<String>> {
        let mut sections: Vec<(Option<String>, Option<String>)> = Vec::new();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with([';', '#']) {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                sections.push((None, None));
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("{CONFIG}: unexpected line {line:?}"))?;
            let section = sections
                .last_mut()
                .ok_or_else(|| format!("{CONFIG}: entry outside a section"))?;
            let slot = match key.trim().to_ascii_lowercase().as_str() {
                "prefix" => &mut section.0,
                "bin" => &mut section.1,
                "csv" => continue,
                other => return Err(format!("{CONFIG}: unreviewed key {other:?}")),
            };
            if slot.replace(value.trim().to_owned()).is_some() {
                return Err(format!("{CONFIG}: duplicate {key}"));
            }
        }
        let mut prefixes = BTreeSet::new();
        let mut tables = Vec::new();
        for (prefix, bin) in sections {
            let (Some(prefix), Some(bin)) = (prefix, bin) else {
                return Err(format!("{CONFIG}: section without prefix or bin"));
            };
            if prefix.is_empty() || !prefixes.insert(prefix.to_ascii_lowercase()) {
                return Err(format!("{CONFIG}: empty or duplicate prefix {prefix:?}"));
            }
            let file = bin
                .get(BIN_PREFIX.len()..)
                .filter(|_| bin[..BIN_PREFIX.len()].eq_ignore_ascii_case(BIN_PREFIX))
                .filter(|f| {
                    f.len() > 4
                        && f.to_ascii_lowercase().ends_with(".tab")
                        && !f.contains(['/', '\\'])
                })
                .ok_or_else(|| format!("{CONFIG}: unreviewed bin path {bin:?}"))?;
            tables.push(file.to_owned());
        }
        if tables.is_empty() {
            return Err(format!("{CONFIG}: no tables"));
        }
        Ok(tables)
    }
    /// Union of the key columns; non-ASCII keys are skipped (they can never match a lookup).
    pub fn from_tables<'a>(tables: impl IntoIterator<Item = (&'a str, &'a Tab)>) -> Self {
        let mut names = Vec::new();
        let mut keys = BTreeSet::new();
        for (name, tab) in tables {
            names.push(name.to_owned());
            if let Some(column) = tab.columns.first() {
                keys.extend(
                    column
                        .rows
                        .iter()
                        .filter(|k| !k.is_empty() && k.is_ascii())
                        .map(|k| k.to_ascii_lowercase()),
                );
            }
        }
        Self {
            tables: names,
            keys,
        }
    }
    /// loc.ini from the physical game root (mountlist `[Physical] ini=data/ini`), tables through
    /// the mounted VFS so loose `data/compiled/strings/<table>.tab` overrides win as in game.
    pub fn load(vfs: &GameVfs) -> Result<Self> {
        let config = std::fs::read(vfs.root.join(CONFIG)).map_err(|e| format!("{CONFIG}: {e}"))?;
        let config = String::from_utf8(config).map_err(|_| format!("{CONFIG}: not UTF-8"))?;
        let mut tables = Vec::new();
        for file in Self::parse_config(&config)? {
            let entry = vfs.find(STRINGS_SCOPE, &file).map_err(|e| e.to_string())?;
            let data = vfs.read(entry).map_err(|e| e.to_string())?;
            let tab = Tab::read(&data).map_err(|e| format!("{}: {e}", vfs.source(entry)))?;
            tables.push((file, tab));
        }
        Ok(Self::from_tables(tables.iter().map(|(f, t)| (f.as_str(), t))))
    }
    /// Native case-insensitive whole-key match; no trimming, prefix form or non-ASCII.
    pub fn contains(&self, key: &str) -> bool {
        !key.is_empty()
            && key.is_ascii()
            && !key.contains(':')
            && self.keys.contains(&key.to_ascii_lowercase())
    }
    pub fn tables(&self) -> &[String] {
        &self.tables
    }
    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab::Column;

    fn tab(keys: &[&str]) -> Tab {
        Tab {
            version: 1,
            format: 1,
            filetime: 0,
            columns: vec![Column {
                version: 1,
                name: "ID".into(),
                rows: keys.iter().map(|k| (*k).into()).collect(),
            }],
        }
    }

    #[test]
    fn config_lists_compiled_tables_and_refuses_unreviewed_sections() {
        let ok = "\u{feff}[default]\nprefix=default\ncsv=#G3:/Data/Raw/Strings/strings.csv\n\
                  bin=#G3:/Data/Compiled/Strings/strings.tab\n\n[hud2]\nprefix=hud2\n\
                  bin=#g3:/data/compiled/strings/HUD2.TAB\n";
        assert_eq!(
            LocCatalogue::parse_config(ok).unwrap(),
            ["strings.tab", "HUD2.TAB"]
        );
        for bad in [
            "",
            "prefix=a\n",
            "[a]\nprefix=a\n",
            "[a]\nbin=#G3:/Data/Compiled/Strings/a.tab\n",
            "[a]\nprefix=\nbin=#G3:/Data/Compiled/Strings/a.tab\n",
            "[a]\nprefix=a\nbin=#G3:/Data/Raw/Strings/a.tab\n",
            "[a]\nprefix=a\nbin=#G3:/Data/Compiled/Strings/sub/a.tab\n",
            "[a]\nprefix=a\nbin=#G3:/Data/Compiled/Strings/a.csv\n",
            "[a]\nprefix=a\nprefix=b\nbin=#G3:/Data/Compiled/Strings/a.tab\n",
            "[a]\nprefix=a\nbin=#G3:/Data/Compiled/Strings/a.tab\nlang=x\n",
            "[a]\nprefix=A\nbin=#G3:/Data/Compiled/Strings/a.tab\n\
             [b]\nprefix=a\nbin=#G3:/Data/Compiled/Strings/b.tab\n",
            "[a]\nprefix=a\nbin=#G3:/Data/Compiled/Strings/a.tab\njunk\n",
        ] {
            assert!(LocCatalogue::parse_config(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn keys_match_case_insensitively_across_tables_without_prefix_or_trimming() {
        let (a, b) = (tab(&["HUD2_Written_Map_Default", "", "Ключ"]), tab(&["FO_It_Map"]));
        let loc = LocCatalogue::from_tables([("hud2.tab", &a), ("focus.tab", &b)]);
        assert_eq!((loc.tables(), loc.len()), (&["hud2.tab".to_owned(), "focus.tab".into()][..], 2));
        for key in ["HUD2_Written_Map_Default", "hud2_written_map_default", "fo_it_map"] {
            assert!(loc.contains(key), "{key}");
        }
        for key in [
            "",
            " HUD2_Written_Map_Default",
            "HUD2_Written_Map_Default ",
            "hud2:HUD2_Written_Map_Default",
            "HUD2_Written_Map",
            "Ключ",
        ] {
            assert!(!loc.contains(key), "{key:?}");
        }
    }
}
