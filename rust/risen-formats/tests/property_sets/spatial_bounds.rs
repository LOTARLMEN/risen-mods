use super::*;
use risen_formats::bounds::{self, spatial};

fn weather(l: &mut Lrent, shape: u32) -> PropertyObject {
    let s = &mut l.archive.strings;
    let props = vec![prop(s, "Shape", "bTPropertyContainer<enum eEWeatherZoneShape>",
        [vec![201, 0], shape.to_le_bytes().to_vec()].concat()),
        prop(s, "OuterRadius", "float", floats(&[5.])),
        prop(s, "OuterExtends", "bCVector", floats(&[2., 3., 4.]))];
    object(s, spatial::WEATHER, 1, ClassData::Raw(vec![1, 0]), props)
}
pub(super) fn cached(l: &mut Lrent, class: &str, version: u32) -> PropertyObject {
    let mut raw = Writer::default(); raw.u32(version);
    raw.f32s(&[10., 20., 30., 40., 50., 60.]);
    if class == spatial::ROOM {
        raw.u8(0); // No BSP.
        if version == 3 {
            raw.u16(1); raw.bytes(&[0; 24]); raw.u8(1); raw.u32(0); raw.bytes(&[0; 6]); raw.u16(0);
        }
    } else {
        if version == 2 { raw.u32(0); } else { raw.u8(1); raw.u32(0); }
        for _ in 0..3 { raw.u8(1); raw.u32(0); }
    }
    raw.u32(4); raw.u8(1); raw.u32(0); // Empty portal cell.
    object(&mut l.archive.strings, class, version as u16, ClassData::Raw(raw.buf), vec![])
}
fn add(l: &mut Lrent, o: PropertyObject) {
    l.context_mut().unwrap().entities[1].property_sets.push(EntityPropertySet {
        unknown: o.body.as_ref().unwrap().class_version, object: o, magic: 0xdeadc0de,
    });
}
fn inspect(l: &Lrent) -> bounds::Bounds {
    bounds::layer_bounds_with_loader(&l.entities()[1], l.strings(), &mut |_: &str, _: &str| Ok(None)).unwrap()
}

#[test]
fn spatial_portal_links_keep_order_proxy_bytes_and_version_fields() {
    for (class, version) in [(spatial::OCCLUDER, 2), (spatial::OCCLUDER, 3),
        (spatial::ROOM, 3), (spatial::ROOM, 4)] {
        let mut l = layer(&[]);
        let mut object = cached(&mut l, class, version);
        let ClassData::Raw(raw) = &mut object.body.as_mut().unwrap().data else { unreachable!() };
        raw.truncate(raw.len() - 4);
        raw.extend_from_slice(&3u32.to_le_bytes());
        let mut records = Vec::new();
        for version in 1..=3 {
            let mut record = Writer::default();
            record.u16(version);
            record.f32s(&[-0., 0., 0., 3., 0., 0., 3., 4., 0., 0., 4., 0., 0., 0., 1.]);
            record.u16(91);
            record.u8(if version == 1 { 0 } else { 2 });
            if version > 1 {
                record.bytes(&[version as u8; 16]);
                record.u32(0x08192a3b);
                record.f32s(&[0., 2., 0., 3., 4., 0.]);
            }
            if version > 2 { record.u32(0x7fc0003a); }
            raw.extend_from_slice(&record.buf);
            records.push(record.buf);
        }
        let mut writer = Writer::default();
        object.write(&mut writer);
        let cell = spatial::stored_portal_cell(&object, l.strings()).unwrap();
        assert_eq!(cell.version, 4);
        assert_eq!(cell.links.len(), 3);
        for (i, (link, bytes)) in cell.links.iter().zip(&records).enumerate() {
            assert_eq!(link.version as usize, i + 1);
            assert_eq!(link.wire, bytes);
            assert_eq!(link.proxy_version, 91);
            assert_eq!(link.proxy_flag, if i == 0 { 0 } else { 2 });
            assert_eq!(link.target.map(|id| (id.guid, id.extra)),
                (i != 0).then_some(([(i + 1) as u8; 16], 0x08192a3b)));
            assert_eq!(link.stored_box, (i != 0).then_some([0., 2., 0., 3., 4., 0.]));
            assert_eq!(link.stored_area.map(f32::to_bits), (i == 2).then_some(0x7fc0003a));
            assert_eq!(spatial::portal_point_box(&link.points).unwrap()[0].to_bits(), (-0f32).to_bits());
            assert_eq!(spatial::portal_point_area(&link.points), Some(12.));
        }
        let mut again = Writer::default();
        object.write(&mut again);
        assert_eq!(again.buf, writer.buf);

        let ClassData::Raw(raw) = &object.body.as_ref().unwrap().data else { unreachable!() };
        for len in 0..raw.len() {
            let mut cut = object.clone();
            cut.body.as_mut().unwrap().data = ClassData::Raw(raw[..len].to_vec());
            assert!(spatial::stored_portal_cell(&cut, l.strings()).is_err(), "{class}/{len}");
        }
        let mut extra = object.clone();
        let ClassData::Raw(raw) = &mut extra.body.as_mut().unwrap().data else { unreachable!() };
        raw.push(0);
        assert!(spatial::stored_portal_cell(&extra, l.strings()).is_err());
        object.body.as_mut().unwrap().class_version += 1;
        assert!(spatial::stored_portal_cell(&object, l.strings()).is_err());
    }
}

#[test]
fn portal_point_diagnostics_refuse_nonfinite_results_independently() {
    let mut points = [[0.; 3]; 4];
    assert_eq!(spatial::portal_point_area(&points), Some(0.));
    points[2][0] = f32::MAX;
    assert!(spatial::portal_point_box(&points).is_some());
    assert!(spatial::portal_point_area(&points).is_none());
    points[2][0] = f32::NAN;
    assert!(spatial::portal_point_box(&points).is_none());
    assert!(spatial::portal_point_area(&points).is_none());
}

#[test]
fn weather_all_four_native_shapes_use_outer_dimensions_and_huge_2d_height() {
    let huge = f32::from_bits(0x5d5e0b6b);
    for (shape, expected) in [(0, [-5., -huge, -5., 5., huge, 5.]),
        (1, [-2., -huge, -4., 2., huge, 4.]), (2, [-5., -5., -5., 5., 5., 5.]),
        (3, [-2., -3., -4., 2., 3., 4.])] {
        let mut l = layer(&[]); let o = weather(&mut l, shape); add(&mut l, o);
        let before = l.write();
        let result = inspect(&l);
        assert_eq!(result.local_box, expected); assert!(!result.approximate);
        assert_eq!(l.write(), before);
        let read = Lrent::read(&before).unwrap();
        assert_eq!(read.write(), before); assert_eq!(inspect(&read).local_box, expected);
    }
    let mut l = layer(&[]); let mut o = weather(&mut l, 1);
    o.body.as_mut().unwrap().props.list[2].value = floats(&[2., -30., 4.]);
    assert_eq!(spatial::weather_boundary(&o, l.strings()).unwrap(), [-2., -huge, -4., 2., huge, 4.]);
    // Unused inner data does not participate and must remain untouched, including unknown bits.
    let p = prop(&mut l.archive.strings, "InnerRadius", "float", floats(&[f32::NAN]));
    o.body.as_mut().unwrap().props.list.push(p); add(&mut l, o);
    let before = l.write(); assert!(!inspect(&l).approximate); assert_eq!(l.write(), before);
}

#[test]
fn weather_invalid_consumed_fields_and_unknown_shapes_stay_incomplete_beside_effect() {
    for variant in 0..14 {
        let mut l = layer(&["gCEffect_PS"]); let mut o = weather(&mut l, if variant < 10 { 2 } else { 3 });
        let b = o.body.as_mut().unwrap();
        match variant {
            0 => b.props.list[0].value[2..6].copy_from_slice(&4u32.to_le_bytes()),
            1 => b.props.list[0].value[0] = 2,
            2 => b.props.list.push(b.props.list[0].clone()),
            3 => { b.props.list.remove(1); }
            4 => b.props.list[1].ty = intern(&mut l.archive.strings, "long"),
            5 => b.props.list[1].value = floats(&[f32::NAN]),
            6 => b.props.list[1].value = floats(&[-5.]),
            7 => b.props.list[1].version = 29,
            8 => b.data = ClassData::Raw(vec![1, 0, 0]),
            9 => b.data = ClassData::Raw(vec![2, 0]),
            10 => b.props.list[2].value = floats(&[2., -3., 4.]),
            11 => b.props.list[2].value = floats(&[f32::INFINITY, 3., 4.]),
            12 => b.props.list.push(b.props.list[2].clone()),
            _ => { b.props.list[2].value.pop(); }
        }
        add(&mut l, o); let before = l.write();
        assert!(inspect(&l).approximate, "variant {variant}"); assert_eq!(l.write(), before);
    }
}

#[test]
fn weather_zero_subtraction_retains_native_positive_zero_and_only_used_fields_are_required() {
    for shape in 0..4 {
        let mut l = layer(&[]); let mut o = weather(&mut l, shape);
        let p = &mut o.body.as_mut().unwrap().props.list;
        p[1].value = floats(&[0.]); p[2].value = floats(&[0.; 3]);
        p.remove(if shape % 2 == 0 { 2 } else { 1 });
        let b = spatial::weather_boundary(&o, l.strings()).unwrap();
        for at in [0, 2, 3, 5] { assert_eq!(b[at].to_bits(), 0); }
        if shape > 1 { assert_eq!(b.map(f32::to_bits), [0; 6]); }
    }
}

#[test]
fn spatial_cached_boxes_remain_approximate_and_survive_layer_template_readback() {
    for (class, version) in [(spatial::OCCLUDER, 3), (spatial::ROOM, 3), (spatial::ROOM, 4)] {
        let mut l = layer(&["gCEffect_PS"]); let o = cached(&mut l, class, version);
        assert_eq!(spatial::cached_boundary(&o, l.strings()).unwrap().payload_version, version);
        add(&mut l, o); let before = l.write(); let b = inspect(&l);
        assert_eq!(b.local_box, [0., 0., 0., 40., 50., 60.]); assert!(b.approximate);
        let read = Lrent::read(&before).unwrap(); assert_eq!(read.write(), before);
        assert_eq!(inspect(&read).local_box, b.local_box);
        let t = template(&l); let bytes = t.write(); let read = Tple::read(&bytes).unwrap();
        assert_eq!(read.write(), bytes);
        let b = bounds::template_bounds(&read, |_, _| Ok(None)).unwrap(); assert!(b.approximate);
        assert_eq!(b.local_box, [0., 0., 0., 40., 50., 60.]); assert_eq!(l.write(), before);
    }
}

#[test]
fn spatial_cache_refuses_ignored_legacy_boxes_truncated_nested_data_and_bad_extents() {
    let mut l = layer(&[]); let legacy = cached(&mut l, spatial::OCCLUDER, 2);
    assert!(spatial::cached_boundary(&legacy, l.strings()).unwrap_err().contains("version"));
    for class in [spatial::OCCLUDER, spatial::ROOM] {
        let valid = cached(&mut l, class, if class == spatial::ROOM { 4 } else { 3 });
        let ClassData::Raw(raw) = &valid.body.as_ref().unwrap().data else { unreachable!() };
        for len in 0..raw.len() {
            let mut bad = valid.clone(); bad.body.as_mut().unwrap().data = ClassData::Raw(raw[..len].to_vec());
            assert!(spatial::cached_boundary(&bad, l.strings()).is_err(), "{class}/{len}");
        }
        for variant in 0..4 {
            let mut bad = valid.clone();
            let ClassData::Raw(data) = &mut bad.body.as_mut().unwrap().data else { unreachable!() };
            match variant {
                0 => data.push(0),
                1 => data[4..8].copy_from_slice(&f32::NAN.to_le_bytes()),
                2 => data[4..8].copy_from_slice(&100f32.to_le_bytes()),
                _ => data[28] = 2,
            }
            assert!(spatial::cached_boundary(&bad, l.strings()).is_err(), "{class}/{variant}");
        }
    }
}

#[test]
fn spatial_cache_validates_nested_bsp_and_arrays_without_rewriting_opaque_numbers() {
    let mut l = layer(&[]);
    let mut room = cached(&mut l, spatial::ROOM, 4);
    let ClassData::Raw(raw) = &mut room.body.as_mut().unwrap().data else { unreachable!() };
    let mut bsp = Writer::default(); bsp.u32(0x4e505342); bsp.u16(1);
    // Uninitialized BSP numeric data is not consumed by GetBoundary; preserve its exact bits.
    bsp.bytes(&[0xff; 32]); bsp.u8(1); bsp.u32(0); bsp.u8(0); bsp.u8(0); bsp.u8(0);
    let mut expanded = raw[..28].to_vec(); expanded.push(1); expanded.extend(bsp.buf); expanded.extend_from_slice(&raw[29..]);
    *raw = expanded;
    let before = { let mut w = Writer::default(); room.write(&mut w); w.buf };
    assert_eq!(spatial::cached_boundary(&room, l.strings()).unwrap().local_box, [10.,20.,30.,40.,50.,60.]);
    let ClassData::Raw(data) = &room.body.as_ref().unwrap().data else { unreachable!() };
    for len in 29..data.len() {
        let mut bad = room.clone(); bad.body.as_mut().unwrap().data = ClassData::Raw(data[..len].to_vec());
        assert!(spatial::cached_boundary(&bad, l.strings()).is_err());
    }
    let mut bad = room.clone();
    let ClassData::Raw(data) = &mut bad.body.as_mut().unwrap().data else { unreachable!() };
    data[29] ^= 1; assert!(spatial::cached_boundary(&bad, l.strings()).is_err());
    let after = { let mut w = Writer::default(); room.write(&mut w); w.buf }; assert_eq!(before, after);
    let mut occluder = cached(&mut l, spatial::OCCLUDER, 3);
    let ClassData::Raw(raw) = &mut occluder.body.as_mut().unwrap().data else { unreachable!() };
    raw[29..33].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(spatial::cached_boundary(&occluder, l.strings()).is_err());
}
