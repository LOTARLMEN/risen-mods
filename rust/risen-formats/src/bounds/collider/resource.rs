//! CM00 header observations. Serialized boxes are separate from cooked/live geometry.
use crate::{archive::Archive, bin_io::Reader, props::{ClassData, PropertyObject}, resource::inline_str};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct Header {
    pub is_convex: bool,
    /// Raw serialized aggregate, including native invalid-box sentinels/float bits.
    pub boundary: [f32; 6],
    pub sub_boundaries: Vec<[f32; 6]>,
}
impl Header {
    /// Native GetIndexedBoundary copies this array entry without checking its box
    /// validity. Missing means the native helper leaves caller output untouched;
    /// neither the aggregate nor cooked geometry is an implicit fallback.
    pub fn indexed_boundary(&self, index: u16) -> Option<[f32; 6]> {
        self.sub_boundaries.get(usize::from(index)).copied()
    }
}

const FIELDS: &[(&str, &str)] = &[
    ("IsConvex", "bool"), ("Boundary", "bCBox"), ("SubBoundaries", "bTObjArray<class bCBox>"),
];
fn fields(values: &[(&str, &str, u16, &[u8])]) -> Result<Header> {
    if values.len() != FIELDS.len() || !values.iter().zip(FIELDS)
        .all(|((n,t,v,_),(name,ty))| n == name && t == ty && *v == 30) {
        return Err("unreviewed collision resource property schema".into());
    }
    let is_convex = match values[0].3 { [0] => false, [1] => true,
        _ => return Err("noncanonical collision IsConvex".into()) };
    if values[1].3.len() != 24 { return Err("invalid collision Boundary framing".into()); }
    let boundary = Reader::new(values[1].3).f32s::<6>().map_err(|e| e.to_string())?;
    let mut r = Reader::new(values[2].3);
    let decode = |r: &mut Reader<'_>| -> crate::bin_io::Result<Vec<[f32; 6]>> {
        if r.u8()? != 1 { return r.err("unreviewed collision SubBoundaries array flag"); }
        let count = r.u32()? as usize;
        if count > r.remaining() / 24 { return r.err("collision SubBoundaries count exceeds frame"); }
        let boxes = (0..count).map(|_| r.f32s::<6>()).collect::<crate::bin_io::Result<Vec<_>>>()?;
        if r.remaining() != 0 { return r.err("trailing collision SubBoundaries bytes"); }
        Ok(boxes)
    };
    Ok(Header { is_convex, boundary, sub_boundaries: decode(&mut r).map_err(|e| e.to_string())? })
}

/// Strict observed CM00 inline header only; does not decode or validate cooked
/// streams. Raw box bits, dates and source-extension padding are not normalized.
pub fn inline_header(data: &[u8]) -> Result<Header> {
    let parse = || -> crate::bin_io::Result<Header> {
        let mut r = Reader::new(data);
        if r.bytes(8)? != b"GR01CM00" { return r.err("unreviewed collision resource magic"); }
        let start = r.u32()? as usize; let size = r.u32()? as usize;
        let payload = r.u32()? as usize; let payload_size = r.u32()? as usize;
        r.bytes(16)?; // opaque date and source-extension buffer
        if start != 40 || start.checked_add(size) != Some(payload)
            || payload.checked_add(payload_size) != Some(data.len()) {
            return r.err("inconsistent CM00 resource framing");
        }
        let object = data.get(start..payload).ok_or_else(|| crate::bin_io::ParseError {
            offset: start, msg: "collision resource object outside input".into() })?;
        let mut o = Reader::new(object);
        if o.bytes(6)? != [1,0,1,1,0,1] || inline_str(&mut o)? != "eCCollisionMeshResource2"
            || o.bytes(7)? != [1,0,0,201,0,201,0] {
            return o.err("unreviewed collision resource object");
        }
        let framed = o.u32()? as usize;
        if framed != o.remaining() || o.u16()? != 201 || o.u32()? != 3 {
            return o.err("unreviewed collision property frame");
        }
        let mut values = Vec::new();
        for _ in 0..3 {
            let name = inline_str(&mut o)?; let ty = inline_str(&mut o)?;
            let version = o.u16()?; let size = o.u32()? as usize;
            values.push((name,ty,version,o.bytes(size)?.to_vec()));
        }
        if o.u16()? != 201 || o.remaining() != 0 { return o.err("invalid collision class-data frame"); }
        fields(&values.iter().map(|(n,t,v,b)| (n.as_str(),t.as_str(),*v,b.as_slice())).collect::<Vec<_>>())
            .map_err(|msg| crate::bin_io::ParseError { offset: start, msg })
    };
    parse().map_err(|e| e.to_string())
}

fn cached_object(o: &PropertyObject, strings: &[String]) -> Result<Header> {
    let b = o.body.as_ref().ok_or("empty collision cache object")?;
    if o.class(strings) != "eCCollisionMeshResource2" || o.version != 1 || b.unknown1 != 1
        || b.unknown2 != 1 || b.unknown3 != 1 || b.unknown4 != 0 || b.class_version != 201
        || b.unknown5 != 201 || b.props.version != 201
        || !matches!(&b.data, ClassData::Raw(raw) if raw == &[201,0]) {
        return Err("unreviewed collision cache object".into());
    }
    let values = b.props.list.iter().map(|p| (
        strings.get(p.name.0 as usize).map(String::as_str).unwrap_or(""),
        strings.get(p.ty.0 as usize).map(String::as_str).unwrap_or(""),p.version,p.value.as_slice())).collect::<Vec<_>>();
    fields(&values)
}

/// Exact GH04/CM00 catalogue framing with all case-folded candidates required unique.
/// Header equality does not prove mounted resolution, loaded state or cooked bounds.
pub fn cached_headers(data: &[u8]) -> Result<BTreeMap<String, Header>> {
    let a = Archive::read(data).map_err(|e| e.to_string())?;
    if a.version != 1 || a.table_version != 1 || a.write() != data {
        return Err("unreviewed collision catalogue archive".into());
    }
    let mut r = Reader::new(&a.body);
    let parse = |r: &mut Reader<'_>| -> crate::bin_io::Result<BTreeMap<String, Header>> {
        if r.bytes(4)? != b"GH04" { return r.err("unreviewed collision catalogue magic"); }
        let count = r.u32()? as usize;
        if count > r.remaining() / 27 { return r.err("collision catalogue count exceeds frame"); }
        let mut out = BTreeMap::new();
        for _ in 0..count {
            if r.bytes(4)? != b"CM00" { return r.err("unreviewed collision catalogue revision"); }
            let o = PropertyObject::read(r, &a.strings)?;
            let header = cached_object(&o, &a.strings).map_err(|msg| crate::bin_io::ParseError { offset: r.pos(), msg })?;
            let index = r.u16()? as usize;
            let key = a.strings.get(index).ok_or_else(|| crate::bin_io::ParseError { offset: r.pos(), msg: "invalid collision catalogue key".into() })?;
            if key.is_empty() || !key.is_ascii() || key.contains(['%', '/', '\\', ':', '\0'])
                || out.insert(key.to_ascii_lowercase(), header).is_some() {
                return r.err("invalid or ambiguous collision catalogue key");
            }
            r.bytes(20)?; // opaque dates/flags
        }
        if r.remaining() != 0 { return r.err("trailing collision catalogue bytes"); }
        Ok(out)
    };
    parse(&mut r).map_err(|e| e.to_string())
}
