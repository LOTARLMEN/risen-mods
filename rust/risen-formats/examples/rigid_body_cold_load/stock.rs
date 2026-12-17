//! Compare stock crate placements with the creator and compiled navigation records.
use super::{COLLIDER, CRATE};
use risen_formats::{
    archive::{Archive, StrRef},
    bin_io::Writer,
    bounds, collision,
    lrent::{Creator, DynamicEntity, Lrent, PropertyId},
    property_sets::collider,
    props::PropertyObject,
    references::{Index, Key, Namespace},
    registry::{self, FileKind, Resolution},
    strs::StrWalk,
    tple::Tple,
    vfs::GameVfs,
    xnav::Grid,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, path::Path};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const NAVIGATION: &str = "data/compiled/navigation";
const CRATE_NAME: &str = "Obj_Dec_Crate_01";
const CIRCLE: &str = "gCCollisionCircle_PS";
type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(super) fn inspect(game: &Path) -> Result<()> {
    let vfs = GameVfs::open(game)?;
    let template = Tple::read(&vfs.read(vfs.find(TEMPLATES, CRATE)?)?)?;
    let creator = template
        .template()
        .ok_or("crate creator is not a direct template")?;
    let stock_classes = creator.set_classes(template.strings());
    let stock_circle = creator
        .sets
        .iter()
        .find(|set| set.object.class(template.strings()) == CIRCLE)
        .ok_or("missing stock crate circle")?;
    let creator_circle_enabled = circle_enabled(&stock_circle.object, template.strings())?;
    let stock_collider = creator
        .sets
        .iter()
        .find(|set| set.object.class(template.strings()) == COLLIDER)
        .ok_or("missing stock crate collider")?;
    let stock_collider = resolved_object(&stock_collider.object, template.strings())?;
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator.id.guid,
    };
    let references = Index::from_vfs(&vfs, PROJECTS)?;
    assert_eq!(
        references.require(creator_key)?.document,
        CRATE.to_ascii_lowercase()
    );
    let links = references.incoming(creator_key).collect::<Vec<_>>();
    // Include renamed instances via creator edges and name-only matches as controls.
    let mut candidates = BTreeMap::<&str, std::collections::BTreeSet<usize>>::new();
    for node in references.nodes().filter(|node| {
        node.key.namespace == Namespace::Entity && node.name.eq_ignore_ascii_case(CRATE_NAME)
    }) {
        candidates
            .entry(&node.document)
            .or_default()
            .insert(node.entity);
    }
    for edge in links.iter().filter(|edge| {
        edge.source.document.ends_with(".lrent") && edge.source.field.ends_with("/creator")
    }) {
        candidates.entry(&edge.source.document).or_default().insert(
            edge.source
                .entity
                .ok_or("crate creator edge lacks a placement")?,
        );
    }

    let registry = registry::Index::from_vfs(&vfs)?;
    let mut selected = BTreeMap::<String, Vec<String>>::new();
    for world in registry.files().filter(|file| file.kind == FileKind::World) {
        for sector in registry.world_view(&world.path)?.sectors {
            if sector.selected_by_world
                && sector.listed_value
                && sector.sector_enabled == Some(1)
                && sector.sector_startup_enabled == Some(true)
            {
                for layer in sector.layers {
                    if let Resolution::Unique(path) = layer.resolution {
                        selected.entry(path).or_default().push(world.path.clone());
                    }
                }
            }
        }
    }
    let (cache_paths, cached) = caches(&vfs)?;
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut owners = Vec::new();
    for (path, indices) in &candidates {
        let entry = vfs.find(PROJECTS, path)?;
        let layer = Lrent::read(&vfs.read(entry)?)?;
        let context = layer.context().ok_or("missing stock crate context")?;
        let strings = layer.strings();
        for &at in indices {
            let owner = context.entities.get(at).ok_or("missing crate owner")?;
            let key = Key {
                namespace: Namespace::Entity,
                guid: owner.id.guid,
            };
            let binding = references.require(key)?;
            assert_eq!((&binding.document as &str, binding.entity), (*path, at));
            let classes = owner.set_classes(strings);
            let direct =
                matches!(&owner.creator, Creator::Proxy(proxy) if proxy.id == Some(creator.id));
            let object = |class| {
                owner
                    .property_sets
                    .iter()
                    .find(|set| set.object.class(strings) == class)
                    .map(|set| &set.object)
            };
            let collider = object(COLLIDER)
                .map(|object| -> Result<_> {
                    let schema = collider::check_collider_schema(object, strings)?;
                    let groups = collision::shapes(object, strings)?
                        .iter()
                        .map(|shape| shape.group)
                        .collect::<Vec<_>>();
                    Ok(json!({
                        "group": bounds::enum_value(object, strings, "Group"),
                        "groups": groups,
                        "kinds": schema.shapes.iter().map(|shape| shape.kind).collect::<Vec<_>>(),
                        "matches_creator": resolved_object(object, strings)? == stock_collider,
                    }))
                })
                .transpose()?;
            let enabled = object(CIRCLE)
                .map(|circle| circle_enabled(circle, strings))
                .transpose()?;
            let cache = cached
                .get(&owner.id.guid)
                .into_iter()
                .flatten()
                .map(|record| {
                    assert_eq!(record.0, owner.id);
                    &record.1
                })
                .collect::<Vec<_>>();
            let worlds = selected.get(*path);
            let (incoming, named) = (
                references.incoming(key).count(),
                references.incoming_names(key).count(),
            );
            for (label, condition) in [
                (
                    "named_crate",
                    layer
                        .archive
                        .str(owner.name)
                        .eq_ignore_ascii_case(CRATE_NAME),
                ),
                ("direct_stock_creator", direct),
                (
                    "matching_creator_date",
                    direct && owner.data_changed == creator.data_changed,
                ),
                ("matching_creator_classes", classes == stock_classes),
                (
                    "matching_creator_collider",
                    collider
                        .as_ref()
                        .is_some_and(|c| c["matches_creator"] == true),
                ),
                (
                    "top_level_leaf",
                    context.parent(at) == Some(0) && context.subtree(at).len() == 1,
                ),
                ("rigid_world_pose", rigid_pose(owner)),
                (
                    "in_active_startup_sector",
                    worlds.is_some_and(|worlds| worlds.len() == 1),
                ),
                ("collision_circle_enabled", enabled == Some(true)),
                ("collision_circle_disabled", enabled == Some(false)),
                ("circle_in_mounted_cache", !cache.is_empty()),
                (
                    "circle_with_cached_area",
                    cache.iter().any(|row| row["areas"].as_u64().unwrap() != 0),
                ),
                ("known_incoming_reference", incoming != 0 || named != 0),
            ] {
                *counts.entry(label).or_default() += usize::from(condition);
            }
            owners.push(json!({
                "path":path,"index":at,"id":owner.id.text(),"classes":classes,"direct_creator":direct,
                "same_creator_date":owner.data_changed == creator.data_changed,"collider":collider,
                "rigid_world_pose":rigid_pose(owner),"position":owner.position(),
                "parent":context.parent(at),"subtree_count":context.subtree(at).len(),"worlds":worlds,
                "circle_enabled":enabled,"cache":cache,"incoming_guids":incoming,"incoming_names":named
            }));
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "exact_documents":references.document_count(),"reference_gaps":references.gaps().len(),
            "registry_gaps":registry.gaps().len(),"cache_paths":cache_paths,
            "creator":creator.id.text(),"creator_classes":stock_classes,
            "creator_circle_enabled":creator_circle_enabled,
            "non_placement_creator_links":links.iter().filter(|edge| !edge.source.field.ends_with("/creator")).count(),
            "layers":candidates.len(),"placements":owners.len(),"counts":counts,"owners":owners
        }))?
    );
    Ok(())
}

fn circle_enabled(circle: &PropertyObject, strings: &[String]) -> Result<bool> {
    collision::checked_boolean(circle, strings, "EnabledAsObstacle")?
        .ok_or_else(|| "missing EnabledAsObstacle on crate circle".into())
}

type CachedCircle = (PropertyId, Value);

fn caches(vfs: &GameVfs) -> Result<(Vec<String>, BTreeMap<[u8; 16], Vec<CachedCircle>>)> {
    let mut paths = Vec::new();
    let mut owners = BTreeMap::<_, Vec<_>>::new();
    for entry in vfs.files(NAVIGATION, ".xnav") {
        let bytes = vfs.read(entry)?;
        let archive = Archive::read(&bytes)?;
        let grid = Grid::read(&archive)?;
        let geometry = grid.geometry()?;
        assert_eq!(archive.write(), bytes);
        assert_eq!(grid.reconstructed_body(), archive.body);
        assert_eq!(geometry.reconstructed_graph(), grid.remaining_graph());
        paths.push(entry.path.clone());
        for (row, circle) in geometry.collision_circles().iter().enumerate() {
            owners.entry(circle.entity_id.guid).or_default().push((
                circle.entity_id,
                json!({"file":entry.path,"row":row,"areas":circle.zone_ids.len()}),
            ));
        }
    }
    Ok((paths, owners))
}

fn resolved_object(object: &PropertyObject, strings: &[String]) -> Result<(Vec<String>, Vec<u8>)> {
    let mut canonical = Vec::<String>::new();
    let mut remap = |id: &mut StrRef| {
        let name = &strings[id.0 as usize];
        let index = canonical
            .iter()
            .position(|old| old == name)
            .unwrap_or_else(|| {
                canonical.push(name.clone());
                canonical.len() - 1
            });
        id.0 = index.try_into().expect("canonical string index");
    };
    let mut object = object.clone();
    let mut walk = StrWalk::new(strings, &mut remap);
    walk.object(&mut object);
    assert!(walk.unknown.is_empty());
    let mut writer = Writer::default();
    object.write(&mut writer);
    Ok((canonical, writer.buf))
}

fn rigid_pose(entity: &DynamicEntity) -> bool {
    let m = &entity.world_matrix;
    let dot = |a: usize, b: usize| (0..3).map(|i| m[a * 4 + i] * m[b * 4 + i]).sum::<f32>();
    let orthonormal =
        (0..3).all(|a| (a..3).all(|b| (dot(a, b) - f32::from(u8::from(a == b))).abs() < 0.0001));
    let determinant = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[1] * (m[4] * m[10] - m[6] * m[8])
        + m[2] * (m[4] * m[9] - m[5] * m[8]);
    m.iter().all(|value| value.is_finite())
        && [m[3], m[7], m[11], m[15]] == [0., 0., 0., 1.]
        && orthonormal
        && (determinant - 1.).abs() < 0.0001
}
