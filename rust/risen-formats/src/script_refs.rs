//! Entity names used by executable scripts, native modules and compiled libraries.
//! Rev.2045 scripts and compiled infos/quests address entities by name, never by GUID:
//! no project GUID occurs in these files. Complete literal strings are indexed: script
//! and native modules give NUL-terminated ASCII strings of their non-executable sections,
//! compiled libraries their GENOMFLE string tables. Names obtained otherwise are covered
//! only by the reviewed `RULES` (Script_Game.dll Rev.2045 static RE + in-game trace,
//! notes/project-compatibility.md); each rule is active only while its evidence string
//! is a literal of the named module. Matching is case-insensitive (conservative).
use crate::{
    archive::Archive,
    props::format_value,
    tple::Tple,
    vfs::{GameVfs, VfsEntry},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

pub type Result<T> = std::result::Result<T, String>;

pub const SCRIPTS: &str = "bin/scripts";
pub const LIBRARY: &str = "data/compiled/library";
pub const TEMPLATES: &str = "data/common/templates";
/// Native modules with hard-coded entity names (`PC_Camera`, `World_MCP`, ...), next to the mountlist.
pub const NATIVE_MODULES: [&str; 3] = ["Engine.dll", "Game.dll", "Script.dll"];
/// Shorter native literals are mostly bytes of tables/code data (`Po`, `DRE`); Rev.2045 has
/// no confirmed native lookup of such a name. Script modules keep every literal.
pub const NATIVE_MIN_LITERAL: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum SourceKind {
    /// `bin/scripts/*.dll`: string literals of compiled script code.
    ScriptModule,
    /// `data/compiled/library/compiled_*.bin`: infos, quests, achievements, music, ...
    CompiledLibrary,
    /// `bin/<NATIVE_MODULES>`: string literals of the engine/game modules.
    NativeModule,
    /// `.tple` whose string property a `Rule::TemplateProperty` reads as an entity name.
    Template,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub path: String,
    pub kind: SourceKind,
    pub strings: usize,
}

/// How a source refers to a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Rule {
    /// A complete literal string of the source.
    Literal,
    /// Built at runtime by a format string: `prefix` + exactly `digits` ASCII digits.
    Pattern { prefix: &'static str, digits: usize },
    /// A string property of a template that native script code passes to an entity lookup.
    TemplateProperty { class: &'static str, property: &'static str },
    /// Native code collects every entity of this class whose name equals another one's, so
    /// any change of the carrier count changes the group (not only 1 -> 0 or 1 -> 2).
    SameNameGroup { class: &'static str },
}

/// A reviewed rule, active while `evidence` + NUL occurs in a non-executable section of the
/// script module `module` (a literal, or an import name after its hint).
pub struct Reviewed {
    pub module: &'static str,
    pub evidence: &'static str,
    pub rule: Rule,
    /// Native sites the rule was derived from.
    pub sites: &'static str,
}

pub const RULES: [Reviewed; 3] = [
    Reviewed {
        module: "Script_Game.dll",
        evidence: "Obj_FinalBattle_Ring_%02i%02i",
        rule: Rule::Pattern { prefix: "Obj_FinalBattle_Ring_", digits: 4 },
        sites: "bCString::Format -> Entity::GetEntity in TitanShowPlates 0x19e060 (4), \
                ZS_Titan_FinishingAttack_01 0x1a9190 (3)",
    },
    Reviewed {
        module: "Script_Game.dll",
        evidence: "??BPropertyCastInfo@PSCastInfo@@QEBA?BVbCString@@XZ",
        rule: Rule::TemplateProperty { class: "gCCastInfo_PS", property: "CastInfo" },
        sites: "InventoryUse_Player_Teleport 0x127800 -> Entity::GetEntity (rune target, in-game trace)",
    },
    Reviewed {
        module: "Script_Game.dll",
        evidence: "?GetRoamingPointsByName@Entity@@SA?AV?$bTValArray@PEAVeCEntity@@@@VbCString@@@Z",
        rule: Rule::SameNameGroup { class: "gCAnchor_PS" },
        sites: "SelectRoutineDestination 0x196c40 GetRoamingPointsByName(anchor.GetName()); \
                Script.dll 0x20d870 compares names over gCNavigationAdmin::GetAnchorPSList",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mention<'a> {
    pub source: &'a Source,
    pub rule: Rule,
}

impl PartialEq for Source {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path && self.kind == other.kind
    }
}
impl Eq for Source {}
impl PartialOrd for Source {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Source {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (&self.path, self.kind).cmp(&(&other.path, other.kind))
    }
}

#[derive(Default)]
pub struct ScriptNames {
    sources: Vec<Source>,
    /// Lowercase literal -> indices into `sources`.
    names: BTreeMap<String, BTreeSet<usize>>,
    /// Lowercase template property value -> (`RULES` index, template source).
    properties: BTreeMap<String, BTreeSet<(usize, usize)>>,
    /// Active `RULES` index -> script module source holding the evidence.
    active: BTreeMap<usize, usize>,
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

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn pattern_matches(name: &str, prefix: &str, digits: usize) -> bool {
    name.len() == prefix.len() + digits
        && name.is_char_boundary(prefix.len())
        && name[..prefix.len()].eq_ignore_ascii_case(prefix)
        && name[prefix.len()..].bytes().all(|b| b.is_ascii_digit())
}

impl ScriptNames {
    /// Every mounted script module, native module, compiled library and the templates
    /// that active template-property rules read.
    pub fn mounted(vfs: &GameVfs) -> Result<Self> {
        let mut out = Self::default();
        let add = |e: &VfsEntry, kind, out: &mut Self| -> Result<()> {
            let bytes = vfs.read(e).map_err(|err| format!("{}: {err}", e.path))?;
            out.add(&e.path, kind, &bytes)
        };
        for e in vfs.files(SCRIPTS, ".dll") {
            add(e, SourceKind::ScriptModule, &mut out)?;
        }
        for e in vfs.files(LIBRARY, ".bin") {
            if basename(&e.path).to_ascii_lowercase().starts_with("compiled_") {
                add(e, SourceKind::CompiledLibrary, &mut out)?;
            }
        }
        // Absent modules are skipped (test trees); an unreadable present one fails closed.
        let bin = vfs.mountlist.parent().ok_or("mountlist has no parent")?;
        for module in NATIVE_MODULES {
            let path = bin.join(module);
            if path.is_file() {
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                out.add(&format!("bin/{module}"), SourceKind::NativeModule, &bytes)?;
            }
        }
        if out.active.keys().any(|&r| matches!(RULES[r].rule, Rule::TemplateProperty { .. })) {
            for e in vfs.files(TEMPLATES, ".tple") {
                let bytes = vfs.read(e).map_err(|err| format!("{}: {err}", e.path))?;
                let template = Tple::read(&bytes).map_err(|err| format!("{}: {err}", e.path))?;
                out.add_template(&e.path, &template);
            }
        }
        Ok(out)
    }

    /// Fails closed: an unreadable source would otherwise hide its names.
    pub fn add(&mut self, path: &str, kind: SourceKind, bytes: &[u8]) -> Result<()> {
        let mut evidence = Vec::new();
        let strings: Vec<String> = match kind {
            SourceKind::ScriptModule | SourceKind::NativeModule => {
                let sections = data_sections(bytes).ok_or_else(|| format!("{path}: not a readable PE module"))?;
                if kind == SourceKind::ScriptModule {
                    for (r, reviewed) in RULES.iter().enumerate() {
                        let needle = [reviewed.evidence.as_bytes(), &[0]].concat();
                        if basename(path).eq_ignore_ascii_case(reviewed.module)
                            && sections.iter().any(|s| s.windows(needle.len()).any(|w| w == needle))
                        {
                            evidence.push(r);
                        }
                    }
                }
                let min = if kind == SourceKind::NativeModule { NATIVE_MIN_LITERAL } else { 1 };
                sections.into_iter().flat_map(literals).filter(|s| s.len() >= min).map(str::to_owned).collect()
            },
            SourceKind::CompiledLibrary => {
                Archive::read(bytes)
                    .map_err(|e| format!("{path}: compiled library string table: {e}"))?
                    .strings
            },
            SourceKind::Template => return Err(format!("{path}: use add_template for templates")),
        };
        let index = self.sources.len();
        self.sources.push(Source {
            path: path.to_owned(),
            kind,
            strings: strings.len(),
        });
        for r in evidence {
            self.active.entry(r).or_insert(index);
        }
        for s in strings.into_iter().filter(|s| !s.is_empty()) {
            self.names.entry(s.to_lowercase()).or_default().insert(index);
        }
        Ok(())
    }

    /// Records the non-empty string values of every `Rule::TemplateProperty` (active or not:
    /// `mentions` applies the rule only while its evidence is indexed). Adds a source only
    /// for a template that holds such a value.
    pub fn add_template(&mut self, path: &str, template: &Tple) {
        let strings = template.strings();
        let mut values = BTreeSet::new();
        for (r, reviewed) in RULES.iter().enumerate() {
            let Rule::TemplateProperty { class, property } = reviewed.rule else { continue };
            for set in template.entities.iter().flat_map(|e| &e.sets) {
                let Some(body) = set.object.body.as_ref().filter(|_| set.object.class(strings) == class) else {
                    continue;
                };
                let Some(p) = body.props.get(strings, property) else { continue };
                let ty = strings.get(p.ty.0 as usize).map_or("", String::as_str);
                if ty == "bCString" && p.value.len() == 2 {
                    let i = u16::from_le_bytes([p.value[0], p.value[1]]) as usize;
                    if let Some(value) = strings.get(i).filter(|v| !v.is_empty()) {
                        values.insert((r, value.to_lowercase()));
                    }
                } else {
                    // Unexpected layout: keep the formatted value rather than drop the reference.
                    values.insert((r, format_value(ty, &p.value, strings).to_lowercase()));
                }
            }
        }
        if values.is_empty() {
            return;
        }
        let index = self.sources.len();
        self.sources.push(Source {
            path: path.to_owned(),
            kind: SourceKind::Template,
            strings: values.len(),
        });
        for (r, value) in values {
            self.properties.entry(value).or_default().insert((r, index));
        }
    }

    pub fn sources(&self) -> &[Source] {
        &self.sources
    }

    pub fn is_empty(&self) -> bool {
        self.sources.is_empty()
    }

    /// Active rules with the script module that holds their evidence.
    pub fn active_rules(&self) -> impl Iterator<Item = (&'static Reviewed, &Source)> {
        self.active.iter().map(|(&r, &s)| (&RULES[r], &self.sources[s]))
    }

    /// Every way the indexed sources refer to `name`, ignoring case. Patterns and groups
    /// are attributed to the module holding their evidence.
    pub fn matches(&self, name: &str) -> Vec<Mention<'_>> {
        if name.is_empty() {
            return Vec::new();
        }
        let lower = name.to_lowercase();
        let mut out = BTreeSet::new();
        for &i in self.names.get(&lower).into_iter().flatten() {
            out.insert(Mention { source: &self.sources[i], rule: Rule::Literal });
        }
        for &(r, i) in self.properties.get(&lower).into_iter().flatten() {
            if self.active.contains_key(&r) {
                out.insert(Mention { source: &self.sources[i], rule: RULES[r].rule });
            }
        }
        for (&r, &i) in &self.active {
            if let Rule::Pattern { prefix, digits } = RULES[r].rule
                && pattern_matches(name, prefix, digits)
            {
                out.insert(Mention { source: &self.sources[i], rule: RULES[r].rule });
            }
        }
        out.into_iter().collect()
    }

    /// Sources that refer to `name` by literal, pattern or template property, ignoring case.
    pub fn mentions(&self, name: &str) -> Vec<&Source> {
        let mut out: Vec<&Source> = self.matches(name).into_iter().map(|m| m.source).collect();
        out.dedup();
        out
    }

    /// The active same-name group rule for carriers of `class`, with its evidence module.
    pub fn same_name_group(&self, class: &str) -> Option<Mention<'_>> {
        self.active.iter().find_map(|(&r, &i)| match RULES[r].rule {
            Rule::SameNameGroup { class: c } if c == class => {
                Some(Mention { source: &self.sources[i], rule: RULES[r].rule })
            },
            _ => None,
        })
    }
}
