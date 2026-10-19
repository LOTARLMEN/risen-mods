//! Checked, lossless editing of known serialized property values.
//! This is a value codec: document operations must also handle bounds, resources and other dependencies.
use crate::{
    lrent::PropertyId,
    props::{Properties, Property, PropertyObject},
    strs,
};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{type_name}: {reason}")]
pub struct ValueError {
    pub type_name: String,
    pub reason: String,
}
pub type Result<T> = std::result::Result<T, ValueError>;

fn error(ty: &str, reason: impl Into<String>) -> ValueError {
    ValueError {
        type_name: ty.into(),
        reason: reason.into(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Char,
    Short,
    Int,
    Long,
    Float,
    Vector2,
    Vector3,
    Vector4,
    Quaternion,
    Box,
    Matrix,
    Motion,
    String,
    StringProxy,
    Guid,
    EntityProxy,
    Enum(String),
    Opaque,
}

impl Kind {
    pub fn of(ty: &str) -> Self {
        match ty {
            "bool" => Self::Bool,
            "char" => Self::Char,
            "short" => Self::Short,
            "int" => Self::Int,
            "long" => Self::Long,
            "float" => Self::Float,
            "bCVector2" => Self::Vector2,
            "bCVector" => Self::Vector3,
            "bCVector4" => Self::Vector4,
            "bCQuaternion" => Self::Quaternion,
            "bCBox" => Self::Box,
            "bCMatrix" => Self::Matrix,
            "bCMotion" => Self::Motion,
            "bCGuid" => Self::Guid,
            "eCEntityProxy" | "eCTemplateEntityProxy" => Self::EntityProxy,
            _ if strs::is_string_type(ty) => Self::String,
            _ if strs::is_string_proxy_type(ty) => Self::StringProxy,
            _ => ty
                .strip_prefix("bTPropertyContainer<enum ")
                .and_then(|s| s.strip_suffix('>'))
                .filter(|s| {
                    !s.is_empty()
                        && s.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b':')
                })
                .map_or(Self::Opaque, |s| Self::Enum(s.into())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    /// char: 0..255, short: i16, int/long: i32 (Windows long is four bytes).
    Integer(i64),
    Float(f32),
    Vector2([f32; 2]),
    Vector3([f32; 3]),
    Vector4([f32; 4]),
    Quaternion([f32; 4]),
    Box([f32; 6]),
    Matrix([f32; 16]),
    Motion {
        position: [f32; 3],
        rotation: [f32; 4],
    },
    String(String),
    StringProxy(Option<String>),
    /// The three alignment bytes are retained from the original serialized value.
    Guid {
        guid: [u8; 16],
        valid: bool,
    },
    /// Keep the full bCPropertyID, including its trailing u32, when changing a reference.
    EntityProxy(Option<PropertyId>),
    Enum {
        name: String,
        value: u32,
    },
    /// Unknown types are inspectable and round-trip through the document, but are not editable here.
    Opaque {
        type_name: String,
        bytes: Vec<u8>,
    },
}

/// A caller-supplied, explicitly identified enum schema. No numeric domain is guessed from its name.
#[derive(Debug)]
pub enum EnumDomain<'a> {
    Values {
        name: &'a str,
        values: &'a [u32],
    },
    /// Bits outside the known mask must remain identical to the source value.
    Flags {
        name: &'a str,
        mask: u32,
    },
}

impl EnumDomain<'_> {
    pub(crate) fn accepts(&self, name: &str, old: u32, new: u32) -> bool {
        match self {
            Self::Values {
                name: schema,
                values,
            } => *schema == name && values.contains(&new),
            Self::Flags { name: schema, mask } => *schema == name && old & !mask == new & !mask,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PropertyEdit {
    pub name: String,
    pub type_name: String,
    pub before: Value,
    pub after: Value,
    /// Exact snapshots also preserve duplicate string indices and unknown header/alignment bytes.
    pub before_bytes: Vec<u8>,
    pub after_bytes: Vec<u8>,
    pub changed: bool,
}

fn string(strings: &[String], index: u16, ty: &str) -> Result<String> {
    strings
        .get(index as usize)
        .cloned()
        .ok_or_else(|| error(ty, format!("string index {index} is out of bounds")))
}

fn size(ty: &str, bytes: &[u8], expected: usize) -> Result<()> {
    if bytes.len() != expected {
        return Err(error(
            ty,
            format!("expected {expected} bytes, got {}", bytes.len()),
        ));
    }
    Ok(())
}

fn flag(ty: &str, byte: u8) -> Result<bool> {
    match byte {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(error(ty, "noncanonical boolean/presence flag")),
    }
}

fn floats<const N: usize>(ty: &str, bytes: &[u8]) -> Result<[f32; N]> {
    size(ty, bytes, N * 4)?;
    let value =
        std::array::from_fn(|i| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap()));
    if !value.iter().all(|f| f.is_finite()) {
        return Err(error(ty, "nonfinite float"));
    }
    Ok(value)
}

impl Property {
    pub fn typed(&self, strings: &[String]) -> Result<Value> {
        let ty = strings
            .get(self.ty.0 as usize)
            .ok_or_else(|| error("property", "invalid type-name index"))?;
        let b = &self.value;
        let value = match Kind::of(ty) {
            Kind::Bool => {
                size(ty, b, 1)?;
                Value::Bool(flag(ty, b[0])?)
            }
            Kind::Char => {
                size(ty, b, 1)?;
                Value::Integer(b[0] as i64)
            }
            Kind::Short => {
                size(ty, b, 2)?;
                Value::Integer(i16::from_le_bytes(b[..].try_into().unwrap()) as i64)
            }
            Kind::Int | Kind::Long => {
                size(ty, b, 4)?;
                Value::Integer(i32::from_le_bytes(b[..].try_into().unwrap()) as i64)
            }
            Kind::Float => Value::Float(floats::<1>(ty, b)?[0]),
            Kind::Vector2 => Value::Vector2(floats(ty, b)?),
            Kind::Vector3 => Value::Vector3(floats(ty, b)?),
            Kind::Vector4 => Value::Vector4(floats(ty, b)?),
            Kind::Quaternion => Value::Quaternion(floats(ty, b)?),
            Kind::Box => Value::Box(floats(ty, b)?),
            Kind::Matrix => Value::Matrix(floats(ty, b)?),
            Kind::Motion => {
                let v = floats::<7>(ty, b)?;
                Value::Motion {
                    position: v[..3].try_into().unwrap(),
                    rotation: v[3..].try_into().unwrap(),
                }
            }
            Kind::String => {
                size(ty, b, 2)?;
                Value::String(string(
                    strings,
                    u16::from_le_bytes(b[..].try_into().unwrap()),
                    ty,
                )?)
            }
            Kind::StringProxy | Kind::EntityProxy => {
                if b.len() < 3 {
                    return Err(error(ty, "truncated proxy"));
                }
                let present = flag(ty, b[2])?;
                if Kind::of(ty) == Kind::StringProxy {
                    size(ty, b, if present { 5 } else { 3 })?;
                    Value::StringProxy(if present {
                        Some(string(
                            strings,
                            u16::from_le_bytes(b[3..5].try_into().unwrap()),
                            ty,
                        )?)
                    } else {
                        None
                    })
                } else {
                    size(ty, b, if present { 23 } else { 3 })?;
                    Value::EntityProxy(if present {
                        Some(PropertyId {
                            guid: b[3..19].try_into().unwrap(),
                            extra: u32::from_le_bytes(b[19..23].try_into().unwrap()),
                        })
                    } else {
                        None
                    })
                }
            }
            Kind::Guid => {
                size(ty, b, 20)?;
                Value::Guid {
                    guid: b[..16].try_into().unwrap(),
                    valid: flag(ty, b[16])?,
                }
            }
            Kind::Enum(name) => {
                size(ty, b, 6)?;
                Value::Enum {
                    name,
                    value: u32::from_le_bytes(b[2..6].try_into().unwrap()),
                }
            }
            Kind::Opaque => Value::Opaque {
                type_name: ty.clone(),
                bytes: b.clone(),
            },
        };
        Ok(value)
    }

    /// Validate the original representation, new value and any new string before committing either.
    /// Property/class versions, proxy/enum headers, GUID alignment and unrelated table entries survive.
    /// For enum changes an explicit domain takes precedence; None uses the catalogue when available.
    pub fn set_typed(
        &mut self,
        strings: &mut Vec<String>,
        value: &Value,
        domain: Option<&EnumDomain<'_>>,
    ) -> Result<PropertyEdit> {
        let name = string(strings, self.name.0, "property name")?;
        let ty = string(strings, self.ty.0, "property type")?;
        let before = self.typed(strings)?;
        if matches!(before, Value::Opaque { .. }) {
            return Err(error(&ty, "opaque values are read-only"));
        }
        let (bytes, pending) = encode(&ty, &self.value, &before, value, strings, domain)?;
        let changed = bytes != self.value;
        if let Some(text) = pending {
            strings.push(text);
        }
        let before_bytes = std::mem::replace(&mut self.value, bytes);
        Ok(PropertyEdit {
            name,
            type_name: ty,
            before,
            after: value.clone(),
            before_bytes,
            after_bytes: self.value.clone(),
            changed,
        })
    }
}

fn intern(strings: &[String], text: &str, ty: &str) -> Result<(u16, Option<String>)> {
    if text.chars().any(|c| c as u32 > 255 || c == '\0') {
        return Err(error(ty, "new strings must be Latin-1 without NUL"));
    }
    if text.chars().count() > u16::MAX as usize {
        return Err(error(ty, "string exceeds 65535 Latin-1 bytes"));
    }
    if strings.len() > 65536 {
        return Err(error(ty, "string table exceeds 65536 entries"));
    }
    if let Some(i) = strings.iter().position(|s| s == text) {
        return Ok((i as u16, None));
    }
    let index = u16::try_from(strings.len())
        .map_err(|_| error(ty, "string table has no room for another entry"))?;
    Ok((index, Some(text.into())))
}

fn encode(
    ty: &str,
    original: &[u8],
    before: &Value,
    value: &Value,
    strings: &[String],
    domain: Option<&EnumDomain<'_>>,
) -> Result<(Vec<u8>, Option<String>)> {
    let bad = || {
        error(
            ty,
            "value does not match the declared property type or range",
        )
    };
    let mut pending = None;
    let mut bytes = Vec::new();
    match (Kind::of(ty), value) {
        (Kind::Bool, Value::Bool(v)) => bytes.push(u8::from(*v)),
        (Kind::Char, Value::Integer(v)) => bytes.push(u8::try_from(*v).map_err(|_| bad())?),
        (Kind::Short, Value::Integer(v)) => {
            bytes.extend_from_slice(&i16::try_from(*v).map_err(|_| bad())?.to_le_bytes())
        }
        (Kind::Int | Kind::Long, Value::Integer(v)) => {
            bytes.extend_from_slice(&i32::try_from(*v).map_err(|_| bad())?.to_le_bytes())
        }
        (Kind::Float, Value::Float(v)) => put_floats(ty, &mut bytes, &[*v])?,
        (Kind::Vector2, Value::Vector2(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Vector3, Value::Vector3(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Vector4, Value::Vector4(v)) | (Kind::Quaternion, Value::Quaternion(v)) => {
            put_floats(ty, &mut bytes, v)?
        }
        (Kind::Box, Value::Box(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Matrix, Value::Matrix(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Motion, Value::Motion { position, rotation }) => {
            put_floats(ty, &mut bytes, position)?;
            put_floats(ty, &mut bytes, rotation)?;
        }
        (Kind::String, Value::String(text)) => {
            if before == value {
                return Ok((original.to_vec(), None));
            } // retain duplicate source indices
            let (index, added) = intern(strings, text, ty)?;
            bytes.extend_from_slice(&index.to_le_bytes());
            pending = added;
        }
        (Kind::StringProxy, Value::StringProxy(text)) => {
            if before == value {
                return Ok((original.to_vec(), None));
            }
            bytes.extend_from_slice(&original[..2]);
            bytes.push(u8::from(text.is_some()));
            if let Some(text) = text {
                let (index, added) = intern(strings, text, ty)?;
                bytes.extend_from_slice(&index.to_le_bytes());
                pending = added;
            }
        }
        (Kind::Guid, Value::Guid { guid, valid }) => {
            bytes.extend_from_slice(guid);
            bytes.push(u8::from(*valid));
            bytes.extend_from_slice(&original[17..20]);
        }
        (Kind::EntityProxy, Value::EntityProxy(id)) => {
            bytes.extend_from_slice(&original[..2]);
            bytes.push(u8::from(id.is_some()));
            if let Some(id) = id {
                bytes.extend_from_slice(&id.guid);
                bytes.extend_from_slice(&id.extra.to_le_bytes());
            }
        }
        (Kind::Enum(declared), Value::Enum { name, value: new }) if declared == *name => {
            let Value::Enum { value: old, .. } = before else {
                return Err(bad());
            };
            if old != new {
                let catalog_domain = crate::enums::schema(name).map(|s| s.domain());
                if !domain
                    .or(catalog_domain.as_ref())
                    .is_some_and(|d| d.accepts(name, *old, *new))
                {
                    return Err(error(
                        ty,
                        "enum change needs a matching explicit/catalogue domain; values/unknown flag bits must be valid",
                    ));
                }
            }
            bytes.extend_from_slice(&original[..2]);
            bytes.extend_from_slice(&new.to_le_bytes());
        }
        _ => return Err(bad()),
    }
    Ok((bytes, pending))
}

fn put_floats(ty: &str, bytes: &mut Vec<u8>, values: &[f32]) -> Result<()> {
    if !values.iter().all(|f| f.is_finite()) {
        return Err(error(ty, "nonfinite float"));
    }
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    Ok(())
}

impl Properties {
    fn unique_index(&self, strings: &[String], name: &str) -> Result<usize> {
        let mut found = None;
        for (i, p) in self.list.iter().enumerate() {
            if string(strings, p.name.0, "property name")? == name {
                if found.replace(i).is_some() {
                    return Err(error(name, "duplicate property name"));
                }
            }
        }
        found.ok_or_else(|| error(name, "property is missing"))
    }
    pub fn typed(&self, strings: &[String], name: &str) -> Result<Value> {
        self.list[self.unique_index(strings, name)?].typed(strings)
    }
    pub fn set_typed(
        &mut self,
        strings: &mut Vec<String>,
        name: &str,
        value: &Value,
        domain: Option<&EnumDomain<'_>>,
    ) -> Result<PropertyEdit> {
        let i = self.unique_index(strings, name)?;
        self.list[i].set_typed(strings, value, domain)
    }
}

impl PropertyObject {
    pub fn typed(&self, strings: &[String], name: &str) -> Result<Value> {
        self.body
            .as_ref()
            .ok_or_else(|| error(name, "empty property object"))?
            .props
            .typed(strings, name)
    }
    pub fn set_typed(
        &mut self,
        strings: &mut Vec<String>,
        name: &str,
        value: &Value,
        domain: Option<&EnumDomain<'_>>,
    ) -> Result<PropertyEdit> {
        self.body
            .as_mut()
            .ok_or_else(|| error(name, "empty property object"))?
            .props
            .set_typed(strings, name, value, domain)
    }
}
