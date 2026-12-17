use super::*;
use risen_formats::bounds::{self,special};

fn streaks(l:&mut Lrent)->PropertyObject{
    let s=&mut l.archive.strings;let file=intern(s,"window.xmsh");let material=intern(s,"rays.xmat");
    let mut fields=vec![prop(s,"Mesh","bCMeshResourceString",file.0.to_le_bytes().to_vec())];
    for name in ["MaxLenght","MinLenght"]{fields.push(prop(s,name,"float",floats(&[200.])));}
    fields.push(prop(s,"MaterialResource","bCImageOrMaterialResourceString",material.0.to_le_bytes().to_vec()));
    for name in ["InnerConeScale","InnerLenghtScale","OuterConeScale"]{fields.push(prop(s,name,"float",floats(&[1.])));}
    fields.push(prop(s,"SupportPointLights","bool",vec![1]));
    let mut w=Writer::default();w.u16(1);w.u32(1);w.bytes(&[0xff;24]);w.u8(1);w.u32(2);
    w.f32s(&[-0., -2., 3., 0., 4., -6.]);
    w.f32s(&[10.,20.,30.,40.,50.,60.]);object(s,"eCLightStreaks_PS",1,ClassData::Raw(w.buf),fields)
}
fn vegetation(l:&mut Lrent,grid:u16)->PropertyObject{
    vegetation_grid(l, grid, [0, 0, 3, 2], &[(0, [0.; 6])])
}

fn vegetation_grid(l: &mut Lrent, grid: u16, rect: [i32; 4], nodes: &[(u32, [f32; 6])]) -> PropertyObject {
    let s=&mut l.archive.strings;
    let fields=vec![prop(s,"UseDefaultViewRange","bool",vec![1]),prop(s,"ViewRange","float",floats(&[1000.])),
        prop(s,"FadeOutStart","float",floats(&[0.5])),prop(s,"GridNodeSize","float",floats(&[1000.])),prop(s,"UseQuality","bool",vec![1])];
    let mut w=Writer::default();w.u16(3);w.u8(1);w.u32(0);w.u32(0);w.u32(0);w.u16(grid);w.f32(500.);
    for coordinate in rect {
        w.i32(coordinate);
    }
    w.u32(nodes.len() as u32);
    for (slot, bounds) in nodes {
        w.u32(*slot);
        w.u16(1);
        w.f32s(bounds);
        w.u32(0);
    }
    if grid==2{w.f32s(&[10.,20.,30.,40.,50.,60.]);}
    object(s,"eCVegetation_PS",3,ClassData::Raw(w.buf),fields)
}
fn mover(l:&mut Lrent)->PropertyObject{
    let s=&mut l.archive.strings;let name=intern(s,"Default");let p=prop(s,"DefaultAnimation","bCString",name.0.to_le_bytes().to_vec());
    let mut w=Writer::default();w.u16(2);w.u32(0);w.bytes(&[0xff;64]);w.bytes(&[2,0,1]);
    object(s,"eCMover_PS",2,ClassData::Raw(w.buf),vec![p])
}
fn add(l:&mut Lrent,o:PropertyObject){let version=o.body.as_ref().unwrap().class_version;
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet{unknown:version,magic:0xdeadc0de,object:o});}
fn inspect(l:&Lrent)->bounds::Bounds{bounds::layer_bounds_with_loader(&l.entities()[1],l.strings(),
    &mut |_:&str,_:&str|panic!("cached specialized callback must not resolve resources")).unwrap()}

#[test]
fn complete_streak_and_grid2_caches_are_partial_and_read_back_without_touching_records(){
    for class in ["eCLightStreaks_PS","eCVegetation_PS"]{
        let mut l=layer(&["gCEffect_PS"]);let o=if class=="eCLightStreaks_PS"{streaks(&mut l)}else{vegetation(&mut l,2)};
        assert_eq!(special::cached_boundary(&o,l.strings()).unwrap(),[10.,20.,30.,40.,50.,60.]);add(&mut l,o);
        let before=l.write();let b=inspect(&l);assert!(b.approximate);assert_eq!(b.local_box,[0.,0.,0.,40.,50.,60.]);
        assert!(b.sources.iter().any(|s|s.contains("serialized cache (rebuild state unproven)")));
        assert_eq!(l.write(),before);assert_eq!(Lrent::read(&before).unwrap().write(),before);
        let t=template(&l);let bytes=t.write();let read=Tple::read(&bytes).unwrap();
        let b=bounds::template_bounds(&read,|_,_|panic!("must not load")).unwrap();
        assert!(b.approximate);assert_eq!(b.local_box,[0.,0.,0.,40.,50.,60.]);assert_eq!(read.write(),bytes);
    }
}

#[test]
fn grid1_reconstructs_the_loaded_slots_and_stays_approximate_after_readback() {
    let mut l = layer(&["gCEffect_PS"]);
    let nodes = [
        (4, [0., -4., 3., 0., 2., 12.]),
        (1, [-100.; 6]),
        (1, [-0., -2., -8., -0., 10., 2.]),
        (5, risen_formats::lrent::EMPTY_BOX),
    ];
    let o = vegetation_grid(&mut l, 1, [-2, -1, 1, 1], &nodes);
    let expected = [-0.0_f32, -4., -8., -0., 10., 12.];
    assert!(special::cached_boundary(&o, l.strings()).unwrap_err().contains("no serialized grid aggregate"));
    assert_eq!(special::preview_vegetation_grid_v1(&o, l.strings()).unwrap().map(f32::to_bits), expected.map(f32::to_bits));

    add(&mut l, o);
    let before = l.write();
    let read = Lrent::read(&before).unwrap();
    let bounds = inspect(&read);
    assert!(bounds.approximate);
    assert_eq!(bounds.local_box, expected);
    assert!(bounds.sources.iter().any(|source| source.contains("grid v1 node union")));
    assert!(!bounds.sources.iter().any(|source| source.contains("serialized cache")));
    assert_eq!(read.write(), before);

    let template = template(&read);
    let bytes = template.write();
    let read = Tple::read(&bytes).unwrap();
    let bounds = bounds::template_bounds(&read, |_, _| panic!("must not load")).unwrap();
    assert!(bounds.approximate);
    assert_eq!(bounds.local_box, expected);
    assert_eq!(read.write(), bytes);
}

#[test]
fn grid1_empty_and_malformed_frames_do_not_supply_finite_bounds() {
    let mut l = layer(&[]);
    let empty = vegetation_grid(&mut l, 1, [1, 1, 0, 0], &[]);
    assert_eq!(special::preview_vegetation_grid_v1(&empty, l.strings()).unwrap(), risen_formats::lrent::EMPTY_BOX);
    for (rect, node) in [
        ([0, 0, 3, 2], (6, [0.; 6])),
        ([0, 0, 3, 2], (u32::MAX, [0.; 6])),
        ([0, 0, 3, 2], (1, [f32::NAN; 6])),
        ([0, 0, 3, 2], (1, [1., 1., 1., 0., 0., 0.])),
        ([0, 0, 0, 0], (0, [0.; 6])),
        ([1, 1, 0, 0], (0, [0.; 6])),
        ([i32::MIN, 0, i32::MAX, 2], (0, [0.; 6])),
        ([0, 0, 30_000, 30_000], (0, [0.; 6])),
        ([0, 0, 70_000, 70_000], (0, [0.; 6])),
    ] {
        let invalid = vegetation_grid(&mut l, 1, rect, &[node]);
        assert!(special::preview_vegetation_grid_v1(&invalid, l.strings()).is_err(), "{rect:?}, {node:?}");
    }

    let grid2 = vegetation(&mut l, 2);
    assert!(special::preview_vegetation_grid_v1(&grid2, l.strings()).is_err());
    let mut grid1 = vegetation(&mut l, 1);
    let ClassData::Raw(bytes) = &grid1.body.as_ref().unwrap().data else { unreachable!() };
    let bytes = bytes.clone();
    for invalid in (0..bytes.len()).map(|end| bytes[..end].to_vec()).chain([[bytes.clone(), vec![0]].concat()]) {
        grid1.body.as_mut().unwrap().data = ClassData::Raw(invalid);
        assert!(special::preview_vegetation_grid_v1(&grid1, l.strings()).is_err());
    }
}

#[test]
fn vegetation_load_retains_the_aggregate_through_node_dimension_changes() {
    let mut l = layer(&[]);
    let nodes = [(0, [-999., -999., -999., 999., 999., 999.]),
                 (1, [-1000., -900., -900., 900., 900., 900.])];
    for (version, expected) in [(1, [-1000., -999., -999., 999., 999., 999.]),
                                (2, [10., 20., 30., 40., 50., 60.])] {
        let mut o = vegetation_grid(&mut l, version, [0, 0, 2, 1], &nodes);
        for (dimension, rebuilds_grid) in [(100.0_f32, true), (500., false)] {
            o.body.as_mut().unwrap().props.list[3].value = dimension.to_le_bytes().to_vec();
            let preview = special::preview_vegetation_load(&o, l.strings()).unwrap();
            assert_eq!(preview, special::VegetationLoadPreview {
                grid_version: version,
                stored_node_dimension: 500.,
                authored_node_dimension: dimension,
                rebuilds_grid,
                boundary: expected,
            });
        }
        for malformed in [0.0_f32, -1., f32::NAN, f32::INFINITY] {
            o.body.as_mut().unwrap().props.list[3].value = malformed.to_le_bytes().to_vec();
            assert!(special::preview_vegetation_load(&o, l.strings()).is_err());
        }
    }

    let empty = vegetation_grid(&mut l, 1, [0, 0, 2, 1], &[]);
    let preview = special::preview_vegetation_load(&empty, l.strings()).unwrap();
    assert!(preview.rebuilds_grid);
    assert_eq!(preview.boundary, risen_formats::lrent::EMPTY_BOX);
}

#[test]
fn vegetation_explicit_refresh_merges_current_nodes_or_uses_the_native_empty_fallback() {
    let rebuilt = [[-156., -19., -14., -93., 17., 2.], [231., 7., 124., 240., 25., 150.]];
    assert_eq!(special::preview_vegetation_grid_refresh(&rebuilt).unwrap(), [-156., -19., -14., 240., 25., 150.]);
    let empty = risen_formats::lrent::EMPTY_BOX;
    for nodes in [&[][..], &[empty]] {
        assert_eq!(special::preview_vegetation_grid_refresh(nodes).unwrap(), [-1., -1., -1., 1., 1., 1.]);
    }
    let zeros = [[-0.0_f32; 6], [0.; 6]];
    assert_eq!(special::preview_vegetation_grid_refresh(&zeros).unwrap().map(f32::to_bits), [(-0.0_f32).to_bits(); 6]);
    assert!(special::preview_vegetation_grid_refresh(&[[0., 0., 1., 0., 0., 0.]]).is_err());
}

#[test]
fn specialized_cache_truncations_array_headers_versions_and_nonfinite_boxes_refuse(){
    for class in ["eCLightStreaks_PS","eCVegetation_PS"]{
        let mut l=layer(&[]);let o=if class=="eCLightStreaks_PS"{streaks(&mut l)}else{vegetation(&mut l,2)};
        let ClassData::Raw(raw)=&o.body.as_ref().unwrap().data else{unreachable!()};
        for end in 0..raw.len(){let mut bad=o.clone();bad.body.as_mut().unwrap().data=ClassData::Raw(raw[..end].to_vec());
            assert!(special::cached_boundary(&bad,l.strings()).is_err(),"{class} cut{end}");}
        let mut tail=o.clone();tail.body.as_mut().unwrap().data=ClassData::Raw([raw.clone(),vec![0]].concat());
        assert!(special::cached_boundary(&tail,l.strings()).is_err());
        for mode in 0..6{
            let mut bad=o.clone();let b=bad.body.as_mut().unwrap();
            match mode{
                0=>b.class_version=99,1=>b.props.list[0].version=31,2=>b.props.list.push(b.props.list[0].clone()),
                3=>{let mut changed=raw.clone();let at=changed.len()-24;changed[at..at+4].copy_from_slice(&f32::NAN.to_le_bytes());b.data=ClassData::Raw(changed);},
                4=>{let mut changed=raw.clone();changed[if class=="eCLightStreaks_PS"{30}else{2}]=2;b.data=ClassData::Raw(changed);},
                _=>{let mut changed=raw.clone();changed[0]=99;b.data=ClassData::Raw(changed);},
            }
            assert!(special::cached_boundary(&bad,l.strings()).is_err(),"{class} mode{mode}");
        }
    }
}

#[test]
fn mover_counts_do_not_imply_application_mode_or_add_editor_key_bounds(){
    let mut l=layer(&["gCEffect_PS"]);let o=mover(&mut l);assert!(special::mover_animation_classes(&o,l.strings()).unwrap().is_empty());
    add(&mut l,o.clone());let before=l.write();let b=inspect(&l);assert!(b.approximate);assert_eq!(b.local_box,[0.;6]);
    assert!(b.sources.iter().any(|s|s.contains("application-mode contribution unresolved")));assert_eq!(l.write(),before);
    let ClassData::Raw(raw)=&o.body.as_ref().unwrap().data else{unreachable!()};
    for end in 0..raw.len(){let mut bad=o.clone();bad.body.as_mut().unwrap().data=ClassData::Raw(raw[..end].to_vec());
        assert!(special::mover_animation_classes(&bad,l.strings()).is_err());}
    for at in [0,2,raw.len()-3,raw.len()-1]{
        let mut bad=o.clone();let mut bytes=raw.clone();bytes[at]=0xff;bad.body.as_mut().unwrap().data=ClassData::Raw(bytes);
        assert!(special::mover_animation_classes(&bad,l.strings()).is_err());
    }
}

#[test]
fn streak_mesh_widening_checks_native_overflow_without_replacing_saved_cache(){
    assert_eq!(special::streak_mesh_boundary([1.,2.,3.,4.,5.,6.],2.).unwrap(),[-1.,0.,1.,6.,7.,8.]);
    assert!(special::streak_mesh_boundary([0.;6],-1.).is_err());
    assert!(special::streak_mesh_boundary([0.;6],f32::NAN).is_err());
    assert!(special::streak_mesh_boundary([f32::MAX;6],f32::MAX).is_err());
}

#[test]
fn streak_property_notifications_preserve_the_cache_until_a_successful_mesh_rebuild() {
    use special::{StreakBoundaryAction as Action, StreakMeshOutcome as Mesh};

    let mut l = layer(&[]);
    let mut o = streaks(&mut l);
    o.body.as_mut().unwrap().props.list[1].value = 37.0_f32.to_le_bytes().to_vec();
    let expected = [10., 20., 30., 40., 50., 60.];
    let ClassData::Raw(raw) = &o.body.as_ref().unwrap().data else { unreachable!() };
    let before = raw.clone();
    let change = |name, flag, mesh| special::preview_streak_property_change(&o, l.strings(), name, flag, mesh);
    for (name, flag, action) in [
        ("MaxLenght", false, Action::DiscardRenderBuffers),
        ("Mesh", true, Action::DiscardRenderBuffers),
        ("mesh", false, Action::DiscardRenderBuffers),
        ("MaterialResource", false, Action::ResolveMaterial),
        ("MaterialResource", true, Action::ResolveMaterial),
    ] {
        assert_eq!(change(name, flag, None).unwrap(), special::StreakBoundaryPreview { action, boundary: expected });
    }
    assert!(change("Mesh", false, None).is_err());
    assert_eq!(change("Mesh", false, Some(Mesh::StateZero)).unwrap(), special::StreakBoundaryPreview {
        action: Action::DiscardPolygons,
        boundary: expected,
    });
    let mesh = Mesh::Rebuilt { resource_boundary: [1., 2., 3., 4., 5., 6.] };
    assert_eq!(change("Mesh", false, Some(mesh)).unwrap(), special::StreakBoundaryPreview {
        action: Action::RebuildFromMesh,
        boundary: [-36., -35., -34., 41., 42., 43.],
    });
    assert!(matches!(&o.body.as_ref().unwrap().data, ClassData::Raw(raw) if raw == &before));
}

#[test]
fn streak_polygon_bounds_use_serialized_vertices_and_do_not_replace_the_cache() {
    let mut l = layer(&[]);
    let mut o = streaks(&mut l);
    let expected = [-0.0_f32, -2., -6., -0., 4., 3.];
    assert_eq!(special::streak_polygon_boundary(&o, l.strings()).unwrap().unwrap().map(f32::to_bits),
        expected.map(f32::to_bits));
    assert_eq!(special::cached_boundary(&o, l.strings()).unwrap(), [10., 20., 30., 40., 50., 60.]);

    let body = o.body.as_mut().unwrap();
    let ClassData::Raw(raw) = &mut body.data else { unreachable!() };
    raw[35..39].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(special::streak_polygon_boundary(&o, l.strings()).is_err());

    let mut empty = Writer::default();
    empty.u16(1);
    empty.u32(0);
    empty.f32s(&[10., 20., 30., 40., 50., 60.]);
    o.body.as_mut().unwrap().data = ClassData::Raw(empty.buf);
    assert_eq!(special::streak_polygon_boundary(&o, l.strings()).unwrap(), None);
}

#[test]
fn specialized_boundary_diagnostics_leave_structural_peer_refusals_in_force(){
    for class in ["eCMover_PS","eCLightStreaks_PS","eCVegetation_PS"]{
        let mut l=layer(&["eCMesh_PS"]);let o=match class{"eCMover_PS"=>mover(&mut l),"eCLightStreaks_PS"=>streaks(&mut l),_=>vegetation(&mut l,2)};add(&mut l,o);
        let before=l.write();let mut source=layer(&["eCMesh_PS"]);let file=intern(&mut source.archive.strings,"changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list[0].value=file.0.to_le_bytes().to_vec();
        let error=ps::plan_layer(&l,1,&[Edit::Replace(donor(&source,"eCMesh_PS"))],&mut Assets::default()).unwrap_err();
        assert!(error.contains(class),"{class}: {error}");assert_eq!(l.write(),before);
    }
}
