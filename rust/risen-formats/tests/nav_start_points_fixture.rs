//! Opt-in retail fixture for the SP_Start template shared by two worlds.
use risen_formats::{
    archive::Archive,
    bounds::object_bounds,
    document::{Plan, Target},
    lrent::{Creator, Lrent},
    props::PropertyObject,
    references::{Index, Key, Namespace},
    registry::{self, FileKind, Resolution},
    tple::Tple,
    vfs::GameVfs,
    xnav::Grid,
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const NAVIGATION: &str = "data/compiled/navigation";
const TEMPLATE: &str = "data/common/templates/navigation/startpoints/sp_start.tple";
const CLASSES: [&str; 2] = ["gCAIHelper_Label_PS", "gCAIHelper_FreePoint_PS"];

const WORLDS: [World; 2] = [
    World {
        name: "World",
        layer: "data/common/projects/world/_system/_startpoints.lrent",
        filename: "_StartPoints.lrent",
        indices: &[3, 20, 21, 22, 23, 24],
    },
    World {
        name: "Testlevel",
        layer: "data/common/projects/testlevel/_system/testlevel_sys_startpoints.lrent",
        filename: "Testlevel_Sys_StartPoints.lrent",
        indices: &[1, 2, 3, 4],
    },
];

struct World {
    name: &'static str,
    layer: &'static str,
    filename: &'static str,
    indices: &'static [usize],
}

#[test]
#[ignore = "uses the mounted SP_Start fixture and may install a verified three-file pair"]
fn sp_start_three_files_for_retail_load() {
    let vfs = GameVfs::open(PathBuf::from(std::env::var_os("RISEN_LABEL_GAME").unwrap())).unwrap();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let install = std::env::var("RISEN_LABEL_INSTALL").as_deref() == Ok("1");
    let registry = registry::Index::from_vfs(&vfs).unwrap();
    assert!(registry.gaps().is_empty());
    let references = Index::from_vfs(&vfs, PROJECTS).unwrap();
    let entry = vfs.find(TEMPLATES, TEMPLATE).unwrap();
    let template_before = vfs.read(entry).unwrap();
    let mut template = Tple::read(&template_before).unwrap();
    let creator = &template.entities[1];
    let creator_id = creator.id;
    assert_eq!(creator_id.text(), "{3F28490F-D145-406D-A543-DBE7C3FD0198}");
    assert_eq!(creator_id.extra, 0);
    assert!(creator.ref_template.is_none());
    assert_eq!(creator.set_classes(template.strings()), CLASSES);
    check_bounds(
        &creator.sets[0].object,
        &creator.sets[1].object,
        template.strings(),
    );
    references.verify_template(TEMPLATE, &template).unwrap();
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator_id.guid,
    };
    let node = references.require(creator_key).unwrap();
    assert_eq!((node.document.as_str(), node.entity), (TEMPLATE, 1));
    assert!(references.incoming_names(creator_key).next().is_none());
    assert!(
        !references
            .gaps()
            .iter()
            .any(|gap| gap.possible_guid == Some(creator_id.guid))
    );
    let expected_edges: BTreeSet<_> = WORLDS
        .iter()
        .flat_map(|world| world.indices.iter().map(|&index| (world.layer, index)))
        .collect();
    let edges: Vec<_> = references
        .incoming(creator_key)
        .map(|edge| {
            let index = edge.source.entity.unwrap();
            assert_eq!(edge.source.field, format!("entities[{index}]/creator"));
            assert_eq!(edge.extra, 0);
            (edge.source.document.as_str(), index)
        })
        .collect();
    assert_eq!(edges.len(), expected_edges.len());
    assert_eq!(edges.into_iter().collect::<BTreeSet<_>>(), expected_edges);

    let mut worlds = BTreeMap::new();
    for world in registry.files().filter(|node| node.kind == FileKind::World) {
        let view = registry.world_view(&world.path).unwrap();
        for sector in view
            .sectors
            .iter()
            .filter(|sector| sector.selected_by_world)
        {
            for layer in &sector.layers {
                for expected in &WORLDS {
                    match &layer.resolution {
                        Resolution::Unique(path) if path == expected.layer => {
                            assert!(worlds.insert(expected.layer, world.path.as_str()).is_none());
                        }
                        Resolution::Ambiguous(paths) => {
                            assert!(!paths.iter().any(|path| path == expected.layer))
                        }
                        _ => (),
                    }
                }
            }
        }
    }
    assert_eq!(
        worlds[LAYER_FOR_WORLD],
        "data/common/projects/world/world.wrl"
    );
    assert_eq!(
        worlds[WORLDS[1].layer],
        "data/common/projects/testlevel/testlevel.wrl"
    );

    let label = template.entities[1].sets.remove(0);
    let template_after = template.write();
    assert_eq!(template_before.len() - template_after.len(), 39);
    assert_eq!(Tple::read(&template_after).unwrap().write(), template_after);
    template.entities[1].sets.insert(0, label);
    assert_eq!(template.write(), template_before);
    let mut plan = validate_plan(
        &vfs,
        entry,
        &template_before,
        template_after,
        &stage.join("SP_Start.tple"),
        install,
    );
    let mut caches = Vec::new();
    for world in &WORLDS {
        let entry = vfs.find(PROJECTS, world.layer).unwrap();
        let before = vfs.read(entry).unwrap();
        let mut layer = Lrent::read(&before).unwrap();
        references.verify_layer(world.layer, &layer).unwrap();
        let cache_path = format!("compiled_navigation_{}.xnav", world.name);
        let cache = vfs
            .read(vfs.find(NAVIGATION, &cache_path).unwrap())
            .unwrap();
        let archive = Archive::read(&cache).unwrap();
        let paths = Grid::read(&archive)
            .unwrap()
            .geometry()
            .unwrap()
            .zone_topology()
            .unwrap()
            .circle_clusters()
            .unwrap()
            .path_topology()
            .unwrap();
        let bindings = paths.interaction_bindings().unwrap();
        let helpers = bindings.helper_test_results().unwrap();
        let mut groups = BTreeMap::<String, Vec<serde_json::Value>>::from([
            ("SP_Start".to_owned(), Vec::new()),
            ("SP_EnterBeach".to_owned(), Vec::new()),
            ("SP_EnterHarbour".to_owned(), Vec::new()),
        ]);
        let mut owners = Vec::new();
        let mut old_labels = Vec::new();
        for &index in world.indices {
            let entity = &layer.entities()[index];
            assert_eq!(entity.set_classes(layer.strings()), CLASSES);
            check_bounds(
                &entity.property_sets[0].object,
                &entity.property_sets[1].object,
                layer.strings(),
            );
            assert!(
                matches!(&entity.creator, Creator::Proxy(proxy) if proxy.id == Some(creator_id))
            );
            let key = Key {
                namespace: Namespace::Entity,
                guid: entity.id.guid,
            };
            let node = references.require(key).unwrap();
            assert_eq!((node.document.as_str(), node.entity), (world.layer, index));
            assert!(references.incoming(key).next().is_none());
            assert!(references.incoming_names(key).next().is_none());
            assert!(
                !references
                    .gaps()
                    .iter()
                    .any(|gap| gap.possible_guid == Some(entity.id.guid))
            );
            let points: Vec<_> = helpers
                .free_points()
                .iter()
                .filter(|point| point.entity.id.is_some_and(|id| id.guid == entity.id.guid))
                .collect();
            let [point] = points.as_slice() else {
                panic!("expected one cached FreePoint at {index}");
            };
            assert_eq!(point.entity.id, Some(entity.id));
            assert!(point.class.is_some());
            assert!(
                !bindings
                    .bindings()
                    .iter()
                    .any(|row| row.interaction.id == Some(entity.id))
            );
            let name = layer.strings()[entity.name.0 as usize].clone();
            let id = json!({"guid": entity.id.text(), "metadata": entity.id.extra});
            if let Some(group) = groups.get_mut(&name) {
                group.push(id.clone());
            }
            owners.push(
                json!({"name": name, "owner": id, "stored": point.nav_test_result,
                "pose": entity.world_matrix.map(f32::to_bits)}),
            );
            old_labels.push(
                layer.context_mut().unwrap().entities[index]
                    .property_sets
                    .remove(0),
            );
        }
        let after = layer.write();
        assert_eq!(before.len() - after.len(), 33 * world.indices.len());
        assert_eq!(Lrent::read(&after).unwrap().write(), after);
        for (&index, label) in world.indices.iter().zip(old_labels) {
            layer.context_mut().unwrap().entities[index]
                .property_sets
                .insert(0, label);
        }
        assert_eq!(layer.write(), before);
        plan.merge(validate_plan(
            &vfs,
            entry,
            &before,
            after,
            &stage.join(world.filename),
            install,
        ))
        .unwrap();
        let receipt = json!({"world": world.name, "owners": owners, "name_groups": groups,
            "cache_sha256": format!("{:x}", Sha256::digest(&cache))});
        let expected = stage.join(format!("expected-{}.json", world.name));
        if install {
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&fs::read(expected).unwrap()).unwrap(),
                receipt
            );
        } else {
            fs::create_dir_all(&stage).unwrap();
            fs::write(expected, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
        }
        caches.push((cache_path, cache));
    }
    let fresh = GameVfs::open(&vfs.root).unwrap();
    registry.verify_vfs(&fresh).unwrap();
    references.verify_vfs(&fresh).unwrap();
    for (path, expected) in caches {
        assert_eq!(
            fresh.read(fresh.find(NAVIGATION, &path).unwrap()).unwrap(),
            expected
        );
    }
    let saved = plan.apply().unwrap();
    assert_eq!(saved.files.len(), 3);
    println!("LABEL_BACKUP={}", saved.backup.unwrap().display());
}

fn check_bounds(label: &PropertyObject, point: &PropertyObject, strings: &[String]) {
    let load = |_: &str, _: &str| Err("unexpected external start-point boundary resource".into());
    let before = object_bounds(&[label, point], strings, load).unwrap();
    let after = object_bounds(&[point], strings, load).unwrap();
    assert!(!before.approximate && !after.approximate);
    assert_eq!(
        before.local_box.map(f32::to_bits),
        after.local_box.map(f32::to_bits)
    );
}

const LAYER_FOR_WORLD: &str = WORLDS[0].layer;

fn validate_plan(
    vfs: &GameVfs,
    entry: &risen_formats::vfs::VfsEntry,
    before: &[u8],
    after: Vec<u8>,
    output: &std::path::Path,
    install: bool,
) -> Plan {
    if install {
        assert_eq!(fs::read(output).unwrap(), after);
    }
    let plan = Target::mounted(vfs, entry, before)
        .unwrap()
        .plan(after, (!install).then_some(output))
        .unwrap();
    assert_eq!(plan.is_installed(), install);
    plan
}
