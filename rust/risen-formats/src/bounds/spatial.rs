//! Weather's authored boundary and explicitly approximate portal/occluder cache diagnostics.
use crate::{bin_io::Reader, props::{ClassData, PropertyObject}, value::Value};
use super::{simple::field, valid_box};

mod bsp;
mod dispatch;
mod frustum;
mod marker;
mod occluder;
mod occluder_portal;
mod portal;
mod registry;
mod room;
pub use bsp::{PortalRoomFragment, PortalRoomNode, PortalRoomNodeKind, PortalRoomRootSplit,
    PortalRoomSphere, portal_room_root_split, portal_room_tree};
pub use dispatch::{PortalLinkGeometry, PortalMarkerPreview, PortalPreviewCell, PortalRoomTree};
pub use frustum::{PortalOpening, PortalRoomIntersection, portal_room_frustum};
pub use marker::{PortalMarkerFrustum, PortalMarkerMesh, portal_marker_frustum};
pub use occluder::{
    OccluderEdge, OccluderEdges, OccluderGeometry, OccluderMeshInput, OccluderShape,
    OccluderShapeEdge, OccluderShapeGroup, OccluderTriangleInput, occluder_edges, occluder_geometry,
    occluder_mesh_input, occluder_shape_groups,
};
pub use occluder_portal::{
    OccluderPortalOpening, occluder_frustum_hit, occluder_portal_opening,
};
pub use portal::{StoredPortalCell, StoredPortalLink, portal_point_area, portal_point_box,
    stored_portal_cell};
pub use registry::{PortalCellOrder, PortalDispatch, PortalLinkRequest};
pub use room::{PortalRoomMeshInput, portal_room_mesh_input};

/// Read the static resource frame used for separate spatial boundary diagnostics.
pub fn mesh_header_boundary(bytes: &[u8]) -> Result<[f32; 6], String> {
    crate::resource::static_mesh_boundary(bytes).map_err(|err| err.to_string())
}

pub const WEATHER: &str = "eCWeatherZone_PS";
pub const OCCLUDER: &str = "eCOccluder_PS";
pub const ROOM: &str = "eCPortalRoom_PS";

/// Native Shape 0/1 replace min/max Y with initial +/-g_fHuge. Bounds depend on
/// OuterRadius or OuterExtends, not the transition's inner dimensions or owner pose.
pub fn weather_boundary(object: &PropertyObject, strings: &[String]) -> Result<[f32; 6], String> {
    if object.class(strings) != WEATHER { return Err("expected weather zone".into()); }
    let body = object.body.as_ref().ok_or("missing weather body")?;
    if !matches!(&body.data, ClassData::Raw(raw) if raw.as_slice() == [1, 0]) {
        return Err("unreviewed weather payload".into());
    }
    let Value::Enum { value: shape, .. } = field(object, strings, "Shape", "bTPropertyContainer<enum eEWeatherZoneShape>")? else {
        return Err("invalid weather Shape".into());
    };
    // Native container Write emits 201. Read consumes but does not test this word;
    // other headers stay incomplete under this selected canonical-input profile.
    if super::value(object, strings, "Shape").and_then(|v| v.get(..2)) != Some(&[201, 0]) {
        return Err("unreviewed weather Shape version".into());
    }
    let extent = match shape {
        0 | 2 => {
            let Value::Float(radius) = field(object, strings, "OuterRadius", "float")? else {
                return Err("invalid weather OuterRadius".into());
            };
            [radius; 3]
        }
        1 | 3 => {
            let Value::Vector3(extent) = field(object, strings, "OuterExtends", "bCVector")? else {
                return Err("invalid weather OuterExtends".into());
            };
            extent
        }
        _ => return Err("unreviewed weather Shape value".into()),
    };
    // SetBox(origin,radius) and Widen(origin box,extent) use subtraction, preserving
    // native signed-zero results rather than replacing the minimum with unary negation.
    let mut b = std::array::from_fn(|i| if i < 3 { 0. - extent[i] } else { 0. + extent[i - 3] });
    if shape < 2 {
        let huge = f32::from_bits(0x5d5e0b6b);
        b[1] = -huge; b[4] = huge;
    }
    if !valid_box(b) { return Err("invalid weather boundary".into()); }
    Ok(b)
}

#[derive(Debug, Clone)]
pub struct CachedBoundary {
    pub local_box: [f32; 6],
    pub payload_version: u32,
}

/// Authored dependency observations, not a rebuilt contribution or an edit permission.
#[derive(Debug, Clone)]
pub struct MeshDependency {
    pub cached: CachedBoundary,
    pub source_name: String,
    pub compiled_name: String,
}

/// Validate the complete reviewed authored frame before exposing its mesh dependency.
/// Historical room v3 fields stay exact; they are never upgraded to the current v4 list.
/// A resource header can be compared with `cached` but must not replace it: native state,
/// owner transforms, generated geometry and BSP/portal-cell rebuilding remain unresolved.
pub fn mesh_dependency(object: &PropertyObject, strings: &[String]) -> Result<MeshDependency, String> {
    let b = object.body.as_ref().ok_or("missing spatial dependency body")?;
    let fields: &[(&str, &str)] = match (object.class(strings), b.class_version) {
        (OCCLUDER, 3) => &[("MeshFileName", "bCString")],
        (ROOM, 3) => &[("MeshFileName", "bCString"), ("EnableRelightingGrid", "bool"),
            ("RelightingGridSpacing", "bCVector"), ("ReverbPreset", "bCString")],
        (ROOM, 4) => &[("MeshFileName", "bCString"), ("ReverbPreset", "bCString")],
        _ => return Err("unreviewed spatial dependency class/version".into()),
    };
    if object.version != 1 || b.unknown1 != 1 || b.unknown2 != 1 || b.unknown3 != 1
        || b.unknown4 != 0 || b.unknown5 != 201 || b.props.version != 201
        || b.props.list.len() != fields.len()
        || !b.props.list.iter().zip(fields).all(|(p, (n, t))| p.version == 30
            && strings.get(p.name.0 as usize).map(String::as_str) == Some(*n)
            && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*t)) {
        return Err("unreviewed spatial dependency envelope/fields".into());
    }
    for p in &b.props.list { p.typed(strings).map_err(|e| e.to_string())?; }
    let cached = cached_boundary(object, strings)?;
    if cached.payload_version != u32::from(b.class_version) {
        return Err("spatial outer/payload version mismatch".into());
    }
    let source_name = super::string_value(object, strings, "MeshFileName").ok_or("missing spatial mesh name")?;
    let compiled_name = super::mesh_lod::compiled_mesh_name(source_name);
    let stem = compiled_name.strip_suffix("._xmsh").unwrap();
    if source_name.is_empty() || !source_name.is_ascii() || source_name.contains(['%', '\0'])
        || stem.is_empty() || stem.contains(':') {
        return Err("unreviewed spatial mesh dependency name".into());
    }
    Ok(MeshDependency { cached, source_name: source_name.into(), compiled_name })
}

/// Snapshot of the serialized callback box, not a complete loaded contribution.
/// Full reference-layout parsing checks trailing arrays/BSP/cells before reading the
/// prefix. Matrix-change callbacks can rebuild both classes from a mesh resource;
/// callers must keep this contribution approximate regardless of a matching owner box.
pub fn cached_boundary(object: &PropertyObject, strings: &[String]) -> Result<CachedBoundary, String> {
    let class = object.class(strings);
    if ![OCCLUDER, ROOM].contains(&class) { return Err("expected portal room or occluder".into()); }
    let body = object.body.as_ref().ok_or("missing spatial body")?;
    let ClassData::Raw(raw) = &body.data else { return Err("spatial cache is not raw".into()); };
    crate::strs::class_reference_layout(strings, class, &body.props, raw)?;
    let mut reader = Reader::new(raw);
    let payload_version = reader.u32().map_err(|e| e.to_string())?;
    if (class == OCCLUDER && payload_version != 3) || (class == ROOM && ![3, 4].contains(&payload_version)) {
        // Occluder v2 reads this prefix into a temporary; it is not its +0x38 callback box.
        return Err("unreviewed spatial cached-boundary version".into());
    }
    let local_box = reader.f32s().map_err(|e| e.to_string())?;
    if !valid_box(local_box) { return Err("invalid spatial cached boundary".into()); }
    Ok(CachedBoundary { local_box, payload_version })
}
