use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    document::{self, Target},
    lrent::{Creator, EntityPropertySet, EntityProxy, new_guid},
    project::restore_documents,
    property_sets::{clock::save_tests as fixture, collider, navigation::tests::stock_fixture},
    value::ArrayElement,
    xnav::{SIGNATURE, ZoneCostPlan, plan_zone_cost, write_count, write_set_proxy},
};
use std::fs;

const SOURCE: &str = "data/common/projects/World/SysDyn_Test.lrent";
const CACHE: &str = "data/compiled/navigation/compiled_navigation_World.xnav";
const SECTOR: &str = "data/common/projects/World/SysDyn_Test.sec";
const TEMPLATE: &str = "data/common/templates/Path.tple";

pub(crate) fn cache(path: PropertyId, zone: PropertyId, weight: f32) -> Vec<u8> {
    cache_weights(path, zone, [10.; 2], weight)
}

fn cache_weights(
    path: PropertyId,
    zone: PropertyId,
    zone_weights: [f32; 2],
    weight: f32,
) -> Vec<u8> {
    let path = EntityProxy {
        version: 1,
        id: Some(path),
    };
    let zone = EntityProxy {
        version: 1,
        id: Some(zone),
    };
    let mut w = Writer::default();
    w.bytes(SIGNATURE.as_bytes());
    w.u32(6);
    w.u32(0);
    w.bytes(&[0x21; 8]);
    for count in [1, 1, 0, 0, 0, 0] {
        w.u32(count);
    }
    for _ in 0..3 {
        write_count(&mut w, 1);
    }
    zone.write(&mut w);
    write_count(&mut w, 1);
    path.write(&mut w);
    w.f32s(&[0., 100., 0., 100., 100., 100.]);
    // Geometry has five empty arrays.
    for _ in 0..5 {
        write_count(&mut w, 0);
    }
    write_count(&mut w, 1);
    w.u32(0);
    write_count(&mut w, 1);
    write_set_proxy(&mut w, Some(StrRef(0)), &zone);
    w.u32(0);
    // Three empty zone lists and an empty circle-cluster array.
    for _ in 0..4 {
        write_count(&mut w, 0);
    }
    write_count(&mut w, 1);
    w.u32(0);
    write_count(&mut w, 1);
    write_set_proxy(&mut w, Some(StrRef(1)), &path);
    w.u32(1);
    w.f32s(&[0.; 9]);
    w.f32s(&[10., 0., 0., 0., 0., 0., 0., 0., 0.]);
    // Interaction bindings and both helper arrays are empty.
    for _ in 0..3 {
        write_count(&mut w, 0);
    }
    write_count(&mut w, 2);
    for (index, proxy) in [zone.clone(), path.clone()].iter().enumerate() {
        write_set_proxy(&mut w, Some(StrRef(index as u16)), proxy);
        w.u8(index as u8);
        write_count(&mut w, 2);
        w.u32(0);
        w.u32(1);
    }
    write_count(&mut w, 2);
    for position in [10., 20.] {
        w.f32s(&[position, 0., 0.]);
        write_set_proxy(&mut w, Some(StrRef(0)), &zone);
        write_set_proxy(&mut w, Some(StrRef(1)), &path);
    }
    write_count(&mut w, 2);
    for (other, zone_weight) in [1, 0].into_iter().zip(zone_weights) {
        write_count(&mut w, 2);
        for (through, cost) in [(false, zone_weight), (true, weight)] {
            w.f32(cost);
            w.u8(u8::from(through));
            w.bytes(&[0xff, 0xce, 0]);
            w.u32(other);
        }
    }
    Archive {
        version: 1,
        table_version: 1,
        strings: vec!["gCNavZone_PS".into(), CLASS.into()],
        body: w.buf,
    }
    .write()
}

struct Fixture {
    game: fixture::ReferenceGame,
    original: Lrent,
    cache_before: Vec<u8>,
}

impl Fixture {
    fn new() -> Self {
        let mut l = fixture::owner(&[]);
        let zone = l.entities()[3].id;
        let mut path_object = stock_fixture(&mut l.archive.strings, CLASS);
        let zone_object = stock_fixture(&mut l.archive.strings, "gCNavZone_PS");
        let ai_zone = stock_fixture(&mut l.archive.strings, "gCAIZone_PS");
        let edits = [
            (
                "Point",
                Value::Array(
                    [[0.; 3], [10., 0., 0.]]
                        .into_iter()
                        .map(|v| ArrayElement::new(Value::Vector3(v)))
                        .collect(),
                ),
            ),
            ("CostFactor", Value::Float(1.)),
            ("ZoneAEntityProxy", Value::EntityProxy(Some(zone))),
            ("ZoneBEntityProxy", Value::EntityProxy(Some(zone))),
            ("ZoneAIntersectionCenter", Value::Vector3([0.; 3])),
            ("ZoneBIntersectionCenter", Value::Vector3([10., 0., 0.])),
        ];
        for (name, value) in edits {
            let property = path_object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .iter_mut()
                .find(|p| l.archive.str(p.name) == name)
                .unwrap();
            property
                .set_typed(&mut l.archive.strings, &value, None)
                .unwrap();
        }
        for (at, object) in [(1, path_object), (3, zone_object)] {
            l.context_mut().unwrap().entities[at].property_sets = vec![EntityPropertySet {
                unknown: object.body.as_ref().unwrap().class_version,
                object,
                magic: 0xDEADC0DE,
            }];
        }
        l.context_mut().unwrap().entities[3].property_sets.insert(
            0,
            EntityPropertySet {
                unknown: ai_zone.body.as_ref().unwrap().class_version,
                object: ai_zone,
                magic: 0xDEADC0DE,
            },
        );
        set_field(&mut l, 3, 1, "CostFactor", Value::Float(1.));
        let mut creator = collider::fixtures::template(&l);
        for entity in &mut creator.entities {
            entity.id.guid = new_guid();
        }
        l.context_mut().unwrap().entities[1].creator = Creator::Proxy(EntityProxy {
            version: 1,
            id: Some(creator.entities[1].id),
        });
        l.context_mut().unwrap().entities[3].creator = Creator::Proxy(EntityProxy {
            version: 1,
            id: Some(creator.entities[1].id),
        });
        let game = fixture::setup(&l);
        fixture::write(&game, TEMPLATE, &creator.write());
        fixture::write(&game, "bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/navigation\n");
        let cache_before = cache(l.entities()[1].id, zone, 10.);
        fixture::write(&game, CACHE, &cache_before);
        Self {
            game,
            original: l,
            cache_before,
        }
    }

    fn plan(&self, factor: f32, stage: Option<&Path>) -> Result<Option<PathCostPlan>> {
        let vfs = GameVfs::open(&self.game.0)?;
        plan_path_cost(&vfs, SOURCE, 1, factor, stage)
    }

    fn plan_zone(&self, factor: f32, stage: Option<&Path>) -> Result<Option<ZoneCostPlan>> {
        let vfs = GameVfs::open(&self.game.0)?;
        plan_zone_cost(&vfs, SOURCE, 3, factor, stage)
    }

    fn verify_original(&self) {
        assert_eq!(
            fs::read(self.game.0.join(SOURCE)).unwrap(),
            self.original.write()
        );
        assert_eq!(
            fs::read(self.game.0.join(CACHE)).unwrap(),
            self.cache_before
        );
    }
}

fn set_field(layer: &mut Lrent, entity: usize, set: usize, name: &str, value: Value) {
    let mut strings = layer.strings().to_vec();
    let object = &mut layer.context_mut().unwrap().entities[entity].property_sets[set].object;
    let at = field(object, &strings, name).unwrap();
    object.body.as_mut().unwrap().props.list[at]
        .set_typed(&mut strings, &value, None)
        .unwrap();
    assert_eq!(strings, layer.strings());
}

#[test]
fn zone_cost_pair_changes_only_zone_weights_and_restores() {
    let test = Fixture::new();
    let root = &test.game.0;
    let stage = root.join("risen-mods/build/zone");
    assert!(test.plan_zone(1., Some(&stage)).unwrap().is_none());
    for (out, factor) in [(Some(stage.as_path()), 10.), (None, 100.)] {
        let plan = test.plan_zone(factor, out).unwrap().unwrap();
        assert_eq!(plan.is_installed(), out.is_none());
        let mut expected = test.original.clone();
        set_field(&mut expected, 3, 1, "CostFactor", Value::Float(factor));
        let expected_cache = cache_weights(
            test.original.entities()[1].id,
            test.original.entities()[3].id,
            [10. * factor; 2],
            10.,
        );
        let report = plan.apply().unwrap();
        assert_eq!(report.files.len(), 2);
        assert_eq!(fs::read(&report.files[0].path).unwrap(), expected.write());
        assert_eq!(fs::read(&report.files[1].path).unwrap(), expected_cache);
        if out.is_some() {
            test.verify_original();
        } else {
            assert!(test.plan_zone(factor, None).unwrap().is_none());
        }
        restore_documents(&report.backup.unwrap(), false).unwrap();
        if out.is_some() {
            assert!(report.files.iter().all(|file| !file.path.exists()));
        }
        test.verify_original();
    }
}

#[test]
fn zone_cost_pair_refuses_stale_baseline_and_transition_inputs_before_writing() {
    let test = Fixture::new();
    let root = &test.game.0;
    let stage = root.join("risen-mods/build/zone");
    assert!(test.plan_zone(3., Some(&stage)).is_err());
    let plan = test.plan_zone(10., Some(&stage)).unwrap().unwrap();
    let mut layer = test.original.clone();
    set_field(
        &mut layer,
        1,
        0,
        "ZoneBIntersectionCenter",
        Value::Vector3([20., 0., 0.]),
    );
    fixture::write(&test.game, SOURCE, &layer.write());
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("mounted reference baseline changed")
    );
    let error = test.plan_zone(10., None).err().unwrap().to_string();
    assert!(
        error.contains("transition endpoint ID or position"),
        "{error}"
    );
    fixture::write(&test.game, SOURCE, &test.original.write());
    let plan = test.plan_zone(10., None).unwrap().unwrap();
    let wrong_cache = cache_weights(
        test.original.entities()[1].id,
        test.original.entities()[3].id,
        [10., 11.],
        10.,
    );
    fixture::write(&test.game, CACHE, &wrong_cache);
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("mounted navigation cache changed")
    );
    let error = test.plan_zone(10., None).err().unwrap().to_string();
    assert!(error.contains("reciprocal baseline"), "{error}");
    assert_eq!(fs::read(root.join(CACHE)).unwrap(), wrong_cache);
    assert_eq!(fs::read(root.join(SOURCE)).unwrap(), test.original.write());
    assert!(!stage.exists());
    assert!(!root.join("risen-mods/backup").exists());

    let mut incomplete = Archive::read(&test.cache_before).unwrap();
    // The final row has two 12-byte edges. Mark its zone edge as a path edge.
    let reverse_zone_flag = incomplete.body.len() - 2 * 12 + 4;
    incomplete.body[reverse_zone_flag] = 1;
    fixture::write(&test.game, CACHE, &incomplete.write());
    let error = test.plan_zone(10., None).err().unwrap().to_string();
    assert!(error.contains("every distinct node pair"), "{error}");
    fixture::write(&test.game, CACHE, &test.cache_before);

    let plan = test.plan_zone(10., Some(&stage)).unwrap().unwrap();
    let cache_output = plan.files()[1].path.clone();
    let layer_output = plan.files()[0].path.clone();
    fs::create_dir_all(&stage).unwrap();
    fs::write(&cache_output, b"later stage output").unwrap();
    assert!(plan.apply().is_err());
    assert_eq!(fs::read(&cache_output).unwrap(), b"later stage output");
    assert!(!layer_output.exists());
    test.verify_original();
}

#[cfg(windows)]
#[test]
fn zone_cost_pair_rolls_back_when_either_target_cannot_be_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    let test = Fixture::new();
    for source in [SOURCE, CACHE] {
        let plan = test.plan_zone(10., None).unwrap().unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(test.game.0.join(source))
            .unwrap();
        let error = plan.apply().unwrap_err().to_string();
        assert!(error.contains("rollback failures: []"), "{error}");
        test.verify_original();
        drop(locked);
    }
}

#[test]
#[ignore = "uses the locally mounted Risen archives"]
fn zone_cost_pair_stock_stages_and_restores_in_both_worlds() {
    let game = std::env::var_os("RISEN_PATH_COST_GAME").expect("set RISEN_PATH_COST_GAME");
    let vfs = GameVfs::open(game).unwrap();
    let temp = fixture::ReferenceGame::new();
    for (world, source, index) in [
        (
            "Testlevel",
            "data/common/projects/Testlevel/_Dyn/Testlevel_Nav.lrent",
            7,
        ),
        (
            "World",
            "data/common/projects/World/Cities/Monastery/Monastery_Nav.lrent",
            1,
        ),
    ] {
        let cache = cache_path(world);
        let layer = vfs.read(vfs.find(PROJECTS, source).unwrap()).unwrap();
        let cached = vfs.read(vfs.find(NAVIGATION, &cache).unwrap()).unwrap();
        let plan = plan_zone_cost(&vfs, source, index, 10., Some(&temp.0.join(world)))
            .unwrap()
            .unwrap();
        let report = plan.apply().unwrap();
        assert_eq!(report.files.len(), 2);
        let mut reopened = Lrent::read(&fs::read(&report.files[0].path).unwrap()).unwrap();
        let before = Lrent::read(&layer).unwrap();
        let set = before.entities()[index]
            .property_sets
            .iter()
            .position(|set| set.object.class(before.strings()) == "gCNavZone_PS")
            .unwrap();
        let field_at = field(
            &before.entities()[index].property_sets[set].object,
            before.strings(),
            "CostFactor",
        )
        .unwrap();
        let old = before.entities()[index].property_sets[set]
            .object
            .body
            .as_ref()
            .unwrap()
            .props
            .list[field_at]
            .typed(before.strings())
            .unwrap();
        assert_eq!(
            reopened.entities()[index].property_sets[set]
                .object
                .body
                .as_ref()
                .unwrap()
                .props
                .list[field_at]
                .typed(reopened.strings())
                .unwrap(),
            Value::Float(10.),
        );
        set_field(&mut reopened, index, set, "CostFactor", old);
        assert_eq!(reopened.write(), layer);
        let original_archive = Archive::read(&cached).unwrap();
        let original = complete(&original_archive).unwrap();
        let mut archive = Archive::read(&fs::read(&report.files[1].path).unwrap()).unwrap();
        let changed = complete(&archive).unwrap();
        let zone = before.entities()[index].id;
        let mut reverse = std::collections::BTreeMap::new();
        for (row, edges) in original.graph.adjacency().iter().enumerate() {
            for (slot, edge) in edges.iter().enumerate() {
                let after = &changed.graph.adjacency()[row][slot];
                let from = &original.graph.nodes()[row];
                let to = &original.graph.nodes()[edge.target as usize];
                if !edge.through_path && from.zone.id == Some(zone) && to.zone.id == Some(zone) {
                    assert_eq!(
                        after.cost.to_bits(),
                        (distance(from.position, to.position) * 10.).to_bits()
                    );
                    reverse.insert((row, slot), edge.cost);
                } else {
                    assert_eq!(after.cost.to_bits(), edge.cost.to_bits());
                }
            }
        }
        let members = original
            .graph
            .nodes()
            .iter()
            .filter(|node| node.zone.id == Some(zone))
            .count();
        assert!(members >= 2);
        assert_eq!(reverse.len(), members * (members - 1));
        eprintln!(
            "{world}: {members} transitions, {} reciprocal weight fields",
            reverse.len()
        );
        let restored_graph = changed.graph.with_costs(&reverse);
        archive.body.truncate(original.graph_offset);
        archive.body.extend(restored_graph);
        assert_eq!(archive.write(), cached);
        restore_documents(&report.backup.unwrap(), false).unwrap();
        assert!(report.files.iter().all(|file| !file.path.exists()));
        let fresh = GameVfs::open(&vfs.root).unwrap();
        assert_eq!(
            fresh.read(fresh.find(PROJECTS, source).unwrap()).unwrap(),
            layer
        );
        assert_eq!(
            fresh.read(fresh.find(NAVIGATION, &cache).unwrap()).unwrap(),
            cached
        );
    }
}

#[test]
fn path_cost_pair_stages_saves_and_restores_with_one_backup() {
    let test = Fixture::new();
    let root = &test.game.0;
    let stage = root.join("risen-mods/build/path");
    assert!(test.plan(1., Some(&stage)).unwrap().is_none());
    for out in [Some(stage.as_path()), None] {
        let planned = test.plan(3.5, out).unwrap().unwrap();
        assert_eq!(planned.is_installed(), out.is_none());
        let files: Vec<_> = planned
            .files()
            .iter()
            .map(|change| (change.path.clone(), change.after.clone().unwrap()))
            .collect();
        assert_eq!(files.len(), 2);
        assert_eq!(
            files[1].1,
            cache(
                test.original.entities()[1].id,
                test.original.entities()[3].id,
                35.
            )
        );
        let l = Lrent::read(&files[0].1).unwrap();
        let mut reversed = l.clone();
        let mut strings = reversed.strings().to_vec();
        let property = reversed.context_mut().unwrap().entities[1].property_sets[0]
            .object
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .iter_mut()
            .find(|p| strings[p.name.0 as usize] == "CostFactor")
            .unwrap();
        assert_eq!(property.typed(&strings).unwrap(), Value::Float(3.5));
        property
            .set_typed(&mut strings, &Value::Float(1.), None)
            .unwrap();
        assert_eq!(reversed.write(), test.original.write());
        let result = planned.apply().unwrap();
        for (path, after) in &files {
            assert_eq!(&fs::read(path).unwrap(), after);
        }
        if out.is_some() {
            test.verify_original();
        }
        let backup = result.backup.unwrap();
        if out.is_none() {
            let later = cache(
                test.original.entities()[1].id,
                test.original.entities()[3].id,
                100.,
            );
            fs::write(&files[1].0, &later).unwrap();
            assert!(restore_documents(&backup, false).is_err());
            assert_eq!(fs::read(&files[0].0).unwrap(), files[0].1);
            assert_eq!(fs::read(&files[1].0).unwrap(), later);
            fs::write(&files[1].0, &files[1].1).unwrap();
        }
        restore_documents(&backup, false).unwrap();
        if out.is_some() {
            assert!(files.iter().all(|(path, _)| !path.exists()));
        }
        test.verify_original();
    }
}

#[test]
fn path_cost_pair_refuses_mismatched_inputs_and_stale_dependencies() {
    let test = Fixture::new();
    let root = &test.game.0;
    let stage = root.join("risen-mods/build/path");
    assert!(
        test.plan(2., None)
            .err()
            .unwrap()
            .to_string()
            .contains("must be one")
    );
    let cache_path = root.join(CACHE);
    assert!(
        document::Plan::write(root, &cache_path, None, test.cache_before.clone(), false)
            .err()
            .unwrap()
            .to_string()
            .contains("guarded layer and cache")
    );
    let vfs = GameVfs::open(root).unwrap();
    let mounted = vfs.find(NAVIGATION, CACHE).unwrap();
    assert!(
        Target::mounted(&vfs, mounted, &test.cache_before)
            .unwrap()
            .plan(test.cache_before.clone(), None)
            .is_err()
    );
    let plan = test.plan(3., Some(&stage)).unwrap().unwrap();
    let different_cache = cache(
        test.original.entities()[1].id,
        test.original.entities()[3].id,
        11.,
    );
    fs::write(&cache_path, &different_cache).unwrap();
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("mounted navigation cache changed")
    );
    assert!(
        test.plan(3., None)
            .err()
            .unwrap()
            .to_string()
            .contains("reciprocal edge")
    );
    fs::write(&cache_path, &test.cache_before).unwrap();
    let mut moved = test.original.clone();
    let mut strings = moved.strings().to_vec();
    let property = moved.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "ZoneBIntersectionCenter")
        .unwrap();
    property
        .set_typed(&mut strings, &Value::Vector3([20., 0., 0.]), None)
        .unwrap();
    fixture::write(&test.game, SOURCE, &moved.write());
    assert!(
        test.plan(3., None)
            .err()
            .unwrap()
            .to_string()
            .contains("endpoint IDs or positions")
    );
    fixture::write(&test.game, SOURCE, &test.original.write());
    let plan = test.plan(3., Some(&stage)).unwrap().unwrap();
    let mut template = crate::tple::Tple::read(&fs::read(root.join(TEMPLATE)).unwrap()).unwrap();
    template.entities[1].data_changed += 1;
    fixture::write(&test.game, TEMPLATE, &template.write());
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("mounted reference baseline changed")
    );
    let plan = test.plan(3., Some(&stage)).unwrap().unwrap();
    fixture::write(&test.game, SECTOR, &fixture::sector(&[]));
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("registry baseline changed")
    );
    assert!(!stage.exists());
    assert!(!root.join("risen-mods/backup").exists());
    test.verify_original();
}

#[cfg(windows)]
#[test]
fn path_cost_pair_rolls_back_when_either_target_cannot_be_replaced() {
    use std::os::windows::fs::OpenOptionsExt;
    let test = Fixture::new();
    let root = &test.game.0;
    for source in [SOURCE, CACHE] {
        let plan = test.plan(10., None).unwrap().unwrap();
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(root.join(source))
            .unwrap();
        let error = plan.apply().unwrap_err().to_string();
        assert!(error.contains("rollback failures: []"), "{error}");
        test.verify_original();
        drop(locked);
    }
    let plan = test.plan(10., None).unwrap().unwrap();
    let saved = plan.apply().unwrap();
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    test.verify_original();
}

#[test]
#[ignore = "uses the locally mounted Risen archives"]
fn path_cost_pair_stock_archives_round_trip_and_testlevel_stages() {
    let game = std::env::var_os("RISEN_PATH_COST_GAME").expect("set RISEN_PATH_COST_GAME");
    let vfs = GameVfs::open(game).unwrap();
    let scope = "data/compiled/navigation";
    let originals: Vec<_> = vfs
        .files(scope, ".xnav")
        .map(|entry| {
            let bytes = vfs.read(entry).unwrap();
            crate::xnav::validate_complete(&bytes).unwrap();
            (entry.path.clone(), bytes)
        })
        .collect();
    assert_eq!(originals.len(), 2);
    let source = "data/common/projects/Testlevel/_Dyn/Testlevel_MainRoom_Interacts.lrent";
    let layer = vfs.read(vfs.find(PROJECTS, source).unwrap()).unwrap();
    let temp = fixture::ReferenceGame::new();
    let stage = temp.0.join("staged");
    let planned = plan_path_cost(&vfs, source, 74, 3., Some(&stage))
        .unwrap()
        .unwrap();
    let result = planned.apply().unwrap();
    assert_eq!(result.files.len(), 2);
    assert!(
        result
            .files
            .iter()
            .all(|file| fs::read(&file.path).unwrap() == *file.after.as_ref().unwrap())
    );
    restore_documents(&result.backup.unwrap(), false).unwrap();
    assert!(result.files.iter().all(|file| !file.path.exists()));
    let fresh = GameVfs::open(&vfs.root).unwrap();
    assert_eq!(
        fresh.read(fresh.find(PROJECTS, source).unwrap()).unwrap(),
        layer
    );
    for (path, bytes) in originals {
        assert_eq!(
            fresh.read(fresh.find(scope, &path).unwrap()).unwrap(),
            bytes
        );
    }
}
