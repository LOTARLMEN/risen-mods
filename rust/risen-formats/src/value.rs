//! Checked, lossless editing of known serialized property values.
//! This is a value codec: document operations must also handle bounds, resources and other dependencies.
use crate::{
    lrent::PropertyId,
    props::{Properties, Property, PropertyObject},
    strs,
};
use std::{cell::OnceCell, sync::Arc};

mod object;
pub use object::{ObjectField, ObjectValue};
mod structured;
pub use structured::{Routine, TrailElement, VisitedNavCluster, WaterFields};
mod interpolator;
pub use interpolator::{BezierKey, LinearKey};
mod accessor;
pub use accessor::AccessorValue;

const MAX_DEPTH: usize = 32;

struct DecodeContext<'a> {
    strings: &'a [String],
    // One shared snapshot per typed property, including all nested objects and array donors.
    table: OnceCell<Arc<[String]>>,
}

impl<'a> DecodeContext<'a> {
    fn new(strings: &'a [String]) -> Self {
        Self {
            strings,
            table: OnceCell::new(),
        }
    }
    fn table(&self) -> Arc<[String]> {
        self.table.get_or_init(|| self.strings.into()).clone()
    }
}

fn check_depth(ty: &str, depth: usize) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(error(ty, "nested value depth exceeds 32"));
    }
    Ok(())
}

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
    BoolContainer,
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
    EulerAngles,
    Range1,
    Range2,
    Range3,
    Range4,
    FloatColor,
    FloatAlphaColor,
    ByteColor,
    ByteAlphaColor,
    String,
    StringProxy,
    Guid,
    EntityProxy,
    Enum(String),
    ObjectBase,
    Routine,
    VisitedNavCluster,
    TrailElement,
    WaterSubZone,
    LinearVector,
    LinearQuaternion,
    BezierVector,
    BezierQuaternion,
    ReferenceArray,
    Array {
        element: String,
        enum_elements: bool,
    },
    Opaque,
}

impl Kind {
    pub fn of(ty: &str) -> Self {
        match ty {
            "bool" => Self::Bool,
            "bTPropertyContainer<bool>" => Self::BoolContainer,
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
            "bCEulerAngles" => Self::EulerAngles,
            "bCRange1" => Self::Range1,
            "bCRange2" => Self::Range2,
            "bCRange3" => Self::Range3,
            "bCRange4" => Self::Range4,
            "bCFloatColor" => Self::FloatColor,
            "bCFloatAlphaColor" => Self::FloatAlphaColor,
            "bCByteColor" => Self::ByteColor,
            "bCByteAlphaColor" => Self::ByteAlphaColor,
            "bCGuid" => Self::Guid,
            "eCEntityProxy" | "eCTemplateEntityProxy" => Self::EntityProxy,
            "gSRoutine" | "gCNavigation_PS::gSRoutine" => Self::Routine,
            "gSVisitedNavCluster" | "gCNavigation_PS::gSVisitedNavCluster" => {
                Self::VisitedNavCluster
            }
            "gSTrailElement" | "gCNavigation_PS::gSTrailElement" => Self::TrailElement,
            "gCWaterSubZone_PS" => Self::WaterSubZone,
            "bTInterpolatorLinear<class bCVector,struct bSKeyFrameLinearEx<class bCVector> >" => {
                Self::LinearVector
            }
            "bTInterpolatorLinear<class bCQuaternion,struct bSKeyFrameLinearEx<class bCQuaternion> >" => {
                Self::LinearQuaternion
            }
            "bTInterpolatorBezier<class bCVector,struct bSKeyFrameBezier<class bCVector> >" => {
                Self::BezierVector
            }
            "bTInterpolatorBezier<class bCQuaternion,struct bSKeyFrameBezier<class bCQuaternion> >" => {
                Self::BezierQuaternion
            }
            "bTRefPropertyArray<class gCStateGraphEventFilter *>"
            | "bTRefPtrArray<class gCStateGraphState *>"
            | "bTRefPtrArray<class gCDynamicLayer *>"
            | "bTRefPtrArray<class gCGeometryLayer *>" => Self::ReferenceArray,
            _ if strs::is_string_type(ty) => Self::String,
            _ if strs::is_string_proxy_type(ty) => Self::StringProxy,
            _ if strs::is_object_base(ty) => Self::ObjectBase,
            _ if ty.starts_with("bTObjArray<") || ty.starts_with("bTValArray<") => array_type(ty)
                .map_or(Self::Opaque, |(element, enum_elements)| Self::Array {
                    element,
                    enum_elements,
                }),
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
    /// Native order: yaw, pitch, roll. No unit conversion or normalization.
    EulerAngles([f32; 3]),
    Range1([f32; 2]),
    /// Min components followed by max components; no automatic sorting.
    Range2([f32; 4]),
    Range3([f32; 6]),
    Range4([f32; 8]),
    /// RGB (and optional alpha); the source's leading four bytes are retained.
    FloatColor([f32; 3]),
    FloatAlphaColor([f32; 4]),
    ByteColor([u8; 3]),
    ByteAlphaColor([u8; 4]),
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
    /// Elements carry their own source metadata, so reordering/removal preserves it.
    Array(Vec<ArrayElement>),
    /// Existing fields are editable; object headers, property layout and class data are retained.
    Object(ObjectValue),
    Routine(Routine),
    VisitedNavCluster(VisitedNavCluster),
    TrailElement(TrailElement),
    /// Versions below 2 carry no fields. Version/header metadata stays with the source.
    WaterSubZone(Option<WaterFields>),
    LinearVector(Vec<LinearKey<3>>),
    LinearQuaternion(Vec<LinearKey<4>>),
    BezierVector(Vec<BezierKey<3>>),
    BezierQuaternion(Vec<BezierKey<4>>),
    /// u32 count + accessor objects; each entry must come from a decoded donor of this array type.
    ReferenceArray(Vec<AccessorValue>),
    /// Unknown types are inspectable and round-trip through the document, but are not editable here.
    Opaque {
        type_name: String,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone)]
pub struct ArrayElement {
    pub value: Value,
    source: Option<ElementSource>,
}

impl PartialEq for ArrayElement {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ElementSource {
    ty: String,
    enum_elements: bool,
    bytes: Vec<u8>,
    before: Arc<Value>,
}

impl ArrayElement {
    /// Create an element without source metadata. Scalars/strings and validated raw enums are
    /// supported. For proxies, GUIDs, float colours and objects clone a decoded donor instead.
    pub fn new(value: Value) -> Self {
        Self {
            value,
            source: None,
        }
    }
}

fn enum_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b':')
}

fn array_type(ty: &str) -> Option<(String, bool)> {
    let inner = ty
        .strip_prefix("bTObjArray<")
        .or_else(|| ty.strip_prefix("bTValArray<"))?
        .strip_suffix('>')?;
    if let Some(name) = inner.strip_prefix("enum ").filter(|name| enum_name(name)) {
        return Some((format!("bTPropertyContainer<enum {name}>"), true));
    }
    let element = inner
        .strip_prefix("class ")
        .or_else(|| inner.strip_prefix("struct "))
        .unwrap_or(inner);
    // Nested arrays need their own checked layout. Do not infer names from a namespace suffix.
    if element.contains(['<', '>']) || matches!(Kind::of(element), Kind::Opaque) {
        return None;
    }
    Some((element.into(), false))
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
        decode(ty, &self.value, strings)
    }

    /// Validate the original representation, new value and all new strings before committing.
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
        let mut pool = StringPool {
            strings,
            pending: Vec::new(),
        };
        let bytes = encode(&ty, &self.value, &before, value, &mut pool, domain)?;
        u32::try_from(bytes.len()).map_err(|_| error(&ty, "property exceeds u32 wire size"))?;
        let pending = pool.pending;
        let changed = bytes != self.value;
        strings.extend(pending);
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

fn decode(ty: &str, b: &[u8], strings: &[String]) -> Result<Value> {
    decode_at(ty, b, &DecodeContext::new(strings), 0)
}

/// Decode one sized object-base record at the start of `b` (class-data streams such as
/// inventory stacks); returns the value and its wire size.
pub(crate) fn decode_object_base(ty: &str, b: &[u8], strings: &[String]) -> Result<(Value, usize)> {
    let len = object::wire_size(ty, b)?;
    Ok((decode(ty, &b[..len], strings)?, len))
}

fn decode_at(ty: &str, b: &[u8], context: &DecodeContext<'_>, depth: usize) -> Result<Value> {
    check_depth(ty, depth)?;
    let strings = context.strings;
    let value = match Kind::of(ty) {
        Kind::Bool => {
            size(ty, b, 1)?;
            Value::Bool(flag(ty, b[0])?)
        }
        Kind::BoolContainer => {
            size(ty, b, 3)?;
            Value::Bool(flag(ty, b[2])?)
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
        Kind::EulerAngles => Value::EulerAngles(floats(ty, b)?),
        Kind::Range1 => Value::Range1(floats(ty, b)?),
        Kind::Range2 => Value::Range2(floats(ty, b)?),
        Kind::Range3 => Value::Range3(floats(ty, b)?),
        Kind::Range4 => Value::Range4(floats(ty, b)?),
        Kind::FloatColor => {
            size(ty, b, 16)?;
            Value::FloatColor(floats(ty, &b[4..])?)
        }
        Kind::FloatAlphaColor => {
            size(ty, b, 20)?;
            Value::FloatAlphaColor(floats(ty, &b[4..])?)
        }
        Kind::ByteColor => {
            size(ty, b, 3)?;
            Value::ByteColor(b.try_into().unwrap())
        }
        Kind::ByteAlphaColor => {
            size(ty, b, 4)?;
            Value::ByteAlphaColor(b.try_into().unwrap())
        }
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
        Kind::Array {
            element,
            enum_elements,
        } => Value::Array(decode_array(
            ty,
            &element,
            enum_elements,
            b,
            context,
            depth + 1,
        )?),
        Kind::ObjectBase => Value::Object(object::decode(ty, b, context, depth + 1)?),
        Kind::Routine | Kind::VisitedNavCluster | Kind::TrailElement | Kind::WaterSubZone => {
            structured::decode(ty, b, context)?
        }
        Kind::LinearVector
        | Kind::LinearQuaternion
        | Kind::BezierVector
        | Kind::BezierQuaternion => interpolator::decode(ty, b)?,
        Kind::ReferenceArray => Value::ReferenceArray(accessor::decode(ty, b, context, depth + 1)?),
        Kind::Opaque => Value::Opaque {
            type_name: ty.into(),
            bytes: b.to_vec(),
        },
    };
    Ok(value)
}

struct StringPool<'a> {
    strings: &'a [String],
    pending: Vec<String>,
}

impl StringPool<'_> {
    fn intern(&mut self, text: &str, ty: &str) -> Result<u16> {
        if text.chars().any(|c| c as u32 > 255 || c == '\0') {
            return Err(error(ty, "new strings must be Latin-1 without NUL"));
        }
        if text.chars().count() > u16::MAX as usize {
            return Err(error(ty, "string exceeds 65535 Latin-1 bytes"));
        }
        if self.strings.len() + self.pending.len() > 65536 {
            return Err(error(ty, "string table exceeds 65536 entries"));
        }
        if let Some(i) = self
            .strings
            .iter()
            .chain(&self.pending)
            .position(|s| s == text)
        {
            return Ok(i as u16);
        }
        let index = u16::try_from(self.strings.len() + self.pending.len())
            .map_err(|_| error(ty, "string table has no room for another entry"))?;
        self.pending.push(text.into());
        Ok(index)
    }
}

fn encode(
    ty: &str,
    original: &[u8],
    before: &Value,
    value: &Value,
    pool: &mut StringPool<'_>,
    domain: Option<&EnumDomain<'_>>,
) -> Result<Vec<u8>> {
    encode_at(ty, original, before, value, pool, domain, 0)
}

fn encode_at(
    ty: &str,
    original: &[u8],
    before: &Value,
    value: &Value,
    pool: &mut StringPool<'_>,
    domain: Option<&EnumDomain<'_>>,
    depth: usize,
) -> Result<Vec<u8>> {
    check_depth(ty, depth)?;
    let bad = || {
        error(
            ty,
            "value does not match the declared property type or range",
        )
    };
    let mut bytes = Vec::new();
    match (Kind::of(ty), value) {
        (Kind::Bool, Value::Bool(v)) => bytes.push(u8::from(*v)),
        (Kind::BoolContainer, Value::Bool(v)) => {
            bytes.extend_from_slice(&original[..2]);
            bytes.push(u8::from(*v));
        }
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
        (Kind::EulerAngles, Value::EulerAngles(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Range1, Value::Range1(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Range2, Value::Range2(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Range3, Value::Range3(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::Range4, Value::Range4(v)) => put_floats(ty, &mut bytes, v)?,
        (Kind::FloatColor, Value::FloatColor(v)) => {
            bytes.extend_from_slice(&original[..4]);
            put_floats(ty, &mut bytes, v)?;
        }
        (Kind::FloatAlphaColor, Value::FloatAlphaColor(v)) => {
            bytes.extend_from_slice(&original[..4]);
            put_floats(ty, &mut bytes, v)?;
        }
        (Kind::ByteColor, Value::ByteColor(v)) => bytes.extend_from_slice(v),
        (Kind::ByteAlphaColor, Value::ByteAlphaColor(v)) => bytes.extend_from_slice(v),
        (Kind::Motion, Value::Motion { position, rotation }) => {
            put_floats(ty, &mut bytes, position)?;
            put_floats(ty, &mut bytes, rotation)?;
        }
        (Kind::String, Value::String(text)) => {
            if before == value && !original.is_empty() {
                return Ok(original.to_vec());
            } // retain duplicate source indices
            let index = pool.intern(text, ty)?;
            bytes.extend_from_slice(&index.to_le_bytes());
        }
        (Kind::StringProxy, Value::StringProxy(text)) => {
            if before == value && !original.is_empty() {
                return Ok(original.to_vec());
            }
            bytes.extend_from_slice(&original[..2]);
            bytes.push(u8::from(text.is_some()));
            if let Some(text) = text {
                let index = pool.intern(text, ty)?;
                bytes.extend_from_slice(&index.to_le_bytes());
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
        (
            Kind::Array {
                element,
                enum_elements,
            },
            Value::Array(elements),
        ) => {
            bytes = encode_array(
                ty,
                &element,
                enum_elements,
                original,
                elements,
                pool,
                domain,
                depth + 1,
            )?;
        }
        (Kind::ObjectBase, Value::Object(next)) => {
            let Value::Object(old) = before else {
                return Err(bad());
            };
            bytes = object::encode(ty, old, next, pool, domain, depth + 1)?;
        }
        (Kind::Routine | Kind::VisitedNavCluster | Kind::TrailElement | Kind::WaterSubZone, _) => {
            bytes = structured::encode(ty, original, before, value, pool)?;
        }
        (
            Kind::LinearVector
            | Kind::LinearQuaternion
            | Kind::BezierVector
            | Kind::BezierQuaternion,
            _,
        ) => {
            bytes = interpolator::encode(ty, value)?;
        }
        (Kind::ReferenceArray, Value::ReferenceArray(items)) => {
            bytes = accessor::encode(ty, original, items, pool, domain, depth + 1)?;
        }
        _ => return Err(bad()),
    }
    Ok(bytes)
}

fn element_size(ty: &str, b: &[u8], enum_elements: bool) -> Result<usize> {
    if enum_elements {
        return Ok(4);
    }
    Ok(match Kind::of(ty) {
        Kind::Bool | Kind::Char => 1,
        Kind::Short | Kind::String => 2,
        Kind::Int | Kind::Long | Kind::Float | Kind::ByteAlphaColor => 4,
        Kind::ByteColor => 3,
        Kind::Vector2 | Kind::Range1 => 8,
        Kind::Vector3 | Kind::EulerAngles => 12,
        Kind::Vector4 | Kind::Quaternion | Kind::Range2 | Kind::FloatColor => 16,
        Kind::Guid | Kind::FloatAlphaColor => 20,
        Kind::Box | Kind::Range3 => 24,
        Kind::Motion => 28,
        Kind::Range4 => 32,
        Kind::Matrix => 64,
        Kind::StringProxy | Kind::EntityProxy => {
            if b.len() < 3 {
                return Err(error(ty, "truncated array proxy"));
            }
            if flag(ty, b[2])? {
                if matches!(Kind::of(ty), Kind::StringProxy) {
                    5
                } else {
                    23
                }
            } else {
                3
            }
        }
        Kind::ObjectBase => object::wire_size(ty, b)?,
        Kind::Routine | Kind::WaterSubZone => structured::wire_size(ty, b)?,
        Kind::VisitedNavCluster => 16,
        Kind::TrailElement => 33,
        _ => return Err(error(ty, "unsupported array element layout")),
    })
}

fn decode_element(
    ty: &str,
    b: &[u8],
    context: &DecodeContext<'_>,
    enum_elements: bool,
    depth: usize,
) -> Result<Value> {
    if enum_elements {
        // Arrays store a raw u32 enum, without the property container's u16 header.
        let mut container = vec![0, 0];
        container.extend_from_slice(b);
        decode_at(ty, &container, context, depth)
    } else {
        decode_at(ty, b, context, depth)
    }
}

fn decode_array(
    ty: &str,
    element: &str,
    enum_elements: bool,
    b: &[u8],
    context: &DecodeContext<'_>,
    depth: usize,
) -> Result<Vec<ArrayElement>> {
    if b.is_empty() || b == [0] {
        return Ok(Vec::new());
    }
    if b.len() < 5 || b[0] != 1 {
        return Err(error(ty, "invalid array header"));
    }
    let count = u32::from_le_bytes(b[1..5].try_into().unwrap()) as usize;
    // All supported elements occupy at least one byte. Bound before allocating or iterating.
    if count > b.len() - 5 {
        return Err(error(ty, "array count exceeds payload"));
    }
    let mut elements = Vec::with_capacity(count.min(4096));
    let mut offset = 5;
    for _ in 0..count {
        let len = element_size(element, &b[offset..], enum_elements)?;
        let raw = b
            .get(offset..offset + len)
            .ok_or_else(|| error(ty, "truncated array element"))?;
        let value = decode_element(element, raw, context, enum_elements, depth)?;
        elements.push(ArrayElement {
            source: Some(ElementSource {
                ty: element.into(),
                enum_elements,
                bytes: raw.to_vec(),
                before: Arc::new(value.clone()),
            }),
            value,
        });
        offset += len;
    }
    if offset != b.len() {
        return Err(error(ty, "trailing array bytes"));
    }
    Ok(elements)
}

fn encode_array(
    ty: &str,
    element: &str,
    enum_elements: bool,
    original: &[u8],
    elements: &[ArrayElement],
    pool: &mut StringPool<'_>,
    domain: Option<&EnumDomain<'_>>,
    depth: usize,
) -> Result<Vec<u8>> {
    // Preserve all three empty representations on no-op, including a present empty array.
    if elements.is_empty()
        && (original.is_empty() || original == [0] || original == [1, 0, 0, 0, 0])
    {
        return Ok(original.to_vec());
    }
    let count = u32::try_from(elements.len()).map_err(|_| error(ty, "array count exceeds u32"))?;
    let mut bytes = vec![1];
    bytes.extend_from_slice(&count.to_le_bytes());
    let context = DecodeContext::new(pool.strings);
    for item in elements {
        let encoded = if let Some(source) = &item.source {
            if source.ty != element || source.enum_elements != enum_elements {
                return Err(error(ty, "array donor has a different element type"));
            }
            // Source indices are only meaningful against their original text. Refuse a donor
            // from another document/table when its indices now resolve to different strings.
            if decode_element(element, &source.bytes, &context, enum_elements, depth)?
                != *source.before
            {
                return Err(error(ty, "array donor string table changed"));
            }
            if enum_elements {
                let mut container = vec![0, 0];
                container.extend_from_slice(&source.bytes);
                encode_at(
                    element,
                    &container,
                    &source.before,
                    &item.value,
                    pool,
                    domain,
                    depth,
                )?[2..]
                    .to_vec()
            } else {
                encode_at(
                    element,
                    &source.bytes,
                    &source.before,
                    &item.value,
                    pool,
                    domain,
                    depth,
                )?
            }
        } else if enum_elements {
            let Value::Enum { name, value } = &item.value else {
                return Err(error(ty, "expected enum array element"));
            };
            let Kind::Enum(declared) = Kind::of(element) else {
                unreachable!()
            };
            let catalog = crate::enums::schema(name).map(|s| s.domain());
            if name != &declared
                || !domain
                    .or(catalog.as_ref())
                    .is_some_and(|d| d.accepts(name, 0, *value))
            {
                return Err(error(
                    ty,
                    "new enum array element needs a matching valid domain",
                ));
            }
            value.to_le_bytes().to_vec()
        } else {
            if matches!(
                Kind::of(element),
                Kind::Guid
                    | Kind::EntityProxy
                    | Kind::StringProxy
                    | Kind::FloatColor
                    | Kind::FloatAlphaColor
                    | Kind::ObjectBase
                    | Kind::Routine
                    | Kind::WaterSubZone
            ) {
                return Err(error(
                    ty,
                    "new metadata-bearing element requires an existing donor",
                ));
            }
            encode_at(element, &[], &item.value, &item.value, pool, domain, depth)?
        };
        bytes.extend_from_slice(&encoded);
    }
    Ok(bytes)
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
