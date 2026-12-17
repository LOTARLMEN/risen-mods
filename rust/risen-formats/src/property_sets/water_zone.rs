//! Observed gCWaterZone_PS project payloads, narrow replacements and mounted save guards.
//! Native evidence: tools/check-gameplay-waterzone.py, notes/gameplay-waterzone-review.md.
//! Schema inspection resolves no targets; replacement policy separately checks changed templates.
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

/// R3: the stock EffectMaterial values (exact). Script.dll builds `eff_env_<material>_...` names;
/// fog has no such effects in the mounted library, like in stock.
pub const ALLOWED_MATERIALS: [&str; 3] = ["fog", "lava", "water"];
/// R4: OnContact scripts used in stock and registered in Script_Game (exact case).
/// Checked natively by tools/check-gameplay-waterzone-domain.py.
pub const ALLOWED_CONTACT_SCRIPTS: [&str; 1] = ["OnTouchLava"];
/// R5: the stock emitter templates by GUID (examples/water_zone_value_domain resolves the names).
pub const EMITTER_TEMPLATES: [(&str, [u8; 16]); 2] = [
    (
        "VFX_EMT_Col_Player_Fog_01",
        [
            244, 1, 7, 7, 128, 160, 90, 69, 181, 74, 112, 35, 118, 90, 139, 66,
        ],
    ),
    (
        "VFX_EMT_Water_Col_01",
        [
            182, 94, 209, 33, 47, 43, 113, 73, 174, 108, 175, 32, 152, 12, 208, 71,
        ],
    ),
];

/// R1–R6 for one replacement: same layout and byte-exact property metadata (the schema fixes the
/// layout and class data); UseWadeMovement canonical (typed decode); DepthRange > 0 (finiteness
/// from the typed decode); EffectMaterial in R3; OnContact absent or in R4; EmitterTemplate empty
/// or a stock template from R5 with extra 0 that `template_resolves` finds in the mounted
/// templates. SubZones and Emitter are frozen. Unchanged stock values are retained without
/// review. Returns the changed fields.
pub fn check_water_zone_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    template_resolves: &dyn Fn(&PropertyId) -> bool,
) -> Result<Vec<&'static str>> {
    let _ = check_water_zone_schema(before, strings)?;
    let new = check_water_zone_schema(after, strings)?;
    let (old_props, new_props) = (
        &before.body.as_ref().unwrap().props.list,
        &after.body.as_ref().unwrap().props.list,
    );
    let mut changed = Vec::new();
    for (index, (a, b)) in old_props.iter().zip(new_props).enumerate() {
        let field = FIELDS[index].0;
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!(
                "{CLASS}: {field} property metadata must stay byte-exact"
            ));
        }
        if a.value == b.value {
            continue;
        }
        changed.push(field);
        match field {
            "UseWadeMovement" => {}
            "DepthRange" if new.depth_range <= 0.0 => {
                return Err(format!("{CLASS}: DepthRange must be > 0"));
            }
            "DepthRange" => {}
            "EffectMaterial" if !ALLOWED_MATERIALS.contains(&new.effect_material.as_str()) => {
                return Err(format!(
                    "{CLASS}: EffectMaterial {:?} is not a stock material (exact)",
                    new.effect_material
                ));
            }
            "EffectMaterial" => {}
            "OnContact" => match &new.on_contact {
                Some(name) if !ALLOWED_CONTACT_SCRIPTS.contains(&name.as_str()) => {
                    return Err(format!(
                        "{CLASS}: OnContact {name:?} is not a registered stock contact script (exact case)"
                    ));
                }
                _ => {}
            },
            "EmitterTemplate" => {
                if let Some(id) = &new.emitter_template {
                    if id.extra != 0 || !EMITTER_TEMPLATES.iter().any(|(_, g)| *g == id.guid) {
                        return Err(format!(
                            "{CLASS}: EmitterTemplate is not a stock emitter template"
                        ));
                    }
                    if !template_resolves(id) {
                        return Err(format!(
                            "{CLASS}: EmitterTemplate does not resolve in the mounted templates"
                        ));
                    }
                }
            }
            _ => return Err(format!("{CLASS}: {field} is frozen by the narrow policy")),
        }
    }
    Ok(changed)
}

/// R7: the only reviewed stock owner signature. Peer edits remain refused.
pub const PEERS: &[&str] = &[CLASS, "eCIlluminated_PS", "eCMesh_PS"];

fn check_signature(entries: &[super::Entry], strings: &[String]) -> Result<()> {
    let mut peers: Vec<_> = entries
        .iter()
        .map(|e| e.object.class(strings))
        .filter(|c| *c != CLASS)
        .collect();
    peers.sort_unstable();
    if peers != ["eCIlluminated_PS", "eCMesh_PS"] {
        return Err(format!(
            "{CLASS}: owner peer signature {} is not reviewed", peers.join(",")
        ));
    }
    Ok(())
}
fn template_resolves(index: &crate::references::Index, id: &PropertyId) -> bool {
    index
        .require(crate::references::Key {
            namespace: crate::references::Namespace::Template,
            guid: id.guid,
        })
        .is_ok()
}

/// R1/R7 for one owner: replacement of an existing WaterZone set only.
#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    before: PropertyObject,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
        index: &crate::references::Index,
    ) -> Result<Self> {
        if template {
            return Err(format!("{CLASS}: template owners are refused"));
        }
        let before = before.ok_or_else(|| format!("{CLASS}: adding the set is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing the set is refused"))?;
        check_water_zone_values(&before.object, &after.object, strings, &|id| template_resolves(index, id))?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        check_signature(entries, strings)?;
        Ok(Self {
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            owner_frame: None,
            before: before.object.clone(),
        })
    }
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
    /// R7: frames, string meanings, owner/ancestor envelope and R1–R6 against the final mounted template graph.
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLASS}: final save changes planned sets, peer frames or string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: final save removes the set"))?;
        check_water_zone_values(&self.before, object, &strings, &|id| template_resolves(index, id))?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "water_zone_tests.rs"]
mod tests;
