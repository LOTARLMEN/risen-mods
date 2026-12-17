//! Compare archived instance inputs and direct creator inputs after mesh removal.
#[path = "census/mod.rs"]
mod census;

use census::Document;
use risen_formats::{
    bounds::{
        hierarchy::{
            AttachedBoundaryInput, ParentBoundaryUpdate, preview_attached_boundary_refresh,
        },
        physical::{
            OVERFLOWED_EMPTY_COLLIDER_BOX, PhysicalBoundaryOwner, PhysicalBoundarySet,
            preview_physical_local_boundary,
        },
    },
    lrent::{Creator, DynamicContext},
    property_sets::{collider, rigid_body},
    props::PropertyObject,
    tple::TemplateEntity,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const MESH: &str = "eCMesh_PS";
const LIGHT: &str = "eCIlluminated_PS";
const COLLIDER: &str = "eCCollisionShape_PS";
const BODY: &str = "eCRigidBody_PS";

type Counts = BTreeMap<String, usize>;
type BoxBits = [u32; 6];

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum WireSet {
    Illumination,
    Collider(Vec<WireShape>),
    RigidBody,
}

#[derive(Serialize)]
struct WireShape {
    bounds: BoxBits,
    overrides: bool,
}

enum Set {
    Illumination,
    Collider(Vec<collider::ShapeData>),
    RigidBody,
}

struct CreatorEntry<'a> {
    location: String,
    entity: &'a TemplateEntity,
    strings: &'a [String],
}

#[derive(Serialize)]
struct CallbackResult {
    outputs: Vec<BoxBits>,
    local_box: BoxBits,
}

#[derive(Serialize)]
struct CreatorReplay {
    location: String,
    sets: Vec<WireSet>,
    attached_to_template: Result<CallbackResult, String>,
    transferred_to_instance: Result<CallbackResult, String>,
}

#[derive(Serialize)]
struct Case {
    location: String,
    world_axis: [u32; 3],
    local_translation: [u32; 3],
    stored: BoxBits,
    sets: Vec<WireSet>,
    instance: Result<CallbackResult, String>,
    creator: Result<CreatorReplay, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attached_refresh: Option<AttachedRefresh>,
}

#[derive(Serialize)]
struct AttachedRefresh {
    parent_index: usize,
    original_tree: BoxBits,
    node: NodeReplay,
    propagation: ParentReplay,
}

#[derive(Serialize)]
struct NodeReplay {
    local_box: BoxBits,
    matrix: [u32; 16],
    previous_box: BoxBits,
    tree_valid: bool,
    world_box: BoxBits,
    replacement_sphere: Option<[u32; 4]>,
    error: Option<&'static str>,
}

#[derive(Serialize)]
struct ParentReplay {
    world_node: BoxBits,
    previous_tree: BoxBits,
    children: Vec<BoxBits>,
    parent: ParentBox,
    world_tree: BoxBits,
    action: &'static str,
    widened: Option<BoxBits>,
}

#[derive(Serialize)]
struct ParentBox {
    entity: BoxBits,
}

#[derive(Serialize)]
struct Report {
    exact_documents: usize,
    instance_selection: Counts,
    instances: Vec<Case>,
}

fn parse_retained_sets<'a>(
    objects: impl IntoIterator<Item = &'a PropertyObject>,
    strings: &[String],
) -> Result<Vec<Set>, String> {
    let mut sets = Vec::new();
    let mut previous_type = 0;
    for object in objects {
        let (kind, set) = match object.class(strings) {
            MESH => continue,
            LIGHT => (61, Set::Illumination),
            COLLIDER => (
                14,
                Set::Collider(collider::check_collider_schema(object, strings)?.shapes),
            ),
            BODY => {
                rigid_body::check_rigid_body_schema(object, strings)?;
                (13, Set::RigidBody)
            }
            _ => return Err("other retained property set".into()),
        };
        if kind <= previous_type {
            return Err("retained property sets lack unique native type order".into());
        }
        previous_type = kind;
        sets.push(set);
    }
    Ok(sets)
}

fn wire_sets(sets: &[Set]) -> Vec<WireSet> {
    sets.iter()
        .map(|set| match set {
            Set::Illumination => WireSet::Illumination,
            Set::Collider(shapes) => WireSet::Collider(
                shapes
                    .iter()
                    .map(|shape| WireShape {
                        bounds: shape.outer_aabb.map(f32::to_bits),
                        overrides: shape.override_entity_aabb,
                    })
                    .collect(),
            ),
            Set::RigidBody => WireSet::RigidBody,
        })
        .collect()
}

fn preview(owner: PhysicalBoundaryOwner<'_>, sets: &[Set]) -> Result<CallbackResult, String> {
    let sets = sets
        .iter()
        .map(|set| match set {
            Set::Illumination => PhysicalBoundarySet::Illumination,
            Set::Collider(shapes) => PhysicalBoundarySet::Collider(shapes),
            Set::RigidBody => PhysicalBoundarySet::RigidBody,
        })
        .collect::<Vec<_>>();
    let out = preview_physical_local_boundary(owner, &sets)?;
    Ok(CallbackResult {
        outputs: out
            .outputs
            .into_iter()
            .map(|bounds| bounds.map(f32::to_bits))
            .collect(),
        local_box: out.local_box.map(f32::to_bits),
    })
}

fn compare_creator(
    entry: &CreatorEntry<'_>,
    owner: PhysicalBoundaryOwner<'_>,
    instance_classes: &[&str],
) -> Result<CreatorReplay, String> {
    if entry.entity.ref_template.is_some() {
        return Err("creator is a reference template".into());
    }
    let mut source_classes = entry.entity.set_classes(entry.strings);
    if !source_classes.contains(&MESH) {
        return Err("creator has no mesh to remove".into());
    }
    let mut instance_classes = instance_classes.to_vec();
    source_classes.sort_unstable();
    instance_classes.sort_unstable();
    if source_classes != instance_classes {
        return Err("creator and instance class lists differ".into());
    }
    let sets = parse_retained_sets(
        entry.entity.sets.iter().map(|set| &set.object),
        entry.strings,
    )?;
    Ok(CreatorReplay {
        location: entry.location.clone(),
        sets: wire_sets(&sets),
        attached_to_template: preview(PhysicalBoundaryOwner::DirectTemplate, &sets),
        transferred_to_instance: preview(owner, &sets),
    })
}

fn attached_refresh(
    context: &DynamicContext,
    at: usize,
    local_box: BoxBits,
) -> Result<AttachedRefresh, String> {
    let entity = &context.entities[at];
    let parent_index = context.parent(at).ok_or("overflow case has no parent")?;
    let parent = context
        .entities
        .get(parent_index)
        .ok_or("invalid parent index")?;
    let child_trees = context
        .children(at)
        .into_iter()
        .map(|i| {
            context
                .entities
                .get(i)
                .map(|entity| entity.geo_box)
                .ok_or("invalid child index")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some([_, _, tree_flag @ 0..=1]) = entity.flags_4000_8000_10000 else {
        return Err("overflow case lacks a canonical tree-valid flag".into());
    };
    let input = AttachedBoundaryInput {
        world_matrix: &entity.world_matrix,
        previous_world_node: entity.world_box,
        previous_world_tree: entity.geo_box,
        tree_valid: tree_flag == 1,
        child_trees: &child_trees,
        parent_tree: parent.geo_box,
    };
    let result = preview_attached_boundary_refresh(local_box.map(f32::from_bits), input)?;
    let replacement_sphere = result.node.replacement_sphere.map(|b| b.map(f32::to_bits));
    let (action, widened) = match result.parent.parent_update {
        ParentBoundaryUpdate::Widen(box_) => ("widen", Some(box_.map(f32::to_bits))),
        ParentBoundaryUpdate::Retain => ("retain", None),
        ParentBoundaryUpdate::Rebuild => ("rebuild", None),
        ParentBoundaryUpdate::SetContextBox => return Err("expected an attached owner".into()),
    };
    Ok(AttachedRefresh {
        parent_index,
        original_tree: entity.geo_box.map(f32::to_bits),
        node: NodeReplay {
            local_box,
            matrix: entity.world_matrix.map(f32::to_bits),
            previous_box: entity.world_box.map(f32::to_bits),
            tree_valid: input.tree_valid,
            world_box: result.node.world_box.map(f32::to_bits),
            replacement_sphere,
            error: None,
        },
        propagation: ParentReplay {
            world_node: if replacement_sphere.is_some() {
                result.node.world_box
            } else {
                entity.world_box
            }
            .map(f32::to_bits),
            previous_tree: result.tree_before_parent_update.map(f32::to_bits),
            children: child_trees.iter().map(|b| b.map(f32::to_bits)).collect(),
            parent: ParentBox {
                entity: parent.geo_box.map(f32::to_bits),
            },
            world_tree: result.parent.world_tree.map(f32::to_bits),
            action,
            widened,
        },
    })
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("physical_boundary_refresh_survey GAME")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let vfs = GameVfs::open(game)?;
    let documents = census::documents(&vfs)?;
    let mut creators = BTreeMap::<_, Vec<_>>::new();
    for (path, document) in &documents {
        if let Document::Template(template) = document {
            for (at, entity) in template.entities.iter().enumerate() {
                creators
                    .entry(entity.id.guid)
                    .or_default()
                    .push(CreatorEntry {
                        location: format!("{path}#{at}"),
                        entity,
                        strings: template.strings(),
                    });
            }
        }
    }

    let mut report = Report {
        exact_documents: documents.len(),
        instance_selection: Counts::new(),
        instances: Vec::new(),
    };
    for (path, document) in &documents {
        let Document::Layer(layer) = document else {
            continue;
        };
        for (at, entity) in layer.entities().iter().enumerate().skip(1) {
            let classes = entity.set_classes(layer.strings());
            if !classes.contains(&MESH) || !(classes.contains(&COLLIDER) || classes.contains(&BODY))
            {
                continue;
            }
            let sets = match parse_retained_sets(
                entity.property_sets.iter().map(|set| &set.object),
                layer.strings(),
            ) {
                Ok(sets) => sets,
                Err(reason) => {
                    *report.instance_selection.entry(reason).or_default() += 1;
                    continue;
                }
            };
            *report
                .instance_selection
                .entry("replay".into())
                .or_default() += 1;
            let local_translation = entity.local_matrix[12..15].try_into().unwrap();
            let owner = PhysicalBoundaryOwner::Dynamic {
                world: &entity.world_matrix,
                local_translation,
                has_visual: false,
            };
            let creator_id = match &entity.creator {
                Creator::Proxy(proxy) => proxy.id,
                Creator::Old { id, .. } => *id,
            };
            let creator = match creator_id {
                None => Err("instance has no creator".into()),
                Some(id) => match creators.get(&id.guid).map(Vec::as_slice) {
                    None => Err("creator is missing".into()),
                    Some([entry]) => compare_creator(entry, owner, &classes),
                    Some(_) => Err("creator is ambiguous".into()),
                },
            };
            let instance = preview(owner, &sets);
            let overflow_bits = OVERFLOWED_EMPTY_COLLIDER_BOX.map(f32::to_bits);
            let attached_refresh = match &instance {
                Ok(result) if result.outputs.contains(&overflow_bits) => Some(attached_refresh(
                    layer.context().ok_or("missing layer context")?,
                    at,
                    result.local_box,
                )?),
                _ => None,
            };
            report.instances.push(Case {
                location: format!("{path}#{at}"),
                world_axis: entity.world_matrix[..3]
                    .try_into()
                    .map(|axis: [f32; 3]| axis.map(f32::to_bits))?,
                local_translation: local_translation.map(f32::to_bits),
                stored: entity.local_box.map(f32::to_bits),
                sets: wire_sets(&sets),
                instance,
                creator,
                attached_refresh,
            });
        }
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
