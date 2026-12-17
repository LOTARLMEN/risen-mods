//! Start-point Label save regressions and opt-in retail fixture installer.
use risen_formats::{
    archive::Archive,
    bin_io::Writer,
    lrent::{Creator, Lrent, new_guid},
    project::restore_documents,
    property_sets::navigation::{
        plan_hlp_guard_label_addition, plan_hlp_guard_label_removal, plan_hlp_story_label_addition,
        plan_hlp_story_label_removal, plan_sp_don_label_addition, plan_sp_don_label_removal,
        plan_sp_harbour_label_addition, plan_sp_harbour_label_removal,
        plan_sp_monastery_label_addition, plan_sp_monastery_label_removal,
        plan_sp_start_label_addition, plan_sp_start_label_removal,
        plan_start_point_label_group_addition, plan_start_point_label_group_removal,
    },
    props::format_guid,
    registry,
    tple::Tple,
    value::Value,
    vfs::GameVfs,
    xnav::{Grid, SIGNATURE},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const NAVIGATION: &str = "data/compiled/navigation";
const LAYER: &str = "data/common/projects/world/_system/_startpoints.lrent";
const TEMPLATE: &str = "data/common/templates/navigation/startpoints/sp_monastery.tple";
const HARBOUR_TEMPLATE: &str = "data/common/templates/navigation/startpoints/sp_harbour.tple";
const DON_TEMPLATE: &str = "data/common/templates/navigation/startpoints/sp_don.tple";
const CACHE: &str = "data/compiled/navigation/compiled_navigation_world.xnav";
const LAYER_PAK: &str = "data/common/projects.pak";
const TEMPLATE_PAK: &str = "data/common/templates.pak";
const START_TEMPLATE: &str = "data/common/templates/navigation/startpoints/sp_start.tple";
const TESTLEVEL_LAYER: &str =
    "data/common/projects/testlevel/_system/testlevel_sys_startpoints.lrent";
const TESTLEVEL_CACHE: &str = "data/compiled/navigation/compiled_navigation_testlevel.xnav";
const SP_START_FILES: [(&str, &str, &str, &str, &str); 3] = [
    (
        PROJECTS,
        LAYER,
        "_StartPoints.lrent",
        LAYER_PAK,
        "world\\_system\\_StartPoints.lrent",
    ),
    (
        PROJECTS,
        TESTLEVEL_LAYER,
        "Testlevel_Sys_StartPoints.lrent",
        "data/common/projects.p00",
        "testlevel\\_system\\Testlevel_Sys_StartPoints.lrent",
    ),
    (
        TEMPLATES,
        START_TEMPLATE,
        "SP_Start.tple",
        TEMPLATE_PAK,
        "navigation\\startpoints\\SP_Start.tple",
    ),
];

fn stock_game() -> GameVfs {
    GameVfs::open(PathBuf::from(std::env::var_os("RISEN_LABEL_GAME").unwrap())).unwrap()
}

fn bytes(vfs: &GameVfs, scope: &str, path: &str) -> Vec<u8> {
    vfs.read(vfs.find(scope, path).unwrap()).unwrap()
}

#[test]
#[ignore = "uses the stock SP_Monastery fixture; set RISEN_LABEL_INSTALL only with Risen closed"]
fn sp_monastery_pair_for_retail_load() {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let install = std::env::var("RISEN_LABEL_INSTALL").as_deref() == Ok("1");
    let plan = plan_sp_monastery_label_removal(&vfs, (!install).then_some(&stage))
        .unwrap_or_else(|error| panic!("could not plan SP_Monastery removal: {error}"));
    assert_eq!(plan.is_installed(), install);
    let [layer, template] = plan.files() else {
        panic!("expected one layer and one template")
    };
    let layer_after = layer.after.clone().unwrap();
    let template_after = template.after.clone().unwrap();
    let layer_before = bytes(&vfs, PROJECTS, LAYER);
    let template_before = bytes(&vfs, TEMPLATES, TEMPLATE);
    assert_eq!(layer_before.len() - layer_after.len(), 33);
    assert_eq!(template_before.len() - template_after.len(), 39);
    let verified_pair = std::env::var_os("RISEN_LABEL_VERIFIED_PAIR").map(PathBuf::from);
    if let Some(reference) = verified_pair
        .as_deref()
        .or(install.then_some(stage.as_path()))
    {
        assert_eq!(
            fs::read(reference.join("_StartPoints.lrent")).unwrap(),
            layer_after
        );
        assert_eq!(
            fs::read(reference.join("SP_Monastery.tple")).unwrap(),
            template_after
        );
    }
    let saved = plan.apply().unwrap();
    if let Some(backup) = saved.backup {
        println!("LABEL_BACKUP={}", backup.display());
    }
    if !install {
        assert_eq!(
            fs::read(stage.join("_StartPoints.lrent")).unwrap(),
            layer_after
        );
        assert_eq!(
            fs::read(stage.join("SP_Monastery.tple")).unwrap(),
            template_after
        );
        let fresh = GameVfs::open(&vfs.root).unwrap();
        assert_eq!(bytes(&fresh, PROJECTS, LAYER), layer_before);
        assert_eq!(bytes(&fresh, TEMPLATES, TEMPLATE), template_before);
        let layer = Lrent::read(&layer_before).unwrap();
        let owner = &layer.entities()[4];
        let cache = bytes(&fresh, NAVIGATION, CACHE);
        let expected = json!({"guid": owner.id.text(), "metadata": owner.id.extra,
            "pose": owner.world_matrix.map(f32::to_bits), "stored": 0,
            "cache_sha256": format!("{:x}", Sha256::digest(cache))});
        fs::write(
            stage.join("expected.json"),
            serde_json::to_vec_pretty(&expected).unwrap(),
        )
        .unwrap();
    }
}

#[test]
#[ignore = "uses the stock SP_Harbour fixture; set RISEN_LABEL_INSTALL only with Risen closed"]
fn sp_harbour_pair_for_retail_load() {
    check_start_point_pair(RetailLabelFixture::Harbour);
}

#[test]
#[ignore = "uses the stock SP_Don fixture; set RISEN_LABEL_INSTALL only with Risen closed"]
fn sp_don_pair_for_retail_load() {
    check_start_point_pair(RetailLabelFixture::Don);
}

#[test]
#[ignore = "uses three previously verified Label edits; set RISEN_LABEL_INSTALL only with Risen closed"]
fn start_point_label_group_for_retail_load() {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let evidence = stage.parent().unwrap();
    let install = std::env::var("RISEN_LABEL_INSTALL").as_deref() == Ok("1");
    let layer_entry = vfs.find(PROJECTS, LAYER).unwrap();
    let layer_before = vfs.read(layer_entry).unwrap();
    let cache = bytes(&vfs, NAVIGATION, CACHE);
    assert_eq!(
        format!("{:x}", Sha256::digest(&layer_before)),
        "5e08804fefa7f2393c4ca8a95b65de1e41cad7261d1fac88979e7cfb091d9ef3"
    );
    let mut combined = Lrent::read(&layer_before).unwrap();
    let mut template_outputs = Vec::new();
    let mut expected = Vec::new();
    let mut all_indices = Vec::new();
    let families = [
        ("monastery", TEMPLATE, "SP_Monastery.tple", &[4][..]),
        ("harbour", HARBOUR_TEMPLATE, "SP_Harbour.tple", &[1, 19][..]),
        (
            "don",
            DON_TEMPLATE,
            "SP_Don.tple",
            &[2, 5, 11, 12, 13, 14, 15, 16, 17, 18][..],
        ),
    ];
    for (name, path, filename, indices) in families {
        let reference = evidence.join(format!("step4-label-{name}-stage"));
        let receipt: serde_json::Value =
            serde_json::from_slice(&fs::read(reference.join("expected.json")).unwrap()).unwrap();
        assert_eq!(
            receipt["cache_sha256"],
            format!("{:x}", Sha256::digest(&cache))
        );
        if let Some(owners) = receipt["owners"].as_array() {
            expected.extend(owners.iter().cloned());
        } else {
            let mut owner = receipt;
            owner["name"] = json!("SP_Monastery");
            expected.push(owner);
        }
        let mut individual = Lrent::read(&layer_before).unwrap();
        for &index in indices {
            assert!(!all_indices.contains(&index));
            all_indices.push(index);
            individual.context_mut().unwrap().entities[index]
                .property_sets
                .remove(0);
            combined.context_mut().unwrap().entities[index]
                .property_sets
                .remove(0);
        }
        assert_eq!(
            individual.write(),
            fs::read(reference.join("_StartPoints.lrent")).unwrap()
        );
        let entry = vfs.find(TEMPLATES, path).unwrap();
        let before = vfs.read(entry).unwrap();
        let mut template = Tple::read(&before).unwrap();
        assert_eq!(
            template.entities[1].set_classes(template.strings()),
            ["gCAIHelper_Label_PS", "gCAIHelper_FreePoint_PS"]
        );
        template.entities[1].sets.remove(0);
        let after = template.write();
        assert_eq!(after, fs::read(reference.join(filename)).unwrap());
        template_outputs.push((filename, after));
    }
    assert_eq!(all_indices.len(), 13);
    assert_eq!(expected.len(), 13);
    let layer_after = combined.write();
    assert_eq!(layer_before.len() - layer_after.len(), 429);
    assert_eq!(Lrent::read(&layer_after).unwrap().write(), layer_after);
    let outputs: Vec<_> = std::iter::once(("_StartPoints.lrent", layer_after))
        .chain(template_outputs)
        .collect();
    let verified = std::env::var_os("RISEN_LABEL_VERIFIED_PAIR").map(PathBuf::from);
    if let Some(reference) = verified.as_deref().or(install.then_some(stage.as_path())) {
        for (filename, after) in &outputs {
            assert_eq!(fs::read(reference.join(filename)).unwrap(), *after);
        }
    }
    let plan =
        plan_start_point_label_group_removal(&vfs, (!install).then_some(stage.as_path())).unwrap();
    assert_eq!(plan.is_installed(), install);
    assert_eq!(plan.files().len(), 4);
    for ((_, expected), file) in outputs.iter().zip(plan.files()) {
        assert_eq!(file.after.as_deref(), Some(expected.as_slice()));
    }
    let fresh = GameVfs::open(&vfs.root).unwrap();
    assert_eq!(bytes(&fresh, NAVIGATION, CACHE), cache);
    let report = plan.apply().unwrap();
    assert_eq!(report.files.len(), 4);
    println!("LABEL_BACKUP={}", report.backup.unwrap().display());
    if !install {
        for (filename, after) in &outputs {
            assert_eq!(fs::read(stage.join(filename)).unwrap(), *after);
        }
        fs::write(
            stage.join("expected.json"),
            serde_json::to_vec_pretty(&json!({"owners": expected})).unwrap(),
        )
        .unwrap();
    }
}

#[test]
#[ignore = "uses mounted stock source documents to build an isolated test installation"]
fn start_point_label_group_restores_every_document() {
    let source = stock_game();
    let fixture = Fixture::world(&source, TEMPLATE);
    let open = || GameVfs::open(&fixture.0).unwrap();
    let files = [
        (
            PROJECTS,
            LAYER,
            "_StartPoints.lrent",
            LAYER_PAK,
            "world\\_system\\_StartPoints.lrent",
        ),
        (
            TEMPLATES,
            TEMPLATE,
            "SP_Monastery.tple",
            TEMPLATE_PAK,
            "navigation\\startpoints\\SP_Monastery.tple",
        ),
        (
            TEMPLATES,
            HARBOUR_TEMPLATE,
            "SP_Harbour.tple",
            "data/common/templates.p00",
            "navigation\\startpoints\\SP_Harbour.tple",
        ),
        (
            TEMPLATES,
            DON_TEMPLATE,
            "SP_Don.tple",
            "data/common/templates.p01",
            "navigation\\startpoints\\SP_Don.tple",
        ),
    ];
    let stock: Vec<_> = files
        .iter()
        .map(|&(scope, path, _, _, _)| bytes(&source, scope, path))
        .collect();
    let mut packed = Vec::new();
    for (&(_, path, _, pak, name), original) in files.iter().zip(&stock) {
        fixture.write(path, original);
        let archive = stored_pak(name, original);
        fixture.write(pak, &archive);
        packed.push(archive);
    }
    let mounted = || {
        let vfs = open();
        files
            .iter()
            .map(|&(scope, path, _, _, _)| bytes(&vfs, scope, path))
            .collect::<Vec<_>>()
    };
    let removed = plan_start_point_label_group_removal(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(removed.files.len(), 4);
    let edited = mounted();
    for (index, (original, output)) in stock.iter().zip(&edited).enumerate() {
        assert_eq!(
            original.len() - output.len(),
            if index == 0 { 429 } else { 39 }
        );
    }
    let stage = fixture.0.join("risen-mods/staged-group-addition");
    let pending = plan_start_point_label_group_addition(&open(), Some(&stage)).unwrap();
    let (_, _, _, last_pak, last_name) = files[3];
    let mut changed = stock[3].clone();
    changed[0] ^= 1;
    fixture.write(last_pak, &stored_pak(last_name, &changed));
    let error = pending.apply().unwrap_err();
    assert!(
        error.to_string().contains("stock SP_Don template donor"),
        "{error}"
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), edited);
    fixture.write(last_pak, &packed[3]);

    let added = plan_start_point_label_group_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 4);
    for (&(_, _, filename, _, _), original) in files.iter().zip(&stock) {
        assert_eq!(fs::read(stage.join(filename)).unwrap(), *original);
    }
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert!(
        files
            .iter()
            .all(|&(_, _, filename, _, _)| !stage.join(filename).exists())
    );
    assert_eq!(mounted(), edited);

    let added = plan_start_point_label_group_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 4);
    assert_eq!(mounted(), stock);
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), edited);
    restore_documents(&removed.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), stock);
    for (&(_, _, _, path, _), archive) in files.iter().zip(packed) {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), archive);
    }
    assert_eq!(
        bytes(&open(), NAVIGATION, CACHE),
        bytes(&source, NAVIGATION, CACHE)
    );
}

#[test]
#[ignore = "uses mounted stock source documents to build an isolated test installation"]
fn sp_don_label_round_trips_all_ten_owners() {
    let source = stock_game();
    let fixture = Fixture::world(&source, DON_TEMPLATE);
    let open = || GameVfs::open(&fixture.0).unwrap();
    let layer = bytes(&source, PROJECTS, LAYER);
    let template = bytes(&source, TEMPLATES, DON_TEMPLATE);
    let cache = bytes(&source, NAVIGATION, CACHE);
    fixture.write(
        LAYER_PAK,
        &stored_pak("world\\_system\\_StartPoints.lrent", &layer),
    );
    fixture.write(
        TEMPLATE_PAK,
        &stored_pak("navigation\\startpoints\\SP_Don.tple", &template),
    );
    let originals = || {
        assert_eq!(bytes(&open(), PROJECTS, LAYER), layer);
        assert_eq!(bytes(&open(), TEMPLATES, DON_TEMPLATE), template);
    };

    let mut extra = Lrent::read(&layer).unwrap();
    let entities = &mut extra.context_mut().unwrap().entities;
    let mut owner = entities[18].clone();
    owner.id.guid = new_guid();
    entities.clear();
    entities.push(owner);
    let extra_layer = "data/common/projects/world/_system/extra_don_owner.lrent";
    let pending = plan_sp_don_label_removal(&open(), None).unwrap();
    fixture.write(extra_layer, &extra.write());
    let error = plan_sp_don_label_removal(&open(), None)
        .err()
        .expect("the eleventh SP_Don creator link was accepted");
    assert!(
        error
            .to_string()
            .contains("expected 10 creator links, found 11"),
        "{error}"
    );
    let error = pending.apply().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("project registry document set changed"),
        "{error}"
    );
    originals();
    assert!(!fixture.0.join("risen-mods/backup").exists());
    fs::remove_file(fixture.0.join(extra_layer)).unwrap();

    let removed = plan_sp_don_label_removal(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    let [removed_layer, removed_template] = removed.files.as_slice() else {
        panic!("expected a layer/template pair")
    };
    let edited_layer = removed_layer.after.as_deref().unwrap();
    let edited_template = removed_template.after.as_deref().unwrap();
    assert_eq!(layer.len() - edited_layer.len(), 330);
    assert_eq!(template.len() - edited_template.len(), 39);
    let edited_pair = || {
        assert_eq!(bytes(&open(), PROJECTS, LAYER), edited_layer);
        assert_eq!(bytes(&open(), TEMPLATES, DON_TEMPLATE), edited_template);
    };
    edited_pair();
    let stage = fixture.0.join("risen-mods/staged-don-addition");
    let staged = plan_sp_don_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(fs::read(stage.join("_StartPoints.lrent")).unwrap(), layer);
    assert_eq!(fs::read(stage.join("SP_Don.tple")).unwrap(), template);
    edited_pair();
    restore_documents(&staged.backup.unwrap(), false).unwrap();
    assert!(!stage.join("_StartPoints.lrent").exists());
    assert!(!stage.join("SP_Don.tple").exists());

    let added = plan_sp_don_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    originals();
    restore_documents(&added.backup.unwrap(), false).unwrap();
    edited_pair();
    restore_documents(&removed.backup.unwrap(), false).unwrap();
    originals();
    assert_eq!(bytes(&open(), NAVIGATION, CACHE), cache);
}

#[derive(Clone, Copy)]
enum RetailLabelFixture {
    Harbour,
    Don,
}

fn check_start_point_pair(fixture: RetailLabelFixture) {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let install = std::env::var("RISEN_LABEL_INSTALL").as_deref() == Ok("1");
    let (template_path, filename, owners): (_, _, &[_]) = match fixture {
        RetailLabelFixture::Harbour => (
            HARBOUR_TEMPLATE,
            "SP_Harbour.tple",
            &[
                (1, "SP_Harbour", "{868D0580-636F-4508-89A4-DA6BD3080BB6}"),
                (19, "SP_Sound", "{43D05C6A-8286-4685-BCB7-A0ACA206AA6C}"),
            ],
        ),
        RetailLabelFixture::Don => (
            DON_TEMPLATE,
            "SP_Don.tple",
            &[
                (2, "SP_Don", "{B4F5E3BD-C221-453C-A10E-40D66220B369}"),
                (
                    5,
                    "SP_BD_VulcanRight",
                    "{C2800C6A-14B6-4CBC-80E2-49257E9A6C91}",
                ),
                (11, "SP_TitanDoor", "{B460F088-4C55-4333-8786-546FFAEB0725}"),
                (
                    12,
                    "SP_BD_VulcanLeft",
                    "{07FCECF1-7A87-474A-8EBF-1DB58557B1D7}",
                ),
                (
                    13,
                    "SP_BD_DonCamp",
                    "{BD141F31-235C-4B9E-9BF5-A1E102156EEF}",
                ),
                (
                    14,
                    "SP_BD_Waterfall",
                    "{C8D47362-2256-413D-96BD-FFEC614D7F7D}",
                ),
                (15, "SP_BD_Farm", "{2E625ECB-210F-47DC-8181-2D265FB68746}"),
                (
                    16,
                    "SP_BD_Druidjail",
                    "{C0C696F7-B3A5-4C32-9320-E77458A34F66}",
                ),
                (
                    17,
                    "SP_BD_Oldmine",
                    "{0441306B-F0C9-4678-A79D-9BD4E580B77E}",
                ),
                (18, "SP_BD_Gyrger", "{BCB79083-3970-4CE8-B0FE-C2EE6E243C05}"),
            ],
        ),
    };
    let layer_entry = vfs.find(PROJECTS, LAYER).unwrap();
    let template_entry = vfs.find(TEMPLATES, template_path).unwrap();
    let layer_before = vfs.read(layer_entry).unwrap();
    let template_before = vfs.read(template_entry).unwrap();
    let cache = bytes(&vfs, NAVIGATION, CACHE);
    let mut layer = Lrent::read(&layer_before).unwrap();
    let mut template = Tple::read(&template_before).unwrap();
    let classes = ["gCAIHelper_Label_PS", "gCAIHelper_FreePoint_PS"];
    let creator = &template.entities[1];
    assert_eq!(creator.set_classes(template.strings()), classes);
    assert!(creator.ref_template.is_none());
    let creator_id = creator.id;
    let archive = Archive::read(&cache).unwrap();
    let topology = Grid::read(&archive)
        .unwrap()
        .geometry()
        .unwrap()
        .zone_topology()
        .unwrap()
        .circle_clusters()
        .unwrap()
        .path_topology()
        .unwrap();
    let bindings = topology.interaction_bindings().unwrap();
    let helpers = bindings.helper_test_results().unwrap();
    let expected: Vec<_> = owners
        .iter()
        .map(|&(index, name, guid)| {
            let entity = &layer.entities()[index];
            assert_eq!(entity.id.text(), guid);
            assert_eq!(entity.id.extra, 0);
            assert_eq!(layer.strings()[entity.name.0 as usize], name);
            assert_eq!(entity.set_classes(layer.strings()), classes);
            assert!(
                matches!(&entity.creator, Creator::Proxy(proxy) if proxy.id == Some(creator_id))
            );
            let matches: Vec<_> = helpers
                .free_points()
                .iter()
                .filter(|point| point.entity.id == Some(entity.id))
                .collect();
            let [point] = matches.as_slice() else {
                panic!("expected one cached {name} FreePoint")
            };
            assert!(point.class.is_some());
            assert!(
                !bindings
                    .bindings()
                    .iter()
                    .any(|row| row.interaction.id == Some(entity.id))
            );
            json!({"name": name, "guid": guid, "metadata": entity.id.extra,
            "pose": entity.world_matrix.map(f32::to_bits), "stored": point.nav_test_result})
        })
        .collect();
    let entities = &mut layer.context_mut().unwrap().entities;
    let mut removed = Vec::new();
    for &(index, _, _) in owners {
        removed.push(entities[index].property_sets.remove(0));
    }
    let template_label = template.entities[1].sets.remove(0);
    let layer_after = layer.write();
    let template_after = template.write();
    assert_eq!(layer_before.len() - layer_after.len(), 33 * owners.len());
    assert_eq!(template_before.len() - template_after.len(), 39);
    assert_eq!(Lrent::read(&layer_after).unwrap().write(), layer_after);
    assert_eq!(Tple::read(&template_after).unwrap().write(), template_after);
    for (&(index, _, _), label) in owners.iter().zip(removed) {
        layer.context_mut().unwrap().entities[index]
            .property_sets
            .insert(0, label);
    }
    template.entities[1].sets.insert(0, template_label);
    assert_eq!(layer.write(), layer_before);
    assert_eq!(template.write(), template_before);

    let verified_pair = std::env::var_os("RISEN_LABEL_VERIFIED_PAIR").map(PathBuf::from);
    if let Some(reference) = verified_pair
        .as_deref()
        .or(install.then_some(stage.as_path()))
    {
        assert_eq!(
            fs::read(reference.join("_StartPoints.lrent")).unwrap(),
            layer_after
        );
        assert_eq!(fs::read(reference.join(filename)).unwrap(), template_after);
    }
    let destination = (!install).then_some(stage.as_path());
    let plan = match fixture {
        RetailLabelFixture::Harbour => plan_sp_harbour_label_removal(&vfs, destination),
        RetailLabelFixture::Don => plan_sp_don_label_removal(&vfs, destination),
    }
    .unwrap();
    assert_eq!(plan.is_installed(), install);
    let [layer_file, template_file] = plan.files() else {
        panic!("expected a layer/template pair")
    };
    assert_eq!(layer_file.after.as_deref(), Some(layer_after.as_slice()));
    assert_eq!(
        template_file.after.as_deref(),
        Some(template_after.as_slice())
    );
    let report = plan.apply().unwrap();
    println!("LABEL_BACKUP={}", report.backup.unwrap().display());
    if !install {
        assert_eq!(
            fs::read(stage.join("_StartPoints.lrent")).unwrap(),
            layer_after
        );
        assert_eq!(fs::read(stage.join(filename)).unwrap(), template_after);
        let fresh = GameVfs::open(&vfs.root).unwrap();
        assert_eq!(bytes(&fresh, PROJECTS, LAYER), layer_before);
        assert_eq!(bytes(&fresh, TEMPLATES, template_path), template_before);
        assert_eq!(bytes(&fresh, NAVIGATION, CACHE), cache);
        fs::write(
            stage.join("expected.json"),
            serde_json::to_vec_pretty(&json!({
                "owners": expected,
                "cache_sha256": format!("{:x}", Sha256::digest(cache)),
                "stock_layer_sha256": format!("{:x}", Sha256::digest(layer_before)),
                "stock_template_sha256": format!("{:x}", Sha256::digest(template_before)),
            }))
            .unwrap(),
        )
        .unwrap();
    }
}

#[test]
#[ignore = "compares against the stock mounted worlds and the previously verified retail stage"]
fn sp_start_library_matches_retail_removal() {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let verified = PathBuf::from(std::env::var_os("RISEN_LABEL_VERIFIED_PAIR").unwrap());
    let plan = plan_sp_start_label_removal(&vfs, Some(&stage)).unwrap();
    assert!(!plan.is_installed());
    assert_eq!(plan.files().len(), 3);
    for file in plan.files() {
        let name = file.path.file_name().unwrap();
        assert_eq!(
            file.after.as_deref().unwrap(),
            fs::read(verified.join(name)).unwrap(),
            "{}",
            file.path.display(),
        );
    }
    let saved = plan.apply().unwrap();
    assert_eq!(saved.files.len(), 3);
    for (_, _, filename, _, _) in SP_START_FILES {
        assert_eq!(
            fs::read(stage.join(filename)).unwrap(),
            fs::read(verified.join(filename)).unwrap()
        );
    }
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert!(
        SP_START_FILES
            .iter()
            .all(|file| !stage.join(file.2).exists())
    );
}

#[test]
#[ignore = "uses mounted stock documents to build an isolated two-world installation"]
fn sp_start_label_round_trips_both_worlds() {
    let source = stock_game();
    let fixture = Fixture::worlds(
        &source,
        START_TEMPLATE,
        &[("World", LAYER), ("Testlevel", TESTLEVEL_LAYER)],
    );
    let testlevel_cache = bytes(&source, NAVIGATION, TESTLEVEL_CACHE);
    fixture.write(TESTLEVEL_CACHE, &testlevel_cache);
    let stock: Vec<_> = SP_START_FILES
        .iter()
        .map(|&(scope, path, _, _, _)| bytes(&source, scope, path))
        .collect();
    let mut archives = Vec::new();
    for (&(_, path, _, archive, entry), original) in SP_START_FILES.iter().zip(&stock) {
        fixture.write(path, original);
        let packed = stored_pak(entry, original);
        fixture.write(archive, &packed);
        archives.push(packed);
    }
    let open = || GameVfs::open(&fixture.0).unwrap();
    let mounted = || {
        let vfs = open();
        SP_START_FILES
            .iter()
            .map(|&(scope, path, _, _, _)| bytes(&vfs, scope, path))
            .collect::<Vec<_>>()
    };
    let stage = fixture.0.join("risen-mods/staged-sp-start");
    let pending = plan_sp_start_label_removal(&open(), Some(&stage)).unwrap();
    let mut changed_cache = testlevel_cache.clone();
    changed_cache[0] ^= 1;
    fixture.write(TESTLEVEL_CACHE, &changed_cache);
    assert!(
        pending
            .apply()
            .unwrap_err()
            .to_string()
            .contains("stock Testlevel XNAV")
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), stock);
    fixture.write(TESTLEVEL_CACHE, &testlevel_cache);
    let pending = plan_sp_start_label_removal(&open(), Some(&stage)).unwrap();
    let mut duplicate = Lrent::read(&stock[1]).unwrap();
    let mut other = duplicate.entities()[1].clone();
    other.id.guid = new_guid();
    let Creator::Proxy(proxy) = &mut other.creator else {
        panic!("expected the SP_Start creator proxy");
    };
    proxy.id = None;
    let context = duplicate.context_mut().unwrap();
    context.entities = vec![other];
    context.hierarchy = vec![(-1, -1)];
    let extra = "data/common/projects/testlevel/_system/ExtraStartPoints.lrent";
    fixture.write(extra, &duplicate.write());
    let error = pending.apply().unwrap_err().to_string();
    assert!(
        error.contains("mounted project registry document set changed"),
        "{error}"
    );
    let error = plan_sp_start_label_removal(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("name or reference bindings changed for SP_Start"),
        "{error}"
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), stock);
    fs::remove_file(fixture.0.join(extra)).unwrap();

    let removed = plan_sp_start_label_removal(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(removed.files.len(), 3);
    let edited = mounted();
    for ((original, output), removed_len) in stock.iter().zip(&edited).zip([198, 132, 39]) {
        assert_eq!(original.len() - output.len(), removed_len);
    }
    fixture.write(TESTLEVEL_LAYER, &stock[1]);
    assert!(
        plan_sp_start_label_addition(&open(), Some(&stage))
            .err()
            .unwrap()
            .to_string()
            .contains("edited SP_Start Testlevel layer")
    );
    assert!(!stage.exists());
    fixture.write(TESTLEVEL_LAYER, &edited[1]);

    let pending = plan_sp_start_label_addition(&open(), Some(&stage)).unwrap();
    let (_, _, _, archive, entry) = SP_START_FILES[1];
    let mut bad_donor = stock[1].clone();
    bad_donor[0] ^= 1;
    fixture.write(archive, &stored_pak(entry, &bad_donor));
    assert!(
        pending
            .apply()
            .unwrap_err()
            .to_string()
            .contains("stock SP_Start Testlevel layer donor")
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), edited);
    fixture.write(archive, &archives[1]);

    let added = plan_sp_start_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 3);
    for ((_, _, filename, _, _), original) in SP_START_FILES.iter().zip(&stock) {
        assert_eq!(fs::read(stage.join(filename)).unwrap(), *original);
    }
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert!(
        SP_START_FILES
            .iter()
            .all(|file| !stage.join(file.2).exists())
    );
    assert_eq!(mounted(), edited);

    let added = plan_sp_start_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 3);
    assert_eq!(mounted(), stock);
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), edited);
    restore_documents(&removed.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), stock);
    for (&(_, _, _, path, _), archive) in SP_START_FILES.iter().zip(archives) {
        assert_eq!(fs::read(fixture.0.join(path)).unwrap(), archive);
    }
    assert_eq!(
        bytes(&open(), NAVIGATION, CACHE),
        bytes(&source, NAVIGATION, CACHE)
    );
    assert_eq!(bytes(&open(), NAVIGATION, TESTLEVEL_CACHE), testlevel_cache);
}

#[test]
#[ignore = "compares the library output with the nine files used in the retail game"]
fn hlp_guard_library_matches_retail_removal() {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let verified = guard_retail_stage();
    let receipt = retail_receipt(&verified);
    let files = receipt["files"].as_array().unwrap();
    let plan = plan_hlp_guard_label_removal(&vfs, Some(&stage)).unwrap();
    assert!(!plan.is_installed());
    assert_eq!(plan.files().len(), 9);
    for file in plan.files() {
        let name = file.path.file_name().unwrap();
        assert_eq!(
            file.after.as_deref().unwrap(),
            fs::read(verified.join(name)).unwrap()
        );
    }
    let saved = plan.apply().unwrap();
    assert_eq!(saved.files.len(), files.len());
    for file in files {
        let filename = file["filename"].as_str().unwrap();
        assert_eq!(
            fs::read(stage.join(filename)).unwrap(),
            fs::read(verified.join(filename)).unwrap()
        );
    }
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert!(
        files
            .iter()
            .all(|file| !stage.join(file["filename"].as_str().unwrap()).exists())
    );
}

#[test]
#[ignore = "uses stock mounted resources to exercise isolated writes and restores"]
fn hlp_guard_label_round_trips_both_worlds() {
    let source = stock_game();
    let receipt = retail_receipt(&guard_retail_stage());
    let files = receipt["files"].as_array().unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_ascii_lowercase())
        .collect();
    let guard = receipt["guard_points"]
        .as_object()
        .unwrap()
        .keys()
        .next()
        .unwrap();
    let (npc_path, entity) = guard.rsplit_once('#').unwrap();
    let npc_index: usize = entity.parse().unwrap();
    let template = &paths[0];
    let mut dependencies: Vec<_> = paths[1..]
        .iter()
        .map(|path| {
            let world = if path.contains("/testlevel/") {
                "Testlevel"
            } else {
                "World"
            };
            (world, path.as_str())
        })
        .collect();
    for source in receipt["guard_points"].as_object().unwrap().keys() {
        let (path, _) = source.rsplit_once('#').unwrap();
        if !dependencies.contains(&("World", path)) {
            dependencies.push(("World", path));
        }
    }
    let fixture = Fixture::worlds(&source, template, &dependencies);
    let world_cache = bytes(&source, NAVIGATION, CACHE);
    let testlevel_cache = bytes(&source, NAVIGATION, TESTLEVEL_CACHE);
    fixture.write(TESTLEVEL_CACHE, &testlevel_cache);
    let mut archives = Vec::new();
    let mut stock = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let (scope, archive) = match index {
            0 => (TEMPLATES, TEMPLATE_PAK.to_owned()),
            1 => (PROJECTS, LAYER_PAK.to_owned()),
            _ => (PROJECTS, format!("data/common/projects.p{:02}", index - 2)),
        };
        let entry = path
            .strip_prefix(scope)
            .unwrap()
            .trim_start_matches('/')
            .replace('/', "\\");
        let original = bytes(&source, scope, path);
        let packed = stored_pak(&entry, &original);
        fixture.write(&archive, &packed);
        fs::remove_file(fixture.0.join(path)).unwrap();
        stock.push(original);
        archives.push((scope, archive, entry, packed));
    }
    let open = || GameVfs::open(&fixture.0).unwrap();
    let mounted = || {
        let vfs = open();
        paths
            .iter()
            .zip(&archives)
            .map(|(path, (scope, _, _, _))| bytes(&vfs, scope, path))
            .collect::<Vec<_>>()
    };

    let stage = fixture.0.join("risen-mods/staged-hlp-guard");
    let pending = plan_hlp_guard_label_removal(&open(), Some(&stage)).unwrap();
    let mut changed_cache = testlevel_cache.clone();
    changed_cache[0] ^= 1;
    fixture.write(TESTLEVEL_CACHE, &changed_cache);
    assert!(
        pending
            .apply()
            .unwrap_err()
            .to_string()
            .contains("stock Testlevel XNAV")
    );
    assert!(!stage.exists());
    fixture.write(TESTLEVEL_CACHE, &testlevel_cache);

    let pending = plan_hlp_guard_label_removal(&open(), Some(&stage)).unwrap();
    let npc_bytes = bytes(&open(), PROJECTS, npc_path);
    let mut npc = Lrent::read(&npc_bytes).unwrap();
    let mut strings = npc.strings().to_vec();
    let npc_set = npc.context_mut().unwrap().entities[npc_index]
        .property_sets
        .iter_mut()
        .find(|set| set.object.class(&strings) == "gCNPC_PS")
        .unwrap();
    npc_set
        .object
        .set_typed(&mut strings, "GuardPoint", &Value::EntityProxy(None), None)
        .unwrap();
    assert_eq!(strings, npc.strings());
    fixture.write(npc_path, &npc.write());
    let error = pending.apply().unwrap_err().to_string();
    assert!(error.contains("baseline changed"), "{error}");
    let error = plan_hlp_guard_label_removal(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("GuardPoint references changed"), "{error}");
    assert!(!stage.exists());
    assert_eq!(mounted(), stock);
    fixture.write(npc_path, &npc_bytes);

    let removed = plan_hlp_guard_label_removal(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(removed.files.len(), 9);
    let edited = mounted();
    assert_eq!(
        stock
            .iter()
            .zip(&edited)
            .map(|(before, after)| before.len() - after.len())
            .sum::<usize>(),
        699
    );
    fixture.write(&paths[1], &stock[1]);
    let error = plan_hlp_guard_label_addition(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("edited Hlp_Guard Testlevel"), "{error}");
    fixture.write(&paths[1], &edited[1]);
    assert!(!stage.exists());

    let last = archives.len() - 1;
    let (_, archive, entry, packed) = &archives[last];
    fs::remove_file(fixture.0.join(archive)).unwrap();
    let error = plan_hlp_guard_label_addition(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("missing packed Hlp_Guard"), "{error}");
    fixture.write(archive, packed);

    let pending = plan_hlp_guard_label_addition(&open(), Some(&stage)).unwrap();
    let mut bad_donor = stock[last].clone();
    bad_donor[0] ^= 1;
    fixture.write(archive, &stored_pak(entry, &bad_donor));
    let error = pending.apply().unwrap_err().to_string();
    assert!(
        error.contains("stock Hlp_Guard") && error.contains("donor"),
        "{error}"
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), edited);
    fixture.write(archive, packed);

    let added = plan_hlp_guard_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 9);
    for (file, original) in files.iter().zip(&stock) {
        assert_eq!(
            fs::read(stage.join(file["filename"].as_str().unwrap())).unwrap(),
            *original
        );
    }
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert!(
        files
            .iter()
            .all(|file| !stage.join(file["filename"].as_str().unwrap()).exists())
    );

    let added = plan_hlp_guard_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 9);
    assert_eq!(mounted(), stock);
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), edited);
    restore_documents(&removed.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), stock);
    assert!(paths.iter().all(|path| !fixture.0.join(path).exists()));
    assert_eq!(bytes(&open(), NAVIGATION, CACHE), world_cache);
    assert_eq!(bytes(&open(), NAVIGATION, TESTLEVEL_CACHE), testlevel_cache);
    for (_, archive, _, packed) in archives {
        assert_eq!(fs::read(fixture.0.join(archive)).unwrap(), packed);
    }
}

fn guard_retail_stage() -> PathBuf {
    PathBuf::from(std::env::var_os("RISEN_LABEL_GUARD_STAGE").unwrap())
}

fn retail_receipt(stage: &std::path::Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(stage.join("expected.json")).unwrap()).unwrap()
}

const STORY_GAME_START: &str = "data/common/projects/world/outdoor/game_start/game_start_dyn.lrent";
const STORY_QUEST_SCOPE: &str = "data/compiled/library";
const STORY_QUESTS: &str = "data/compiled/library/compiled_quests.bin";

#[test]
#[ignore = "compares the mounted library output with the 29 retail-tested files"]
fn hlp_story_library_matches_retail_removal() {
    let vfs = stock_game();
    let stage = PathBuf::from(std::env::var_os("RISEN_LABEL_STAGE").unwrap());
    let retail = story_retail_stage();
    let receipt = retail_receipt(&retail);
    let files = receipt["files"].as_array().unwrap();
    let plan = plan_hlp_story_label_removal(&vfs, Some(&stage)).unwrap();
    assert!(!plan.is_installed());
    assert_eq!(plan.files().len(), 29);
    for file in plan.files() {
        let name = file.path.file_name().unwrap();
        assert_eq!(
            file.after.as_deref().unwrap(),
            fs::read(retail.join(name)).unwrap()
        );
    }
    let saved = plan.apply().unwrap();
    assert_eq!(saved.files.len(), 29);
    for file in files {
        let name = file["filename"].as_str().unwrap();
        assert_eq!(
            fs::read(stage.join(name)).unwrap(),
            fs::read(retail.join(name)).unwrap()
        );
    }
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert!(
        files
            .iter()
            .all(|file| !stage.join(file["filename"].as_str().unwrap()).exists())
    );
}

#[test]
#[ignore = "uses stock archive donors and the existing Game_Start_Dyn loose baseline in an isolated tree"]
fn hlp_story_label_round_trips_and_rechecks_dependencies() {
    let source = stock_game();
    let retail = story_retail_stage();
    let receipt = retail_receipt(&retail);
    let files = receipt["files"].as_array().unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_ascii_lowercase())
        .collect();
    let extra_layer = "data/common/projects/world/cities/monastery/monastery_nav.lrent";
    let mut layers: Vec<_> = paths[1..]
        .iter()
        .map(|path| {
            let world = if path.contains("/testlevel/") {
                "Testlevel"
            } else {
                "World"
            };
            (world, path.as_str())
        })
        .collect();
    layers.push(("World", extra_layer));
    let fixture = Fixture::worlds(&source, &paths[0], &layers);
    fixture.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/navigation\ndata/compiled/library\n");
    let testlevel = bytes(&source, NAVIGATION, TESTLEVEL_CACHE);
    let quests = bytes(&source, STORY_QUEST_SCOPE, STORY_QUESTS);
    fixture.write(TESTLEVEL_CACHE, &testlevel);
    fixture.write(STORY_QUESTS, &quests);
    let mut archives = Vec::new();
    let mut stock = Vec::new();
    let mut game_start_archive = None;
    for (index, path) in paths.iter().enumerate() {
        let (scope, archive) = match index {
            0 => (TEMPLATES, TEMPLATE_PAK.to_owned()),
            1 => (PROJECTS, LAYER_PAK.to_owned()),
            _ => (PROJECTS, format!("data/common/projects.p{:02}", index - 2)),
        };
        let name = path
            .strip_prefix(scope)
            .unwrap()
            .trim_start_matches('/')
            .replace('/', "\\");
        let entry = source.find(scope, path).unwrap();
        let original = source.read(entry).unwrap();
        let packed = if path == STORY_GAME_START {
            game_start_archive = Some(index);
            let donor = source.read(source.revealed(entry).unwrap()).unwrap();
            assert_ne!(donor, original);
            stored_pak(&name, &donor)
        } else {
            fs::remove_file(fixture.0.join(path)).unwrap();
            stored_pak(&name, &original)
        };
        fixture.write(&archive, &packed);
        archives.push((scope, archive, name, packed));
        stock.push(original);
    }
    let open = || GameVfs::open(&fixture.0).unwrap();
    let mounted = || {
        let vfs = open();
        paths
            .iter()
            .zip(&archives)
            .map(|(path, (scope, _, _, _))| bytes(&vfs, scope, path))
            .collect::<Vec<_>>()
    };
    let stage = fixture.0.join("risen-mods/staged-hlp-story");
    let mut changed_quests = quests.clone();
    changed_quests[0] ^= 1;
    let pending = plan_hlp_story_label_removal(&open(), Some(&stage)).unwrap();
    fixture.write(STORY_QUESTS, &changed_quests);
    let error = pending.apply().unwrap_err().to_string();
    assert!(error.contains("Hlp_Story quest archive"), "{error}");
    assert!(!stage.exists());
    fixture.write(STORY_QUESTS, &quests);

    let extra = fs::read(fixture.0.join(extra_layer)).unwrap();
    let mut duplicate = Lrent::read(&extra).unwrap();
    let name = duplicate.archive.intern("Hlp_Story_RupertParty_04a");
    duplicate.context_mut().unwrap().entities[1].name = name;
    fixture.write(extra_layer, &duplicate.write());
    let error = plan_hlp_story_label_removal(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("Hlp_Story name bindings changed"), "{error}");
    assert!(!stage.exists());
    fixture.write(extra_layer, &extra);
    assert_eq!(mounted(), stock);

    let removed = plan_hlp_story_label_removal(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(removed.files.len(), 29);
    let edited = mounted();
    for (file, result) in files.iter().zip(&edited) {
        assert_eq!(
            *result,
            fs::read(retail.join(file["filename"].as_str().unwrap())).unwrap()
        );
    }
    assert_eq!(
        stock
            .iter()
            .zip(&edited)
            .map(|(a, b)| a.len() - b.len())
            .sum::<usize>(),
        5616
    );

    fixture.write(&paths[0], &stock[0]);
    let error = plan_hlp_story_label_addition(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(error.contains("edited Hlp_Story template"), "{error}");
    fixture.write(&paths[0], &edited[0]);

    let (_, archive, name, packed) = &archives[game_start_archive.unwrap()];
    fs::remove_file(fixture.0.join(archive)).unwrap();
    let error = plan_hlp_story_label_addition(&open(), Some(&stage))
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("missing packed Hlp_Story Game_Start_Dyn"),
        "{error}"
    );
    fixture.write(archive, packed);

    let pending = plan_hlp_story_label_addition(&open(), Some(&stage)).unwrap();
    fixture.write(
        archive,
        &stored_pak(name, &stock[game_start_archive.unwrap()]),
    );
    let error = pending.apply().unwrap_err().to_string();
    assert!(
        error.contains("stock Hlp_Story Game_Start_Dyn.lrent donor"),
        "{error}"
    );
    assert!(!stage.exists());
    assert_eq!(mounted(), edited);
    fixture.write(archive, packed);

    let pending = plan_hlp_story_label_addition(&open(), Some(&stage)).unwrap();
    let mut changed_cache = testlevel.clone();
    changed_cache[0] ^= 1;
    fixture.write(TESTLEVEL_CACHE, &changed_cache);
    let error = pending.apply().unwrap_err().to_string();
    assert!(error.contains("stock Testlevel XNAV"), "{error}");
    assert!(!stage.exists());
    assert_eq!(mounted(), edited);
    fixture.write(TESTLEVEL_CACHE, &testlevel);

    let staged = plan_hlp_story_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(staged.files.len(), 29);
    for (file, original) in files.iter().zip(&stock) {
        assert_eq!(
            fs::read(stage.join(file["filename"].as_str().unwrap())).unwrap(),
            *original
        );
    }
    restore_documents(&staged.backup.unwrap(), false).unwrap();
    assert!(
        files
            .iter()
            .all(|file| !stage.join(file["filename"].as_str().unwrap()).exists())
    );

    let added = plan_hlp_story_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 29);
    assert_eq!(mounted(), stock);
    restore_documents(&added.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), edited);
    restore_documents(&removed.backup.unwrap(), false).unwrap();
    assert_eq!(mounted(), stock);
    assert!(
        paths
            .iter()
            .all(|path| fixture.0.join(path).is_file() == (path == STORY_GAME_START))
    );
    assert_eq!(bytes(&open(), NAVIGATION, TESTLEVEL_CACHE), testlevel);
    assert_eq!(bytes(&open(), STORY_QUEST_SCOPE, STORY_QUESTS), quests);
    for (_, archive, _, packed) in archives {
        assert_eq!(fs::read(fixture.0.join(archive)).unwrap(), packed);
    }
}

fn story_retail_stage() -> PathBuf {
    PathBuf::from(std::env::var_os("RISEN_LABEL_STORY_STAGE").unwrap())
}

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("risen-sp-label-{}", format_guid(&new_guid(), true)));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, contents: &[u8]) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn world(source: &GameVfs, template: &str) -> Self {
        Self::worlds(source, template, &[("World", LAYER)])
    }

    fn worlds(source: &GameVfs, template: &str, worlds: &[(&str, &str)]) -> Self {
        let fixture = Self::new();
        fixture.write("bin/mountlist_packed.ini", b"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/navigation\n");
        let registry = registry::Index::from_vfs(source).unwrap();
        for &(world, layer) in worlds {
            fixture.copy_layer_registration(source, &registry, world, layer);
        }
        fixture.write(template, &bytes(source, TEMPLATES, template));
        fixture.write(CACHE, &bytes(source, NAVIGATION, CACHE));
        fixture
    }

    fn copy_layer_registration(
        &self,
        source: &GameVfs,
        registry: &registry::Index,
        world: &str,
        layer: &str,
    ) {
        let view = registry.world_view(world).unwrap();
        let sector = view
            .sectors
            .iter()
            .find(|sector| {
                sector.selected_by_world
                    && sector.layers.iter().any(|registration| {
                        registration.resolution == registry::Resolution::Unique(layer.to_owned())
                    })
            })
            .unwrap()
            .sector
            .require()
            .unwrap();
        for path in [view.world.as_str(), view.world_data.as_str(), sector, layer]
            .into_iter()
            .chain(view.local_world_data.as_deref())
        {
            self.write(path, &bytes(source, PROJECTS, path));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let path = self.0.canonicalize().unwrap();
        assert_eq!(
            path.parent(),
            Some(std::env::temp_dir().canonicalize().unwrap().as_path())
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("risen-sp-label-")
        );
        fs::remove_dir_all(path).unwrap();
    }
}

fn stored_pak(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut directory = Writer::default();
    directory.u32(0); // Empty root name.
    directory.bytes(&[0; 24]); // Root timestamps.
    directory.u32(16); // Directory attributes.
    directory.u32(1);
    directory.u32(0); // File entry.
    directory.u32(name.len() as u32);
    directory.bytes(name.as_bytes());
    directory.u8(0);
    directory.u64(48); // Payload offset.
    directory.bytes(&[0; 24]); // File timestamps.
    directory.bytes(&[0; 12]); // Attributes, encryption and compression.
    directory.u32(bytes.len() as u32);
    directory.u32(bytes.len() as u32);

    let mut archive = Writer::default();
    archive.u32(1);
    archive.bytes(b"G3V0");
    archive.bytes(&[0; 16]);
    archive.u64(48);
    archive.u64(48 + bytes.len() as u64);
    archive.u64(48 + bytes.len() as u64 + directory.buf.len() as u64);
    archive.bytes(bytes);
    archive.bytes(&directory.buf);
    archive.buf
}

#[test]
#[ignore = "uses mounted stock source documents to build an isolated test installation"]
fn sp_monastery_label_guards_and_restores_an_isolated_installation() {
    let source = stock_game();
    let fixture = Fixture::world(&source, TEMPLATE);
    let layer = bytes(&source, PROJECTS, LAYER);
    let template = bytes(&source, TEMPLATES, TEMPLATE);
    let cache = bytes(&source, NAVIGATION, CACHE);
    let open = || GameVfs::open(&fixture.0).unwrap();
    let plan = || {
        plan_sp_monastery_label_removal(&open(), None)
            .unwrap_or_else(|error| panic!("could not plan isolated Label save: {error}"))
    };
    let originals = || {
        assert_eq!(fs::read(fixture.0.join(LAYER)).unwrap(), layer);
        assert_eq!(fs::read(fixture.0.join(TEMPLATE)).unwrap(), template);
    };

    let pending = plan();
    let mut changed_cache = Archive::read(&cache).unwrap();
    changed_cache.body[SIGNATURE.len() + 8] ^= 1;
    fixture.write(CACHE, &changed_cache.write());
    assert!(
        pending
            .apply()
            .unwrap_err()
            .to_string()
            .contains("stock World XNAV")
    );
    originals();
    assert!(!fixture.0.join("risen-mods/backup").exists());
    fixture.write(CACHE, &cache);

    let pending = plan();
    let extra_template = "data/common/templates/duplicate.tple";
    fixture.write(extra_template, &template);
    assert!(
        pending
            .apply()
            .unwrap_err()
            .to_string()
            .contains("reference document set changed")
    );
    originals();
    assert!(!fixture.0.join("risen-mods/backup").exists());
    fs::remove_file(fixture.0.join(extra_template)).unwrap();

    let second_layer = "data/common/projects/world/_system/extra_label_instance.lrent";
    let mut duplicate = Lrent::read(&layer).unwrap();
    for entity in &mut duplicate.context_mut().unwrap().entities {
        entity.id.guid = new_guid();
    }
    fixture.write(second_layer, &duplicate.write());
    let error = match plan_sp_monastery_label_removal(&open(), None) {
        Ok(_) => panic!("second SP_Monastery instance was accepted"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("expected 1 creator links"));
    originals();
    fs::remove_file(fixture.0.join(second_layer)).unwrap();

    let installed = plan().apply().unwrap();
    assert_eq!(installed.files.len(), 2);
    assert_eq!(
        fs::read(fixture.0.join(LAYER)).unwrap().len(),
        layer.len() - 33
    );
    assert_eq!(
        fs::read(fixture.0.join(TEMPLATE)).unwrap().len(),
        template.len() - 39
    );
    assert_eq!(fs::read(fixture.0.join(CACHE)).unwrap(), cache);

    let error = match plan_sp_monastery_label_addition(&open(), None) {
        Ok(_) => panic!("a missing packed Label donor was accepted"),
        Err(error) => error,
    };
    assert!(
        error
            .to_string()
            .contains("missing packed SP_Monastery layer donor")
    );

    let layer_name = "world\\_system\\_StartPoints.lrent";
    let template_name = "navigation\\startpoints\\SP_Monastery.tple";
    let layer_pak = stored_pak(layer_name, &layer);
    let template_pak = stored_pak(template_name, &template);
    fixture.write(LAYER_PAK, &layer_pak);
    fixture.write(TEMPLATE_PAK, &template_pak);
    let changed_layer = fs::read(fixture.0.join(LAYER)).unwrap();
    let changed_template = fs::read(fixture.0.join(TEMPLATE)).unwrap();
    let edited_pair = || {
        assert_eq!(fs::read(fixture.0.join(LAYER)).unwrap(), changed_layer);
        assert_eq!(
            fs::read(fixture.0.join(TEMPLATE)).unwrap(),
            changed_template
        );
        assert_eq!(fs::read(fixture.0.join(CACHE)).unwrap(), cache);
    };
    let stage = fixture.0.join("risen-mods/staged-addition");
    let plan = plan_sp_monastery_label_addition(&open(), Some(&stage)).unwrap();
    let mut altered_donor = template.clone();
    altered_donor[0] ^= 1;
    fixture.write(TEMPLATE_PAK, &stored_pak(template_name, &altered_donor));
    assert!(
        plan.apply()
            .unwrap_err()
            .to_string()
            .contains("stock SP_Monastery template donor")
    );
    assert!(!stage.exists());
    edited_pair();
    fixture.write(TEMPLATE_PAK, &template_pak);

    fixture.write(TEMPLATE, &template);
    let error = match plan_sp_monastery_label_addition(&open(), None) {
        Ok(_) => panic!("a partially edited Label pair was accepted"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("edited SP_Monastery template"));
    fixture.write(TEMPLATE, &changed_template);

    let staged = plan_sp_monastery_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(fs::read(stage.join("_StartPoints.lrent")).unwrap(), layer);
    assert_eq!(fs::read(stage.join("SP_Monastery.tple")).unwrap(), template);
    edited_pair();
    restore_documents(&staged.backup.unwrap(), false).unwrap();
    assert!(!stage.join("_StartPoints.lrent").exists());
    assert!(!stage.join("SP_Monastery.tple").exists());

    let added = plan_sp_monastery_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(added.files.len(), 2);
    originals();
    restore_documents(&added.backup.unwrap(), false).unwrap();
    edited_pair();
    restore_documents(&installed.backup.unwrap(), false).unwrap();
    originals();
    assert_eq!(fs::read(fixture.0.join(LAYER_PAK)).unwrap(), layer_pak);
    assert_eq!(
        fs::read(fixture.0.join(TEMPLATE_PAK)).unwrap(),
        template_pak
    );
}

#[test]
#[ignore = "uses mounted stock source documents to build an isolated test installation"]
fn sp_harbour_label_rejects_an_extra_instance_and_restores_both_documents() {
    let source = stock_game();
    let fixture = Fixture::world(&source, HARBOUR_TEMPLATE);
    let open = || GameVfs::open(&fixture.0).unwrap();
    let layer = bytes(&source, PROJECTS, LAYER);
    let template = bytes(&source, TEMPLATES, HARBOUR_TEMPLATE);
    let originals = || {
        assert_eq!(fs::read(fixture.0.join(LAYER)).unwrap(), layer);
        assert_eq!(
            fs::read(fixture.0.join(HARBOUR_TEMPLATE)).unwrap(),
            template
        );
    };
    let pending = plan_sp_harbour_label_removal(&open(), None).unwrap();
    let extra_layer = "data/common/projects/world/_system/extra_harbour_owner.lrent";
    let mut changed = Lrent::read(&layer).unwrap();
    let entities = &mut changed.context_mut().unwrap().entities;
    let mut owner = entities[19].clone();
    owner.id.guid = new_guid();
    entities.clear();
    entities.push(owner);
    fixture.write(extra_layer, &changed.write());
    let error = match plan_sp_harbour_label_removal(&open(), None) {
        Ok(_) => panic!("a third SP_Harbour template reference was accepted"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("expected 2 creator links"));
    let error = pending.apply().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("project registry document set changed"),
        "{error}"
    );
    originals();
    assert!(!fixture.0.join("risen-mods/backup").exists());
    fs::remove_file(fixture.0.join(extra_layer)).unwrap();

    let plan = plan_sp_harbour_label_removal(&open(), None).unwrap();
    let expected: Vec<_> = plan
        .files()
        .iter()
        .map(|file| file.after.clone().unwrap())
        .collect();
    let saved = plan.apply().unwrap();
    assert_eq!(saved.files.len(), 2);
    assert_eq!(fs::read(fixture.0.join(LAYER)).unwrap(), expected[0]);
    assert_eq!(
        fs::read(fixture.0.join(HARBOUR_TEMPLATE)).unwrap(),
        expected[1]
    );
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    originals();
    assert_eq!(
        bytes(&open(), NAVIGATION, CACHE),
        bytes(&source, NAVIGATION, CACHE)
    );
}

#[test]
#[ignore = "uses mounted stock source documents to build an isolated test installation"]
fn sp_harbour_label_addition_reconstructs_both_stock_documents() {
    let source = stock_game();
    let fixture = Fixture::world(&source, HARBOUR_TEMPLATE);
    let open = || GameVfs::open(&fixture.0).unwrap();
    let layer = bytes(&source, PROJECTS, LAYER);
    let template = bytes(&source, TEMPLATES, HARBOUR_TEMPLATE);
    let archive_layer_name = "world\\_system\\_StartPoints.lrent";
    let layer_pak = stored_pak(archive_layer_name, &layer);
    let template_pak = stored_pak("navigation\\startpoints\\SP_Harbour.tple", &template);
    fixture.write(LAYER_PAK, &layer_pak);
    let removal = plan_sp_harbour_label_removal(&open(), None).unwrap();
    let [removed_layer, removed_template] = removal.files() else {
        panic!("expected a layer/template pair")
    };
    let edited_layer = removed_layer.after.as_deref().unwrap();
    let edited_template = removed_template.after.as_deref().unwrap();
    fixture.write(LAYER, edited_layer);
    fixture.write(HARBOUR_TEMPLATE, edited_template);
    assert!(!fixture.0.join("risen-mods/backup").exists());
    let edited_pair = || {
        assert_eq!(fs::read(fixture.0.join(LAYER)).unwrap(), edited_layer);
        assert_eq!(
            fs::read(fixture.0.join(HARBOUR_TEMPLATE)).unwrap(),
            edited_template
        );
    };
    let error = plan_sp_harbour_label_addition(&open(), None)
        .err()
        .expect("the missing packed template donor was accepted");
    assert!(
        error
            .to_string()
            .contains("missing packed SP_Harbour template donor"),
        "{error}"
    );
    edited_pair();
    fixture.write(TEMPLATE_PAK, &template_pak);

    let stock = Lrent::read(&layer).unwrap();
    let mut partial = Lrent::read(edited_layer).unwrap();
    partial.context_mut().unwrap().entities[19]
        .property_sets
        .insert(0, stock.entities()[19].property_sets[0].clone());
    fixture.write(LAYER, &partial.write());
    let error = plan_sp_harbour_label_addition(&open(), None)
        .err()
        .expect("the layer with SP_Sound Label still present was accepted");
    assert!(
        error.to_string().contains("edited SP_Harbour layer"),
        "{error}"
    );
    assert_eq!(bytes(&open(), PROJECTS, LAYER), partial.write());
    assert_eq!(bytes(&open(), TEMPLATES, HARBOUR_TEMPLATE), edited_template);
    fixture.write(LAYER, edited_layer);

    let stage = fixture.0.join("risen-mods/staged-harbour-addition");
    let pending = plan_sp_harbour_label_addition(&open(), Some(&stage)).unwrap();
    let mut altered_donor = layer.clone();
    altered_donor[0] ^= 1;
    fixture.write(LAYER_PAK, &stored_pak(archive_layer_name, &altered_donor));
    let error = pending.apply().unwrap_err();
    assert!(
        error.to_string().contains("stock SP_Harbour layer donor"),
        "{error}"
    );
    assert!(!stage.exists());
    assert!(!fixture.0.join("risen-mods/backup").exists());
    edited_pair();
    fixture.write(LAYER_PAK, &layer_pak);

    let staged = plan_sp_harbour_label_addition(&open(), Some(&stage))
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(fs::read(stage.join("_StartPoints.lrent")).unwrap(), layer);
    assert_eq!(fs::read(stage.join("SP_Harbour.tple")).unwrap(), template);
    edited_pair();
    restore_documents(&staged.backup.unwrap(), false).unwrap();
    assert!(!stage.join("_StartPoints.lrent").exists());
    assert!(!stage.join("SP_Harbour.tple").exists());

    let installed = plan_sp_harbour_label_addition(&open(), None)
        .unwrap()
        .apply()
        .unwrap();
    assert_eq!(installed.files.len(), 2);
    assert_eq!(bytes(&open(), PROJECTS, LAYER), layer);
    assert_eq!(bytes(&open(), TEMPLATES, HARBOUR_TEMPLATE), template);
    restore_documents(&installed.backup.unwrap(), false).unwrap();
    edited_pair();
    assert_eq!(fs::read(fixture.0.join(LAYER_PAK)).unwrap(), layer_pak);
    assert_eq!(
        fs::read(fixture.0.join(TEMPLATE_PAK)).unwrap(),
        template_pak
    );
    assert_eq!(
        bytes(&open(), NAVIGATION, CACHE),
        bytes(&source, NAVIGATION, CACHE)
    );
}
