//! Schema-based, read-only reference extraction from saved wire data. No byte scanning.
use super::{SavedProperty, SavedSet, SetEncoding, error};
use crate::{
    bin_io::{Reader, Result},
    props::format_guid,
};
use serde::Serialize;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SavedReferenceKind {
    Entity,
    Template,
    EntityName,
    ScriptName,
    PartyName,
    StateName,
    SectorName,
    Text,
    UnreviewedGuid,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavedReference {
    pub field: String,
    pub kind: SavedReferenceKind,
    /// Full wire value, including proxy version/presence or inline string length.
    pub range: Range<usize>,
    /// None is an absent proxy, not a null GUID or an empty string.
    pub value: Option<String>,
    pub extra: Option<u32>,
    pub version: Option<u16>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavedOpaqueRange {
    pub field: String,
    pub range: Range<usize>,
    pub reason: String,
}
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct SavedReferenceScan {
    pub references: Vec<SavedReference>,
    /// Unknown and non-reference values remain immutable bytes; no migration is authorized.
    pub opaque_ranges: Vec<SavedOpaqueRange>,
}
#[derive(Debug, Clone, Copy)]
pub struct SavedReferenceLimits {
    /// Shared budget for variable array elements and property frames in one set.
    pub items: usize,
    pub depth: usize,
}
impl Default for SavedReferenceLimits {
    fn default() -> Self {
        Self {
            items: 65_536,
            depth: 16,
        }
    }
}

struct Cursor<'a> {
    r: Reader<'a>,
    base: usize,
}
impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8], base: usize) -> Self {
        Self {
            r: Reader::new(bytes),
            base,
        }
    }
    fn pos(&self) -> usize {
        self.base + self.r.pos()
    }
    fn fail<T>(&self, message: &str) -> Result<T> {
        Err(error(self.pos(), message))
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        self.r
            .bytes(n)
            .map_err(|e| error(self.base + e.offset, e.msg))
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn version(&mut self, expected: u16) -> Result<()> {
        if self.u16()? != expected {
            return self.fail("unreviewed saved reference version");
        }
        Ok(())
    }
    fn flag(&mut self) -> Result<bool> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => self.fail("unreviewed saved reference flag"),
        }
    }
    fn text(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        Ok(self.take(n)?.iter().map(|&b| b as char).collect())
    }
    fn end(&self) -> Result<()> {
        if self.r.remaining() != 0 {
            return self.fail("bytes after saved reference profile");
        }
        Ok(())
    }
}
struct Budget {
    left: usize,
    depth: usize,
}
impl Budget {
    fn use_items(&mut self, c: &Cursor<'_>, n: usize) -> Result<()> {
        if n > self.left {
            return c.fail("saved reference item limit exceeded");
        }
        self.left -= n;
        Ok(())
    }
    fn count(&mut self, c: &mut Cursor<'_>, minimum: usize) -> Result<usize> {
        let n = c.u32()? as usize;
        if n > c.r.remaining() / minimum {
            return c.fail("saved reference count exceeds payload");
        }
        self.use_items(c, n)?;
        Ok(n)
    }
}
fn opaque(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    n: usize,
    reason: &str,
) -> Result<()> {
    let start = c.pos();
    c.take(n)?;
    if n != 0 {
        out.opaque_ranges.push(SavedOpaqueRange {
            field: field.into(),
            range: start..c.pos(),
            reason: reason.into(),
        });
    }
    Ok(())
}
fn rest(c: &mut Cursor<'_>, out: &mut SavedReferenceScan, field: &str, reason: &str) -> Result<()> {
    opaque(c, out, field, c.r.remaining(), reason)
}
fn text(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    kind: SavedReferenceKind,
) -> Result<()> {
    let start = c.pos();
    let value = c.text()?;
    out.references.push(SavedReference {
        field: field.into(),
        kind,
        range: start..c.pos(),
        value: Some(value),
        extra: None,
        version: None,
    });
    Ok(())
}
fn proxy(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    kind: SavedReferenceKind,
) -> Result<()> {
    let start = c.pos();
    let version = if kind == SavedReferenceKind::Template {
        2
    } else {
        1
    };
    c.version(version)?;
    let (value, extra) = if c.flag()? {
        if matches!(
            kind,
            SavedReferenceKind::ScriptName | SavedReferenceKind::EntityName
        ) {
            (Some(c.text()?), None)
        } else {
            let guid = c.take(16)?;
            let extra = c.u32()?;
            (Some(format_guid(guid, true)), Some(extra))
        }
    } else {
        (None, None)
    };
    out.references.push(SavedReference {
        field: field.into(),
        kind,
        range: start..c.pos(),
        value,
        extra,
        version: Some(version),
    });
    Ok(())
}
fn enumeration(c: &mut Cursor<'_>, out: &mut SavedReferenceScan, field: &str) -> Result<()> {
    c.version(201)?;
    opaque(c, out, field, 4, "non-reference enum value")
}
fn property(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    ty: &str,
    budget: &mut Budget,
    depth: usize,
) -> Result<()> {
    use SavedReferenceKind::*;
    match ty {
        "eCEntityProxy" => proxy(c, out, field, Entity),
        "eCTemplateEntityProxy" => proxy(c, out, field, Template),
        "eCEntityStringProxy" => proxy(c, out, field, EntityName),
        "eCScriptProxyScript" | "eCScriptProxy" => proxy(c, out, field, ScriptName),
        "bCString" => text(c, out, field, Text),
        "bCGuid" | "bCPropertyID" => {
            let start = c.pos();
            let guid = c.take(16)?;
            let extra = if ty == "bCPropertyID" {
                Some(c.u32()?)
            } else {
                None
            };
            out.references.push(SavedReference {
                field: field.into(),
                kind: UnreviewedGuid,
                range: start..c.pos(),
                value: Some(format_guid(guid, true)),
                extra,
                version: None,
            });
            Ok(())
        }
        // Reviewed ref-array wire format: u32 count, no presence byte.
        ty if ty.starts_with("bTRefPtrArray<") => {
            let inner = ty
                .strip_prefix("bTRefPtrArray<")
                .unwrap()
                .strip_suffix('>')
                .unwrap_or("")
                .trim();
            let inner = inner.strip_prefix("class ").unwrap_or(inner);
            if !matches!(
                inner,
                "eCEntityProxy" | "eCTemplateEntityProxy" | "eCEntityStringProxy"
            ) {
                return rest(c, out, field, "unreviewed saved reference-array element");
            }
            if depth >= budget.depth {
                return c.fail("saved reference nesting limit exceeded");
            }
            let n = budget.count(c, 3)?;
            for i in 0..n {
                property(c, out, &format!("{field}[{i}]"), inner, budget, depth + 1)?;
            }
            Ok(())
        }
        _ => rest(
            c,
            out,
            field,
            "saved value not interpreted; reference coverage uncertain",
        ),
    }
}
fn properties(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    budget: &mut Budget,
    depth: usize,
) -> Result<()> {
    c.version(201)?;
    let n = budget.count(c, 10)?;
    for i in 0..n {
        let name = c.text()?;
        let ty = c.text()?;
        c.u16()?;
        let size = c.u32()? as usize;
        let start = c.pos();
        let bytes = c.take(size)?;
        let mut p = Cursor::new(bytes, start);
        property(
            &mut p,
            out,
            &format!("{field}/properties[{i}]/{name}"),
            &ty,
            budget,
            depth,
        )?;
        p.end()?;
    }
    Ok(())
}
fn nested_object(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    field: &str,
    budget: &mut Budget,
    depth: usize,
    tail_version: u16,
) -> Result<()> {
    if depth >= budget.depth {
        return c.fail("saved reference nesting limit exceeded");
    }
    // Native bCObjectBase::Write, not a class descriptor or accessor object.
    c.version(201)?;
    let size = c.u32()? as usize;
    let start = c.pos();
    let bytes = c.take(size)?;
    let mut body = Cursor::new(bytes, start);
    properties(&mut body, out, field, budget, depth + 1)?;
    let tail = body.pos();
    body.version(tail_version)?;
    body.end()?;
    out.opaque_ranges.push(SavedOpaqueRange {
        field: format!("{field}/class_data"),
        range: tail..body.pos(),
        reason: "native version-only class data retained opaque".into(),
    });
    Ok(())
}
fn native(
    c: &mut Cursor<'_>,
    out: &mut SavedReferenceScan,
    ty: u8,
    budget: &mut Budget,
) -> Result<()> {
    use SavedReferenceKind::*;
    match ty {
        5 => {
            c.version(40)?;
            opaque(
                c,
                out,
                "navigation/position_tag",
                16,
                "non-reference vector/tag",
            )?;
            c.version_byte_array()?;
            let n = budget.count(c, 13)?;
            for i in 0..n {
                c.version(1)?;
                text(c, out, &format!("navigation/routines[{i}]/name"), Text)?;
                for j in 0..3 {
                    proxy(
                        c,
                        out,
                        &format!("navigation/routines[{i}]/points[{j}]"),
                        Entity,
                    )?;
                }
            }
            for field in ["field_70", "field_80", "field_90"] {
                proxy(c, out, &format!("navigation/{field}"), Entity)?;
            }
            opaque(c, out, "navigation/vector_a0", 12, "non-reference vector")?;
            proxy(c, out, "navigation/field_b0", Entity)?;
            c.flag()?;
            c.flag()?;
            c.version_byte_array()?;
            let n = budget.count(c, 18)?;
            for i in 0..n {
                c.version(1)?;
                opaque(
                    c,
                    out,
                    &format!("navigation/visited[{i}]"),
                    16,
                    "non-reference tag/vector",
                )?;
            }
            c.version_byte_array()?;
            let n = budget.count(c, 35)?;
            for i in 0..n {
                c.version(1)?;
                opaque(
                    c,
                    out,
                    &format!("navigation/trail[{i}]"),
                    32,
                    "non-reference pose/tag",
                )?;
                c.flag()?;
            }
            Ok(())
        }
        30 => {
            for offset in [0x60, 0x70, 0x80, 0x98, 0xa8, 0xb8, 0xc8] {
                enumeration(c, out, &format!("npc/field_{offset:x}"))?;
            }
            opaque(c, out, "npc/scalars_d8", 12, "non-reference floats")?;
            for _ in 0..3 {
                c.flag()?;
            }
            for offset in [0xe8, 0xf8, 0x108] {
                proxy(c, out, &format!("npc/field_{offset:x}"), Entity)?;
            }
            enumeration(c, out, "npc/field_128")?;
            opaque(c, out, "npc/float_138", 4, "non-reference float")?;
            enumeration(c, out, "npc/field_158")?;
            enumeration(c, out, "npc/field_168")?;
            text(c, out, "npc/text_178", Text)?;
            let n = budget.count(c, 26)?;
            for i in 0..n {
                let f = format!("npc/entries[{i}]");
                opaque(c, out, &format!("{f}/tag"), 4, "non-reference integer")?;
                text(c, out, &format!("{f}/name"), Text)?;
                for j in 0..3 {
                    proxy(c, out, &format!("{f}/scripts[{j}]"), ScriptName)?;
                }
                proxy(c, out, &format!("{f}/entity"), Entity)?;
                opaque(c, out, &format!("{f}/values"), 8, "non-reference integers")?;
            }
            Ok(())
        }
        36 => {
            proxy(c, out, "routine/script", ScriptName)?;
            text(c, out, "routine/text_30", Text)?;
            opaque(
                c,
                out,
                "routine/values_38",
                8,
                "non-reference float/integer",
            )?;
            text(c, out, "routine/text_58", Text)?;
            text(c, out, "routine/text_60", Text)?;
            for offset in [0x70, 0x80, 0xa8, 0xb8, 0xc8] {
                enumeration(c, out, &format!("routine/field_{offset:x}"))?;
            }
            c.flag()?;
            text(c, out, "routine/text_90", Text)?;
            proxy(c, out, "routine/entity_98", Entity)
        }
        40 => {
            if c.u32()? != 0x32435546 {
                return c.fail("unreviewed saved interaction magic");
            }
            enumeration(c, out, "interaction/field_110")?;
            enumeration(c, out, "interaction/field_100")?;
            opaque(c, out, "interaction/value_168", 4, "non-reference integer")?;
            c.version_byte_array()?;
            let n = budget.count(c, 12)?;
            for i in 0..n {
                nested_object(c, out, &format!("interaction/slots[{i}]"), budget, 0, 201)?;
            }
            Ok(())
        }
        80 => text(c, out, "state_graph/state", StateName),
        _ => rest(
            c,
            out,
            "native_payload",
            "native saved state retained opaque; reference coverage uncertain",
        ),
    }
}
impl Cursor<'_> {
    fn version_byte_array(&mut self) -> Result<()> {
        if self.u8()? != 1 {
            return self.fail("unreviewed saved array header");
        }
        Ok(())
    }
}
impl SavedSet<'_> {
    pub fn references(&self) -> Result<SavedReferenceScan> {
        self.references_with_limits(SavedReferenceLimits::default())
    }
    pub fn references_with_limits(
        &self,
        limits: SavedReferenceLimits,
    ) -> Result<SavedReferenceScan> {
        let mut out = SavedReferenceScan::default();
        let mut budget = Budget {
            left: limits.items,
            depth: limits.depth,
        };
        let origin = self.range().start + 7;
        let mut c = Cursor::new(self.payload, origin);
        let Some(profile) = self.profile() else {
            rest(&mut c, &mut out, "payload", "unknown saved type ID")?;
            return Ok(out);
        };
        if profile.encoding == SetEncoding::Native {
            native(&mut c, &mut out, self.type_id, &mut budget)?;
            c.end()?;
            return Ok(out);
        }
        let accessor = self.object_with_limit(limits.items)?;
        if let Some(object) = accessor.and_then(|a| a.object) {
            budget.use_items(&c, object.properties.len())?;
            for (i, p) in object.properties.iter().enumerate() {
                let mut c = Cursor::new(p.value, p.range.start);
                property(
                    &mut c,
                    &mut out,
                    &format!("properties[{i}]/{}", p.name),
                    &p.ty,
                    &mut budget,
                    0,
                )?;
                c.end()?;
            }
            let mut c = Cursor::new(object.class_data, object.class_data_range.start);
            match self.type_id {
                31 => {
                    c.version(212)?;
                    c.version(2)?;
                    c.version_byte_array()?;
                    let n = budget.count(&mut c, 12)?;
                    for i in 0..n {
                        nested_object(
                            &mut c,
                            &mut out,
                            &format!("inventory/stacks[{i}]"),
                            &mut budget,
                            0,
                            1,
                        )?;
                    }
                    c.version(3)?;
                    let n = budget.count(&mut c, 16)?;
                    for i in 0..n {
                        let slot = c.u32()?;
                        nested_object(
                            &mut c,
                            &mut out,
                            &format!("inventory/slots[{i}]/slot_{slot}"),
                            &mut budget,
                            0,
                            1,
                        )?;
                    }
                }
                64 => {
                    c.version(3)?;
                    text(
                        &mut c,
                        &mut out,
                        "party/name",
                        SavedReferenceKind::PartyName,
                    )?;
                    c.flag()?;
                    proxy(&mut c, &mut out, "party/entity", SavedReferenceKind::Entity)?;
                }
                88 => {
                    let entries = self
                        .sector_persistence_with_limit(budget.left)?
                        .unwrap_or_default();
                    budget.use_items(&c, entries.len())?;
                    for (i, e) in entries.into_iter().enumerate() {
                        out.references.push(SavedReference {
                            field: format!("persistence/entries[{i}]"),
                            kind: SavedReferenceKind::SectorName,
                            range: e.range.start + 2..e.range.end - 1,
                            value: Some(e.name),
                            extra: None,
                            version: None,
                        });
                    }
                    rest(
                        &mut c,
                        &mut out,
                        "persistence/class_data",
                        "sector states decoded by sector_persistence API",
                    )?;
                }
                _ => rest(
                    &mut c,
                    &mut out,
                    "class_data",
                    "non-reference or unreviewed saved class data retained opaque",
                )?,
            }
            c.end()?;
        }
        Ok(out)
    }
}
impl SavedProperty<'_> {
    pub fn references(&self) -> Result<SavedReferenceScan> {
        let mut c = Cursor::new(self.value, self.range.start);
        let mut out = SavedReferenceScan::default();
        let limits = SavedReferenceLimits::default();
        let mut budget = Budget {
            left: limits.items,
            depth: limits.depth,
        };
        property(&mut c, &mut out, &self.name, &self.ty, &mut budget, 0)?;
        c.end()?;
        Ok(out)
    }
}
