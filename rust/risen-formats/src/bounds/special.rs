//! Remaining stock custom callbacks: complete-frame caches and Mover mode dependence.
use crate::{bin_io::Reader,props::{ClassData,ObjectBody,PropertyObject},value::Value};
use crate::lrent::EMPTY_BOX;
type Result<T>=std::result::Result<T,String>;

fn body<'a>(o:&'a PropertyObject,strings:&[String],version:u16,fields:&[(&str,&str)])->Result<&'a ObjectBody>{
    let b=o.body.as_ref().ok_or("missing specialized boundary object")?;
    if o.version!=1 || b.unknown1!=1 || b.unknown2!=1 || b.unknown3!=1 || b.unknown4!=0
        || b.class_version!=version || b.unknown5!=201 || b.props.version!=201 || b.props.list.len()!=fields.len()
        || !b.props.list.iter().zip(fields).all(|(p,(n,t))|p.version==30
            && strings.get(p.name.0 as usize).map(String::as_str)==Some(*n)
            && strings.get(p.ty.0 as usize).map(String::as_str)==Some(*t)){
        return Err("unreviewed specialized boundary envelope/fields".into());
    }
    for p in &b.props.list {p.typed(strings).map_err(|e|e.to_string())?;}
    Ok(b)
}

fn vegetation_body<'a>(o: &'a PropertyObject, strings: &[String]) -> Result<&'a ObjectBody> {
    body(o, strings, 3, &[
        ("UseDefaultViewRange", "bool"), ("ViewRange", "float"), ("FadeOutStart", "float"),
        ("GridNodeSize", "float"), ("UseQuality", "bool"),
    ])
}

fn streak_body<'a>(o: &'a PropertyObject, strings: &[String]) -> Result<&'a ObjectBody> {
    body(o, strings, 1, &[
        ("Mesh", "bCMeshResourceString"), ("MaxLenght", "float"), ("MinLenght", "float"),
        ("MaterialResource", "bCImageOrMaterialResourceString"), ("InnerConeScale", "float"),
        ("InnerLenghtScale", "float"), ("OuterConeScale", "float"), ("SupportPointLights", "bool"),
    ])
}

/// Complete framing is checked before exposing a serialized LightStreaks or Vegetation cache.
pub fn cached_boundary(o:&PropertyObject,strings:&[String])->Result<[f32;6]>{
    let class=o.class(strings);
    let b=match class{
        "eCLightStreaks_PS"=>streak_body(o,strings)?,
        "eCVegetation_PS"=>vegetation_body(o,strings)?,
        _=>return Err("not a reviewed specialized cache".into()),
    };
    let ClassData::Raw(raw)=&b.data else{return Err("specialized cache must be raw".into());};
    let box_=crate::strs::class_cached_boundary(strings,class,raw)?.ok_or("no serialized grid aggregate")?;
    if !super::valid_box(box_){return Err("invalid specialized cached box".into());}
    Ok(box_)
}

/// Reconstruct the version 1 aggregate at the end of the grid reader, before node-dimension
/// changes can reinsert entries. An empty grid returns the native invalid box.
pub fn preview_vegetation_grid_v1(o: &PropertyObject, strings: &[String]) -> Result<[f32; 6]> {
    let grid = read_vegetation_grid(o, strings)?;
    if grid.version != 1 {
        return Err("expected Vegetation grid version 1".into());
    }
    vegetation_node_union(grid.nodes.into_values())
}

/// The aggregate observed after loading the grid and applying the authored node dimension.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VegetationLoadPreview {
    pub grid_version: u16,
    pub stored_node_dimension: f32,
    pub authored_node_dimension: f32,
    pub rebuilds_grid: bool,
    pub boundary: [f32; 6],
}

/// Applying a different dimension rebuilds the node collection but retains the aggregate.
/// This preview assumes successful native entry loading and reinsertion.
pub fn preview_vegetation_load(o: &PropertyObject, strings: &[String]) -> Result<VegetationLoadPreview> {
    let grid = read_vegetation_grid(o, strings)?;
    let [authored] = super::floats(o, strings, "GridNodeSize").ok_or("invalid authored Vegetation node dimension")?;
    if authored <= 0. || !grid.node_dimension.is_finite() || grid.node_dimension <= 0. {
        return Err("invalid Vegetation node dimension".into());
    }
    let boundary = match grid.stored_boundary {
        Some(bounds) if bounds == EMPTY_BOX || super::valid_box(bounds) => bounds,
        Some(_) => return Err("invalid Vegetation grid box".into()),
        None => vegetation_node_union(grid.nodes.into_values())?,
    };
    Ok(VegetationLoadPreview {
        grid_version: grid.version,
        stored_node_dimension: grid.node_dimension,
        authored_node_dimension: authored,
        rebuilds_grid: grid.node_dimension != authored,
        boundary,
    })
}

/// Preview the aggregate from an explicit refresh of existing node boxes.
/// Supply occupied boxes in ascending slot order after any node refresh.
pub fn preview_vegetation_grid_refresh(node_boxes: &[[f32; 6]]) -> Result<[f32; 6]> {
    let bounds = vegetation_node_union(node_boxes.iter().copied())?;
    Ok(if bounds == EMPTY_BOX { [-1., -1., -1., 1., 1., 1.] } else { bounds })
}

fn read_vegetation_grid(o: &PropertyObject, strings: &[String]) -> Result<crate::strs::VegetationGrid> {
    if o.class(strings) != "eCVegetation_PS" {
        return Err("not a Vegetation property set".into());
    }
    let body = vegetation_body(o, strings)?;
    let ClassData::Raw(raw) = &body.data else {
        return Err("Vegetation payload must be raw".into());
    };
    crate::strs::vegetation_grid(strings, raw)
}

fn vegetation_node_union(nodes: impl IntoIterator<Item = [f32; 6]>) -> Result<[f32; 6]> {
    let mut bounds = EMPTY_BOX;
    for node in nodes {
        if node != EMPTY_BOX && !super::valid_box(node) {
            return Err("invalid Vegetation node box".into());
        }
        super::merge_native_box(&mut bounds, node);
    }
    Ok(bounds)
}

/// Read-only Mover framing/dependencies, not editor-mode key bounds or edit eligibility.
pub fn mover_animation_classes(o:&PropertyObject,strings:&[String])->Result<Vec<String>>{
    if o.class(strings)!="eCMover_PS" {return Err("not a Mover".into());}
    let b=body(o,strings,2,&[("DefaultAnimation","bCString")])?;
    let ClassData::Raw(raw)=&b.data else{return Err("Mover payload must be raw".into());};
    crate::strs::class_reference_layout(strings,"eCMover_PS",&b.props,raw)?;
    let mut r=Reader::new(raw);let parse=|r:&mut Reader<'_>|->crate::bin_io::Result<Vec<PropertyObject>>{
        if r.u16()?!=2{return r.err("unreviewed Mover wire version");}
        let n=r.u32()? as usize;if n>r.remaining()/3{return r.err("Mover animation count exceeds frame");}
        let mut objects=Vec::new();for _ in 0..n{objects.push(PropertyObject::read(r,strings)?);}
        r.bytes(64)?;if r.u16()?!=2 || r.u8()?>1 || r.remaining()!=0{return r.err("unreviewed Mover base frame");}
        Ok(objects)
    };
    let objects=parse(&mut r).map_err(|e|e.to_string())?;
    let mut classes=vec![];
    for animation in objects{
        let class=animation.class(strings);
        if !["eCMoverAnimationLinear","eCMoverAnimationBezier","eCMoverAnimationFile","eCMoverAnimationSkeletal"].contains(&class){
            return Err("unreviewed nested Mover animation".into());
        }
        let a=animation.body.as_ref().ok_or("empty Mover animation")?;
        for p in &a.props.list{
            if matches!(p.typed(strings).map_err(|e|e.to_string())?,Value::Opaque{..}){
                return Err("opaque Mover animation property".into());
            }
        }
        classes.push(class.to_owned());
    }
    Ok(classes)
}

/// Explicit native mesh-rebuild arithmetic for LightStreaks. It does not prove that
/// the serialized cache was rebuilt from this mesh and MaxLenght.
pub fn streak_mesh_boundary(mesh:[f32;6],max_length:f32)->Result<[f32;6]>{
    if !super::valid_box(mesh) || !max_length.is_finite() || max_length<0. {return Err("invalid streak rebuild inputs".into());}
    let b=std::array::from_fn(|i|if i<3{mesh[i]-max_length}else{mesh[i]+max_length});
    if !super::valid_box(b){return Err("streak widening overflows".into());}Ok(b)
}

/// Bound the stored polygon vertices in record order. An empty vertex list has no box.
/// This observation is independent of the stored cache and of the current mesh resource.
pub fn streak_polygon_boundary(object: &PropertyObject, strings: &[String]) -> Result<Option<[f32; 6]>> {
    if object.class(strings) != "eCLightStreaks_PS" {
        return Err("not a LightStreaks property set".into());
    }
    let object_body = streak_body(object, strings)?;
    let ClassData::Raw(wire) = &object_body.data else {
        return Err("LightStreaks payload must be raw".into());
    };
    let mut bounds = EMPTY_BOX;
    crate::strs::visit_streak_polygon_vertices(strings, wire, |[x, y, z]| {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err("nonfinite LightStreaks polygon vertex".into());
        }
        super::merge_native_box(&mut bounds, [x, y, z, x, y, z]);
        Ok(())
    })?;
    Ok((bounds != EMPTY_BOX).then_some(bounds))
}

/// The resolved resource state at the mesh callback's final cache-state check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StreakMeshOutcome {
    /// The resolved resource has state zero after the cache request.
    StateZero,
    /// The resource supplies this box and polygon rebuilding completes.
    Rebuilt { resource_boundary: [f32; 6] },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreakBoundaryAction {
    DiscardRenderBuffers,
    ResolveMaterial,
    DiscardPolygons,
    RebuildFromMesh,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreakBoundaryPreview {
    pub action: StreakBoundaryAction,
    pub boundary: [f32; 6],
}

/// Preview a property exit notification using the assigned fields and the previous cached box.
/// Supply the mesh outcome only when the exact Mesh name arrives with a false notification flag.
pub fn preview_streak_property_change(
    object: &PropertyObject,
    strings: &[String],
    property: &str,
    notification_flag: bool,
    mesh: Option<StreakMeshOutcome>,
) -> Result<StreakBoundaryPreview> {
    if object.class(strings) != "eCLightStreaks_PS" || property.contains('\0') {
        return Err("invalid LightStreaks property notification".into());
    }
    let cached = cached_boundary(object, strings)?;
    let (action, boundary) = match (property, notification_flag) {
        ("Mesh", false) => match mesh.ok_or("missing resolved LightStreaks mesh outcome")? {
            StreakMeshOutcome::StateZero => (StreakBoundaryAction::DiscardPolygons, cached),
            StreakMeshOutcome::Rebuilt { resource_boundary } => {
                let [length] = super::floats(object, strings, "MaxLenght").ok_or("invalid LightStreaks MaxLenght")?;
                (StreakBoundaryAction::RebuildFromMesh, streak_mesh_boundary(resource_boundary, length)?)
            }
        },
        ("MaterialResource", _) => (StreakBoundaryAction::ResolveMaterial, cached),
        _ => (StreakBoundaryAction::DiscardRenderBuffers, cached),
    };
    Ok(StreakBoundaryPreview { action, boundary })
}
