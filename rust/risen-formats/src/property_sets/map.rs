//! Strict read-only inspection of the observed gCMapInfo_PS and gCMap_PS project payloads.
//! Native evidence: tools/check-gameplay-map.py, notes/gameplay-map-review.md.
//! Schema acceptance neither resolves bitmap/loc/script/entity names nor enables edits.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};

pub const INFO_CLASS: &str = "gCMapInfo_PS";
pub const CLASS: &str = "gCMap_PS";
pub type Result<T> = std::result::Result<T, String>;

/// Rev.2045 gCMapInfo_PS StaticConstructor order (all 177 corpus sets).
pub const INFO_FIELDS: &[(&str, &str)] = &[
    ("MapImage", "eCGuiBitmapProxy2"),
    ("ToolTip", "eCLocString"),
    ("CalcRotation", "bool"),
];
/// Rev.2045 gCMap_PS StaticConstructor order (all 12 corpus sets). Priority is registered as
/// `long` although the native accessor returns `unsigned long`.
pub const MAP_FIELDS: &[(&str, &str)] = &[
    ("Marker", "bTObjArray<class gCMapEntry>"),
    ("Title", "eCLocString"),
    ("Image", "eCGuiBitmapProxy2"),
    ("DefaultMarkerImage", "eCGuiBitmapProxy2"),
    ("MapTopLeft", "bCVector2"),
    ("MapBottomRight", "bCVector2"),
    ("CanUse", "eCScriptProxyScript"),
    ("Priority", "long"),
];
/// gCMapEntry registration order; the element inherits bCObjectBase's u16 201 class data.
pub const ENTRY_FIELDS: &[(&str, &str)] = &[
    ("Entity", "eCEntityStringProxy"),
    ("Overlay", "eCGuiBitmapProxy2"),
];
pub const ENTRY_CLASS: &str = "gCMapEntry";
pub const ENTRY_DATA: [u8; 2] = [201, 0];
/// OnWrite emits u16 1; OnRead discards it.
pub const INFO_DATA: [u8; 2] = [1, 0];
/// OnWrite emits u16 2; OnRead skips nothing for v2 (v1 legacy marker lists are not observed).
pub const MAP_DATA: [u8; 2] = [2, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapInfoData {
    pub map_image: String,
    pub tool_tip: String,
    pub calc_rotation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    /// Entity name (not a GUID); None is an absent proxy.
    pub entity: Option<String>,
    pub overlay: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapData {
    pub markers: Vec<MapEntry>,
    pub title: String,
    pub image: String,
    pub default_marker_image: String,
    pub top_left: [f32; 2],
    pub bottom_right: [f32; 2],
    pub can_use: Option<String>,
    pub priority: i64,
}

fn same_fields(object: &PropertyObject, strings: &[String], fields: &[(&str, &str)]) -> bool {
    let list = &object.body.as_ref().unwrap().props.list;
    list.len() == fields.len()
        && list.iter().zip(fields).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
}

/// Shared header/class-data/property-list check; returns the decoded values in list order.
fn checked_values(
    object: &PropertyObject,
    strings: &[String],
    class: &str,
    class_version: u16,
    data: &[u8],
    fields: &[(&str, &str)],
) -> Result<Vec<Value>> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{class}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(class) {
        return Err(format!("{class}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{class}: unreviewed object/property header"));
    }
    if b.class_version != class_version {
        return Err(format!(
            "{class}: unreviewed class version {}",
            b.class_version
        ));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw[..] == *data) {
        return Err(format!("{class}: unreviewed class data"));
    }
    if !same_fields(object, strings, fields) {
        return Err(format!("{class}: unreviewed property list/type/version"));
    }
    let values = b
        .props
        .list
        .iter()
        .zip(fields)
        .map(|(p, (name, _))| {
            p.typed(strings)
                .map_err(|e| format!("{class}: invalid {name}: {e}"))
        })
        .collect::<Result<Vec<_>>>()?;
    super::validate_object(object, strings)?;
    Ok(values)
}

/// Exact observed header, list and class data with typed values. No bitmap or loc-key lookup.
pub fn check_map_info_schema(object: &PropertyObject, strings: &[String]) -> Result<MapInfoData> {
    let values = checked_values(object, strings, INFO_CLASS, 1, &INFO_DATA, INFO_FIELDS)?;
    match <[Value; 3]>::try_from(values) {
        Ok([Value::String(map_image), Value::String(tool_tip), Value::Bool(calc_rotation)]) => {
            Ok(MapInfoData {
                map_image,
                tool_tip,
                calc_rotation,
            })
        }
        _ => Err(format!("{INFO_CLASS}: unexpected typed values")),
    }
}

fn entry(value: &Value) -> Result<MapEntry> {
    let Value::Object(o) = value else {
        return Err(format!("{CLASS}: Marker element is not an object"));
    };
    if o.type_name() != ENTRY_CLASS
        || o.version() != 201
        || o.properties_version() != 201
        || o.class_data() != ENTRY_DATA
    {
        return Err(format!(
            "{CLASS}: unreviewed {ENTRY_CLASS} header/class data"
        ));
    }
    let fields = o.fields();
    if fields.len() != ENTRY_FIELDS.len()
        || fields
            .iter()
            .zip(ENTRY_FIELDS)
            .any(|(f, (name, ty))| f.name() != *name || f.type_name() != *ty || f.version() != 30)
    {
        return Err(format!("{CLASS}: unreviewed {ENTRY_CLASS} property list"));
    }
    match (fields[0].value(), fields[1].value()) {
        (Value::StringProxy(entity), Value::String(overlay)) => Ok(MapEntry {
            entity: entity.clone(),
            overlay: overlay.clone(),
        }),
        _ => Err(format!("{CLASS}: unexpected {ENTRY_CLASS} values")),
    }
}

/// Exact observed header, list, class data and gCMapEntry elements with typed values. Entity
/// names are not resolved here: stock `PC_Hero` is runtime-bound and ambiguous in the corpus.
pub fn check_map_schema(object: &PropertyObject, strings: &[String]) -> Result<MapData> {
    let values = checked_values(object, strings, CLASS, 2, &MAP_DATA, MAP_FIELDS)?;
    let Ok(
        [Value::Array(markers), Value::String(title), Value::String(image), Value::String(default_marker_image), Value::Vector2(top_left), Value::Vector2(bottom_right), Value::StringProxy(can_use), Value::Integer(priority)],
    ) = <[Value; 8]>::try_from(values)
    else {
        return Err(format!("{CLASS}: unexpected typed values"));
    };
    Ok(MapData {
        markers: markers
            .iter()
            .map(|e| entry(&e.value))
            .collect::<Result<_>>()?,
        title,
        image,
        default_marker_image,
        top_left,
        bottom_right,
        can_use,
        priority,
    })
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;
