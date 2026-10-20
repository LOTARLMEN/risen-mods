//! Sized bCObjectBase values. This codec only edits fields; it never interprets class data.
use super::*;
use crate::{
    archive::StrRef,
    bin_io::{Reader, Writer},
};

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectField {
    name: String,
    type_name: String,
    version: u16,
    value: Value,
}

impl ObjectField {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn type_name(&self) -> &str {
        &self.type_name
    }
    pub fn version(&self) -> u16 {
        self.version
    }
    pub fn value(&self) -> &Value {
        &self.value
    }
}

#[derive(Debug)]
struct Source {
    type_name: String,
    version: u16,
    properties: Properties,
    class_data: Vec<u8>,
    // Unknown fields/class data may contain string indices. Retain the full original prefix;
    // comparing only decoded fields cannot prove that a cross-table donor is safe.
    table: Arc<[String]>,
}

#[derive(Debug, Clone)]
pub struct ObjectValue {
    fields: Vec<ObjectField>,
    source: Arc<Source>,
}

impl PartialEq for ObjectValue {
    fn eq(&self, other: &Self) -> bool {
        self.source.type_name == other.source.type_name
            && self.source.version == other.source.version
            && self.source.properties.version == other.source.properties.version
            && self.source.class_data == other.source.class_data
            && self.fields == other.fields
    }
}

impl ObjectValue {
    pub fn type_name(&self) -> &str {
        &self.source.type_name
    }
    pub fn version(&self) -> u16 {
        self.source.version
    }
    pub fn properties_version(&self) -> u16 {
        self.source.properties.version
    }
    pub fn class_data(&self) -> &[u8] {
        &self.source.class_data
    }
    pub(crate) fn reference_strings(&self) -> &[String] {
        &self.source.table
    }

    pub(crate) fn reference_layout(
        &self,
    ) -> std::result::Result<Vec<crate::strs::LayoutSite>, String> {
        if crate::strs::is_object_base(self.type_name()) && matches!(self.class_data().len(), 0 | 2)
        {
            // Reviewed object-base records carry only their own version (or no class data).
            return Ok(Vec::new());
        }
        crate::strs::class_reference_layout(
            &self.source.table,
            self.type_name(),
            &self.source.properties,
            self.class_data(),
        )
    }
    pub fn fields(&self) -> &[ObjectField] {
        &self.fields
    }

    fn unique_index(&self, name: &str) -> Result<usize> {
        let mut matches = self
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| f.name == name);
        let index = matches
            .next()
            .ok_or_else(|| error(self.type_name(), format!("missing field {name}")))?
            .0;
        if matches.next().is_some() {
            return Err(error(self.type_name(), format!("duplicate field {name}")));
        }
        Ok(index)
    }

    pub fn get(&self, name: &str) -> Result<&Value> {
        Ok(&self.fields[self.unique_index(name)?].value)
    }

    /// Modify a decoded field, then commit the containing Value via Property::set_typed.
    /// Errors at commit leave both the original property and string table unchanged.
    pub fn get_mut(&mut self, name: &str) -> Result<&mut Value> {
        let index = self.unique_index(name)?;
        Ok(&mut self.fields[index].value)
    }
}

pub(super) fn wire_size(ty: &str, bytes: &[u8]) -> Result<usize> {
    if bytes.len() < 6 {
        return Err(error(ty, "truncated object-base header"));
    }
    let len = u32::from_le_bytes(bytes[2..6].try_into().unwrap()) as usize;
    6usize
        .checked_add(len)
        .filter(|&n| n <= bytes.len())
        .ok_or_else(|| error(ty, "object-base size exceeds payload"))
}

pub(super) fn decode(
    ty: &str,
    bytes: &[u8],
    context: &DecodeContext<'_>,
    depth: usize,
) -> Result<ObjectValue> {
    check_depth(ty, depth)?;
    let len = wire_size(ty, bytes)?;
    size(ty, bytes, len)?;
    let parse = |e: crate::bin_io::ParseError| error(ty, e.to_string());
    let mut r = Reader::new(&bytes[6..]);
    // Bound the count by the smallest possible property header before reading/allocating.
    r.u16().map_err(parse)?;
    let count = r.u32().map_err(parse)? as usize;
    if count > r.remaining() / 10 {
        return Err(error(ty, "object-base property count exceeds payload"));
    }
    let mut r = Reader::new(&bytes[6..]);
    let properties = Properties::read(&mut r).map_err(parse)?;
    let class_data = bytes[6 + r.pos()..].to_vec();
    let mut fields = Vec::with_capacity(properties.list.len());
    for p in &properties.list {
        let name = string(context.strings, p.name.0, ty)?;
        let type_name = string(context.strings, p.ty.0, ty)?;
        let value = decode_at(&type_name, &p.value, context, depth)?;
        fields.push(ObjectField {
            name,
            type_name,
            version: p.version,
            value,
        });
    }
    Ok(ObjectValue {
        fields,
        source: Arc::new(Source {
            type_name: ty.into(),
            version: u16::from_le_bytes(bytes[..2].try_into().unwrap()),
            properties,
            class_data,
            table: context.table(),
        }),
    })
}

pub(super) fn encode(
    ty: &str,
    before: &ObjectValue,
    next: &ObjectValue,
    pool: &mut StringPool<'_>,
    domain: Option<&EnumDomain<'_>>,
    depth: usize,
) -> Result<Vec<u8>> {
    check_depth(ty, depth)?;
    let source = &before.source;
    if ty != next.type_name()
        || source.type_name != ty
        || source.version != next.source.version
        || source.properties.version != next.source.properties.version
        || source.class_data != next.source.class_data
        || before.fields.len() != next.fields.len()
    {
        return Err(error(
            ty,
            "object-base type, headers, layout and class data must remain unchanged",
        ));
    }
    if !pool.strings.starts_with(&source.table) || !pool.strings.starts_with(&next.source.table) {
        return Err(error(ty, "object-base donor string table changed"));
    }
    let mut properties = Writer::default();
    properties.u16(source.properties.version);
    properties
        .u32(u32::try_from(next.fields.len()).map_err(|_| error(ty, "field count exceeds u32"))?);
    for ((old, new), raw) in before
        .fields
        .iter()
        .zip(&next.fields)
        .zip(&source.properties.list)
    {
        if (old.name(), old.type_name(), old.version())
            != (new.name(), new.type_name(), new.version())
        {
            return Err(error(ty, "object-base field layout must remain unchanged"));
        }
        let bytes = if matches!(&old.value, Value::Opaque { .. }) {
            if old.value != new.value {
                return Err(error(ty, format!("opaque field {} is read-only", old.name)));
            }
            raw.value.clone()
        } else {
            encode_at(
                &old.type_name,
                &raw.value,
                &old.value,
                &new.value,
                pool,
                domain,
                depth,
            )?
        };
        StrRef(raw.name.0).write(&mut properties);
        StrRef(raw.ty.0).write(&mut properties);
        properties.u16(raw.version);
        properties
            .u32(u32::try_from(bytes.len()).map_err(|_| error(ty, "field exceeds u32 wire size"))?);
        properties.bytes(&bytes);
    }
    properties.bytes(&source.class_data);
    let mut out = Writer::default();
    out.u16(source.version);
    out.u32(
        u32::try_from(properties.buf.len())
            .map_err(|_| error(ty, "object exceeds u32 wire size"))?,
    );
    out.bytes(&properties.buf);
    Ok(out.buf)
}
