//! Template bounds: model resource bounds plus property-set contributions (not collision simulation).
use crate::lrent::{EMPTY_BOX, box_union};
use crate::props::PropertyObject;
use crate::tple::Tple;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};
pub mod mesh_lod;
pub mod collider;
pub mod simple;
pub mod spatial;
pub mod navigation;
pub mod anchor;
pub mod particle;
pub mod tree;
pub mod animation;
pub mod special;
pub mod hierarchy;
pub mod physical;
mod transform;

/// Resource provider for complete bounds inspection. A closure provides single headers only;
/// GameVfs can additionally return checked native LOD chains with final-save dependencies.
pub trait Loader {
    fn load(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>, String>;
    fn mesh_lods(&mut self, _file: &str) -> Result<Option<mesh_lod::MeshLods>, String> { Ok(None) }
}
impl<F> Loader for F where F: FnMut(&str, &str) -> Result<Option<([f32; 6], String)>, String> {
    fn load(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>, String> { self(scope, name) }
}

#[derive(Deserialize)]
struct BoundaryCatalogue { classes: Vec<BoundaryClass> }
#[derive(Deserialize)]
struct BoundaryClass {
    class_name: String,
    classification: String,
    constant_box: Option<[f32; 6]>,
    visual: Option<VisualProfile>,
}
#[derive(Deserialize)]
struct VisualProfile { classification: String }
// Only byte-checked constant callbacks are used. An unreviewed native handler must
// not become a zero contribution merely because this inspector has no decoder.
static BOUNDARY_CLASSES: LazyLock<BTreeMap<String, BoundaryClass>> = LazyLock::new(|| {
    let catalogue: BoundaryCatalogue = serde_json::from_str(include_str!("../data/property-set-boundaries-rev2045.json"))
        .expect("checked native boundary catalogue");
    catalogue.classes.into_iter().map(|c| (c.class_name.clone(), c)).collect()
});

/// Native eCEntity::HasVisual, where its result is provable from these authored sets.
/// Some callbacks depend on application state; an unknown result stays unknown unless
/// another set unconditionally provides a visual. This does not authorize any set edit.
pub fn visual_presence(objects: &[&PropertyObject], strings: &[String]) -> Option<bool> {
    let mut unknown = false;
    for object in objects {
        let profile = BOUNDARY_CLASSES.get(object.class(strings)).and_then(|c| c.visual.as_ref());
        let result = match profile.map(|v| v.classification.as_str()) {
            Some("true") => Some(true),
            Some("false") => Some(false),
            Some("not_editor_billboard") => {
                let fields: Vec<_> = object.body.as_ref().into_iter().flat_map(|b| &b.props.list)
                    .filter(|p| strings.get(p.name.0 as usize).is_some_and(|s| s == "EditorBillboard"))
                    .collect();
                match fields.as_slice() {
                    [p] if p.version == 30 && strings.get(p.ty.0 as usize).is_some_and(|s| s == "bool") => {
                        match p.value.as_slice() { [0] => Some(true), [1] => Some(false), _ => None }
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        match result {
            Some(true) => return Some(true),
            Some(false) => {},
            None => unknown = true,
        }
    }
    if unknown { None } else { Some(false) }
}

fn circle_bounds(object: &PropertyObject, strings: &[String]) -> Result<[f32; 6], String> {
    use crate::value::Value;
    crate::property_sets::navigation::check_navigation_schema(object, strings)?;
    let props = &object.body.as_ref().unwrap().props;
    let get = |name| props.typed(strings, name).map_err(|e| e.to_string());
    let (Value::Integer(count), Value::Array(offsets), Value::Array(radii)) =
        (get("CircleCount")?, get("Offset")?, get("Radius")?) else {
            return Err("incomplete collision-circle bounds".into());
        };
    if usize::try_from(count).ok() != Some(offsets.len()) || offsets.len() != radii.len() {
        return Err("collision-circle count/array mismatch".into());
    }
    // Game.dll 0x926283 clears the box first: the origin contributes even to off-center circles.
    let mut b = [0.; 6];
    for (offset, radius) in offsets.iter().zip(&radii) {
        let (Value::Vector3(p), Value::Float(r)) = (&offset.value, &radius.value) else {
            return Err("invalid collision-circle element".into());
        };
        // The native callback explicitly flattens min/max Y back to the offset's Y.
        let part = [p[0] - r, p[1], p[2] - r, p[0] + r, p[1], p[2] + r];
        if !r.is_finite() || *r < 0. || !valid_box(part) {
            return Err("nonfinite or invalid collision-circle extent".into());
        }
        b = box_union(b, part);
    }
    Ok(b)
}

pub fn value<'a>(o: &'a PropertyObject, strings: &[String], name: &str) -> Option<&'a [u8]> {
    Some(&o.body.as_ref()?.props.get(strings, name)?.value)
}

pub fn string_value<'a>(o: &PropertyObject, strings: &'a [String], name: &str) -> Option<&'a str> {
    let b = value(o, strings, name)?;
    strings.get(u16::from_le_bytes(b.get(..2)?.try_into().ok()?) as usize).map(String::as_str)
}

pub fn floats<const N: usize>(o: &PropertyObject, strings: &[String], name: &str) -> Option<[f32; N]> {
    let b = value(o, strings, name)?;
    if b.len() != N * 4 { return None; }
    let v = std::array::from_fn(|k| f32::from_le_bytes(b[k * 4..k * 4 + 4].try_into().unwrap()));
    v.iter().all(|x| x.is_finite()).then_some(v)
}

pub fn enum_value(o: &PropertyObject, strings: &[String], name: &str) -> Option<u32> {
    let b = value(o, strings, name)?;
    (b.len() == 6).then(|| u32::from_le_bytes(b[2..6].try_into().unwrap()))
}

pub fn valid_box(b: [f32; 6]) -> bool {
    b.iter().all(|x| x.is_finite()) && (0..3).all(|k| b[k] <= b[3 + k])
}

// SharedBase Merge keeps the destination's endpoint when the values compare equal.
fn merge_native_box(bounds: &mut [f32; 6], part: [f32; 6]) {
    for axis in 0..3 {
        if part[axis] < bounds[axis] {
            bounds[axis] = part[axis];
        }
        if part[axis + 3] > bounds[axis + 3] {
            bounds[axis + 3] = part[axis + 3];
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bounds {
    pub local_box: [f32; 6],
    pub sources: Vec<String>,
    pub approximate: bool,
    pub(crate) coverage: BoundaryCoverage,
    pub(crate) mesh_guards: Vec<mesh_lod::Guard>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum BoundaryCoverage {
    Incomplete,
    Empty,
    OriginOnly,
    Complete,
}

/// Loader receives (VFS scope, compiled basename). Resources may be absent, but corrupt/ambiguous
/// mounted resources are errors. Bone/particle/tree runtime bounds remain explicitly approximate.
pub fn template_bounds(t: &Tple, mut load: impl FnMut(&str, &str) -> Result<Option<([f32; 6], String)>, String>)
    -> Result<Bounds, String>
{
    let te = t.template().ok_or("multi-template")?;
    object_bounds(&te.sets.iter().map(|s| &s.object).collect::<Vec<_>>(), t.strings(), &mut load)
}

pub fn object_bounds(objects: &[&PropertyObject], strings: &[String], mut load: impl FnMut(&str, &str) -> Result<Option<([f32; 6], String)>, String>)
    -> Result<Bounds, String>
{
    object_bounds_with_loader(objects, strings, &mut load)
}

pub fn object_bounds_with_loader(objects: &[&PropertyObject], strings: &[String], load: &mut impl Loader)
    -> Result<Bounds, String>
{
    inspect_bounds(objects, strings, load, Attachment::Unknown)
}

enum Attachment<'a> { Unknown, Layer(&'a [f32; 16]), Template }

/// Read-only direct-template attachment diagnostic. This models the two reviewed
/// collider/body attachment branches; it does not predict a constructed instance's
/// bounds, resolve template references or change the generic planner's context.
/// Other runtime/resource-dependent callbacks keep their existing incompleteness.
pub fn template_attached_bounds_with_loader(entity: &crate::tple::TemplateEntity,
    strings: &[String], load: &mut impl Loader) -> Result<Bounds, String>
{
    if entity.ref_template.is_some() { return Err("referenced template attachment is unresolved".into()); }
    let objects = entity.sets.iter().map(|s| &s.object).collect::<Vec<_>>();
    inspect_bounds(&objects, strings, load, Attachment::Template)
}

/// Read-only callback model for sets attached to this serialized layer owner. The world
/// matrix supplies the collider's native first-axis scale; templates have no such context.
/// Exact here describes the reviewed authored callback inputs, not live physics or edit eligibility.
pub fn layer_bounds_with_loader(entity: &crate::lrent::DynamicEntity, strings: &[String], load: &mut impl Loader)
    -> Result<Bounds, String>
{
    let objects = entity.property_sets.iter().map(|s| &s.object).collect::<Vec<_>>();
    inspect_bounds(&objects, strings, load, Attachment::Layer(&entity.world_matrix))
}

fn inspect_bounds(objects: &[&PropertyObject], strings: &[String], load: &mut impl Loader,
    attachment: Attachment<'_>) -> Result<Bounds, String>
{
    let mut b = EMPTY_BOX;
    let mut sources = Vec::new();
    let mut origin_sources = 0;
    let mut approximate = false;
    let mut mesh_guards = Vec::new();
    let visual = visual_presence(objects, strings);
    for o in objects {
        match o.class(strings) {
            "eCMesh_PS" => {
                if let Some(file) = string_value(o, strings, "MeshFileName") {
                    let compiled = mesh_lod::compiled_mesh_name(file);
                    if !compiled.is_ascii() || compiled.contains('%') { approximate = true; }
                    if mesh_lod::is_lod_name(file) {
                        if let Some(mesh) = load.mesh_lods(file)? {
                            b = box_union(b, mesh.local_box);
                            sources.extend(mesh.sources);
                            mesh_guards.push(mesh.guard);
                            continue;
                        }
                        approximate = true; // a single header cannot establish a native LOD chain
                    }
                    if let Some((part, path)) = load.load("data/common/meshes", &compiled)? {
                        if valid_box(part) { b = box_union(b, part); sources.push(path); }
                        else { approximate = true; }
                    } else { approximate = true; }
                } else { approximate = true; }
            }
            "eCAnimation_PS" | "eCSpeedTreeBBMesh_PS" => {
                approximate=true; // Runtime pose/attachments or BB resource loaded state are unproven.
                let bb=o.class(strings)=="eCSpeedTreeBBMesh_PS";
                let name=if bb {animation::billboard_resource_name(o,strings)}else{animation::resource_name(o,strings)};
                let scope=if bb {"data/common/meshes"}else{"data/compiled/animations"};
                if let Ok(name)=name && let Some((part,path))=load.load(scope,&name)? && valid_box(part){
                    b=box_union(b,part);
                    sources.push(format!("{path} ({} header; runtime state unproven)",if bb {"tree billboard mesh"}else{"actor"}));
                }
            }
            "eCStrip_PS" => {
                // Engine.dll 0x6fee20: an unpopulated strip merges OffsetLeft/OffsetRight.
                for prop in ["OffsetLeft", "OffsetRight"] {
                    if let Some(v) = floats::<3>(o, strings, prop) {
                        b = box_union(b, [v[0], v[1], v[2], v[0], v[1], v[2]]);
                        sources.push(format!("eCStrip_PS.{prop}"));
                    } else { approximate = true; }
                }
            }
            "eCAudioEmitter_PS" if enum_value(o, strings, "Shape") == Some(1) => {
                if let Some(part) = floats::<6>(o, strings, "BoxShape").filter(|b| valid_box(*b)) {
                    b = box_union(b, part); sources.push("eCAudioEmitter_PS.BoxShape".into());
                } else { approximate = true; }
            }
            "eCDecal_PS" => {
                if let (Some(size), Some(offset)) = (floats::<3>(o, strings, "Size"), floats::<3>(o, strings, "Offset")) {
                    if size.iter().all(|&v| v >= 0.) {
                        let part = std::array::from_fn(|k| offset[k % 3] + if k < 3 { -size[k] / 2. } else { size[k - 3] / 2. });
                        if valid_box(part) {
                            b = box_union(b, part); sources.push("eCDecal_PS.Size/Offset".into());
                        } else { approximate = true; }
                    } else { approximate = true; }
                } else { approximate = true; }
            }
            "eCBillboard_PS" => {
                if let (Some(size), Some(offset)) = (floats::<2>(o, strings, "Size"), floats::<3>(o, strings, "Offset")) {
                    if let Ok(radius) = simple::billboard_radius(size) {
                        let part = std::array::from_fn(|k| if k < 3 { offset[k] - radius } else { offset[k - 3] + radius });
                        if valid_box(part) {
                            b = box_union(b, part); sources.push("eCBillboard_PS.Size/Offset".into());
                        } else { approximate = true; }
                    } else { approximate = true; }
                } else { approximate = true; }
            }
            "eCAudioEmitter_PS" => {
                // Engine.dll 0x4eacf0: non-box audio volume = origin +/- MinDistance * 10.
                if let Some([distance]) = floats::<1>(o, strings, "MinDistance") {
                    let radius = distance * 10.;
                    if radius.is_finite() && radius >= 0. {
                        b = box_union(b, [-radius, -radius, -radius, radius, radius, radius]);
                        sources.push("eCAudioEmitter_PS.MinDistance*10".into());
                    } else { approximate = true; }
                } else { approximate = true; }
            }
            "eCMover_PS" => {
                approximate=true; // Generic callback depends on the host's IsEditorRunning.
                if let Ok(classes)=special::mover_animation_classes(o,strings){
                    sources.push(format!("eCMover_PS.{} animations (application-mode contribution unresolved)",classes.len()));
                }
            }
            class @ ("eCLightStreaks_PS" | "eCVegetation_PS") => {
                approximate=true; // Stored cache does not prove mesh/grid rebuild dependencies.
                if let Ok(part)=special::cached_boundary(o,strings){
                    b=box_union(b,part);
                    sources.push(format!("{class}.serialized cache (rebuild state unproven)"));
                } else if class == "eCVegetation_PS"
                    && let Ok(part) = special::preview_vegetation_grid_v1(o, strings)
                    && valid_box(part)
                {
                    b = box_union(b, part);
                    sources.push("eCVegetation_PS.grid v1 node union (load-time aggregate)".into());
                }
            }
            "eCParticle_PS" => { approximate = true; }
            "eCSpeedTree_PS" => {
                approximate = true; // Inline header alone does not prove native cache/loaded state.
                if let Ok(name) = tree::resource_name(o, strings)
                    && let Some((part, path)) = load.load("data/compiled/speedtrees", &name)?
                    && valid_box(part) {
                    b = box_union(b, part);
                    sources.push(format!("{path} (SpeedTree header; cache/loaded state unproven)"));
                }
            }
            "eCWeatherZone_PS" => match spatial::weather_boundary(o, strings) {
                Ok(part) => {
                    b = box_union(b, part);
                    sources.push("eCWeatherZone_PS.Shape/outer dimensions".into());
                }
                Err(_) => approximate = true,
            },
            "eCOccluder_PS" | "eCPortalRoom_PS" => {
                approximate = true; // Mesh/world-matrix rebuilding is not established by raw cache bytes.
                if let Ok(cached) = spatial::cached_boundary(o, strings) {
                    b = box_union(b, cached.local_box);
                    sources.push(format!("{}.serialized cache (mesh rebuild unproven)", o.class(strings)));
                }
            }
            "eCRigidBody_PS" if !matches!(attachment, Attachment::Unknown) => {
                let has_collider = objects.iter().any(|p| p.class(strings) == "eCCollisionShape_PS");
                let part = match attachment {
                    Attachment::Template => simple::template_rigid_body_boundary(o, strings, has_collider),
                    _ => simple::attached_rigid_body_boundary(o, strings, visual, has_collider),
                };
                match part {
                    Ok(Some(part)) => {
                        b = box_union(b, part);
                        sources.push("eCRigidBody_PS.origin (native zero-point boundary)".into());
                        origin_sources += 1;
                    }
                    Ok(None) => {},
                    Err(_) => approximate = true,
                }
            }
            class if simple::CLASSES.contains(&class) => {
                match simple::local_boundary(o, strings) {
                    Ok(part) => {
                        b = box_union(b, part);
                        sources.push(format!("{class}.reviewed authored boundary"));
                    }
                    Err(_) => approximate = true,
                }
            }
            "gCCollisionCircle_PS" => {
                match visual {
                    Some(true) => {}, // native HasVisual suppresses the entire circle contribution
                    Some(false) => match circle_bounds(o, strings) {
                        Ok(part) => {
                            b = box_union(b, part);
                            sources.push("gCCollisionCircle_PS.Offset/Radius + origin".into());
                        }
                        Err(_) => approximate = true,
                    },
                    None => approximate = true,
                }
            }
            "gCAnchor_PS" => {
                approximate = true; // Runtime Interaction list and application-dependent IsVisual.
                if let Ok(seed) = anchor::seed_boundary(o, strings) {
                    b = box_union(b, seed);
                    sources.push("gCAnchor_PS.seed +/-300 (runtime Interaction list unresolved)".into());
                }
            }
            class if navigation::CLASSES.contains(&class) => {
                match navigation::local_boundary(o, strings) {
                    Ok(part) => {
                        b = box_union(b, part);
                        sources.push(format!("{class}.authored geometry + native origin"));
                    }
                    Err(_) => approximate = true,
                }
            }
            "eCCollisionShape_PS" => {
                let context = match attachment {
                    Attachment::Template => Some(collider::template_boundary(o, strings)),
                    Attachment::Layer(world) => visual.map(|v| collider::local_boundary(o, strings, world, v)),
                    Attachment::Unknown => None,
                };
                if let Some(result) = context {
                    match result {
                        Ok(Some(part)) => {
                            b = box_union(b, part);
                            sources.push(format!("eCCollisionShape.OuterAABBLocal ({} context)",
                                if matches!(attachment, Attachment::Template) { "direct template attachment" } else { "attached owner" }));
                            continue;
                        }
                        Ok(None) => continue,
                        Err(_) => approximate = true,
                    }
                }
                // Engine.dll 0x652b00: with a visual only explicitly overriding shapes contribute.
                // The other branch also scales by the owner's world-matrix basis magnitude.
                // This object-only API cannot establish that factor, even for a valid raw box.
                if visual != Some(true) { approximate = true; }
                for shape in crate::collision::shapes(o, strings).map_err(|e| e.to_string())? {
                    if visual.is_none() || (visual == Some(true) && shape.override_entity_aabb.is_none()) {
                        approximate = true;
                    }
                    if visual != Some(true) || shape.override_entity_aabb == Some(true) {
                        if let Some(part) = shape.outer_box {
                            b = box_union(b, part); sources.push("eCCollisionShape.OuterAABBLocal".into());
                            approximate |= shape.version < 74;
                        } else { approximate = true; }
                    }
                }
            }
            class => match BOUNDARY_CLASSES.get(class).map(|c| c.classification.as_str()) {
                Some("base_invalid_box") => {},
                Some("zero_point_box") => {
                    b = box_union(b, [0.; 6]);
                    sources.push(format!("{class}.origin (native zero-point boundary)"));
                    origin_sources += 1;
                }
                Some("constant_box") => {
                    let part = BOUNDARY_CLASSES[class].constant_box.expect("checked constant box");
                    b = box_union(b, part);
                    sources.push(format!("{class}.native constant box"));
                }
                _ => approximate = true,
            },
        }
    }
    let valid = valid_box(b);
    let coverage = if approximate {
        BoundaryCoverage::Incomplete
    } else if b == EMPTY_BOX {
        BoundaryCoverage::Empty
    } else if !valid {
        BoundaryCoverage::Incomplete
    } else if origin_sources != 0 && origin_sources == sources.len() {
        BoundaryCoverage::OriginOnly
    } else {
        BoundaryCoverage::Complete
    };
    if !valid {
        b = [-50., -50., -50., 50., 50., 50.];
        sources.push("default 1 m cube (unresolved bounds)".into());
        approximate = true;
    }
    Ok(Bounds { local_box: b, sources, approximate, coverage, mesh_guards })
}
