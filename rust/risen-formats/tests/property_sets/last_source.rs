use super::*;
use risen_formats::{document, project::restore_documents, references::Index};

const LAYER: &str = "data/common/projects/World/edit.lrent";
const PROJECTS: &str = "data/common/projects";

fn source() -> Lrent {
    let mut layer = layer(&["eCMesh_PS", "eCIlluminated_PS"]);
    let name = intern(&mut layer.archive.strings, "");
    let context = layer.context_mut().unwrap();
    context.hierarchy[1] = (0, 2);
    context.entities[2].local_matrix = context.entities[2].world_matrix;
    let owner = &mut context.entities[1];
    owner.name = name;
    owner.save_game_relevant = Some(0);
    owner.geo_box = owner.world_box;
    owner.geo_sphere = owner.world_sphere;
    context.translate(1, [80., 0., 0.]).unwrap();
    layer
}

fn plan(layer: &Lrent, graph: &Index) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        layer,
        1,
        &[Edit::Remove("eCMesh_PS".into())],
        &mut Assets::default(),
        graph,
        LAYER,
    )
}

#[test]
fn independent_mesh_leaf_removal_saves_and_restores_staged_and_installed() {
    let game = ReferenceGame::new();
    let layer = source();
    let path = game.write("edit", &layer);
    let vfs = GameVfs::open(&game.0).unwrap();
    let graph = Index::from_vfs(&vfs, PROJECTS).unwrap();
    let plan = plan(&layer, &graph).unwrap();
    let bounds = plan.report().bounds.as_ref().unwrap();
    assert!(!bounds.approximate);
    assert!(!plan.report().conservative_aggregate_bounds);
    assert_eq!(bounds.local_box, [89., -1., -1., 91., 1., 1.]);

    let after = Lrent::read(plan.after_bytes()).unwrap();
    let before_owner = &layer.entities()[1];
    let owner = &after.entities()[1];
    assert_eq!(owner.set_classes(after.strings()), ["eCIlluminated_PS"]);
    let mut old_peer = Writer::default();
    let mut new_peer = Writer::default();
    before_owner.property_sets[1].object.write(&mut old_peer);
    owner.property_sets[0].object.write(&mut new_peer);
    assert_eq!(old_peer.buf, new_peer.buf);
    assert_eq!(owner.local_matrix, before_owner.local_matrix);
    assert_eq!(owner.world_matrix, before_owner.world_matrix);
    assert_eq!(owner.data_changed, before_owner.data_changed);
    assert_eq!(owner.id, before_owner.id);
    assert_eq!(owner.save_game_relevant, Some(0));
    assert_eq!(owner.unknown_b3, 0);
    assert_eq!(owner.world_box, [179., -1., -1., 181., 1., 1.]);
    assert_eq!(owner.geo_box, owner.world_box);
    assert_eq!(owner.world_sphere, owner.geo_sphere);
    assert_eq!(after.entities()[0].geo_box, [-101., -1., -1., 181., 1., 1.]);
    assert_eq!(
        after.context().unwrap().context_box,
        Some(after.entities()[0].geo_box)
    );
    assert_eq!(after.strings(), layer.strings());

    let baseline = layer.write();
    let target = Target::mounted(&vfs, vfs.find(PROJECTS, LAYER).unwrap(), &baseline).unwrap();
    let staged_path = game.0.join("risen-mods/stage/edit.lrent");
    for out in [Some(staged_path.as_path()), None] {
        let saved = plan.save_plan(&target, out).unwrap().apply().unwrap();
        let target_path = out.unwrap_or(&path);
        let bytes = std::fs::read(target_path).unwrap();
        assert_eq!(bytes, plan.after_bytes());
        assert_eq!(Lrent::read(&bytes).unwrap().write(), bytes);
        restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), baseline);
        assert!(!staged_path.exists());
    }
}

#[test]
fn last_source_serializes_native_affine_rounding() {
    use risen_formats::bounds::hierarchy::preview_world_node_update;

    let game = ReferenceGame::new();
    let mut layer = source();
    let context = layer.context_mut().unwrap();
    let owner = &mut context.entities[1];
    let matrix = [
        1.13, 0.37, 0.21, 0., 0.23, 0.81, -0.4, 0., 0.16, 0.2, 0.91, 0., 2.3, 4.6, 7.4, 1.,
    ];
    owner.local_matrix = matrix;
    owner.world_matrix = matrix;
    owner.world_box = transform_box(owner.local_box, &matrix);
    owner.world_sphere = box_sphere(owner.world_box);
    owner.geo_box = owner.world_box;
    owner.geo_sphere = owner.world_sphere;
    context.update_root_bounds();
    game.write("edit", &layer);
    let graph = Index::from_vfs(&GameVfs::open(&game.0).unwrap(), PROJECTS).unwrap();
    let plan = plan(&layer, &graph).unwrap();
    let local = plan.report().bounds.as_ref().unwrap().local_box;
    let preview =
        preview_world_node_update(local, &matrix, layer.entities()[1].world_box, true).unwrap();
    assert_ne!(preview.world_box, transform_box(local, &matrix));
    let after = Lrent::read(plan.after_bytes()).unwrap();
    assert_eq!(
        after.entities()[1].world_box.map(f32::to_bits),
        preview.world_box.map(f32::to_bits)
    );
    assert_eq!(
        after.entities()[1].world_sphere,
        preview.replacement_sphere.unwrap()
    );
}

#[test]
fn last_source_refuses_unreviewed_owner_and_reference_scope_before_planning() {
    let game = ReferenceGame::new();
    let original = source();
    game.write("edit", &original);
    assert!(
        plan(&original, &game.graph())
            .unwrap_err()
            .contains("complete mounted project")
    );

    for mode in [
        "named",
        "save_relevant",
        "creator",
        "children",
        "authored_root",
    ] {
        let mut layer = original.clone();
        let name = intern(&mut layer.archive.strings, "ScriptTarget");
        let context = layer.context_mut().unwrap();
        let owner = &mut context.entities[1];
        match mode {
            "named" => owner.name = name,
            "save_relevant" => owner.save_game_relevant = Some(1),
            "creator" => {
                owner.creator = Creator::Proxy(EntityProxy {
                    version: 1,
                    id: Some(owner.id),
                })
            }
            "children" => context.hierarchy[1] = (1, 2),
            "authored_root" => context.entities[0].geo_box[3] += 10.,
            _ => unreachable!(),
        }
        let expected = if mode == "authored_root" {
            "consistent owner"
        } else {
            "top-level mesh leaf"
        };
        let path = game.write("edit", &layer);
        let vfs = GameVfs::open(&game.0).unwrap();
        let graph = Index::from_vfs(&vfs, PROJECTS).unwrap();
        let before = layer.write();
        let error = plan(&layer, &graph).unwrap_err();
        assert!(error.contains(expected), "{mode}: {error}");
        assert_eq!(layer.write(), before);
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
}

#[test]
fn last_source_save_rechecks_merged_references_and_destination() {
    let game = ReferenceGame::new();
    let layer = source();
    let path = game.write("edit", &layer);
    let peer = super::layer(&["eCIlluminated_PS"]);
    let peer_path = game.write("peer", &peer);
    let mut added_reference = peer.clone();
    add_reference(
        &mut added_reference,
        "Owner",
        "eCEntityProxy",
        proxy_bytes(layer.entities()[1].id),
    );
    let vfs = GameVfs::open(&game.0).unwrap();
    let graph = Index::from_vfs(&vfs, PROJECTS).unwrap();
    let plan = plan(&layer, &graph).unwrap();
    let before = layer.write();
    let target = Target::mounted(&vfs, vfs.find(PROJECTS, LAYER).unwrap(), &before).unwrap();
    for reverse in [false, true] {
        let removal = plan.save_plan(&target, None).unwrap();
        let edit = document::Plan::write(
            &game.0,
            &peer_path,
            Some(peer.write()),
            added_reference.write(),
            false,
        )
        .unwrap();
        let (mut combined, rest) = if reverse {
            (edit, removal)
        } else {
            (removal, edit)
        };
        combined.merge(rest).unwrap();
        let error = combined.apply().unwrap_err().to_string();
        assert!(error.contains("incoming GUID"), "{error}");
    }
    let other = game.0.join("data/common/projects/World/other.lrent");
    let wrong_target = plan.save_plan(&target, Some(&other)).unwrap();
    assert!(
        wrong_target
            .apply()
            .unwrap_err()
            .to_string()
            .contains("must save its planned layer")
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(std::fs::read(&peer_path).unwrap(), peer.write());
    assert!(!other.exists());
    assert!(!game.0.join("risen-mods/backup").exists());

    let mut unrelated = peer.clone();
    unrelated.context_mut().unwrap().entities[1].enabled = 0;
    let mut removal = plan.save_plan(&target, None).unwrap();
    removal
        .merge(
            document::Plan::write(
                &game.0,
                &peer_path,
                Some(peer.write()),
                unrelated.write(),
                false,
            )
            .unwrap(),
        )
        .unwrap();
    let saved = removal.apply().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), plan.after_bytes());
    assert_eq!(std::fs::read(&peer_path).unwrap(), unrelated.write());
    restore_documents(&saved.backup.unwrap(), false).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(std::fs::read(&peer_path).unwrap(), peer.write());
}
