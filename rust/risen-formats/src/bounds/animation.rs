//! Authored actor/BB-mesh diagnostics and explicit actor boundary snapshots.
use crate::{archive::Archive, bin_io::Reader, props::{ClassData, ObjectBody, PropertyObject}, resource::inline_str};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;

fn body<'a>(object: &'a PropertyObject, strings: &[String], expected: &[(&str,&str)]) -> Result<&'a ObjectBody> {
    let b=object.body.as_ref().ok_or("missing animation/BB object")?;
    if object.version!=1 || b.unknown1!=1 || b.unknown2!=1 || b.unknown3!=1 || b.unknown4!=0
        || b.class_version!=1 || b.unknown5!=201 || b.props.version!=201 || b.props.list.len()!=expected.len()
        || !b.props.list.iter().zip(expected).all(|(p,(n,t))| p.version==30
            && strings.get(p.name.0 as usize).map(String::as_str)==Some(*n)
            && strings.get(p.ty.0 as usize).map(String::as_str)==Some(*t)) {
        return Err("unreviewed animation/BB envelope or field list".into());
    }
    for p in &b.props.list { p.typed(strings).map_err(|e|e.to_string())?; }
    Ok(b)
}
fn compiled_name(name: &str, ext: &str) -> Result<String> {
    if name.is_empty() || !name.is_ascii() || name.contains(['%', '\0']) {
        return Err("unreviewed actor/BB resource name".into());
    }
    let base=name.rsplit(['/', '\\']).next().unwrap();
    let stem=base.rsplit_once('.').map_or(base,|(stem,_)|stem);
    if stem.is_empty() || stem.contains(':') { return Err("empty or invalid actor/BB stem".into()); }
    Ok(format!("{stem}.{ext}"))
}

/// Authored resource dependency only. BodyPart's nonvirtual helper must not be treated
/// as an independent PS contribution; its virtual slot still inherits the invalid box.
pub fn resource_name(object: &PropertyObject, strings: &[String]) -> Result<String> {
    let class=object.class(strings);
    let mut expected=vec![("ResourceFilePath","bCString")];
    match class {
        "eCAnimation_PS" => {
            expected.extend([("MaterialSwitch","int"),("EnableRepositioning","bool")]);
            if object.body.as_ref().is_some_and(|b|b.props.list.len()==4) {expected.push(("RagDollMass","float"));}
        }
        "eCBodyPart_PS" => {
            if object.body.as_ref().is_some_and(|b|b.props.list.len()==2) {expected.push(("MaterialSwitch","int"));}
        }
        _=>return Err("not an Animation/BodyPart frame".into()),
    }
    let b=body(object,strings,&expected)?;
    if !matches!(&b.data,ClassData::Raw(raw) if matches!(raw.as_slice(),[2,0,0|1])) {
        return Err("unreviewed actor base payload".into());
    }
    compiled_name(super::string_value(object,strings,"ResourceFilePath").ok_or("missing actor name")?,"_xmac")
}

#[derive(Debug,Clone,Copy)]
pub struct BillboardData { pub records:usize, pub vectors:usize }
pub fn billboard_data(object:&PropertyObject,strings:&[String])->Result<BillboardData>{
    if object.class(strings)!="eCSpeedTreeBBMesh_PS" {return Err("not a tree billboard mesh".into());}
    let b=body(object,strings,&[("MeshFileName","bCString"),("MaxSubMeshTriangles","int")])?;
    let ClassData::Raw(raw)=&b.data else{return Err("billboard payload must be raw".into());};
    let mut r=Reader::new(raw);
    let parse=|r:&mut Reader<'_>|->crate::bin_io::Result<BillboardData>{
        if r.u16()?!=1 {return r.err("unreviewed BB payload version");}
        let mut counts=[0;2];
        for (i,stride) in [16,12].into_iter().enumerate(){
            if r.u8()?!=1{return r.err("unreviewed BB array header");}
            let n=r.u32()? as usize;
            if n>r.remaining()/stride{return r.err("BB array count exceeds frame");}
            r.bytes(n*stride)?;counts[i]=n;
        }
        if r.u16()?!=2 || r.u8()?>1 || r.remaining()!=0 {return r.err("unreviewed BB base payload");}
        Ok(BillboardData{records:counts[0],vectors:counts[1]})
    };
    parse(&mut r).map_err(|e|e.to_string())
}
pub fn billboard_resource_name(object:&PropertyObject,strings:&[String])->Result<String>{
    billboard_data(object,strings)?;
    compiled_name(super::string_value(object,strings,"MeshFileName").ok_or("missing BB mesh name")?,"_xmsh")
}

/// Arithmetic stage of the native expanded-pose branch: grow EACH endpoint by 10%
/// of the full axis span. Callers must establish the runtime branch separately.
pub fn expanded_pose_box(pose:[f32;6])->Result<[f32;6]>{
    if !super::valid_box(pose){return Err("invalid pose box".into());}
    let growth:[f32;3]=std::array::from_fn(|i|(pose[i+3]-pose[i])*0.1);
    let result=std::array::from_fn(|i|if i<3{pose[i]-growth[i]}else{pose[i]+growth[i-3]});
    if !super::valid_box(result){return Err("pose expansion overflows".into());}
    Ok(result)
}

/// Boundary fields from an Animation or a BodyPart after any resource refresh.
#[derive(Debug, Clone, Copy)]
pub struct ActorBoundarySnapshot {
    /// `None` represents an absent runtime actor. Otherwise supply its cached pose box.
    pub pose: Option<[f32; 6]>,
    pub fallback: [f32; 6],
}

/// Replay Animation's boundary callback from fields captured after any requested refresh.
/// Supply the BodyParts in native attachment order. The returned box may be the native
/// empty sentinel when the callback copies an empty fallback.
pub fn preview_animation_boundary(
    actor: ActorBoundarySnapshot,
    runtime_flags: u8,
    static_pose_count: i32,
    body_parts: &[ActorBoundarySnapshot],
) -> Result<[f32; 6]> {
    let Some(mut boundary) = usable_pose(actor.pose)? else {
        return checked_fallback(actor.fallback);
    };
    if runtime_flags & 4 != 0 || static_pose_count != 0 {
        return expanded_pose_box(boundary);
    }
    super::merge_native_box(&mut boundary, checked_fallback(actor.fallback)?);
    for part in body_parts {
        if let Some(pose) = usable_pose(part.pose)? {
            super::merge_native_box(&mut boundary, pose);
        }
        super::merge_native_box(&mut boundary, checked_fallback(part.fallback)?);
    }
    Ok(boundary)
}

fn usable_pose(pose: Option<[f32; 6]>) -> Result<Option<[f32; 6]>> {
    let Some(pose) = pose else { return Ok(None) };
    // The native predicate rejects even a single sentinel endpoint and all-point boxes.
    if pose[..3].contains(&f32::MAX) || pose[3..].contains(&-f32::MAX) || pose[..3] == pose[3..] {
        return Ok(None);
    }
    if !super::valid_box(pose) {
        return Err("invalid actor pose box".into());
    }
    Ok(Some(pose))
}

fn checked_fallback(boundary: [f32; 6]) -> Result<[f32; 6]> {
    if boundary != crate::lrent::EMPTY_BOX && !super::valid_box(boundary) {
        return Err("invalid actor fallback box".into());
    }
    Ok(boundary)
}

/// Reviewed MA02 inline header only. XAC/body-part/material streams stay opaque.
pub fn resource_boundary(data:&[u8])->Result<[f32;6]>{
    let mut r=Reader::new(data);
    let parse=|r:&mut Reader<'_>|->crate::bin_io::Result<[f32;6]>{
        if r.bytes(8)?!=b"GR01MA02"{return r.err("unreviewed actor magic");}
        let start=r.u32()? as usize;let size=r.u32()? as usize;
        let payload=r.u32()? as usize;let payload_size=r.u32()? as usize;
        r.bytes(8)?; // opaque date
        if r.bytes(5)?!=b".xac\0"{return r.err("unreviewed actor source extension");}
        r.bytes(3)?; // native buffer padding is opaque, including stock 0xfe bytes
        if start!=40 || size!=payload.saturating_sub(start) || payload.checked_add(payload_size)!=Some(data.len()){
            return r.err("actor resource framing differs");
        }
        let bytes=data.get(start..payload).ok_or_else(||crate::bin_io::ParseError{offset:start,msg:"actor header outside file".into()})?;
        let mut o=Reader::new(bytes);
        if o.bytes(6)?!=[1,0,1,1,0,1] || inline_str(&mut o)?!="eCMotionActorResource2"
            || o.bytes(7)?!=[1,0,0,201,0,201,0]{return o.err("unreviewed actor resource object");}
        let framed=o.u32()? as usize;
        if framed!=o.remaining() || o.u16()?!=201 || o.u32()?!=1 || inline_str(&mut o)?!="Boundary"
            || inline_str(&mut o)?!="bCBox" || o.u16()?!=30 || o.u32()?!=24{
            return o.err("unreviewed actor Boundary");
        }
        let b=o.f32s::<6>()?;
        if o.u16()?!=201 || o.remaining()!=0 || !super::valid_box(b){return o.err("invalid actor Boundary/payload");}
        Ok(b)
    };
    parse(&mut r).map_err(|e|e.to_string())
}

/// Read-only GH04/MA02 cached actor Boundary values; flags/dates remain opaque.
pub fn cache_boundaries(data:&[u8])->Result<BTreeMap<String,[f32;6]>>{
    let a=Archive::read(data).map_err(|e|e.to_string())?;
    if a.version!=1 || a.table_version!=1 || a.write()!=data{return Err("unreviewed actor cache archive".into());}
    let mut r=Reader::new(&a.body);
    let parse=|r:&mut Reader<'_>|->crate::bin_io::Result<BTreeMap<String,[f32;6]>>{
        if r.bytes(4)?!=b"GH04"{return r.err("unreviewed actor cache magic");}
        let n=r.u32()? as usize;if n>r.remaining()/27{return r.err("actor cache count exceeds frame");}
        let mut out=BTreeMap::new();
        for _ in 0..n{
            if r.bytes(4)?!=b"MA02"{return r.err("unreviewed actor cache revision");}
            let o=PropertyObject::read(r,&a.strings)?;let Some(b)=&o.body else{return r.err("empty actor header");};
            if o.class(&a.strings)!="eCMotionActorResource2" || o.version!=1 || b.unknown1!=1 || b.unknown2!=1
                || b.unknown3!=1 || b.unknown4!=0 || b.class_version!=201 || b.unknown5!=201 || b.props.version!=201
                || b.props.list.len()!=1 || !matches!(&b.data,ClassData::Raw(raw) if raw==&[201,0]){
                return r.err("unreviewed cached actor envelope");
            }
            let p=&b.props.list[0];
            if a.str(p.name)!="Boundary" || a.str(p.ty)!="bCBox" || p.version!=30 || p.value.len()!=24{
                return r.err("unreviewed cached actor Boundary");
            }
            let b=Reader::new(&p.value).f32s::<6>()?;
            let index=r.u16()? as usize;let Some(key)=a.strings.get(index) else{return r.err("invalid actor cache key");};
            if !super::valid_box(b) || key.is_empty() || !key.is_ascii() || key.contains(['%','/','\\',':','\0'])
                || out.insert(key.to_ascii_lowercase(),b).is_some(){return r.err("invalid or duplicate actor cache key/box");}
            r.bytes(20)?;
        }
        if r.remaining()!=0{return r.err("trailing actor cache bytes");}Ok(out)
    };
    parse(&mut r).map_err(|e|e.to_string())
}
