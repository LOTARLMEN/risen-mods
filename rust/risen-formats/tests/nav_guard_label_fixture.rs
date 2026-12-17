//! Prepare audited Label family edits for stock and edited retail loads.
use risen_formats::{
    archive::Archive,
    bounds::object_bounds,
    document::{Plan, Target},
    lrent::{Creator, Lrent, PropertyId},
    property_sets::map,
    props::PropertyObject,
    references::{Index, Key, Namespace},
    registry::{self, FileKind, Resolution},
    tple::Tple,
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const NAVIGATION: &str = "data/compiled/navigation";
const WORLDS: [&str; 2] = ["World", "Testlevel"];

#[test]
#[ignore = "uses the mounted Hlp_Guard audit and stages or installs the reviewed nine-file fixture"]
fn hlp_guard_for_retail_load() {
    prepare_fixture(
        "data/common/templates/navigation/ai_helpers/hlp_guard.tple",
        &["gCAIHelper_Label_PS", "gCAIHelper_FreePoint_PS"],
        [19, 1],
        8,
        9,
    );
}

#[test]
#[ignore = "uses the mounted Hlp_Story audit and stages or installs the reviewed 29-file fixture"]
fn hlp_story_for_retail_load() {
    prepare_fixture(
        "data/common/templates/navigation/ai_helpers/hlp_story.tple",
        &[
            "gCAIHelper_Label_PS",
            "gCAIHelper_FreePoint_PS",
            map::INFO_CLASS,
        ],
        [163, 6],
        28,
        0,
    );
}

fn prepare_fixture(
    template_path: &str,
    classes: &[&str],
    world_counts: [usize; 2],
    layer_count: usize,
    guard_count: usize,
) {
    let vfs = GameVfs::open(PathBuf::from(std::env::var_os("RISEN_LABEL_GAME").unwrap())).unwrap();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let audit: Json = serde_json::from_slice(
        &fs::read(PathBuf::from(
            std::env::var_os("RISEN_LABEL_AUDIT").unwrap(),
        ))
        .unwrap(),
    )
    .unwrap();
    let install = std::env::var("RISEN_LABEL_INSTALL").as_deref() == Ok("1");
    let total = world_counts.iter().sum::<usize>();
    let template_owner = format!("{template_path}#1");
    let family = &audit["label_presence"]["removal_families"][&template_owner];
    assert_eq!(family["unchanged_bounds"], total + 1);
    let empty = serde_json::Map::new();
    let bindings = family["guard_points"].as_object().unwrap_or(&empty);
    assert_eq!(bindings.len(), guard_count);
    let markers = family["map_markers"].as_object();
    assert_eq!(markers.is_some(), classes.contains(&map::INFO_CLASS));
    if let Some(markers) = markers {
        assert_eq!(markers.len(), total + 1);
    }
    let quests = &audit["label_presence"]["story_quests"];
    if markers.is_some() {
        check_quests(&vfs, quests);
    }
    let mut layers = BTreeMap::<&str, Vec<usize>>::new();
    for location in family["owners"][classes.join(",")].as_array().unwrap() {
        let (path, entity) = location.as_str().unwrap().rsplit_once('#').unwrap();
        if path != template_path {
            layers
                .entry(path)
                .or_default()
                .push(entity.parse().unwrap());
        } else {
            assert_eq!(entity, "1");
        }
    }
    assert_eq!(layers.len(), layer_count);
    assert_eq!(layers.values().map(Vec::len).sum::<usize>(), total);

    let references = Index::from_vfs(&vfs, PROJECTS).unwrap();
    let registry = registry::Index::from_vfs(&vfs).unwrap();
    let selected = selected_layers(&registry);
    let template_entry = vfs.find(TEMPLATES, template_path).unwrap();
    let before = vfs.read(template_entry).unwrap();
    let mut template = Tple::read(&before).unwrap();
    references
        .verify_template(template_path, &template)
        .unwrap();
    let creator = &template.entities[1];
    let creator_id = creator.id;
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator_id.guid,
    };
    let root = references.require(creator_key).unwrap();
    assert_eq!((root.document.as_str(), root.entity), (template_path, 1));
    assert!(creator.ref_template.is_none());
    assert_eq!(creator.set_classes(template.strings()), classes);
    check_peers(
        creator.sets.iter().map(|set| &set.object).collect(),
        template.strings(),
        markers.map(|markers| &markers[&template_owner]),
    );
    let expected_links: BTreeSet<_> = layers
        .iter()
        .flat_map(|(&path, ids)| ids.iter().map(move |&i| (path, i)))
        .collect();
    let creator_links: Vec<_> = references
        .incoming(creator_key)
        .map(|link| {
            assert_eq!(link.target, creator_key);
            assert_eq!(link.extra, creator_id.extra);
            let index = link.source.entity.unwrap();
            assert_eq!(link.source.field, format!("entities[{index}]/creator"));
            (link.source.document.as_str(), index)
        })
        .collect();
    assert_eq!(creator_links.len(), expected_links.len());
    assert_eq!(
        creator_links.into_iter().collect::<BTreeSet<_>>(),
        expected_links
    );
    assert!(references.incoming_names(creator_key).next().is_none());

    let label = template.entities[1].sets.remove(0);
    let after = template.write();
    assert_eq!(before.len() - after.len(), 39);
    assert_eq!(Tple::read(&after).unwrap().write(), after);
    template.entities[1].sets.insert(0, label);
    assert_eq!(template.write(), before);
    let mut files = Vec::new();
    let mut plan = document_plan(
        &vfs,
        template_entry,
        &before,
        after,
        &stage,
        install,
        &mut files,
    );

    let caches = WORLDS.map(|world| Cache::read(&vfs, world));
    let mut observed = BTreeMap::new();
    let mut owner_ids = BTreeSet::from([creator_id.guid]);
    let mut receipts = BTreeMap::<&str, Vec<Json>>::new();
    for (path, mut indices) in layers {
        indices.sort_unstable();
        let worlds = &selected[path];
        let [world] = worlds.as_slice() else {
            panic!("expected one selected world for {path}")
        };
        let cache = caches
            .iter()
            .find(|cache| cache.world_path == *world)
            .unwrap();
        let entry = vfs.find(PROJECTS, path).unwrap();
        let before = vfs.read(entry).unwrap();
        let mut layer = Lrent::read(&before).unwrap();
        references.verify_layer(path, &layer).unwrap();
        let mut labels = Vec::new();
        for &index in &indices {
            let entity = &layer.entities()[index];
            let id = entity.id;
            assert!(owner_ids.insert(id.guid));
            assert!(
                matches!(&entity.creator, Creator::Proxy(proxy) if proxy.id == Some(creator_id))
            );
            assert_eq!(entity.set_classes(layer.strings()), classes);
            let location = format!("{path}#{index}");
            let marker = markers.map(|markers| &markers[&location]);
            check_peers(
                entity.property_sets.iter().map(|set| &set.object).collect(),
                layer.strings(),
                marker,
            );
            let key = Key {
                namespace: Namespace::Entity,
                guid: id.guid,
            };
            let owner = references.require(key).unwrap();
            assert_eq!((owner.document.as_str(), owner.entity), (path, index));
            assert!(references.incoming_names(key).next().is_none());
            let pose = entity.world_matrix.map(f32::to_bits);
            if let Some(marker) = marker {
                assert_eq!(marker["guid"], id.text());
                assert_eq!(marker["metadata"], id.extra);
                assert_eq!(marker["world_pose"], json!(pose));
                assert_eq!(marker["name"], owner.name);
                assert!(
                    marker["selected_name_matches"][world]
                        .as_array()
                        .unwrap()
                        .contains(&json!(location))
                );
            }
            for link in references.incoming(key) {
                assert_eq!((link.target, link.extra), (key, id.extra));
                let npc_index = link.source.entity.unwrap();
                let location = format!("{}#{npc_index}", link.source.document);
                let expected = &bindings[&location];
                assert!(
                    link.source.field.contains("/gCNPC_PS/")
                        && link.source.field.ends_with(":GuardPoint")
                );
                assert_eq!(expected["target"], format!("{path}#{index}"));
                assert_eq!(expected["target_guid"], id.text());
                assert_eq!(expected["target_metadata"], id.extra);
                assert_eq!(expected["target_pose"], json!(pose));
                check_npc(
                    &vfs,
                    &references,
                    &selected,
                    &link.source.document,
                    npc_index,
                    id,
                    expected,
                );
                assert!(observed.insert(location, expected.clone()).is_none());
            }
            assert!(!cache.interactions.contains(&id.guid));
            let &(cached_id, stored) = cache.points.get(&id.guid).expect("cached FreePoint");
            assert_eq!(cached_id, id);
            let mut receipt = json!({
                "guid": id.text(), "metadata": id.extra, "name": owner.name, "pose": pose, "stored": stored,
            });
            if marker.is_some() {
                receipt["location"] = json!(location);
            }
            receipts.entry(cache.world).or_default().push(receipt);
            labels.push(
                layer.context_mut().unwrap().entities[index]
                    .property_sets
                    .remove(0),
            );
        }
        let after = layer.write();
        assert_eq!(before.len() - after.len(), indices.len() * 33);
        assert_eq!(Lrent::read(&after).unwrap().write(), after);
        for (index, label) in indices.into_iter().zip(labels) {
            layer.context_mut().unwrap().entities[index]
                .property_sets
                .insert(0, label);
        }
        assert_eq!(layer.write(), before);
        plan.merge(document_plan(
            &vfs, entry, &before, after, &stage, install, &mut files,
        ))
        .unwrap();
    }
    assert_eq!(observed.len(), bindings.len());
    for (world, count) in WORLDS.into_iter().zip(world_counts) {
        assert_eq!(receipts[world].len(), count);
    }
    assert!(
        !references
            .gaps()
            .iter()
            .any(|gap| gap.possible_guid.is_some_and(|id| owner_ids.contains(&id)))
    );

    let cache_digests: BTreeMap<_, _> = caches
        .iter()
        .map(|cache| (cache.world, &cache.digest))
        .collect();
    let mut receipt = json!({"files": files, "owners": receipts, "guard_points": observed, "caches": cache_digests});
    if let Some(markers) = markers {
        receipt["map_markers"] = json!(markers);
        receipt["story_quests"] = quests.clone();
    }
    let receipt_path = stage.join("expected.json");
    if install {
        assert_eq!(
            serde_json::from_slice::<Json>(&fs::read(&receipt_path).unwrap()).unwrap(),
            receipt
        );
    }
    let fresh = GameVfs::open(&vfs.root).unwrap();
    assert!(!install || !fresh.no_physical);
    references.verify_vfs(&fresh).unwrap();
    registry.verify_vfs(&fresh).unwrap();
    for cache in &caches {
        assert_eq!(cache.digest, digest(&cache_bytes(&fresh, cache.world)));
    }
    if markers.is_some() {
        check_quests(&fresh, quests);
    }
    let saved = plan.apply().unwrap();
    println!("LABEL_BACKUP={}", saved.backup.unwrap().display());
    assert_eq!(saved.files.len(), layer_count + 1);
    if !install {
        fs::write(receipt_path, serde_json::to_vec_pretty(&receipt).unwrap()).unwrap();
    }
}

fn selected_layers(registry: &registry::Index) -> BTreeMap<String, Vec<String>> {
    assert!(registry.gaps().is_empty());
    let mut selected = BTreeMap::<_, Vec<_>>::new();
    for file in registry.files().filter(|file| file.kind == FileKind::World) {
        let view = registry.world_view(&file.path).unwrap();
        for sector in view
            .sectors
            .iter()
            .filter(|sector| sector.selected_by_world)
        {
            for layer in &sector.layers {
                if let Resolution::Unique(layer) = &layer.resolution {
                    selected
                        .entry(layer.clone())
                        .or_default()
                        .push(view.world.clone());
                }
            }
        }
    }
    selected
}

fn check_npc(
    vfs: &GameVfs,
    refs: &Index,
    selected: &BTreeMap<String, Vec<String>>,
    path: &str,
    index: usize,
    target: PropertyId,
    expected: &Json,
) {
    let layer = Lrent::read(&vfs.read(vfs.find(PROJECTS, path).unwrap()).unwrap()).unwrap();
    refs.verify_layer(path, &layer).unwrap();
    let entity = &layer.entities()[index];
    let name = &layer.strings()[entity.name.0 as usize];
    assert_eq!(expected["npc"], *name);
    assert_eq!(expected["npc_guid"], entity.id.text());
    assert_eq!(expected["npc_metadata"], entity.id.extra);
    let mut npc = entity
        .property_sets
        .iter()
        .filter(|set| set.object.class(layer.strings()) == "gCNPC_PS");
    assert_eq!(
        npc.next()
            .unwrap()
            .object
            .typed(layer.strings(), "GuardPoint")
            .unwrap(),
        Value::EntityProxy(Some(target))
    );
    assert!(npc.next().is_none());
    assert_eq!(&expected["worlds"], &json!(selected[path]));
}

struct Cache {
    world: &'static str,
    world_path: String,
    digest: String,
    points: BTreeMap<[u8; 16], (PropertyId, u32)>,
    interactions: BTreeSet<[u8; 16]>,
}

impl Cache {
    fn read(vfs: &GameVfs, world: &'static str) -> Self {
        let bytes = cache_bytes(vfs, world);
        let archive = Archive::read(&bytes).unwrap();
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
        let mut points = BTreeMap::new();
        for helper in helpers.free_points() {
            if let Some(id) = helper.entity.id {
                assert!(
                    points
                        .insert(id.guid, (id, helper.nav_test_result))
                        .is_none()
                );
            }
        }
        Self {
            world,
            world_path: format!("{PROJECTS}/{world}/{world}.wrl").to_ascii_lowercase(),
            digest: digest(&bytes),
            points,
            interactions: bindings
                .bindings()
                .iter()
                .filter_map(|row| row.interaction.id.map(|id| id.guid))
                .collect(),
        }
    }
}

fn cache_bytes(vfs: &GameVfs, world: &str) -> Vec<u8> {
    let name = format!("compiled_navigation_{world}.xnav");
    vfs.read(vfs.find(NAVIGATION, &name).unwrap()).unwrap()
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn check_quests(vfs: &GameVfs, quests: &Json) {
    let entry = vfs
        .find("data/compiled/library", "compiled_quests.bin")
        .unwrap();
    assert_eq!(quests["sha256"], digest(&vfs.read(entry).unwrap()));
}

fn check_peers(sets: Vec<&PropertyObject>, strings: &[String], marker: Option<&Json>) {
    let load = |_: &str, _: &str| Err("unexpected external Label boundary resource".into());
    let before = object_bounds(&sets, strings, load).unwrap();
    let after = object_bounds(&sets[1..], strings, load).unwrap();
    assert!(!before.approximate && !after.approximate);
    assert_eq!(
        before.local_box.map(f32::to_bits),
        after.local_box.map(f32::to_bits)
    );
    if let Some(marker) = marker {
        let info = map::check_map_info_schema(sets[2], strings).unwrap();
        assert_eq!(marker["map_image"], info.map_image);
        assert_eq!(marker["tool_tip"], info.tool_tip);
        assert_eq!(marker["calc_rotation"], info.calc_rotation);
    }
}

fn document_plan(
    vfs: &GameVfs,
    entry: &risen_formats::vfs::VfsEntry,
    before: &[u8],
    after: Vec<u8>,
    stage: &Path,
    install: bool,
    files: &mut Vec<Json>,
) -> Plan {
    let filename = Path::new(&entry.path)
        .file_name()
        .unwrap()
        .to_str()
        .unwrap();
    let output = stage.join(filename);
    if install {
        assert_eq!(fs::read(&output).unwrap(), after);
    }
    files.push(json!({"path": entry.path, "filename": filename, "stock": digest(before), "edited": digest(&after)}));
    let plan = Target::mounted(vfs, entry, before)
        .unwrap()
        .plan(after, (!install).then_some(output.as_path()))
        .unwrap();
    assert_eq!(plan.is_installed(), install);
    plan
}
