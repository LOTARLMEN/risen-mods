//! Read-only SpeedTree header diagnostics. Loaded resource/cache state remains unproven.
use crate::{archive::Archive, bin_io::Reader, props::{ClassData, PropertyObject}, resource::inline_str};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;

/// An explicit snapshot of the resource bound to a tree or billboard property set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeResourceSnapshot {
    pub state: i32,
    pub boundary: [f32; 6],
}

/// Preview the callback after resource lookup from the actual bound resource, if any.
pub fn preview_cached_boundary(resource: Option<TreeResourceSnapshot>) -> Result<Option<[f32; 6]>> {
    let Some(resource) = resource.filter(|resource| resource.state != 0) else {
        return Ok(None);
    };
    if resource.boundary == crate::lrent::EMPTY_BOX {
        return Ok(None);
    }
    if !super::valid_box(resource.boundary) {
        return Err("invalid cached tree resource boundary".into());
    }
    Ok(Some(resource.boundary))
}

/// Preview the billboard callback after SetMeshFileName completes with an explicit lookup result.
/// A missing or state-zero replacement retains the previous resource binding.
pub fn preview_billboard_mesh_change(
    previous: Option<TreeResourceSnapshot>,
    resolved: Option<TreeResourceSnapshot>,
) -> Result<Option<[f32; 6]>> {
    preview_cached_boundary(resolved.filter(|resource| resource.state != 0).or(previous))
}

pub fn resource_name(object: &PropertyObject, strings: &[String]) -> Result<String> {
    if object.class(strings) != "eCSpeedTree_PS" { return Err("not a SpeedTree set".into()); }
    let b = object.body.as_ref().ok_or("empty SpeedTree")?;
    if object.version != 1 || b.unknown1 != 1 || b.unknown2 != 1 || b.unknown3 != 1
        || b.unknown4 != 0 || b.unknown5 != 201 || b.class_version != 1 || b.props.version != 201 {
        return Err("unreviewed SpeedTree frame".into());
    }
    let ClassData::Raw(raw) = &b.data else { return Err("SpeedTree needs raw payload".into()); };
    if !matches!(raw.as_slice(), [1, 0, 2, 0, 0 | 1]) { return Err("unreviewed SpeedTree payload".into()); }
    let fields: Vec<_> = b.props.list.iter().map(|p|
        (strings.get(p.name.0 as usize).map(String::as_str).unwrap_or(""),
         strings.get(p.ty.0 as usize).map(String::as_str).unwrap_or(""))).collect();
    let mut expected = vec![("ResourceFilePath", "bCSpeedTreeResourceString"), ("EnableWind", "bool"),
        ("InfluenceGlobalAmbientOcclusion", "bool")];
    if fields.get(3).is_some_and(|f| f.0 == "AmbientEnvironment") {
        expected.push(("AmbientEnvironment", "bTPropertyContainer<enum eEAmbientEnvironment>"));
    }
    expected.extend([("LoDNearDistance", "float"), ("LoDFarDistance", "float")]);
    if fields.last().is_some_and(|f| f.0 == "LoDFactor") { expected.push(("LoDFactor", "float")); }
    if fields != expected || (fields.get(3).is_some_and(|f| f.0 == "AmbientEnvironment")
        && fields.last().is_some_and(|f| f.0 == "LoDFactor")) || b.props.list.iter().any(|p| p.version != 30) {
        return Err("unreviewed SpeedTree fields".into());
    }
    for p in &b.props.list {
        match p.typed(strings).map_err(|e| e.to_string())? {
            crate::value::Value::Float(v) if !v.is_finite() => return Err("nonfinite SpeedTree field".into()),
            crate::value::Value::Opaque { .. } => return Err("opaque SpeedTree field".into()),
            _ => {},
        }
    }
    let name = super::string_value(object, strings, "ResourceFilePath").ok_or("invalid SpeedTree path")?;
    if name.is_empty() || !name.is_ascii() || name.contains(['%', '\0']) { return Err("unreviewed SpeedTree name".into()); }
    // Native resource lookup forces the compiled extension after splitting the final extension.
    let base = name.rsplit(['/', '\\']).next().unwrap();
    let stem = base.rsplit_once('.').map_or(base, |(stem, _)| stem);
    if stem.is_empty() { return Err("empty SpeedTree resource stem".into()); }
    Ok(format!("{stem}._xspt"))
}

/// Read the reviewed inline ST01 Boundary, without decoding or rewriting the SPT payload.
pub fn resource_boundary(data: &[u8]) -> Result<[f32; 6]> {
    let mut r = Reader::new(data);
    let parse = |r: &mut Reader<'_>| -> crate::bin_io::Result<[f32; 6]> {
        if r.bytes(8)? != b"GR01ST01" { return r.err("unreviewed SpeedTree magic"); }
        let start = r.u32()? as usize; let size = r.u32()? as usize;
        let payload = r.u32()? as usize; let payload_size = r.u32()? as usize;
        r.bytes(8)?; // preserved opaque resource date
        if r.bytes(8)? != b".spt\0\0\0\0" || start != 40 || size != payload.saturating_sub(start)
            || payload.checked_add(payload_size) != Some(data.len()) || payload_size < 4 {
            return r.err("unreviewed SpeedTree resource framing");
        }
        let object = data.get(start..payload).ok_or_else(|| crate::bin_io::ParseError {
            offset: start, msg: "SpeedTree object outside file".into() })?;
        let mut o = Reader::new(object);
        if o.bytes(6)? != [1,0,1,1,0,1] || inline_str(&mut o)? != "eCSpeedTreeResource2"
            || o.bytes(7)? != [1,0,0,201,0,201,0] {
            return o.err("unreviewed SpeedTree resource object");
        }
        let framed = o.u32()? as usize;
        if framed != o.remaining() || o.u16()? != 201 || o.u32()? != 1
            || inline_str(&mut o)? != "Boundary" || inline_str(&mut o)? != "bCBox"
            || o.u16()? != 30 || o.u32()? != 24 {
            return o.err("unreviewed SpeedTree Boundary property");
        }
        let boundary = o.f32s::<6>()?;
        if o.u16()? != 201 || o.remaining() != 0 || !super::valid_box(boundary) {
            return o.err("invalid SpeedTree Boundary/payload frame");
        }
        // OnLoadData consumes a u32 byte count followed by the opaque original SPT bytes.
        let mut p = Reader::new(&data[payload..]);
        if p.u32()? as usize != p.remaining() { return p.err("SpeedTree SPT byte count differs"); }
        Ok(boundary)
    };
    parse(&mut r).map_err(|e| e.to_string())
}

/// Native GH04/ST01 cache framing. Read-only; flags/dates remain opaque and unchanged.
pub fn cache_boundaries(data: &[u8]) -> Result<BTreeMap<String, [f32; 6]>> {
    let archive = Archive::read(data).map_err(|e| e.to_string())?;
    if archive.version != 1 || archive.table_version != 1 || archive.write() != data {
        return Err("unreviewed SpeedTree archive frame".into());
    }
    let mut r = Reader::new(&archive.body);
    let parse = |r: &mut Reader<'_>| -> crate::bin_io::Result<BTreeMap<String, [f32; 6]>> {
        if r.bytes(4)? != b"GH04" { return r.err("unreviewed SpeedTree cache magic"); }
        let count = r.u32()? as usize;
        if count > r.remaining() / 27 { return r.err("SpeedTree cache count exceeds framing"); }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            if r.bytes(4)? != b"ST01" { return r.err("unreviewed tree resource revision"); }
            let object = PropertyObject::read(r, &archive.strings)?;
            let Some(b) = &object.body else { return r.err("empty tree cache object"); };
            if object.class(&archive.strings) != "eCSpeedTreeResource2" || object.version != 1
                || b.unknown1 != 1 || b.unknown2 != 1 || b.unknown3 != 1 || b.unknown4 != 0
                || b.class_version != 201 || b.unknown5 != 201 || b.props.version != 201
                || b.props.list.len() != 1 || !matches!(&b.data, ClassData::Raw(raw) if raw == &[201,0]) {
                return r.err("unreviewed tree cache object");
            }
            let p = &b.props.list[0];
            if archive.str(p.name) != "Boundary" || archive.str(p.ty) != "bCBox"
                || p.version != 30 || p.value.len() != 24 { return r.err("unreviewed tree cache Boundary"); }
            let boundary = Reader::new(&p.value).f32s::<6>()?;
            let key = archive.str(crate::archive::StrRef(r.u16()?)).to_owned();
            if !super::valid_box(boundary) || key.is_empty() || !key.is_ascii()
                || key.contains(['%', '/', '\\', ':', '\0']) || key == "<bad string index>"
                || entries.insert(key.to_ascii_lowercase(), boundary).is_some() {
                return r.err("invalid or duplicate tree cache key/boundary");
            }
            r.bytes(20)?;
        }
        if r.remaining() != 0 { return r.err("trailing tree cache bytes"); }
        Ok(entries)
    };
    parse(&mut r).map_err(|e| e.to_string())
}
