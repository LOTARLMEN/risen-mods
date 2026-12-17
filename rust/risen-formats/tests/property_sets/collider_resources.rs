use super::*;
use risen_formats::bounds::collider::resource;

fn values()->Vec<(&'static str,&'static str,Vec<u8>)>{
    vec![("IsConvex","bool",vec![0]),("Boundary","bCBox",floats(&[1.,2.,3.,4.,5.,6.])),
        ("SubBoundaries","bTObjArray<class bCBox>",[vec![1],1u32.to_le_bytes().to_vec(),floats(&[-1.,-2.,-3.,4.,5.,6.])].concat())]
}
fn inline(values:&[(&str,&str,Vec<u8>)])->Vec<u8>{
    let mut w=Writer::default();w.bytes(b"GR01CM00");w.bytes(&[0;32]);
    let start=w.buf.len();w.bytes(&[1,0,1,1,0,1]);
    let text=|w:&mut Writer,s:&str|{w.u16(s.len() as u16);w.bytes(s.as_bytes());};
    text(&mut w,"eCCollisionMeshResource2");w.bytes(&[1,0,0,201,0,201,0]);
    let framed=w.buf.len();w.u32(0);let body=w.buf.len();w.u16(201);w.u32(values.len() as u32);
    for (name,ty,raw) in values {text(&mut w,name);text(&mut w,ty);w.u16(30);w.u32(raw.len() as u32);w.bytes(raw);}
    w.u16(201);let payload=w.buf.len();
    w.buf[framed..framed+4].copy_from_slice(&((payload-body)as u32).to_le_bytes());
    w.bytes(b"opaque cooked payload");
    for (i,n) in [start,payload-start,payload,w.buf.len()-payload].into_iter().enumerate(){w.buf[8+4*i..12+4*i].copy_from_slice(&(n as u32).to_le_bytes());}
    w.buf
}
fn cached(names:&[&str],values:&[(&str,&str,Vec<u8>)])->Vec<u8>{
    let mut strings=Vec::new();let mut w=Writer::default();w.bytes(b"GH04");w.u32(names.len()as u32);
    for name in names{
        w.bytes(b"CM00");let props=values.iter().map(|(n,t,v)|prop(&mut strings,n,t,v.clone())).collect();
        object(&mut strings,"eCCollisionMeshResource2",201,ClassData::Raw(vec![201,0]),props).write(&mut w);
        w.u16(intern(&mut strings,name).0);w.bytes(&[0xa7;20]);
    }
    Archive{version:1,body:w.buf,table_version:1,strings}.write()
}

#[test]
fn collision_resource_headers_keep_indexed_boxes_separate_from_aggregate_and_payload(){
    let v=values();let bytes=inline(&v);let before=bytes.clone();
    let h=resource::inline_header(&bytes).unwrap();
    assert_eq!(h.boundary,[1.,2.,3.,4.,5.,6.]);assert_eq!(h.indexed_boundary(0),Some([-1.,-2.,-3.,4.,5.,6.]));
    assert!(h.indexed_boundary(1).is_none());
    assert!(risen_formats::xcom::CollisionMesh::read(&bytes).is_err());
    let cache=cached(&["Fixture._xcom"],&v);let c=resource::cached_headers(&cache).unwrap();
    assert_eq!(c["fixture._xcom"].indexed_boundary(0),h.indexed_boundary(0));
    assert_eq!(Archive::read(&cache).unwrap().write(),cache);assert_eq!(bytes,before);
    let mut empty=v;empty[2].2=vec![1,0,0,0,0];
    assert!(resource::inline_header(&inline(&empty)).unwrap().indexed_boundary(0).is_none());
}

#[test]
fn collision_resource_header_preserves_invalid_and_nonfinite_raw_box_bits(){
    let mut v=values();v[1].2=floats(&EMPTY_BOX);
    v[2].2[5..9].copy_from_slice(&0x7fc12345u32.to_le_bytes());
    let bytes=inline(&v);let h=resource::inline_header(&bytes).unwrap();
    assert_eq!(h.boundary.map(f32::to_bits),EMPTY_BOX.map(f32::to_bits));
    assert_eq!(h.indexed_boundary(0).unwrap()[0].to_bits(),0x7fc12345);
    let cache=resource::cached_headers(&cached(&["raw._xcom"],&v)).unwrap();
    assert_eq!(cache["raw._xcom"].indexed_boundary(0).unwrap()[0].to_bits(),0x7fc12345);
}

#[test]
fn collision_resource_header_refuses_malformed_late_fields_frames_and_cache_ambiguity(){
    for variant in 0..7{
        let mut v=values();match variant{
            0=>v[0].2=vec![2],1=>{v[1].2.pop();},2=>v[2].0="Boundary",
            3=>v[2].1="bCBox",4=>v[2].2[0]=0,5=>v[2].2[1..5].copy_from_slice(&u32::MAX.to_le_bytes()),
            _=>v[2].2.push(0),
        }
        let bytes=inline(&v);assert!(resource::inline_header(&bytes).is_err(),"{variant}");
        assert!(resource::cached_headers(&cached(&["fixture._xcom"],&v)).is_err(),"cache{variant}");
    }
    let original=inline(&values());
    for (at,raw) in [(8,41u32.to_le_bytes().to_vec()),(12,0u32.to_le_bytes().to_vec()),(40,vec![2]),
        (original.len()-b"opaque cooked payload".len()-2,vec![200,0])]{
        let mut b=original.clone();b[at..at+raw.len()].copy_from_slice(&raw);assert!(resource::inline_header(&b).is_err());
    }
    for names in [vec!["a._xcom","A._xcom"],vec!["../bad._xcom"],vec![""]]{
        assert!(resource::cached_headers(&cached(&names,&values())).is_err());
    }
    let mut b=cached(&["a._xcom"],&values());b.push(0);assert!(resource::cached_headers(&b).is_err());
}
