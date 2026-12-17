use super::*;
use risen_formats::bounds::{self, spatial};

fn frame(l: &mut Lrent, class: &str, version: u32, name: &str) -> PropertyObject {
    let mut o = super::spatial_bounds::cached(l, class, version);
    let s = &mut l.archive.strings;
    let name = intern(s, name); let reverb = intern(s, "GenericRoom");
    let mut fields = vec![prop(s, "MeshFileName", "bCString", name.0.to_le_bytes().to_vec())];
    if class == spatial::ROOM {
        if version == 3 {
            fields.push(prop(s, "EnableRelightingGrid", "bool", vec![1]));
            fields.push(prop(s, "RelightingGridSpacing", "bCVector", floats(&[150.; 3])));
        }
        fields.push(prop(s, "ReverbPreset", "bCString", reverb.0.to_le_bytes().to_vec()));
    }
    o.body.as_mut().unwrap().props.list = fields; o
}
use super::static_mesh_file as header;
fn add(l: &mut Lrent, o: PropertyObject) {
    let version = o.body.as_ref().unwrap().class_version;
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet { unknown: version, magic: 0xdeadc0de, object: o });
}

#[test]
fn spatial_mesh_frames_preserve_historical_fields_and_keep_candidate_boxes_separate() {
    let different = [-100., -200., -300., 400., 500., 600.];
    let bytes = header(&[("Boundary", "bCBox", floats(&different))]);
    assert_eq!(spatial::mesh_header_boundary(&bytes).unwrap(), different);
    for (class, version) in [(spatial::OCCLUDER, 3), (spatial::ROOM, 3), (spatial::ROOM, 4)] {
        let mut l = layer(&["gCEffect_PS"]);
        let o = frame(&mut l, class, version, "#g3:/data/raw/rooms/house.L01.xmsh");
        let dep = spatial::mesh_dependency(&o, l.strings()).unwrap();
        assert_eq!(dep.compiled_name, "house.L01._xmsh");
        assert_eq!(dep.cached.local_box, [10., 20., 30., 40., 50., 60.]);
        add(&mut l, o); let before = l.write();
        let got = bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(),
            &mut |_: &str, _: &str| Ok(Some((different, "unused mesh header".into())))).unwrap();
        assert!(got.approximate); assert_eq!(got.local_box, [0., 0., 0., 40., 50., 60.]);
        assert_eq!(l.write(), before);
        let read = Lrent::read(&before).unwrap(); assert_eq!(read.write(), before);
        let t = template(&l); let before = t.write(); let read = Tple::read(&before).unwrap();
        let o = &read.entities[1].sets.last().unwrap().object;
        assert_eq!(spatial::mesh_dependency(o, read.strings()).unwrap().compiled_name, dep.compiled_name);
        let got = bounds::template_bounds(&read, |_, _| Ok(Some((different, "unused".into())))).unwrap();
        assert!(got.approximate); assert_eq!(got.local_box, [0., 0., 0., 40., 50., 60.]);
        assert_eq!(read.write(), before);
    }
}

#[test]
fn spatial_mesh_dependency_refuses_unreviewed_frames_names_and_outer_payload_mismatches() {
    for (class, version) in [(spatial::OCCLUDER, 3), (spatial::ROOM, 3), (spatial::ROOM, 4)] {
        let mut l = layer(&[]); let o = frame(&mut l, class, version, "house.xmsh");
        for mode in 0..15 {
            let mut bad = o.clone(); let b = bad.body.as_mut().unwrap();
            match mode {
                0 => bad.version = 2, 1 => b.unknown1 = 2, 2 => b.unknown2 = 2,
                3 => b.unknown3 = 2, 4 => b.unknown4 = 1, 5 => b.unknown5 = 200,
                6 => b.props.version = 200, 7 => b.class_version = 99,
                8 => b.props.list[0].version = 31, 9 => b.props.list.push(b.props.list[0].clone()),
                10 => { b.props.list.remove(0); }, 11 => b.props.list[0].value.push(0),
                12 => b.props.list[0].ty = intern(&mut l.archive.strings, "bCMeshResourceString"),
                13 => b.props.list[0].name = intern(&mut l.archive.strings, "Mesh"),
                _ => if let ClassData::Raw(raw) = &mut b.data { raw.push(0); },
            }
            assert!(spatial::mesh_dependency(&bad, l.strings()).is_err(), "{class}/{mode}");
        }
        for name in ["", ".xmsh", "/", "%s.xmsh", "x\0.xmsh", "x:house.xmsh", "Ива.xmsh"] {
            let bad = frame(&mut l, class, version, name);
            assert!(spatial::mesh_dependency(&bad, l.strings()).is_err(), "{class}/{name}");
        }
        let ClassData::Raw(raw) = &o.body.as_ref().unwrap().data else { unreachable!() };
        for end in 0..raw.len() {
            let mut bad = o.clone(); bad.body.as_mut().unwrap().data = ClassData::Raw(raw[..end].to_vec());
            assert!(spatial::mesh_dependency(&bad, l.strings()).is_err());
        }
    }
    let mut l = layer(&[]); let mut o = frame(&mut l, spatial::ROOM, 3, "room.xmsh");
    o.body.as_mut().unwrap().data = super::spatial_bounds::cached(&mut l, spatial::ROOM, 4).body.unwrap().data;
    assert!(spatial::mesh_dependency(&o, l.strings()).unwrap_err().contains("mismatch"));
}

#[test]
fn spatial_mesh_header_checks_the_whole_property_list_and_unique_finite_boundary() {
    let boundary = ("Boundary", "bCBox", floats(&[1., 2., 3., 4., 5., 6.]));
    let bytes = header(&[boundary.clone(), ("Opaque", "unknown", vec![0xff; 3])]);
    assert!(spatial::mesh_header_boundary(&bytes).is_ok());
    // Even truncations after a valid Boundary cannot skip validation of later properties.
    for end in 0..bytes.len() { assert!(spatial::mesh_header_boundary(&bytes[..end]).is_err(), "cut{end}"); }
    assert!(spatial::mesh_header_boundary(&header(&[boundary.clone(), boundary])).is_err());
    for value in [floats(&[f32::NAN; 6]), floats(&[5., 2., 3., 4., 5., 6.]), vec![0; 23]] {
        assert!(spatial::mesh_header_boundary(&header(&[("Boundary", "bCBox", value)])).is_err());
    }
    assert!(spatial::mesh_header_boundary(&header(&[("Boundary", "bCVector", floats(&[0.; 6]))])).is_err());
    let mut opaque = bytes.clone(); opaque.extend([0xff; 100]);
    assert_eq!(spatial::mesh_header_boundary(&bytes).unwrap(), spatial::mesh_header_boundary(&opaque).unwrap());
    let mut other = bytes; other[..8].copy_from_slice(b"GR01MA02");
    assert!(spatial::mesh_header_boundary(&other).is_err());
}

#[test]
fn spatial_mesh_diagnostics_do_not_enable_retained_peer_structural_edits() {
    for (class, version) in [(spatial::OCCLUDER, 3), (spatial::ROOM, 3), (spatial::ROOM, 4)] {
        let mut l = layer(&["eCMesh_PS"]); let o = frame(&mut l, class, version, "house.xmsh");
        assert!(spatial::mesh_dependency(&o, l.strings()).is_ok()); add(&mut l, o);
        let before = l.write(); let mut source = layer(&["eCMesh_PS"]);
        let file = intern(&mut source.archive.strings, "changed.xmsh");
        source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap()
            .props.list[0].value = file.0.to_le_bytes().to_vec();
        let edits = [Edit::Replace(donor(&source, "eCMesh_PS"))];
        assert!(ps::plan_layer(&l, 1, &edits, &mut Assets::default()).unwrap_err().contains(class));
        assert_eq!(l.write(), before);
        let t = template(&l); let bytes = t.write();
        assert!(ps::plan_template(&t, &edits, &mut Assets::default()).unwrap_err().contains(class));
        assert_eq!(t.write(), bytes);
    }
}

fn room_mesh() -> risen_formats::geometry::Mesh {
    risen_formats::geometry::Mesh {
        vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
        triangles: vec![[0, 1, 2], [0, 2, 1]],
    }
}

#[test]
fn portal_room_input_keeps_vertex_order_and_reverses_each_triangle_for_the_plane() {
    let mesh = room_mesh();
    let mut matrix = risen_formats::lrent::IDENTITY;
    matrix[12..15].copy_from_slice(&[4., 6., 8.]);
    let input = spatial::portal_room_mesh_input(&mesh, &matrix).unwrap();
    assert_eq!(input.world_positions, [[4., 6., 8.], [5., 6., 8.], [4., 7., 8.], [4., 6., 9.]]);
    assert_eq!(input.planes.iter().map(|p| p.map(f32::to_bits)).collect::<Vec<_>>(), [
        [0x80000000, 0x80000000, 0xbf7fffff, 0x40ffffff],
        [0, 0, 0x3f7fffff, 0xc0ffffff],
    ]);
    matrix[15] = 2.;
    let input = spatial::portal_room_mesh_input(&mesh, &matrix).unwrap();
    assert_eq!(input.world_positions, [[2., 3., 4.], [2.5, 3., 4.], [2., 3.5, 4.], [2., 3., 4.5]]);
    assert_eq!(input.planes.iter().map(|p| p.map(f32::to_bits)).collect::<Vec<_>>(), [
        [0x80000000, 0x80000000, 0xbf7fffff, 0x407fffff],
        [0, 0, 0x3f7fffff, 0xc07fffff],
    ]);
}

#[test]
fn portal_room_input_matches_signed_projection_and_the_native_divisor_threshold() {
    let mesh = room_mesh();
    let mut matrix = risen_formats::lrent::IDENTITY;
    matrix[12..15].copy_from_slice(&[4., 6., 8.]);
    matrix[3] = 0.25;
    matrix[15] = -2.;
    let input = spatial::portal_room_mesh_input(&mesh, &matrix).unwrap();
    assert_eq!(input.world_positions[1].map(f32::to_bits), [0xc036db6e, 0xc05b6db8, 0xc0924925]);
    assert_eq!(input.planes[0].map(f32::to_bits), [0x3f0e00d7, 0, 0xbf55013f, 0xc00e00d3]);

    matrix[3] = 0.;
    matrix[15] = f32::from_bits(0x3727c5ac);
    let input = spatial::portal_room_mesh_input(&mesh, &matrix).unwrap();
    assert_eq!(input.world_positions[0], [400_000., 600_000., 800_000.]);
    assert_eq!(input.planes[0].map(f32::to_bits), [0x80000000, 0x80000000, 0xbf7fffff, 0x49435000]);
    matrix[15] *= 0.5;
    assert_eq!(spatial::portal_room_mesh_input(&mesh, &matrix).unwrap_err(), "undefined room plane 0");
}

#[test]
fn portal_room_input_refuses_bad_indices_nonfinite_arithmetic_and_undefined_planes() {
    let mesh = room_mesh();
    let mut matrix = risen_formats::lrent::IDENTITY;
    let mut bad = mesh.clone();
    bad.triangles[1] = [0, 1, 9];
    assert!(spatial::portal_room_mesh_input(&bad, &matrix).unwrap_err().contains("outside vertices"));
    bad = mesh.clone();
    bad.triangles[1] = [0, 1, 1];
    assert_eq!(spatial::portal_room_mesh_input(&bad, &matrix).unwrap_err(), "undefined room plane 1");
    matrix[14] = f32::INFINITY;
    assert_eq!(spatial::portal_room_mesh_input(&mesh, &matrix).unwrap_err(), "nonfinite room world matrix");
    matrix[14] = f32::MAX;
    matrix[10] = f32::MAX;
    assert_eq!(spatial::portal_room_mesh_input(&mesh, &matrix).unwrap_err(), "nonfinite room world position 3");
    matrix = risen_formats::lrent::IDENTITY;
    matrix[15] = 0.;
    assert_eq!(spatial::portal_room_mesh_input(&mesh, &matrix).unwrap_err(), "undefined room plane 0");
}
