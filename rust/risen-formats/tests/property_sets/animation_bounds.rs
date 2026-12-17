use super::*;
use risen_formats::bounds::{self,animation};

fn actor(l:&mut Lrent,class:&str,optional:bool)->PropertyObject{
    let s=&mut l.archive.strings;let file=intern(s,"#G3:/data/raw/actor.xac");
    let mut fields=vec![prop(s,"ResourceFilePath","bCString",file.0.to_le_bytes().to_vec())];
    if class=="eCAnimation_PS" || optional{fields.push(prop(s,"MaterialSwitch","int",0i32.to_le_bytes().to_vec()));}
    if class=="eCAnimation_PS"{
        fields.push(prop(s,"EnableRepositioning","bool",vec![1]));
        if optional{fields.push(prop(s,"RagDollMass","float",floats(&[80.])));}
    }
    object(s,class,1,ClassData::Raw(vec![2,0,1]),fields)
}
fn bb_raw()->Vec<u8>{
    let mut w=Writer::default();w.u16(1);w.u8(1);w.u32(1);w.bytes(&[0xff;16]);
    w.u8(1);w.u32(1);w.bytes(&[0xfe;12]);w.bytes(&[2,0,1]);w.buf
}
fn billboard(l:&mut Lrent)->PropertyObject{
    let s=&mut l.archive.strings;let file=intern(s,"world._xmsh");
    let props=vec![prop(s,"MeshFileName","bCString",file.0.to_le_bytes().to_vec()),
        prop(s,"MaxSubMeshTriangles","int",300i32.to_le_bytes().to_vec())];
    object(s,"eCSpeedTreeBBMesh_PS",1,ClassData::Raw(bb_raw()),props)
}
fn add(l:&mut Lrent,o:PropertyObject){l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet{unknown:1,magic:0xdeadc0de,object:o});}
fn inspect(l:&Lrent)->bounds::Bounds{
    bounds::layer_bounds_with_loader(&l.entities()[1],l.strings(),&mut |_:&str,_:&str|Ok(Some(([10.,20.,30.,40.,50.,60.],"fixture".into())))).unwrap()
}
fn text(w:&mut Writer,s:&str){w.u16(s.len() as u16);w.bytes(s.as_bytes());}
fn inline(b:[f32;6])->Vec<u8>{
    let mut p=Writer::default();p.u16(201);p.u32(1);text(&mut p,"Boundary");text(&mut p,"bCBox");p.u16(30);p.u32(24);p.f32s(&b);p.u16(201);
    let mut o=Writer::default();o.bytes(&[1,0,1,1,0,1]);text(&mut o,"eCMotionActorResource2");o.bytes(&[1,0,0,201,0,201,0]);
    o.u32(p.buf.len() as u32);o.bytes(&p.buf);
    let mut w=Writer::default();w.bytes(b"GR01MA02");w.u32(40);w.u32(o.buf.len() as u32);w.u32(40+o.buf.len() as u32);w.u32(4);
    w.bytes(&[0x12;8]);w.bytes(b".xac\0\xfe\xfe\xfe");w.bytes(&o.buf);w.bytes(&[0x12;4]);w.buf
}
fn cache(entries:&[(&str,[f32;6])])->Vec<u8>{
    let mut strings=vec![];let mut w=Writer::default();w.bytes(b"GH04");w.u32(entries.len() as u32);
    for(name,b)in entries{
        let p=prop(&mut strings,"Boundary","bCBox",floats(b));
        let o=object(&mut strings,"eCMotionActorResource2",201,ClassData::Raw(vec![201,0]),vec![p]);
        w.bytes(b"MA02");o.write(&mut w);intern(&mut strings,name).write(&mut w);w.bytes(&[0;20]);
    }
    Archive{version:1,table_version:1,strings,body:w.buf}.write()
}

#[test]
fn actor_historical_frames_keep_resource_diagnostics_partial_and_bytes_exact(){
    for optional in [false,true]{
        let mut l=layer(&["gCEffect_PS"]);let o=actor(&mut l,"eCAnimation_PS",optional);
        assert_eq!(animation::resource_name(&o,l.strings()).unwrap(),"actor._xmac");add(&mut l,o);
        let before=l.write();let b=inspect(&l);assert!(b.approximate);assert_eq!(b.local_box,[0.,0.,0.,40.,50.,60.]);
        assert!(b.sources.iter().any(|s|s.contains("actor header; runtime state unproven")));
        assert_eq!(l.write(),before);let read=Lrent::read(&before).unwrap();assert_eq!(read.write(),before);
        let t=template(&l);let bytes=t.write();let read=Tple::read(&bytes).unwrap();
        let b=bounds::template_bounds(&read,|_,_|Ok(Some(([10.,20.,30.,40.,50.,60.],"fixture".into())))).unwrap();
        assert!(b.approximate);assert_eq!(b.local_box,[0.,0.,0.,40.,50.,60.]);assert_eq!(read.write(),bytes);
    }
}

#[test]
fn malformed_actor_fields_frames_and_payloads_do_not_load_headers(){
    for mode in 0..10{
        let mut l=layer(&["gCEffect_PS"]);let mut o=actor(&mut l,"eCAnimation_PS",true);
        let b=o.body.as_mut().unwrap();
        match mode{
            0=>b.data=ClassData::Raw(vec![2,0,2]),1=>b.data=ClassData::Raw(vec![2,0]),2=>b.class_version=2,
            3=>b.props.list.push(b.props.list[0].clone()),4=>b.props.list[0].value.push(0),
            5=>b.props.list[0].version=31,6=>b.props.list[2].value=vec![2],7=>b.props.list[3].value=floats(&[f32::NAN]),
            8=>b.props.list.swap(0,1),_=>{let name=intern(&mut l.archive.strings,"actor%02d.xac");b.props.list[0].value=name.0.to_le_bytes().to_vec();}
        }
        assert!(animation::resource_name(&o,l.strings()).is_err());add(&mut l,o);let before=l.write();
        let b=bounds::layer_bounds_with_loader(&l.entities()[1],l.strings(),&mut |_:&str,_:&str|panic!("bad actor must not load")).unwrap();
        assert!(b.approximate);assert_eq!(b.local_box,[0.;6]);assert_eq!(l.write(),before);
    }
}

#[test]
fn billboard_complete_arrays_preserve_opaque_records_and_refuse_bad_frames(){
    let mut l=layer(&[]);let o=billboard(&mut l);let d=animation::billboard_data(&o,l.strings()).unwrap();
    assert_eq!((d.records,d.vectors),(1,1));assert_eq!(animation::billboard_resource_name(&o,l.strings()).unwrap(),"world._xmsh");
    for end in 0..bb_raw().len(){
        let mut bad=o.clone();bad.body.as_mut().unwrap().data=ClassData::Raw(bb_raw()[..end].to_vec());
        assert!(animation::billboard_data(&bad,l.strings()).is_err(),"truncated{end}");
    }
    for at in [0,2,3,23,24,40,41,42]{
        let mut raw=bb_raw();raw[at]=0xff;let mut bad=o.clone();bad.body.as_mut().unwrap().data=ClassData::Raw(raw);
        assert!(animation::billboard_data(&bad,l.strings()).is_err(),"malformed{at}");
    }
    let mut bad=o.clone();bad.body.as_mut().unwrap().data=ClassData::Raw([bb_raw(),vec![0]].concat());
    assert!(animation::billboard_data(&bad,l.strings()).is_err());
    add(&mut l,o);let before=l.write();let b=inspect(&l);assert!(b.approximate);assert_eq!(b.local_box,[10.,20.,30.,40.,50.,60.]);
    assert!(b.sources.iter().any(|s|s.contains("tree billboard mesh header; runtime state unproven")));
    assert_eq!(Lrent::read(&before).unwrap().write(),before);assert_eq!(l.write(),before);
    let t=template(&l);let bytes=t.write();let read=Tple::read(&bytes).unwrap();
    assert!(bounds::template_bounds(&read,|_,_|Ok(None)).unwrap().approximate);assert_eq!(read.write(),bytes);
}

#[test]
fn bodypart_helper_is_not_an_independent_property_set_boundary(){
    for optional in [false,true]{
        let mut l=layer(&["eCMesh_PS"]);let o=actor(&mut l,"eCBodyPart_PS",optional);
        assert_eq!(animation::resource_name(&o,l.strings()).unwrap(),"actor._xmac");add(&mut l,o);
        let before=l.write();let b=inspect(&l);assert!(!b.approximate);assert_eq!(b.local_box,[10.,20.,30.,40.,50.,60.]);
        assert_eq!(b.sources.len(),1);assert_eq!(l.write(),before);
        let standalone=&l.entities()[1].property_sets[1].object;
        let b=bounds::object_bounds(&[standalone],l.strings(),|_,_|panic!("must not call BodyPart helper")).unwrap();
        assert!(b.approximate);assert_eq!(b.local_box,[-50.,-50.,-50.,50.,50.,50.]);
    }
}

#[test]
fn actor_inline_and_cache_framing_is_strict_without_interpreting_opaque_padding(){
    let b=[-10.,-0.,-30.,40.,50.,60.];let bytes=inline(b);let c=cache(&[("actor",b)]);
    assert_eq!(animation::resource_boundary(&bytes).unwrap().map(f32::to_bits),b.map(f32::to_bits));
    assert_eq!(risen_formats::resource::boundary(&bytes).unwrap().map(f32::to_bits),b.map(f32::to_bits));
    assert_eq!(animation::cache_boundaries(&c).unwrap()["actor"].map(f32::to_bits),b.map(f32::to_bits));
    assert!(animation::cache_boundaries(&cache(&[("actor",b),("ACTOR",b)])).is_err());
    assert!(animation::cache_boundaries(&cache(&[("actor",[f32::NAN;6])])).is_err());
    for end in 0..bytes.len(){assert!(animation::resource_boundary(&bytes[..end]).is_err());}
    for end in 0..c.len(){assert!(animation::cache_boundaries(&c[..end]).is_err());}
    for at in [0,8,12,16,20,32,40,42,46,70,77,81,85,99,134]{
        let mut bad=bytes.clone();bad[at]^=0x7f;assert!(animation::resource_boundary(&bad).is_err(),"header{at}");
        assert!(risen_formats::resource::boundary(&bad).is_none());
    }
    let mut padding=bytes.clone();padding[37..40].copy_from_slice(&[0,0x80,0xff]);
    assert_eq!(animation::resource_boundary(&padding).unwrap().map(f32::to_bits),b.map(f32::to_bits));
    assert_eq!(bytes,inline(b));assert_eq!(c,cache(&[("actor",b)]));
}

#[test]
fn expanded_pose_arithmetic_keeps_native_order_and_refuses_overflow(){
    assert_eq!(animation::expanded_pose_box([-10.,-20.,-30.,10.,20.,30.]).unwrap(),[-12.,-24.,-36.,12.,24.,36.]);
    assert!(animation::expanded_pose_box([-f32::MAX,-1.,-1.,f32::MAX,1.,1.]).is_err());
    assert!(animation::expanded_pose_box([f32::NAN;6]).is_err());
    assert!(animation::expanded_pose_box([1.,0.,0.,-1.,0.,0.]).is_err());
}

#[test]
fn animation_snapshot_validates_only_the_boxes_used_by_the_selected_branch() {
    use animation::{ActorBoundarySnapshot, preview_animation_boundary};

    let pose = [-10., -20., -30., 10., 20., 30.];
    let actor = ActorBoundarySnapshot { pose: Some(pose), fallback: [f32::NAN; 6] };
    let malformed_part = ActorBoundarySnapshot { pose: Some([f32::NAN; 6]), fallback: [0.; 6] };
    assert_eq!(
        preview_animation_boundary(actor, 4, 0, &[malformed_part]).unwrap(),
        [-12., -24., -36., 12., 24., 36.]
    );
    assert!(preview_animation_boundary(actor, 0, 0, &[]).is_err());

    let actor = ActorBoundarySnapshot { fallback: [0.; 6], ..actor };
    assert!(preview_animation_boundary(actor, 0, 0, &[malformed_part]).is_err());
    let reversed_pose = ActorBoundarySnapshot { pose: Some([0., 0., 1., 0., 0., -1.]), ..actor };
    assert!(preview_animation_boundary(reversed_pose, 4, 0, &[]).is_err());

    let absent_actor = ActorBoundarySnapshot { pose: None, ..actor };
    assert_eq!(preview_animation_boundary(absent_actor, 0, 0, &[malformed_part]).unwrap(), [0.; 6]);
}

#[test]
fn actor_and_billboard_inspection_does_not_enable_structural_peer_edits(){
    for class in ["eCAnimation_PS","eCBodyPart_PS","eCSpeedTreeBBMesh_PS"]{
        let mut l=layer(&["eCMesh_PS"]);let o=if class=="eCSpeedTreeBBMesh_PS"{billboard(&mut l)}else{actor(&mut l,class,true)};add(&mut l,o);
        let before=l.write();let mut source=layer(&["eCMesh_PS"]);let file=intern(&mut source.archive.strings,"changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list[0].value=file.0.to_le_bytes().to_vec();
        let error=ps::plan_layer(&l,1,&[Edit::Replace(donor(&source,"eCMesh_PS"))],&mut Assets::default()).unwrap_err();
        assert!(error.contains(class),"{class}: {error}");assert_eq!(l.write(),before);
    }
}
