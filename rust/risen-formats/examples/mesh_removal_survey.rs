//! Replay the direct removal dispatch on exact mounted property-set lists.
#[path = "census/mod.rs"]
mod census;

use census::Document;
use risen_formats::{
    bounds::{
        hierarchy::preview_dynamic_local_boundary,
        mesh_lod::{MeshRemovalPreview, MeshRemovalSet, preview_mesh_removal},
    },
    lrent::{Creator, EMPTY_BOX},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const MESH: &str = "eCMesh_PS";
const LIGHT: &str = "eCIlluminated_PS";
const BODY: &str = "eCRigidBody_PS";

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Dispatch {
    MissingClass,
    MissingTypeSlot,
    Remove {
        index: usize,
        notification_count: usize,
        cycle_owner_cache: bool,
        remaining_has_listener: Option<bool>,
    },
}

#[derive(Serialize)]
struct Group<'a> {
    source: &'static str,
    classes: Vec<&'a str>,
    owners: usize,
    mesh_index: usize,
    uncached: Dispatch,
    cached: Dispatch,
}

#[derive(Serialize)]
struct Fixture<'a> {
    classes: &'a [&'a str],
    mesh_index: Option<usize>,
    cached: bool,
    result: Result<Dispatch, &'static str>,
}

#[derive(Serialize)]
struct BoundaryCase {
    location: String,
    source: &'static str,
    retained_sets: usize,
    translation: [u32; 3],
    stored_box: [u32; 6],
    explicit_refresh_box: [u32; 6],
}

#[derive(Serialize)]
struct Report<'a> {
    exact_documents: usize,
    groups: Vec<Group<'a>>,
    fixtures: Vec<Fixture<'a>>,
    empty_after_removal: Vec<BoundaryCase>,
}

fn replay(classes: &[&str], index: Option<usize>, cached: bool) -> Result<Dispatch, &'static str> {
    let sets = classes
        .iter()
        .map(|&class| MeshRemovalSet {
            class,
            is_listener: match class {
                MESH => Some(false),
                LIGHT | BODY => Some(true),
                _ => None,
            },
        })
        .collect::<Vec<_>>();
    Ok(match preview_mesh_removal(&sets, index, cached)? {
        MeshRemovalPreview::MissingClass => Dispatch::MissingClass,
        MeshRemovalPreview::MissingTypeSlot => Dispatch::MissingTypeSlot,
        MeshRemovalPreview::Remove {
            index,
            notification_count,
            cycle_owner_cache,
            remaining_has_listener,
        } => Dispatch::Remove {
            index,
            notification_count,
            cycle_owner_cache,
            remaining_has_listener,
        },
    })
}

fn record<'a>(
    groups: &mut BTreeMap<(&'static str, Vec<&'a str>), usize>,
    source: &'static str,
    classes: Vec<&'a str>,
) -> Result<bool, &'static str> {
    let count = classes.iter().filter(|&&class| class == MESH).count();
    match count {
        0 => Ok(false),
        1 => {
            *groups.entry((source, classes)).or_default() += 1;
            Ok(true)
        }
        _ => Err("duplicate mounted mesh property-set class"),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("mesh_removal_survey GAME")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let vfs = GameVfs::open(game)?;
    let documents = census::documents(&vfs)?;
    let mut creators = BTreeMap::<_, Vec<_>>::new();
    for (_, document) in &documents {
        if let Document::Template(template) = document {
            for (at, entity) in template.entities.iter().enumerate() {
                let kind = match (at, entity.ref_template.is_some()) {
                    (0, _) => "layer_root_creator",
                    (_, true) => "layer_alias_creator",
                    (_, false) => "layer_direct_creator",
                };
                creators.entry(entity.id.guid).or_default().push(kind);
            }
        }
    }

    let mut groups = BTreeMap::new();
    let mut boundaries = Vec::new();
    for (path, document) in &documents {
        match document {
            Document::Layer(layer) => {
                for (at, entity) in layer.entities().iter().enumerate().skip(1) {
                    let id = match &entity.creator {
                        Creator::Proxy(proxy) => proxy.id,
                        Creator::Old { id, .. } => *id,
                    };
                    let source = match id {
                        None => "layer_no_creator",
                        Some(id) => match creators.get(&id.guid).map(Vec::as_slice) {
                            None => "layer_missing_creator",
                            Some([kind]) => *kind,
                            Some(_) => "layer_ambiguous_creator",
                        },
                    };
                    let classes = entity.set_classes(layer.strings());
                    let empty_after_removal =
                        classes.iter().all(|&class| matches!(class, MESH | LIGHT));
                    let retained_sets = classes.len().saturating_sub(1);
                    let has_mesh = record(&mut groups, source, classes)?;
                    if has_mesh && empty_after_removal {
                        let translation = entity.local_matrix[12..15].try_into().unwrap();
                        let bounds = preview_dynamic_local_boundary(
                            &vec![EMPTY_BOX; retained_sets],
                            translation,
                        )?;
                        boundaries.push(BoundaryCase {
                            location: format!("{path}#{at}"),
                            source,
                            retained_sets,
                            translation: translation.map(f32::to_bits),
                            stored_box: entity.local_box.map(f32::to_bits),
                            explicit_refresh_box: bounds.map(f32::to_bits),
                        });
                    }
                }
            }
            Document::Template(template) => {
                for entity in template
                    .entities
                    .iter()
                    .skip(1)
                    .filter(|e| e.ref_template.is_none())
                {
                    record(
                        &mut groups,
                        "template_direct",
                        entity.set_classes(template.strings()),
                    )?;
                }
            }
        }
    }

    let groups = groups
        .into_iter()
        .map(|((source, classes), owners)| {
            let mesh_index = classes.iter().position(|&class| class == MESH).unwrap();
            Ok(Group {
                source,
                owners,
                mesh_index,
                uncached: replay(&classes, Some(mesh_index), false)?,
                cached: replay(&classes, Some(mesh_index), true)?,
                classes,
            })
        })
        .collect::<Result<_, &'static str>>()?;
    let fixtures: &[(&[&str], Option<usize>, bool)] = &[
        (&[], None, true),
        (&["ecmesh_ps", LIGHT], Some(0), false),
        (&[LIGHT, MESH], None, true),
        (&[LIGHT, MESH], Some(255), true),
        (&[LIGHT, MESH], Some(2), true),
        (&[LIGHT, MESH], Some(0), true),
        (&[MESH], Some(0), false),
        (&[LIGHT, MESH], Some(1), true),
        (&[MESH, "eCCollisionShape_PS"], Some(0), false),
        (&[MESH, "eCCollisionShape_PS", LIGHT], Some(0), true),
    ];
    let fixtures = fixtures
        .iter()
        .map(|&(classes, mesh_index, cached)| Fixture {
            classes,
            mesh_index,
            cached,
            result: replay(classes, mesh_index, cached),
        })
        .collect();
    let report = Report {
        exact_documents: documents.len(),
        groups,
        fixtures,
        empty_after_removal: boundaries,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
