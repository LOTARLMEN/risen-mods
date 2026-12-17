use super::*;
use risen_formats::{bounds::{self, tree}, resource};

fn tree_set(l: &mut Lrent) -> PropertyObject {
    let s = &mut l.archive.strings; let name = intern(s, "#G3:/data/raw/model.spt");
    let fields = vec![prop(s, "ResourceFilePath", "bCSpeedTreeResourceString", name.0.to_le_bytes().to_vec()),
        prop(s, "EnableWind", "bool", vec![1]), prop(s, "InfluenceGlobalAmbientOcclusion", "bool", vec![0]),
        prop(s, "LoDNearDistance", "float", floats(&[100.])), prop(s, "LoDFarDistance", "float", floats(&[200.]))];
    object(s, "eCSpeedTree_PS", 1, ClassData::Raw(vec![1,0,2,0,1]), fields)
}
fn text(w: &mut Writer, s: &str) { w.u16(s.len() as u16); w.bytes(s.as_bytes()); }
fn inline(b: [f32; 6]) -> Vec<u8> {
    let mut p = Writer::default(); p.u16(201); p.u32(1); text(&mut p, "Boundary"); text(&mut p, "bCBox");
    p.u16(30); p.u32(24); p.f32s(&b); p.u16(201);
    let mut o = Writer::default(); o.bytes(&[1,0,1,1,0,1]); text(&mut o, "eCSpeedTreeResource2");
    o.bytes(&[1,0,0,201,0,201,0]); o.u32(p.buf.len() as u32); o.bytes(&p.buf);
    let mut w = Writer::default(); w.bytes(b"GR01ST01"); w.u32(40); w.u32(o.buf.len() as u32);
    w.u32(40+o.buf.len() as u32); w.u32(8); w.bytes(&[0x12;8]); w.bytes(b".spt\0\0\0\0");
    w.bytes(&o.buf); w.u32(4); w.bytes(&[0x11,0x22,0x33,0x44]); w.buf
}
fn cache(entries: &[(&str, [f32; 6])]) -> Vec<u8> {
    let mut strings = vec![]; let mut w = Writer::default(); w.bytes(b"GH04"); w.u32(entries.len() as u32);
    for (name,b) in entries {
        let p = prop(&mut strings, "Boundary", "bCBox", floats(b));
        let o = object(&mut strings, "eCSpeedTreeResource2", 201, ClassData::Raw(vec![201,0]), vec![p]);
        w.bytes(b"ST01"); o.write(&mut w); intern(&mut strings, name).write(&mut w); w.bytes(&[0;20]);
    }
    Archive { version: 1, table_version: 1, strings, body: w.buf }.write()
}

#[test]
fn tree_runtime_preview_checks_only_the_selected_resource_boundary() {
    let boundary = [-10., -0., -30., 40., 50., 60.];
    assert_eq!(tree::preview_cached_boundary(None).unwrap(), None);
    for state in [-1, 1, 2, 3] {
        let snapshot = tree::TreeResourceSnapshot { state, boundary };
        let actual = tree::preview_cached_boundary(Some(snapshot)).unwrap().unwrap();
        assert_eq!(actual.map(f32::to_bits), boundary.map(f32::to_bits));
    }
    let unavailable = tree::TreeResourceSnapshot { state: 0, boundary: [f32::NAN; 6] };
    assert_eq!(tree::preview_cached_boundary(Some(unavailable)).unwrap(), None);
    let empty = tree::TreeResourceSnapshot { state: 1, boundary: risen_formats::lrent::EMPTY_BOX };
    assert_eq!(tree::preview_cached_boundary(Some(empty)).unwrap(), None);
    for boundary in [[f32::NAN; 6], [f32::INFINITY; 6], [1., 0., 0., 0., 1., 1.]] {
        assert!(tree::preview_cached_boundary(Some(tree::TreeResourceSnapshot { state: 1, boundary })).is_err());
    }
}

#[test]
fn billboard_mesh_preview_retains_the_previous_binding_until_replacement_succeeds() {
    let old_box = [-10., -0., -30., 40., 50., 60.];
    let previous = tree::TreeResourceSnapshot { state: 3, boundary: old_box };
    let new_box = [-50., 60., 70., 80., 90., 100.];
    let unavailable = tree::TreeResourceSnapshot { state: 0, boundary: new_box };
    let loaded = tree::TreeResourceSnapshot { state: 1, boundary: new_box };
    for resolved in [None, Some(unavailable)] {
        let kept = tree::preview_billboard_mesh_change(Some(previous), resolved).unwrap().unwrap();
        assert_eq!(kept.map(f32::to_bits), old_box.map(f32::to_bits));
        assert_eq!(tree::preview_billboard_mesh_change(None, resolved).unwrap(), None);
    }
    assert_eq!(tree::preview_billboard_mesh_change(Some(previous), Some(loaded)).unwrap(), Some(new_box));
    let previous_unavailable = tree::TreeResourceSnapshot { state: 0, ..previous };
    assert_eq!(tree::preview_billboard_mesh_change(Some(previous_unavailable), None).unwrap(), None);
    let malformed = tree::TreeResourceSnapshot { state: 1, boundary: [f32::NAN; 6] };
    assert!(tree::preview_billboard_mesh_change(Some(previous), Some(malformed)).is_err());
}

#[test]
fn tree_headers_and_caches_preserve_boxes_and_reject_malformed_frames() {
    let b = [-10.,-0.,-30.,40.,50.,60.]; let bytes = inline(b);
    assert_eq!(tree::resource_boundary(&bytes).unwrap().map(f32::to_bits), b.map(f32::to_bits));
    assert_eq!(resource::boundary(&bytes).unwrap().map(f32::to_bits), b.map(f32::to_bits));
    let c = cache(&[("model",b)]);
    assert_eq!(tree::cache_boundaries(&c).unwrap()["model"].map(f32::to_bits), b.map(f32::to_bits));
    assert!(tree::cache_boundaries(&cache(&[("model",b),("MODEL",b)])).is_err());
    assert!(tree::cache_boundaries(&cache(&[("model",[f32::NAN;6])])).is_err());
    for end in 0..bytes.len() { assert!(tree::resource_boundary(&bytes[..end]).is_err(), "inline truncation {end}"); }
    for end in 0..c.len() { assert!(tree::cache_boundaries(&c[..end]).is_err(), "cache truncation {end}"); }
    for at in [0,8,12,16,20,32,40,42,46,68,75,79,83,97,132,134] {
        let mut bad = bytes.clone(); bad[at] ^= 0x7f;
        assert!(tree::resource_boundary(&bad).is_err(), "mutated header {at}");
        assert!(resource::boundary(&bad).is_none());
    }
    let mut extra = bytes.clone(); extra.push(0); assert!(tree::resource_boundary(&extra).is_err());
    assert_eq!(bytes, inline(b)); assert_eq!(c, cache(&[("model",b)]));
}

#[test]
fn tree_header_diagnostics_remain_partial_in_layers_and_templates() {
    let mut l = layer(&["gCEffect_PS"]); let o = tree_set(&mut l);
    assert_eq!(tree::resource_name(&o, l.strings()).unwrap(), "model._xspt");
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet { unknown: 1, magic: 0xdeadc0de, object: o });
    let before = l.write(); let b = [10.,20.,30.,40.,50.,60.];
    let mut load = |scope: &str, name: &str| {
        assert_eq!(scope,"data/compiled/speedtrees"); assert_eq!(name,"model._xspt");
        Ok(Some((b,"fixture tree".into())))
    };
    let got = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut load).unwrap();
    assert!(got.approximate); assert_eq!(got.local_box,[0.,0.,0.,40.,50.,60.]);
    assert!(got.sources.iter().any(|s| s.contains("cache/loaded state unproven")));
    assert_eq!(l.write(),before); assert_eq!(Lrent::read(&before).unwrap().write(),before);
    let t = template(&l); let bytes = t.write(); let read = Tple::read(&bytes).unwrap();
    let got = bounds::template_bounds(&read,&mut load).unwrap();
    assert!(got.approximate); assert_eq!(got.local_box,[0.,0.,0.,40.,50.,60.]); assert_eq!(read.write(),bytes);
    let objects = l.entities()[1].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>();
    assert!(bounds::object_bounds(&objects,l.strings(),|_,_| Err("ambiguous resource".into())).is_err());
    let missing = bounds::object_bounds(&objects,l.strings(),|_,_| Ok(None)).unwrap();
    assert!(missing.approximate); assert_eq!(missing.local_box,[0.;6]);
}

#[test]
fn tree_malformed_paths_frames_and_values_do_not_supply_header_contributions() {
    for case in 0..7 {
        let mut l = layer(&["gCEffect_PS"]); let mut o = tree_set(&mut l);
        match case {
            0 => o.body.as_mut().unwrap().data = ClassData::Raw(vec![1,0,2,0,2]),
            1 => o.body.as_mut().unwrap().class_version = 2,
            2 => { let b = o.body.as_mut().unwrap(); b.props.list.push(b.props.list[0].clone()); }
            3 => o.body.as_mut().unwrap().props.list[0].value.push(0),
            4 => o.body.as_mut().unwrap().props.list[1].value = vec![2],
            5 => { let s = intern(&mut l.archive.strings,"model%04d.spt"); o.body.as_mut().unwrap().props.list[0].value=s.0.to_le_bytes().to_vec(); }
            _ => o.body.as_mut().unwrap().props.list[3].value = floats(&[f32::INFINITY]),
        }
        assert!(tree::resource_name(&o,l.strings()).is_err(),"case{case}");
        l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {unknown:1,magic:0xdeadc0de,object:o});
        let before=l.write(); let got=bounds::layer_bounds_with_loader(&l.entities()[1],l.strings(),
            &mut |_:&str,_:&str| panic!("invalid tree must not load")).unwrap();
        assert!(got.approximate); assert_eq!(got.local_box,[0.;6]); assert_eq!(l.write(),before);
    }
}

#[test]
fn particle_curves_keep_legacy_blobs_and_refuse_inconsistent_byte_counts() {
    for legacy in [0u32,2,99] {
        let mut w=Writer::default(); w.u16(3); w.u32(legacy); w.u32(3); w.bytes(&[0x11,0x22,0x33]);
        for _ in 0..4 { w.u32(1);w.u32(0); }
        let mut l=layer(&[]); let o=object(&mut l.archive.strings,"eCParticle_PS",3,ClassData::Raw(w.buf.clone()),vec![]);
        l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {unknown:3,magic:0xdeadc0de,object:o});
        let before=l.write(); assert!(l.walk_strs(&mut |_| {}).is_empty()); assert_eq!(l.write(),before);
        assert!(Donor::from_layer(&l,1,"eCParticle_PS").is_ok());
        assert_eq!(Lrent::read(&before).unwrap().write(),before);
        for end in 2..w.buf.len() {
            let mut cut=l.clone(); cut.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().data=ClassData::Raw(w.buf[..end].to_vec());
            assert!(!cut.walk_strs(&mut |_| {}).is_empty(),"truncated legacy curve{end}");
        }
    }
    let mut w=Writer::default();w.u16(3);w.u32(1);w.u32(8);w.u32(1);w.bytes(&[0;8]);
    for _ in 0..4 {w.u32(1);w.u32(0);}
    for declared in [0,1,7,9,u32::MAX] {
        let mut bad=w.buf.clone();bad[6..10].copy_from_slice(&declared.to_le_bytes());
        let mut l=layer(&[]);let o=object(&mut l.archive.strings,"eCParticle_PS",3,ClassData::Raw(bad),vec![]);
        l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {unknown:3,magic:0xdeadc0de,object:o});
        assert!(!l.walk_strs(&mut |_| {}).is_empty());
    }
}

#[test]
fn runtime_particle_and_tree_peers_still_refuse_structural_visual_edits() {
    for class in ["eCParticle_PS","eCSpeedTree_PS"] {
        let mut l=layer(&["eCMesh_PS"]);
        let o=if class=="eCSpeedTree_PS" {tree_set(&mut l)} else {
            let mut w=Writer::default();w.u16(3);for _ in 0..5 {w.u32(1);w.u32(0);}
            object(&mut l.archive.strings,class,3,ClassData::Raw(w.buf),vec![])
        };
        l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {unknown:1,magic:0xdeadc0de,object:o});
        let before=l.write();let mut source=layer(&["eCMesh_PS"]);let file=intern(&mut source.archive.strings,"changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list[0].value=file.0.to_le_bytes().to_vec();
        let error=ps::plan_layer(&l,1,&[Edit::Replace(donor(&source,"eCMesh_PS"))],&mut Assets::default()).unwrap_err();
        assert!(error.contains(class),"{class}: {error}");assert_eq!(l.write(),before);
    }
}
