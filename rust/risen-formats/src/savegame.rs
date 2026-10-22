//! Read-only Rev.2045 RISNSG01 container, layer index and entity record headers.
//! Native provenance and deliberately opaque payloads: notes/savegames.md.
mod payload;
mod references;
pub use references::{SavedOpaqueRange, SavedReference, SavedReferenceKind, SavedReferenceLimits, SavedReferenceScan};
use crate::{
    bin_io::{ParseError, Reader, Result},
    lrent::PropertyId,
};
use flate2::{Decompress, FlushDecompress, Status};
pub use payload::{
    EntityPayload, InlineObject, SavedAccessor, SavedProperty, SavedSectorState, SavedSet,
    SetEncoding, SetProfile, set_profile, set_profiles,
};
use serde::Serialize;
use std::{collections::BTreeSet, ops::Range};

pub const MAGIC: &[u8; 8] = b"RISNSG01";
const HEADER_SIZE: usize = 28;
const ENTITY_HEADER_SIZE: usize = 65;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Includes the 28-byte logical header. No allocation uses an untrusted size hint.
    pub decoded_bytes: usize,
    pub layer_count: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            decoded_bytes: 256 * 1024 * 1024,
            layer_count: 65_536,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Header {
    /// Reviewed profiles: 0 (raw), 2 (one complete zlib stream after the header).
    pub flags: u32,
    pub metadata_offset: usize,
    pub world_offset: usize,
    pub modules_offset: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Metadata {
    pub version: u32,
    /// Version 1 has no serialized title; native uses the source file title instead.
    pub title: Option<String>,
    /// Six native u32 fields (+4,+8,+0xc,+0x10,+0x20,+0x24); no inferred meanings.
    pub fields: [u32; 6],
    pub world_name: String,
    /// Native length-12 extension; semantics intentionally not inferred.
    pub extra: [u8; 12],
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedLayer {
    /// Exact native GetFileName key, including extension. Lookup is case-sensitive.
    pub filename: String,
    /// Relative to the first byte after the 16-byte world header.
    pub relative_offset: u32,
    pub payload_size: u32,
    pub record_count: u32,
    range: Range<usize>,
}
impl SavedLayer {
    /// Logical file coordinates, including the context's 8-byte size/count header.
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
}

/// A context record header and its borrowed, uninterpreted entity/property-set bytes.
/// Native lookup for an existing entity uses its ID globally, not just in this layer.
#[derive(Debug)]
pub struct EntityRecord<'a> {
    pub id: PropertyId,
    pub parent_id: PropertyId,
    pub creator_id: PropertyId,
    /// Native IsNativeSaveGameEntity flag: false takes the template-spawn branch.
    pub native_savegame_entity: bool,
    pub payload: &'a [u8],
    range: Range<usize>,
}
impl<'a> EntityRecord<'a> {
    /// Logical file coordinates, including the 65-byte record header.
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// Opt-in Rev.2045 entity envelope. Empty writer placeholders return None.
    /// Unknown set types stay borrowed opaque bytes; no class data is guessed.
    pub fn decode_payload(&self) -> Result<Option<EntityPayload<'a>>> {
        payload::decode(self.payload, self.range.start + ENTITY_HEADER_SIZE)
    }
}

#[derive(Debug)]
pub struct SaveGame {
    header: Header,
    metadata: Metadata,
    removed_entities: Vec<PropertyId>,
    layers: Vec<SavedLayer>,
    logical: Vec<u8>,
    thumbnail: Range<usize>,
    preload: Range<usize>,
    /// Bytes outside the indexed blocks are retained, without authorizing migration.
    unindexed: Vec<Range<usize>>,
}

fn error(offset: usize, msg: impl Into<String>) -> ParseError {
    ParseError {
        offset,
        msg: msg.into(),
    }
}

fn text(r: &mut Reader<'_>) -> Result<String> {
    let n = r.u16()? as usize;
    Ok(r.bytes(n)?.iter().map(|&b| b as char).collect())
}

fn decode(data: &[u8], flags: u32, limit: usize) -> Result<Vec<u8>> {
    if limit < HEADER_SIZE {
        return Err(error(0, "savegame decoded size limit is below its header"));
    }
    if flags == 0 {
        if data.len() > limit {
            return Err(error(0, "savegame exceeds decoded size limit"));
        }
        return Ok(data.to_vec());
    }
    let mut out = data[..HEADER_SIZE].to_vec();
    let mut inflater = Decompress::new(true);
    let input = &data[HEADER_SIZE..];
    let mut chunk = [0u8; 32 * 1024];
    loop {
        let before = (inflater.total_in(), inflater.total_out());
        // One extra byte distinguishes a valid stream of exactly limit bytes from overflow.
        let available = (limit - out.len()).saturating_add(1).min(chunk.len());
        let status = inflater
            .decompress(
                &input[before.0 as usize..],
                &mut chunk[..available],
                FlushDecompress::None,
            )
            .map_err(|e| {
                error(
                    HEADER_SIZE + before.0 as usize,
                    format!("invalid savegame zlib stream: {e}"),
                )
            })?;
        let produced = (inflater.total_out() - before.1) as usize;
        if produced > limit - out.len() {
            return Err(error(0, "savegame exceeds decoded size limit"));
        }
        out.extend_from_slice(&chunk[..produced]);
        if status == Status::StreamEnd {
            if inflater.total_in() as usize != input.len() {
                return Err(error(
                    HEADER_SIZE + inflater.total_in() as usize,
                    "bytes after savegame zlib stream",
                ));
            }
            return Ok(out);
        }
        if before == (inflater.total_in(), inflater.total_out()) {
            return Err(error(data.len(), "truncated savegame zlib stream"));
        }
    }
}

impl SaveGame {
    pub fn read(data: &[u8]) -> Result<Self> {
        Self::read_with_limits(data, Limits::default())
    }

    pub fn read_with_limits(data: &[u8], limits: Limits) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.bytes(8)? != MAGIC {
            return r.err("not a RISNSG01 savegame");
        }
        let flags = r.u32()?;
        if !matches!(flags, 0 | 2) {
            return r.err("unreviewed savegame flags");
        }
        if r.u32()? != 0 {
            return r.err("unreviewed savegame reserved field");
        }
        let header = Header {
            flags,
            metadata_offset: r.u32()? as usize,
            world_offset: r.u32()? as usize,
            modules_offset: r.u32()? as usize,
        };
        let logical = decode(data, flags, limits.decoded_bytes)?;
        if header.metadata_offset != HEADER_SIZE
            || header.world_offset <= HEADER_SIZE
            || header.world_offset >= header.modules_offset
            || header.modules_offset > logical.len()
        {
            return Err(error(16, "invalid savegame section offsets"));
        }
        let mut r = Reader::new(&logical[..header.world_offset]);
        r.bytes(header.metadata_offset)?;
        let version = r.u32()?;
        if !matches!(version, 1 | 2) {
            return r.err("unreviewed savegame metadata version");
        }
        let title = if version == 2 {
            let n = r.u16()? as usize;
            if n % 2 != 0 {
                return r.err("odd savegame UTF-16 byte length");
            }
            let units: Vec<u16> = r
                .bytes(n)?
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            Some(
                String::from_utf16(&units)
                    .map_err(|_| error(r.pos(), "invalid savegame UTF-16 title"))?,
            )
        } else {
            None
        };
        let mut fields = [0; 6];
        for field in &mut fields {
            *field = r.u32()?;
        }
        let world_name = text(&mut r)?;
        let image_size = r.u32()? as usize;
        let thumbnail_start = r.pos();
        r.bytes(image_size)?; // G3IMG bytes are deliberately opaque.
        let thumbnail = thumbnail_start..r.pos();
        if r.u32()? != 12 {
            return r.err("unreviewed savegame metadata extension");
        }
        let metadata = Metadata {
            version,
            title,
            fields,
            world_name,
            extra: r.array()?,
        };
        let preload = r.pos()..header.world_offset;

        let mut r = Reader::new(&logical[..header.modules_offset]);
        r.bytes(header.world_offset)?;
        if r.u32()? != 1 {
            return r.err("unreviewed savegame world version");
        }
        let index = r.u32()? as usize;
        let legacy = r.u32()? as usize;
        let removed = r.u32()?;
        let origin = r.pos();
        let absolute = |relative: usize| {
            origin
                .checked_add(relative)
                .filter(|&at| at <= header.modules_offset)
                .ok_or_else(|| error(origin, "savegame world offset out of range"))
        };
        let (index, legacy) = (absolute(index)?, absolute(legacy)?);
        if removed != 0 || legacy.checked_add(4) != Some(index) {
            return r.err("unreviewed savegame world index layout");
        }
        if r.u8()? != 1 {
            return r.err("unreviewed removed-entity array header");
        }
        let count = r.u32()? as usize;
        if legacy < r.pos() || count > (legacy - r.pos()) / 20 {
            return r.err("removed-entity count exceeds world data");
        }
        let mut removed_entities = Vec::new();
        for _ in 0..count {
            removed_entities.push(PropertyId::read(&mut r)?);
        }
        let blocks_start = r.pos();
        r.bytes(legacy - blocks_start)?;
        if r.u32()? != 0 {
            return r.err("unreviewed legacy savegame index");
        }
        if r.u8()? != 1 {
            return r.err("unreviewed savegame layer-index header");
        }
        let count = r.u32()? as usize;
        if count > limits.layer_count || count > r.remaining() / 6 {
            return r.err("savegame layer count exceeds data or configured limit");
        }
        let mut layers = Vec::new();
        let mut names = BTreeSet::new();
        for _ in 0..count {
            let filename = text(&mut r)?;
            if filename.is_empty()
                || filename.chars().any(char::is_control)
                || !names.insert(filename.clone())
            {
                return r.err("invalid or duplicate savegame layer key");
            }
            let relative_offset = r.u32()?;
            let start = absolute(relative_offset as usize)?;
            if start < blocks_start || start.checked_add(8).is_none_or(|end| end > legacy) {
                return r.err("savegame layer header outside block area");
            }
            let mut block = Reader::new(&logical[start..legacy]);
            let payload_size = block.u32()?;
            let record_count = block.u32()?;
            if payload_size as usize > block.remaining() {
                return r.err("savegame layer payload exceeds block area");
            }
            layers.push(SavedLayer {
                filename,
                relative_offset,
                payload_size,
                record_count,
                range: start..start + 8 + payload_size as usize,
            });
        }
        if r.remaining() != 0 {
            return r.err("bytes after savegame layer index");
        }
        let mut ordered: Vec<_> = layers.iter().map(|l| l.range.clone()).collect();
        ordered.sort_by_key(|range| range.start);
        let mut end = blocks_start;
        let mut unindexed = Vec::new();
        for range in ordered {
            if range.start < end {
                return Err(error(range.start, "overlapping savegame layer blocks"));
            }
            if range.start > end {
                unindexed.push(end..range.start);
            }
            end = range.end;
        }
        if end < legacy {
            unindexed.push(end..legacy);
        }
        Ok(Self {
            header,
            metadata,
            removed_entities,
            layers,
            logical,
            thumbnail,
            preload,
            unindexed,
        })
    }

    pub fn layers(&self) -> &[SavedLayer] {
        &self.layers
    }
    pub fn header(&self) -> &Header {
        &self.header
    }
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }
    pub fn removed_entities(&self) -> &[PropertyId] {
        &self.removed_entities
    }
    pub fn layer_bytes(&self, filename: &str) -> Option<&[u8]> {
        self.layers
            .iter()
            .find(|l| l.filename == filename)
            .map(|l| &self.logical[l.range.clone()])
    }
    /// Explicit checked header decoding, independent of container/index parsing.
    /// A missing exact filename returns None; malformed records return an error.
    /// Default limit: 65,536 records per layer. Payloads remain borrowed and opaque.
    pub fn entity_records(&self, filename: &str) -> Result<Option<Vec<EntityRecord<'_>>>> {
        self.entity_records_with_limit(filename, 65_536)
    }

    pub fn entity_records_with_limit(
        &self,
        filename: &str,
        record_limit: usize,
    ) -> Result<Option<Vec<EntityRecord<'_>>>> {
        let Some(layer) = self.layers.iter().find(|l| l.filename == filename) else {
            return Ok(None);
        };
        let origin = layer.range.start + 8;
        let mut r = Reader::new(&self.logical[origin..layer.range.end]);
        let count = layer.record_count as usize;
        if count > record_limit || count > r.remaining() / ENTITY_HEADER_SIZE {
            return Err(error(
                origin,
                "entity record count exceeds layer data or configured limit",
            ));
        }
        let parsed = (|| {
            let mut records = Vec::new();
            for _ in 0..count {
                let start = r.pos();
                let id = PropertyId::read(&mut r)?;
                let parent_id = PropertyId::read(&mut r)?;
                let creator_id = PropertyId::read(&mut r)?;
                let flag = r.u8()?;
                if flag > 1 {
                    return r.err("unreviewed native-savegame-entity flag");
                }
                let size = r.u32()? as usize;
                let payload = r.bytes(size)?;
                records.push(EntityRecord {
                    id,
                    parent_id,
                    creator_id,
                    native_savegame_entity: flag == 1,
                    payload,
                    range: origin + start..origin + r.pos(),
                });
            }
            if r.remaining() != 0 {
                return r.err("bytes after indexed entity records");
            }
            Ok(records)
        })();
        parsed
            .map(Some)
            .map_err(|e: ParseError| error(origin + e.offset, e.msg))
    }
    /// Decompressed logical file, with its original outer header (including flags).
    /// This is not a serialized compressed .save; no writer/migration API is provided.
    pub fn logical_bytes(&self) -> &[u8] {
        &self.logical
    }
    pub fn thumbnail_bytes(&self) -> &[u8] {
        &self.logical[self.thumbnail.clone()]
    }
    pub fn preload_bytes(&self) -> &[u8] {
        &self.logical[self.preload.clone()]
    }
    pub fn module_bytes(&self) -> &[u8] {
        &self.logical[self.header.modules_offset..]
    }
    pub fn unindexed_world_ranges(&self) -> &[Range<usize>] {
        &self.unindexed
    }
}
