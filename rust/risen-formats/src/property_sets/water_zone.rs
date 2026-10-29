//! Observed gCWaterZone_PS project payloads (OpenSpec 2.2h step 1): strict read-only schema.
//! Native evidence: tools/check-gameplay-waterzone.py, notes/gameplay-waterzone-review.md.
//! Effect material, script and proxy targets are not resolved; nothing here approves an edit.
use crate::{
    lrent::PropertyId,
    props::{ClassData, PropertyObject},
    value::{Value, WaterFields},
};

pub const CLASS: &str = "gCWaterZone_PS";
pub type Result<T> = std::result::Result<T, String>;

pub const SUB_ZONE_CLASS: &str = "gCWaterSubZone_PS";
/// Rev.2045 StaticConstructor order; the only layout of the 37 corpus sets.
pub const FIELDS: &[(&str, &str)] = &[
    ("SubZones", "bTObjArray<class gCWaterSubZone_PS>"),
    ("UseWadeMovement", "bool"),
    ("EffectMaterial", "bCString"),
    ("DepthRange", "float"),
    ("OnContact", "eCScriptProxyScript"),
    ("EmitterTemplate", "eCTemplateEntityProxy"),
    ("Emitter", "eCEntityProxy"),
];
/// Native OnWrite always writes this u16 as the class data (OnRead stores it, unchecked).
pub const CLASS_DATA: [u8; 2] = [1, 0];
/// Sub-zone payload version: inherited bCObjectBase::GetVersion; OnRead skips the payload
/// below 2, so only the full payload is reviewed.
pub const SUB_ZONE_VERSION: u16 = 201;

/// One sub-zone, with the native member names (`value::WaterFields` keeps neutral ones).
#[derive(Debug, Clone, PartialEq)]
pub struct SubZone {
    pub face_normal: [f32; 3],
    pub covering_points: Vec<[f32; 3]>,
    pub square_radius: f32,
    pub radius_offset: [f32; 3],
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
}

impl From<&WaterFields> for SubZone {
    fn from(w: &WaterFields) -> Self {
        let [min_x, max_x, min_z, max_z] = w.vector2;
        Self {
            face_normal: w.vector0,
            covering_points: w.points.clone(),
            square_radius: w.scalar,
            radius_offset: w.vector1,
            min_x,
            max_x,
            min_z,
            max_z,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WaterZoneData {
    pub sub_zones: Vec<SubZone>,
    pub use_wade_movement: bool,
    pub effect_material: String,
    pub depth_range: f32,
    pub on_contact: Option<String>,
    /// `None` is an empty proxy.
    pub emitter_template: Option<PropertyId>,
    pub emitter: Option<PropertyId>,
}

fn same_fields(object: &PropertyObject, strings: &[String]) -> bool {
    let list = &object.body.as_ref().unwrap().props.list;
    list.len() == FIELDS.len()
        && list.iter().zip(FIELDS).all(|(p, (name, ty))| {
            p.version == 30
                && strings.get(p.name.0 as usize).map(String::as_str) == Some(*name)
                && strings.get(p.ty.0 as usize).map(String::as_str) == Some(*ty)
        })
}

/// Raw SubZones wire: array header u8 1 + u32 count, then per element the sub-zone's own
/// OnWrite payload with version 201 and a CoveringPoint array whose u8 is 1 (native OnRead
/// reads the u32 count unconditionally, so the shortened u8-0 form is refused).
fn check_sub_zone_wire(raw: &[u8]) -> Result<usize> {
    let bad = |what: &str| format!("{CLASS}: unreviewed SubZones wire ({what})");
    let u32_at = |at: usize| -> Result<usize> {
        raw.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
            .ok_or_else(|| bad("truncated"))
    };
    if raw.first() != Some(&1) {
        return Err(bad("array header"));
    }
    let count = u32_at(1)?;
    let mut at = 5;
    for _ in 0..count {
        let version = raw
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes(b.try_into().unwrap()));
        if version != Some(SUB_ZONE_VERSION) {
            return Err(bad("sub-zone version"));
        }
        at += 2 + 12;
        if raw.get(at) != Some(&1) {
            return Err(bad("CoveringPoint header"));
        }
        let points = u32_at(at + 1)?;
        at += 5 + points.checked_mul(12).ok_or_else(|| bad("point count"))? + 32;
    }
    if at != raw.len() {
        return Err(bad("trailing bytes"));
    }
    Ok(count)
}

/// Exact observed header, the single observed list, class data u16 1, raw sub-zone wire and
/// typed values. Native OnRead accepts any class data u16; only the written constant is reviewed.
pub fn check_water_zone_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<WaterZoneData> {
    let b = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{CLASS}: empty property set"))?;
    if strings.get(b.class.0 as usize).map(String::as_str) != Some(CLASS) {
        return Err(format!("{CLASS}: wrong class"));
    }
    if object.version != 1
        || b.unknown1 != 1
        || b.unknown2 != 1
        || b.unknown3 != 1
        || b.unknown4 != 0
        || b.unknown5 != 201
        || b.props.version != 201
    {
        return Err(format!("{CLASS}: unreviewed object/property header"));
    }
    if b.class_version != 79 {
        return Err(format!(
            "{CLASS}: unreviewed class version {}",
            b.class_version
        ));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw[..] == CLASS_DATA) {
        return Err(format!("{CLASS}: unreviewed class data"));
    }
    if !same_fields(object, strings) {
        return Err(format!("{CLASS}: unreviewed property list/type/version"));
    }
    let mut data = WaterZoneData {
        sub_zones: Vec::new(),
        use_wade_movement: false,
        effect_material: String::new(),
        depth_range: 0.0,
        on_contact: None,
        emitter_template: None,
        emitter: None,
    };
    for p in &b.props.list {
        let name = strings[p.name.0 as usize].as_str();
        let value = p
            .typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {name}: {e}"))?;
        let unexpected = || format!("{CLASS}: unexpected {name} value");
        match (name, value) {
            ("SubZones", Value::Array(elements)) => {
                if check_sub_zone_wire(&p.value)? != elements.len() {
                    return Err(unexpected());
                }
                for e in &elements {
                    let Value::WaterSubZone(Some(fields)) = &e.value else {
                        return Err(unexpected());
                    };
                    data.sub_zones.push(fields.into());
                }
            }
            ("UseWadeMovement", Value::Bool(v)) => data.use_wade_movement = v,
            ("EffectMaterial", Value::String(v)) => data.effect_material = v,
            ("DepthRange", Value::Float(v)) => data.depth_range = v,
            ("OnContact", Value::StringProxy(v)) => data.on_contact = v,
            ("EmitterTemplate", Value::EntityProxy(v)) => data.emitter_template = v,
            ("Emitter", Value::EntityProxy(v)) => data.emitter = v,
            _ => return Err(unexpected()),
        }
    }
    super::validate_object(object, strings)?;
    Ok(data)
}

#[cfg(test)]
#[path = "water_zone_tests.rs"]
mod tests;
