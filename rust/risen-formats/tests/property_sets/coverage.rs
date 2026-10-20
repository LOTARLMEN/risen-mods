use super::*;
use risen_formats::references::{Builder, Namespace};

fn raw(class: &str, bytes: Vec<u8>, strings: Vec<String>) -> Lrent {
    let mut layer = layer(&[]);
    layer.archive.strings.extend(strings);
    let set = object(
        &mut layer.archive.strings,
        class,
        1,
        ClassData::Raw(bytes),
        vec![],
    );
    layer.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object: set,
        });
    layer
}
fn graph(layer: &Lrent) -> risen_formats::references::Index {
    let mut b = Builder::new();
    b.add_layer("a.lrent", layer).unwrap();
    b.finish()
}
fn portal(w: &mut Writer, id: PropertyId, version: u16) {
    w.u16(version);
    w.bytes(&[0x11; 60]);
    w.bytes(&proxy_bytes(id));
    if version > 1 {
        w.bytes(&[0x11; 24]);
    }
    if version > 2 {
        w.f32(1.);
    }
}
fn cell(w: &mut Writer, id: PropertyId) {
    w.u32(3);
    w.u8(1);
    w.u32(1);
    portal(w, id, 3);
}
fn bsp(w: &mut Writer, child: bool) {
    w.u32(0x4e505342);
    w.u16(1);
    w.bytes(&[0x11; 32]);
    w.u8(1);
    w.u32(1);
    w.bytes(&[0x11; 128]);
    w.u8(0);
    w.u8(u8::from(child));
    if child {
        bsp(w, false);
    }
    w.u8(0);
}
fn array(w: &mut Writer, stride: usize) {
    w.u8(1);
    w.u32(1);
    w.bytes(&vec![0x11; stride]);
}

#[test]
fn portal_room_and_occluder_expose_real_proxies_without_enabling_baked_geometry_transfer() {
    let id = PropertyId {
        guid: [0x11; 16],
        extra: 9,
    };
    for class in ["eCPortalRoom_PS", "eCOccluder_PS"] {
        let mut w = Writer::default();
        if class == "eCPortalRoom_PS" {
            w.u32(4);
            w.bytes(&[0x11; 24]);
            w.u8(1);
            bsp(&mut w, true);
        } else {
            w.u32(3);
            w.bytes(&[0x11; 24]);
            for stride in [32, 12, 44, 20] {
                array(&mut w, stride);
            }
        }
        cell(&mut w, id);
        let mut l = raw(class, w.buf, vec![]);
        let bytes = l.write();
        let g = graph(&l);
        assert!(g.gaps().is_empty(), "{:?}", g.gaps());
        assert_eq!(g.references().len(), 1);
        assert_eq!(g.references()[0].target.guid, id.guid);
        assert_eq!(g.references()[0].target.namespace, Namespace::Entity);
        assert_eq!(g.references()[0].extra, 9);
        assert!(!l.walk_strs(&mut |_| {}).is_empty());
        assert_eq!(l.write(), bytes);
    }
}

#[test]
fn reference_only_numeric_layouts_do_not_scan_guid_looking_bytes() {
    let mut samples = vec![];
    let mut w = Writer::default();
    w.u16(1);
    array(&mut w, 16);
    array(&mut w, 12);
    w.u16(2);
    w.u8(1);
    samples.push(("eCSpeedTreeBBMesh_PS", w.buf));
    let mut w = Writer::default();
    w.u16(1);
    w.u32(1);
    w.bytes(&[0x11; 24]);
    array(&mut w, 12);
    w.bytes(&[0x11; 24]);
    samples.push(("eCLightStreaks_PS", w.buf));
    // A native-discarded legacy scale buffer, followed by four empty v1 curves.
    let mut w = Writer::default();
    w.u16(3);
    w.u32(0);
    w.u32(20);
    w.bytes(&[0x11; 20]);
    for _ in 0..4 {
        w.u32(1);
        w.u32(0);
    }
    samples.push(("eCParticle_PS", w.buf));
    for (class, bytes) in samples {
        let l = raw(class, bytes.clone(), vec![]);
        let g = graph(&l);
        assert!(g.gaps().is_empty(), "{class}: {:?}", g.gaps());
        assert!(g.references().is_empty());
        for end in 1..bytes.len() {
            let g = graph(&raw(class, bytes[..end].to_vec(), vec![]));
            assert!(!g.gaps().is_empty(), "{class} accepted truncation at {end}");
        }
        let mut tail = bytes;
        tail.push(0);
        assert!(!graph(&raw(class, tail, vec![])).gaps().is_empty());
    }
}

#[test]
fn malformed_bsp_unknown_versions_flags_counts_and_invalid_proxy_validity_stay_gaps() {
    let id = PropertyId {
        guid: [0x11; 16],
        extra: 9,
    };
    let mut w = Writer::default();
    w.u32(4);
    w.bytes(&[0; 24]);
    w.u8(1);
    bsp(&mut w, false);
    cell(&mut w, id);
    let bytes = w.buf;
    for mode in 0..6 {
        let mut b = bytes.clone();
        match mode {
            0 => b[0] = 99,
            1 => b[28] = 2,
            2 => b[29] = 0,
            3 => b[68..72].copy_from_slice(&u32::MAX.to_le_bytes()),
            4 => b.truncate(40),
            _ => b.push(1),
        }
        assert!(
            !graph(&raw("eCPortalRoom_PS", b, vec![])).gaps().is_empty(),
            "mode {mode}"
        );
    }
    // The existing reference scanner must retain malformed validity, not treat it as valid.
    let mut w = Writer::default();
    w.u32(4);
    w.bytes(&[0; 24]);
    w.u8(0);
    w.u32(3);
    w.u8(1);
    w.u32(1);
    w.u16(3);
    w.bytes(&[0; 60]);
    w.u16(1);
    w.u8(2);
    w.bytes(&[0x11; 20]);
    w.bytes(&[0; 28]);
    assert!(
        !graph(&raw("eCPortalRoom_PS", w.buf, vec![]))
            .gaps()
            .is_empty()
    );
}

#[test]
fn dynamic_context_id_is_own_metadata_only_in_the_exact_reviewed_class_and_field() {
    for (own, field) in [(true, "ID"), (true, "OtherID"), (false, "ID")] {
        let mut l = layer(&["eCIlluminated_PS"]);
        let p = prop(
            &mut l.archive.strings,
            field,
            "bCGuid",
            [vec![0x11; 16], vec![1, 0, 0, 0]].concat(),
        );
        if own {
            let ClassData::DynamicLayer(layer) = &mut l.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            layer.context.body.as_mut().unwrap().props.list.push(p);
        } else {
            l.context_mut().unwrap().entities[1].property_sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .push(p);
        }
        let g = graph(&l);
        assert_eq!(g.gaps().is_empty(), own && field == "ID");
        assert!(g.references().is_empty());
    }
}

#[test]
fn sector_persistence_strings_are_file_dependencies_not_entity_name_proxies() {
    let mut l = layer(&[]);
    let slot = intern(&mut l.archive.strings, "World_Sector");
    let mut w = Writer::default();
    w.u16(1);
    w.u8(1);
    w.u32(1);
    w.u16(1);
    slot.write(&mut w);
    w.u8(1);
    let obj = object(
        &mut l.archive.strings,
        "gCSectorPersistence_PS",
        1,
        ClassData::Raw(w.buf),
        vec![],
    );
    l.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object: obj,
        });
    let g = graph(&l);
    assert!(g.gaps().is_empty());
    assert!(g.references().is_empty());
    assert!(g.name_references().is_empty());
}

#[test]
fn vegetation_nested_accessors_are_scanned_but_numeric_instance_rows_are_not() {
    let mut l = layer(&[]);
    let target = PropertyId {
        guid: [0x11; 16],
        extra: 9,
    };
    let mesh = intern(&mut l.archive.strings, "grass._xmsh");
    let name = intern(&mut l.archive.strings, "NamedTarget");
    let p = prop(
        &mut l.archive.strings,
        "Target",
        "eCEntityProxy",
        proxy_bytes(target),
    );
    let np = prop(
        &mut l.archive.strings,
        "Named",
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    let mut raw = Writer::default();
    raw.u16(3);
    raw.u32(0);
    raw.u64(0);
    mesh.write(&mut raw);
    let nested = object(
        &mut l.archive.strings,
        "eCVegetation_Mesh",
        3,
        ClassData::Raw(raw.buf),
        vec![p, np],
    );
    let mut w = Writer::default();
    w.u16(3);
    w.u8(1);
    w.u32(1);
    w.u16(0);
    mesh.write(&mut w);
    w.u32(1);
    w.u32(1);
    nested.write(&mut w);
    w.u16(2);
    w.bytes(&[0; 20]);
    w.u32(1);
    w.u32(0);
    w.u16(1);
    w.bytes(&[0; 24]);
    w.u32(1);
    w.bytes(&[0x11; 44]);
    w.bytes(&[0; 24]);
    let obj = object(
        &mut l.archive.strings,
        "eCVegetation_PS",
        3,
        ClassData::Raw(w.buf),
        vec![],
    );
    l.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 3,
            magic: 0xDEADC0DE,
            object: obj,
        });
    let g = graph(&l);
    assert!(g.gaps().is_empty(), "{:?}", g.gaps());
    assert_eq!(g.references().len(), 1);
    assert_eq!(g.references()[0].target.guid, target.guid);
    assert_eq!(g.name_references().len(), 1);
    assert_eq!(g.name_references()[0].name, "NamedTarget");
    let mut copy = l.clone();
    assert!(!copy.walk_strs(&mut |_| {}).is_empty());
    assert_eq!(copy.write(), l.write());
}

#[test]
fn only_the_exact_reviewed_stock_particle_short_tail_is_reference_complete() {
    let mut w = Writer::default();
    w.u16(2);
    for _ in 0..5 {
        w.u32(1);
        w.u32(0);
    }
    w.u32(2);
    w.u32(45);
    w.u32(1);
    w.u16(135);
    w.f32s(&[500., 500., 1000., 1000., 1., 1., 1., 1.]);
    let original = w.buf;
    let l = raw("eCParticle_PS", original.clone(), vec![]);
    assert!(graph(&l).gaps().is_empty());
    let mut l = l;
    assert!(!l.walk_strs(&mut |_| {}).is_empty());
    assert_eq!(Lrent::read(&l.write()).unwrap().write(), l.write());
    for mode in 0..3 {
        let mut changed = original.clone();
        match mode {
            0 => {
                changed.pop();
            }
            1 => {
                *changed.last_mut().unwrap() ^= 1;
            }
            _ => changed.push(0),
        }
        assert!(
            !graph(&raw("eCParticle_PS", changed, vec![]))
                .gaps()
                .is_empty()
        );
    }
}
