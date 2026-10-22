use super::*;
use risen_formats::lrent::{box_sphere, box_union, matrix_product, quat_matrix, transform_box};

pub(super) fn nested() -> Lrent {
    let mut l = populated([10; 16], "DRE");
    for (guid, name) in [
        (11, "Parent"),
        (12, "Moved_é"),
        (13, "Child"),
        (14, "Other"),
        (15, "Unrelated"),
    ] {
        let mut entity = populated([guid; 16], name).entities()[0].clone();
        entity.name = l.archive.intern(name);
        l.context_mut().unwrap().entities.push(entity);
    }
    let c = l.context_mut().unwrap();
    c.hierarchy = vec![(0, 1), (1, 2), (2, 3), (0, 4), (0, 5), (-1, -1)];
    let mut a = quat_matrix([0., 0.38268343, 0., 0.9238795], [100., 20., -30.]);
    for v in &mut a[..12] {
        *v *= 2.;
    }
    c.entities[1].local_matrix = a;
    c.entities[4].local_matrix = quat_matrix([0., -0.70710677, 0., 0.70710677], [-70., 40., 99.]);
    c.entities[2].local_matrix = quat_matrix([0., 0., 0., 1.], [5., 6., 7.]);
    c.entities[3].local_matrix = quat_matrix([0., 0., 0., 1.], [9., 3., -2.]);
    for i in [1, 2, 3, 4, 5] {
        let p = c.parent(i).unwrap();
        let parent_world = c.entities[p].world_matrix;
        let e = &mut c.entities[i];
        e.world_matrix = matrix_product(&e.local_matrix, &parent_world);
        e.local_box = [-1., -2., -3., 4., 5., 6.];
        e.world_box = transform_box(e.local_box, &e.world_matrix);
        e.world_sphere = box_sphere(e.world_box);
        e.geo_box = e.world_box;
        e.geo_sphere = e.world_sphere;
    }
    for (p, ch) in [(2, 3), (1, 2)] {
        c.entities[p].geo_box = box_union(c.entities[p].geo_box, c.entities[ch].geo_box);
        c.entities[p].geo_sphere = box_sphere(c.entities[p].geo_box);
    }
    c.update_root_bounds();
    l
}

fn target() -> Lrent {
    let mut l = populated([20; 16], "Destination");
    l.archive.intern("padding");
    let mut e = populated([21; 16], "NewParent").entities()[0].clone();
    e.name = l.archive.intern("NewParent");
    e.world_matrix = quat_matrix([0., 0.70710677, 0., 0.70710677], [80., -55., 200.]);
    e.local_matrix = e.world_matrix;
    l.context_mut().unwrap().entities.push(e);
    l.context_mut().unwrap().hierarchy = vec![(0, 1), (-1, -1)];
    l
}

pub(super) fn staged() -> Temp {
    let t = fixture(false);
    t.write(&format!("{BASE}/one.lrent"), &nested().write());
    t.write(&format!("{BASE}/two.lrent"), &target().write());
    t.write(
        &format!("{BASE}/w.wrldatasc"),
        b"[Sector.List]\na=true\nb=false\n",
    );
    t
}

fn assert_worlds(old: &Lrent, new: &Lrent, guids: &[[u8; 16]]) {
    for guid in guids {
        let a = old.entities().iter().find(|e| e.id.guid == *guid).unwrap();
        let b = new.entities().iter().find(|e| e.id.guid == *guid).unwrap();
        assert_eq!(a.world_matrix, b.world_matrix);
        assert_eq!(a.world_box, b.world_box);
        assert_eq!(a.local_box, b.local_box);
        assert_eq!(a.world_sphere, b.world_sphere);
        assert_eq!(a.id, b.id);
        assert_eq!(old.archive.str(a.name), new.archive.str(b.name));
    }
}

#[test]
fn nested_reparent_keeps_pose_payloads_and_authored_bounds_and_restores() {
    let t = staged();
    let original = read(&t, "one.lrent");
    let mut donor = Lrent::read(&original).unwrap();
    donor.context_mut().unwrap().entities[1].geo_box[0] -= 999.;
    t.write(&format!("{BASE}/one.lrent"), &donor.write());
    let (vfs, graph, refs) = open(&t);
    let edit = graph.reparent_entity("one", 2, 4).unwrap();
    let result = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let out = Lrent::read(&read(&t, "one.lrent")).unwrap();
    assert_eq!(out.context().unwrap().parent(2), Some(4));
    assert_eq!(out.context().unwrap().parent(3), Some(2));
    assert_worlds(&donor, &out, &[[12; 16], [13; 16]]);
    assert_eq!(donor.entities()[1].geo_box, out.entities()[1].geo_box);
    for i in [0, 1, 2, 3, 4, 5] {
        let mut expected = donor.entities()[i].clone();
        if i == 2 {
            expected.local_matrix = out.entities()[i].local_matrix;
        }
        expected.geo_box = out.entities()[i].geo_box;
        expected.geo_sphere = out.entities()[i].geo_sphere;
        assert_eq!(
            risen_formats::strs::resolved_entity(donor.strings(), &expected),
            risen_formats::strs::resolved_entity(out.strings(), &out.entities()[i])
        );
    }
    let recomposed = matrix_product(
        &out.entities()[2].local_matrix,
        &out.entities()[4].world_matrix,
    );
    for (a, b) in recomposed.iter().zip(out.entities()[2].world_matrix) {
        assert!((a - b).abs() < 0.001);
    }
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!(read(&t, "one.lrent"), donor.write());
}

#[test]
fn nested_transfer_remaps_strings_preserves_identity_incoming_refs_and_atomic_restore() {
    let t = staged();
    let mut incoming = populated([30; 16], "Incoming");
    dependency(&mut incoming, "eCEntityProxy", guid_ref([12; 16]));
    let name = incoming.archive.intern("Moved_é");
    dependency(
        &mut incoming,
        "eCEntityStringProxy",
        [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
    );
    t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
    let before = [read(&t, "one.lrent"), read(&t, "two.lrent")];
    let (vfs, graph, refs) = open(&t);
    let edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
    let result = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    assert_eq!(result.files.len(), 2);
    let from = Lrent::read(&read(&t, "one.lrent")).unwrap();
    let to = Lrent::read(&read(&t, "two.lrent")).unwrap();
    assert_eq!(from.entities().len(), 4);
    assert_eq!(to.entities().len(), 4);
    assert_eq!(from.context().unwrap().parent(2), Some(0)); // old index 4
    assert_eq!(to.context().unwrap().parent(2), Some(1));
    assert_eq!(to.context().unwrap().parent(3), Some(2));
    assert_worlds(&nested(), &to, &[[12; 16], [13; 16]]);
    assert_eq!(from.archive.strings, nested().archive.strings);
    for (i, old) in [2, 3].into_iter().enumerate() {
        let mut expected = nested().entities()[old].clone();
        if i == 0 {
            expected.local_matrix = to.entities()[2 + i].local_matrix;
        }
        assert_eq!(
            risen_formats::strs::resolved_entity(nested().strings(), &expected),
            risen_formats::strs::resolved_entity(to.strings(), &to.entities()[2 + i])
        );
    }
    let (_, _, after_refs) = open(&t);
    assert_eq!(
        after_refs
            .require(references::Key {
                namespace: references::Namespace::Entity,
                guid: [12; 16]
            })
            .unwrap()
            .document,
        format!("{BASE}/two.lrent")
    );
    assert_eq!(read(&t, "incoming.lrent"), incoming.write());
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!([read(&t, "one.lrent"), read(&t, "two.lrent")], before);
}

#[test]
fn invalid_hierarchies_poses_layouts_and_duplicate_guids_refuse_without_mutation() {
    for case in 0..11 {
        let mut a = nested();
        let mut b = target();
        match case {
            0 => {
                a.context_mut().unwrap().hierarchy.pop();
            }
            1 => a.context_mut().unwrap().hierarchy.insert(0, (0, 2)),
            2 => a.context_mut().unwrap().hierarchy[0] = (3, 1),
            3 => b.context_mut().unwrap().entities[1].world_matrix = [0.; 16],
            4 => b.context_mut().unwrap().entities[1].world_matrix[0] = f32::INFINITY,
            5 => b.context_mut().unwrap().entities[0].id.guid = [12; 16],
            6 => dependency(&mut a, "UnknownTransferType", vec![1, 2, 3]),
            7 => b.archive.strings.resize(65536, "padding".into()),
            8 => a.context_mut().unwrap().entities[2].name = StrRef(65535),
            9 => b.context_mut().unwrap().hierarchy[0] = (1, 1),
            _ => a.context_mut().unwrap().entities[3].world_matrix[12] += 10.,
        }
        if case == 6 {
            let ps = a.context_mut().unwrap().entities[0]
                .property_sets
                .pop()
                .unwrap();
            a.context_mut().unwrap().entities[2].property_sets.push(ps);
        }
        let before = (a.write(), b.write());
        assert!(a.transfer_subtree(2, &mut b, 1).is_err(), "case {case}");
        assert_eq!((a.write(), b.write()), before, "case {case}");
    }
    for (i, p) in [(0, 1), (2, 2), (2, 3), (2, 1), (2, 999), (999, 0)] {
        let mut a = nested();
        let before = a.write();
        assert!(a.reparent(i, p).is_err());
        assert_eq!(a.write(), before);
    }
}

#[test]
fn transferring_last_subtree_keeps_source_root_identity_and_finite_empty_bounds() {
    let mut source = nested();
    source.reparent(4, 1).unwrap();
    source.reparent(5, 1).unwrap();
    let root = source.entities()[0].id;
    let mut to = target();
    source.transfer_subtree(1, &mut to, 0).unwrap();
    assert_eq!(source.entities().len(), 1);
    assert_eq!(source.entities()[0].id, root);
    assert_eq!(
        source.entities()[0].geo_box,
        risen_formats::lrent::EMPTY_BOX
    );
    assert_eq!(source.entities()[0].geo_sphere, [-f32::MAX, 0., 0., 0.]);
    assert_eq!(source.context().unwrap().hierarchy, vec![(-1, -1)]);
    assert_eq!(
        Lrent::read(&source.write()).unwrap().write(),
        source.write()
    );
}

#[test]
fn relocation_checks_final_world_membership_and_changed_mounted_baselines() {
    for mode in 0..4 {
        let t = staged();
        if mode == 0 {
            t.write(&format!("{BASE}/w.wrldatasc"), b"[Sector.List]\na=true\n");
        }
        let (vfs, graph, refs) = open(&t);
        let edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
        if mode == 0 {
            assert!(edit.save(&vfs, &refs).is_err());
            continue;
        }
        let plan = edit.save(&vfs, &refs).unwrap();
        match mode {
            1 => t.write(
                &format!("{BASE}/two.lrent"),
                &populated([55; 16], "Stale").write(),
            ),
            2 => t.write(&format!("{BASE}/new.lrent"), &layer()),
            _ => t.write(
                "bin/mountlist_packed.ini",
                b"[Root]\nRootPath=..\nNoPhysical=true\n[Packed]\ndata/common/projects\n",
            ),
        };
        assert!(plan.apply().is_err());
        assert!(!t.0.join("risen-mods/backup").exists());
        assert_eq!(read(&t, "one.lrent"), nested().write());
    }
}

#[test]
fn transfer_and_reparent_compose_with_final_dependency_checks() {
    let t = staged();
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
    let next = edit
        .preview()
        .unwrap()
        .reparent_entity("two", 2, 0)
        .unwrap();
    edit.then(next).unwrap();
    edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let to = Lrent::read(&read(&t, "two.lrent")).unwrap();
    assert_eq!(to.context().unwrap().parent(2), Some(0));
    assert_worlds(&nested(), &to, &[[12; 16], [13; 16]]);
    let (vfs, graph, refs) = open(&t);
    let mut edit = graph.transfer_entity("two", 2, "one", 1).unwrap();
    let detach = edit.preview().unwrap().unregister_sector("w", "a").unwrap();
    edit.then(detach).unwrap();
    assert!(edit.save(&vfs, &refs).is_err());
}

#[test]
fn transfer_refuses_unresolved_dependencies_and_incoming_name_ambiguity() {
    for mode in 0..3 {
        let t = staged();
        let mut source = nested();
        if mode == 0 {
            dependency(&mut source, "eCEntityProxy", guid_ref([99; 16]));
        }
        if mode == 1 {
            dependency(&mut source, "UnknownReference", vec![0; 16]);
        }
        if mode == 2 {
            t.write(
                &format!("{BASE}/duplicate.lrent"),
                &populated([45; 16], "Moved_é").write(),
            );
            let mut incoming = populated([46; 16], "Incoming");
            let name = incoming.archive.intern("Moved_é");
            dependency(
                &mut incoming,
                "eCEntityStringProxy",
                [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
            );
            t.write(&format!("{BASE}/incoming.lrent"), &incoming.write());
        }
        t.write(&format!("{BASE}/one.lrent"), &source.write());
        let (vfs, graph, refs) = open(&t);
        let edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
        assert!(edit.save(&vfs, &refs).is_err(), "mode {mode}");
        assert!(!t.0.join("risen-mods/backup").exists());
    }
}

#[test]
fn archived_transfer_keeps_both_overrides_until_transaction_restore() {
    for name in ["one.lrent", "two.lrent"] {
        let t = staged();
        let original = read(&t, name);
        let other_name = if name == "one.lrent" {
            "two.lrent"
        } else {
            "one.lrent"
        };
        let other = read(&t, other_name);
        std::fs::remove_file(t.0.join(format!("{BASE}/{name}"))).unwrap();
        let packed = pak(name, &original);
        let archive = t.write("data/common/projects.pak", &packed);
        let (vfs, graph, refs) = open(&t);
        let report = graph
            .transfer_entity("one", 2, "two", 1)
            .unwrap()
            .save(&vfs, &refs)
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(report.files.len(), 2);
        assert!(t.0.join(format!("{BASE}/{name}")).exists());
        let fresh = GameVfs::open(&t.0).unwrap();
        let graph = references::Index::from_vfs(&fresh, BASE).unwrap();
        assert!(graph.duplicates().next().is_none());
        assert_eq!(std::fs::read(&archive).unwrap(), packed);
        transactions::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
        assert!(!t.0.join(format!("{BASE}/{name}")).exists());
        assert_eq!(read(&t, other_name), other);
        let fresh = GameVfs::open(&t.0).unwrap();
        assert_eq!(
            fresh.read(fresh.find(BASE, name).unwrap()).unwrap(),
            original
        );
        assert_eq!(std::fs::read(&archive).unwrap(), packed);
    }
}

#[test]
fn unrelated_authored_geometry_and_descendant_local_poses_remain_exact() {
    let mut from = nested();
    from.context_mut().unwrap().entities[5].geo_box = [0.; 6];
    from.context_mut().unwrap().entities[5].geo_sphere = [123.; 4];
    let unrelated = from.entities()[5].clone();
    let strings = from.archive.strings.clone();
    let expected = risen_formats::strs::resolved_entity(&strings, &unrelated);
    let mut reparented = from.clone();
    reparented.reparent(2, 4).unwrap();
    assert_eq!(
        risen_formats::strs::resolved_entity(&strings, &reparented.entities()[5]),
        expected
    );
    let mut to = target();
    from.transfer_subtree(2, &mut to, 1).unwrap();
    assert_eq!(
        risen_formats::strs::resolved_entity(&strings, &from.entities()[3]),
        expected
    );
    assert_eq!(
        to.entities()[3].local_matrix,
        nested().entities()[3].local_matrix
    );
    assert_eq!(to.entities()[3].geo_box, nested().entities()[3].geo_box);
}

fn level_set(l: &mut Lrent, entity: usize, class: &str, data: Vec<u8>) {
    let class = l.archive.intern(class);
    l.context_mut().unwrap().entities[entity]
        .property_sets
        .push(EntityPropertySet {
            unknown: 12,
            magic: 0xDEADC0DE,
            object: object(class.0, ClassData::Raw(data), vec![]),
        });
}

/// eCVegetation_PS v3: two type names, one eCVegetation_Mesh accessor, an empty v1 grid.
fn vegetation(l: &mut Lrent, tail: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(3);
    w.u8(1);
    w.u32(2);
    for name in ["Tree_A", "Bush_é"] {
        w.u16(1);
        w.u16(l.archive.intern(name).0);
    }
    w.u32(16);
    w.u32(1);
    w.u16(1);
    w.u8(1);
    w.bytes(&[1, 0, 1]);
    w.u16(l.archive.intern("eCVegetation_Mesh").0);
    w.bytes(&[0; 7]);
    let mesh = l.archive.intern("Tree_A._xmsh").0;
    w.u32(22);
    w.u16(201);
    w.u32(0);
    w.u16(3);
    w.bytes(&[0; 12]);
    w.u16(mesh);
    w.u16(1);
    w.bytes(&[0; 20]);
    w.u32(0);
    w.bytes(tail);
    w.buf
}

/// eCPortalRoom_PS v4 without BSP; one v3 portal to `guid`.
fn portal_room(guid: [u8; 16]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(4);
    w.bytes(&[0; 24]);
    w.u8(0);
    w.u32(4);
    w.u8(1);
    w.u32(1);
    w.u16(3);
    w.bytes(&[0; 60]);
    w.bytes(&guid_ref(guid));
    w.bytes(&[0; 28]);
    w.buf
}

fn raw(l: &Lrent, entity: usize) -> Vec<u8> {
    match &l.entities()[entity].property_sets.last().unwrap().object.body.as_ref().unwrap().data {
        ClassData::Raw(d) => d.clone(),
        _ => panic!("not raw class data"),
    }
}

#[test]
fn transfers_carry_reviewed_level_classes_but_copies_still_refuse() {
    use risen_formats::strs::{resolved_entity, resolved_transfer_entity};
    let t = staged();
    let mut one = nested();
    let data = vegetation(&mut one, &[]);
    level_set(&mut one, 2, "eCVegetation_PS", data);
    level_set(&mut one, 3, "eCPortalRoom_PS", portal_room([14; 16]));
    t.write(&format!("{BASE}/one.lrent"), &one.write());
    for i in [2, 3] {
        assert!(!resolved_entity(one.strings(), &one.entities()[i]).2.is_empty());
    }
    assert!(target().import(&one, &[1]).is_err());
    let before = [read(&t, "one.lrent"), read(&t, "two.lrent")];
    let (vfs, graph, refs) = open(&t);
    assert!(refs.gaps().is_empty());
    let edit = graph.transfer_entity("one", 2, "two", 1).unwrap();
    let result = edit.save(&vfs, &refs).unwrap().apply().unwrap();
    let to = Lrent::read(&read(&t, "two.lrent")).unwrap();
    assert_worlds(&one, &to, &[[12; 16], [13; 16]]);
    for (k, old) in [2, 3].into_iter().enumerate() {
        let mut expected = one.entities()[old].clone();
        if k == 0 {
            expected.local_matrix = to.entities()[2].local_matrix;
        }
        let resolved = resolved_transfer_entity(one.strings(), &expected);
        assert!(resolved.2.is_empty());
        assert!(resolved.1.contains(&"Bush_é".to_string()) || k == 1);
        assert_eq!(resolved, resolved_transfer_entity(to.strings(), &to.entities()[2 + k]));
    }
    // The destination table differs, so the vegetation indices really were rewritten.
    assert_ne!(raw(&one, 2), raw(&to, 2));
    assert_eq!(raw(&one, 3), raw(&to, 3));
    let (_, _, after) = open(&t);
    assert!(after.references().iter().any(|r| {
        r.source.document == format!("{BASE}/two.lrent") && r.target.guid == [14; 16]
    }));
    transactions::restore_documents(result.backup.as_ref().unwrap(), false).unwrap();
    assert_eq!([read(&t, "one.lrent"), read(&t, "two.lrent")], before);

    // An unconsumed tail or a level class outside the reviewed list still refuses.
    for case in 0..2 {
        let mut a = nested();
        if case == 0 {
            let data = vegetation(&mut a, &[0]);
            level_set(&mut a, 2, "eCVegetation_PS", data);
        } else {
            level_set(&mut a, 2, "eCLightStreaks_PS", vec![1, 0, 0, 0, 0, 0]);
        }
        let mut b = target();
        let unchanged = (a.write(), b.write());
        assert!(a.transfer_subtree(2, &mut b, 1).is_err(), "case {case}");
        assert_eq!((a.write(), b.write()), unchanged);
    }
}