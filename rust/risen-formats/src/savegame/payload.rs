//! Reviewed entity/set envelopes and inline objects; no save writer or migration.
use super::{error, text};
use crate::bin_io::{ParseError, Reader, Result};
use serde::{Deserialize, Serialize};
use std::{ops::Range, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum SetEncoding {
    Native,
    Object,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SetProfile {
    pub type_id: u8,
    pub class_name: String,
    pub encoding: SetEncoding,
    pub module: String,
    pub vtable_rva: u32,
    pub type_getter_rva: u32,
    pub relevance_getter_rva: u32,
}
#[derive(Deserialize)]
struct Profiles {
    profiles: Vec<SetProfile>,
}
static PROFILES: LazyLock<Profiles> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/savegame-sets-rev2045.json"))
        .expect("checked-in saved-set profiles")
});
pub fn set_profiles() -> &'static [SetProfile] {
    &PROFILES.profiles
}
pub fn set_profile(type_id: u8) -> Option<&'static SetProfile> {
    set_profiles()
        .binary_search_by_key(&type_id, |p| p.type_id)
        .ok()
        .map(|i| &set_profiles()[i])
}

#[derive(Debug)]
pub struct EntityPayload<'a> {
    pub version: u16,
    /// Two matrices, three boxes, two spheres in native order (232 bytes).
    /// Borrowed without floating-point normalization or inferred field names.
    pub geometry: Option<&'a [u8]>,
    pub sets: Vec<SavedSet<'a>>,
    pub bytes: &'a [u8],
    range: Range<usize>,
}
#[derive(Debug)]
pub struct SavedSet<'a> {
    pub version: u16,
    pub type_id: u8,
    pub payload: &'a [u8],
    /// Logical file coordinates, including the 7-byte set header.
    range: Range<usize>,
}

impl EntityPayload<'_> {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
}

fn checked<T>(origin: usize, f: impl FnOnce() -> Result<T>) -> Result<T> {
    f().map_err(|e: ParseError| error(origin + e.offset, e.msg))
}
fn flag(r: &mut Reader<'_>) -> Result<bool> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => r.err("unreviewed saved payload flag"),
    }
}
pub(super) fn decode(bytes: &[u8], origin: usize) -> Result<Option<EntityPayload<'_>>> {
    if bytes.is_empty() {
        return Ok(None);
    }
    checked(origin, || {
        let mut r = Reader::new(bytes);
        let version = r.u16()?;
        if version != 214 {
            return r.err("unreviewed saved entity version");
        }
        let geometry = if flag(&mut r)? {
            Some(r.bytes(232)?)
        } else {
            None
        };
        let count = r.u8()? as usize;
        if count > r.remaining() / 7 {
            return r.err("saved set count exceeds entity payload");
        }
        let mut sets = Vec::new();
        for _ in 0..count {
            let start = r.pos();
            let version = r.u16()?;
            let type_id = r.u8()?;
            let size = r.u32()? as usize;
            let payload = r.bytes(size)?;
            sets.push(SavedSet {
                version,
                type_id,
                payload,
                range: origin + start..origin + r.pos(),
            });
        }
        if r.remaining() != 0 {
            return r.err("bytes after saved property sets");
        }
        Ok(Some(EntityPayload {
            version,
            geometry,
            sets,
            bytes,
            range: origin..origin + bytes.len(),
        }))
    })
}

#[derive(Debug)]
pub struct SavedProperty<'a> {
    pub name: String,
    pub ty: String,
    pub version: u16,
    pub value: &'a [u8],
    pub range: Range<usize>,
}
#[derive(Debug)]
pub struct InlineObject<'a> {
    pub version: u16,
    pub descriptor_flag: u8,
    pub class_name: String,
    pub unknown3: u16,
    pub unknown4: u8,
    pub class_version: u16,
    pub unknown5: u16,
    pub properties_version: u16,
    pub properties: Vec<SavedProperty<'a>>,
    pub class_data: &'a [u8],
    pub class_data_range: Range<usize>,
}
#[derive(Debug)]
pub struct SavedAccessor<'a> {
    pub version: u16,
    pub present: bool,
    pub object: Option<InlineObject<'a>>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavedSectorState {
    pub name: String,
    pub enabled: bool,
    pub range: Range<usize>,
}

impl<'a> SavedSet<'a> {
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn profile(&self) -> Option<&'static SetProfile> {
        set_profile(self.type_id)
    }

    /// None means no reviewed object encoding for this type. In particular, a native
    /// payload is never inferred to be an accessor just because its prefix looks like one.
    pub fn object(&self) -> Result<Option<SavedAccessor<'a>>> {
        self.object_with_limit(65_536)
    }

    pub fn object_with_limit(&self, property_limit: usize) -> Result<Option<SavedAccessor<'a>>> {
        let Some(profile) = self.profile().filter(|p| p.encoding == SetEncoding::Object) else {
            return Ok(None);
        };
        let origin = self.range.start + 7;
        checked(origin, || {
            let mut r = Reader::new(self.payload);
            let version = r.u16()?;
            if version != 1 {
                return r.err("unreviewed saved accessor version");
            }
            let present = flag(&mut r)?;
            let object = if present {
                let object_version = r.u16()?;
                if object_version != 1 {
                    return r.err("unreviewed saved object version");
                }
                {
                    let descriptor_flag = r.u8()?;
                    if descriptor_flag != 1 {
                        return r.err("unreviewed saved object descriptor flag");
                    }
                    let class_name = text(&mut r)?;
                    if class_name != profile.class_name {
                        return r.err("saved object class differs from native type profile");
                    }
                    let unknown3 = r.u16()?;
                    let unknown4 = r.u8()?;
                    let class_version = r.u16()?;
                    let unknown5 = r.u16()?;
                    let size = r.u32()? as usize;
                    let body_origin = r.pos();
                    let bytes = r.bytes(size)?;
                    let object = checked(body_origin, || {
                        let mut sub = Reader::new(bytes);
                        let properties_version = sub.u16()?;
                        if properties_version != 201 {
                            return sub.err("unreviewed saved properties version");
                        }
                        let count = sub.u32()? as usize;
                        if count > property_limit || count > sub.remaining() / 10 {
                            return sub.err(
                                "saved property count exceeds object payload or configured limit",
                            );
                        }
                        let mut properties = Vec::new();
                        for _ in 0..count {
                            let name = text(&mut sub)?;
                            let ty = text(&mut sub)?;
                            let version = sub.u16()?;
                            let size = sub.u32()? as usize;
                            let start = origin + body_origin + sub.pos();
                            let value = sub.bytes(size)?;
                            properties.push(SavedProperty {
                                name,
                                ty,
                                version,
                                value,
                                range: start..start + size,
                            });
                        }
                        let start = origin + body_origin + sub.pos();
                        let class_data = sub.bytes(sub.remaining())?;
                        Ok(InlineObject {
                            version: object_version,
                            descriptor_flag,
                            class_name,
                            unknown3,
                            unknown4,
                            class_version,
                            unknown5,
                            properties_version,
                            properties,
                            class_data,
                            class_data_range: start..start + class_data.len(),
                        })
                    })?;
                    Some(object)
                }
            } else {
                None
            };
            if r.remaining() != 0 {
                return r.err("bytes after saved accessor object");
            }
            Ok(Some(SavedAccessor {
                version,
                present,
                object,
            }))
        })
    }

    /// Explicit first semantic class-data profile. Duplicates and original case/order
    /// remain visible, matching the native sequential application of sector entries.
    pub fn sector_persistence(&self) -> Result<Option<Vec<SavedSectorState>>> {
        self.sector_persistence_with_limit(65_536)
    }

    pub fn sector_persistence_with_limit(
        &self,
        entry_limit: usize,
    ) -> Result<Option<Vec<SavedSectorState>>> {
        if self.type_id != 88 {
            return Ok(None);
        }
        let accessor = self.object()?.expect("reviewed type 88 object profile");
        let object = accessor.object.ok_or_else(|| {
            error(
                self.range.start + 7,
                "empty saved sector persistence object",
            )
        })?;
        if object.class_version != 1 || !object.properties.is_empty() {
            return Err(error(
                self.range.start + 7,
                "unreviewed saved sector persistence object profile",
            ));
        }
        let origin = object.class_data_range.start;
        checked(origin, || {
            let mut r = Reader::new(object.class_data);
            if r.u16()? != 1 || r.u8()? != 1 {
                return r.err("unreviewed saved sector persistence header");
            }
            let count = r.u32()? as usize;
            if count > entry_limit || count > r.remaining() / 5 {
                return r.err("saved sector count exceeds class data or configured limit");
            }
            let mut entries = Vec::new();
            for _ in 0..count {
                let start = origin + r.pos();
                if r.u16()? != 1 {
                    return r.err("unreviewed saved sector entry version");
                }
                let name = text(&mut r)?;
                let enabled = flag(&mut r)?;
                entries.push(SavedSectorState {
                    name,
                    enabled,
                    range: start..origin + r.pos(),
                });
            }
            if r.remaining() != 0 {
                return r.err("bytes after saved sector entries");
            }
            Ok(Some(entries))
        })
    }
}
