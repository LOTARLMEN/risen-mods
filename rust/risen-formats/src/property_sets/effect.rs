//! Observed gCEffect_PS schemas and the narrow names/Offset/Enabled replacement policy.
//! Native evidence: tools/check-gameplay-effect.py, notes/gameplay-effect-review.md.
//! Schema acceptance neither resolves effect/script names nor enables donor edits.
use crate::{
    props::{ClassData, PropertyObject},
    value::Value,
};

pub const CLASS: &str = "gCEffect_PS";
pub type Result<T> = std::result::Result<T, String>;
#[path = "effect_library.rs"]
mod library;
pub use library::{EffectLibrary, LIBRARY_FILE, LIBRARY_SCOPE};
const TARGET: &str = "bTPropertyContainer<enum gEEffectTargetMode>";
const LOOP: &str = "bTPropertyContainer<enum gEEffectLoopMode>";
const DECAY: &str = "bTPropertyContainer<enum gEEffectDecayMode>";
const STOP: &str = "bTPropertyContainer<enum gEEffectStopMode>";

/// Rev.2045 StaticConstructor order (6754 corpus sets).
pub const CURRENT_FIELDS: &[(&str, &str)] = &[
    ("Effect", "bCString"),
    ("EffectMedium", "bCString"),
    ("EffectHigh", "bCString"),
    ("Offset", "bCVector"),
    ("Static", "bool"),
    ("Enabled", "bool"),
    ("TargetMode", TARGET),
    ("TargetScript", "eCScriptProxyScript"),
    ("LoopMode", LOOP),
    ("DecayMode", DECAY),
    ("StopMode", STOP),
    ("SecondsBetweenRepeats", "bCRange1"),
    ("RepeatProbability", "bCRange1"),
    ("UseMaxRepeats", "bool"),
    ("MaxNumRepeats", "bCRange1"),
];
/// Before the two quality-specific names (83 corpus sets).
pub const FIELDS_NO_QUALITY: &[(&str, &str)] = &[
    ("Effect", "bCString"),
    ("Offset", "bCVector"),
    ("Static", "bool"),
    ("Enabled", "bool"),
    ("TargetMode", TARGET),
    ("TargetScript", "eCScriptProxyScript"),
    ("LoopMode", LOOP),
    ("DecayMode", DECAY),
    ("StopMode", STOP),
    ("SecondsBetweenRepeats", "bCRange1"),
    ("RepeatProbability", "bCRange1"),
    ("UseMaxRepeats", "bool"),
    ("MaxNumRepeats", "bCRange1"),
];
/// Before quality-specific names and DecayMode (one corpus set).
pub const FIELDS_NO_QUALITY_DECAY: &[(&str, &str)] = &[
    ("Effect", "bCString"),
    ("Offset", "bCVector"),
    ("Static", "bool"),
    ("Enabled", "bool"),
    ("TargetMode", TARGET),
    ("TargetScript", "eCScriptProxyScript"),
    ("LoopMode", LOOP),
    ("StopMode", STOP),
    ("SecondsBetweenRepeats", "bCRange1"),
    ("RepeatProbability", "bCRange1"),
    ("UseMaxRepeats", "bool"),
    ("MaxNumRepeats", "bCRange1"),
];
/// Before target properties, DecayMode and quality names (60 corpus sets).
pub const LEGACY_FIELDS: &[(&str, &str)] = &[
    ("Effect", "bCString"),
    ("Offset", "bCVector"),
    ("Static", "bool"),
    ("Enabled", "bool"),
    ("LoopMode", LOOP),
    ("StopMode", STOP),
    ("SecondsBetweenRepeats", "bCRange1"),
    ("RepeatProbability", "bCRange1"),
    ("UseMaxRepeats", "bool"),
    ("MaxNumRepeats", "bCRange1"),
];
/// Project OnWrite emits u16 1; OnRead discards that u16. Native save data is a separate bool.
pub const CLASS_DATA: [u8; 2] = [1, 0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectLayout {
    Current,
    WithoutQuality,
    WithoutQualityAndDecay,
    Legacy,
}
impl EffectLayout {
    pub const ALL: [(Self, &'static [(&'static str, &'static str)]); 4] = [
        (Self::Current, CURRENT_FIELDS),
        (Self::WithoutQuality, FIELDS_NO_QUALITY),
        (Self::WithoutQualityAndDecay, FIELDS_NO_QUALITY_DECAY),
        (Self::Legacy, LEGACY_FIELDS),
    ];
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectData {
    pub layout: EffectLayout,
    pub effect: String,
    /// None means the field is absent, distinct from a present empty fallback name.
    pub effect_medium: Option<String>,
    pub effect_high: Option<String>,
    /// None is an absent proxy, or an absent historical field (distinguished by layout).
    pub target_script: Option<String>,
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
/// Exact observed envelopes/lists and typed values; no resource/script resolution, enum edit
/// domains or repeat-range policy. In particular, unordered authored Range1 pairs stay readable.
pub fn check_effect_schema(object: &PropertyObject, strings: &[String]) -> Result<EffectData> {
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
    if b.class_version != 1 {
        return Err(format!(
            "{CLASS}: unreviewed class version {}",
            b.class_version
        ));
    }
    if !matches!(&b.data, ClassData::Raw(raw) if raw[..] == CLASS_DATA) {
        return Err(format!("{CLASS}: unreviewed class data"));
    }
    let layout = EffectLayout::ALL
        .iter()
        .find(|(_, fields)| same_fields(object, strings, fields))
        .map(|(layout, _)| *layout)
        .ok_or_else(|| format!("{CLASS}: unreviewed property list/type/version"))?;
    let mut data = EffectData {
        layout,
        effect: String::new(),
        effect_medium: None,
        effect_high: None,
        target_script: None,
    };
    for p in &b.props.list {
        let name = &strings[p.name.0 as usize];
        let value = p
            .typed(strings)
            .map_err(|e| format!("{CLASS}: invalid {name}: {e}"))?;
        match (name.as_str(), value) {
            ("Effect", Value::String(s)) => data.effect = s,
            ("EffectMedium", Value::String(s)) => data.effect_medium = Some(s),
            ("EffectHigh", Value::String(s)) => data.effect_high = Some(s),
            ("TargetScript", Value::StringProxy(s)) => data.target_script = s,
            _ => {}
        }
    }
    super::validate_object(object, strings)?;
    Ok(data)
}

/// R2–R5: only the three names, Offset and Enabled may change in a current set. Unchanged
/// unresolved stock names are not repaired. Returns changed nonempty names for diagnostics.
pub fn check_effect_values(
    before: &PropertyObject,
    after: &PropertyObject,
    strings: &[String],
    library: &EffectLibrary,
) -> Result<Vec<String>> {
    let old = check_effect_schema(before, strings)?;
    let new = check_effect_schema(after, strings)?;
    if old.layout != EffectLayout::Current || new.layout != EffectLayout::Current {
        return Err(format!(
            "{CLASS}: only the current property list is editable"
        ));
    }
    for object in [before, after] {
        let list = &object.body.as_ref().unwrap().props.list;
        for index in [6, 9, 10] {
            let Value::Enum { value: 0, .. } =
                list[index].typed(strings).map_err(|e| e.to_string())?
            else {
                return Err(format!(
                    "{CLASS}: requires TargetMode Self and DecayMode/StopMode Decay"
                ));
            };
        }
        if !matches!(
            list[7].typed(strings).map_err(|e| e.to_string())?,
            Value::StringProxy(None)
        ) {
            return Err(format!("{CLASS}: TargetScript must be an absent proxy"));
        }
        if !matches!(
            list[8].typed(strings).map_err(|e| e.to_string())?,
            Value::Enum { value: 0..=2, .. }
        ) {
            return Err(format!("{CLASS}: unreviewed LoopMode"));
        }
    }
    let (old_props, new_props) = (
        &before.body.as_ref().unwrap().props.list,
        &after.body.as_ref().unwrap().props.list,
    );
    let mut changed = Vec::new();
    for (index, (a, b)) in old_props.iter().zip(new_props).enumerate() {
        let field = CURRENT_FIELDS[index].0;
        if a.name != b.name || a.ty != b.ty || a.version != b.version {
            return Err(format!(
                "{CLASS}: {field} property metadata must stay byte-exact"
            ));
        }
        if a.value == b.value {
            continue;
        }
        match index {
            0..=2 => {
                let Value::String(old_name) = a.typed(strings).map_err(|e| e.to_string())? else {
                    unreachable!()
                };
                let Value::String(name) = b.typed(strings).map_err(|e| e.to_string())? else {
                    unreachable!()
                };
                if name != old_name && !name.is_empty() {
                    if !library.contains(&name) {
                        return Err(format!(
                            "{CLASS}: {field} {name:?} is not in the effect library"
                        ));
                    }
                    changed.push(name);
                }
            }
            3 => {
                let Value::Vector3(v) = b.typed(strings).map_err(|e| e.to_string())? else {
                    unreachable!()
                };
                if !v.iter().all(|v| v.is_finite()) {
                    return Err(format!("{CLASS}: Offset must be finite"));
                }
            }
            5 => { /* canonical bool is checked by the schema */ }
            _ => return Err(format!("{CLASS}: {field} is frozen by the narrow policy")),
        }
    }
    Ok(changed)
}

/// Reviewed unchanged peers of the mounted Effect owners. This authorizes no edits to those
/// systems; CreateEffect uses the owner/offset rather than fetching sibling property sets.
pub const PEERS: &[&str] = &[
    "gCEffect_PS",
    "eCAnimation_PS",
    "eCAudioEmitter_PS",
    "eCBillboard_PS",
    "eCCollisionShape_PS",
    "eCDecal_PS",
    "eCIlluminated_PS",
    "eCMesh_PS",
    "eCMover_PS",
    "eCParticle_PS",
    "eCPointLight_PS",
    "eCRigidBody_PS",
    "eCStrip_PS",
    "gCCharacterMovement_PS",
    "gCCollisionCircle_PS",
    "gCCombatSystem_PS",
    "gCDamage_PS",
    "gCDialog_PS",
    "gCDynamicCollisionCircle_PS",
    "gCFocus_PS",
    "gCInteraction_PS",
    "gCInventory_PS",
    "gCMapInfo_PS",
    "gCNPC_PS",
    "gCNavOffset_PS",
    "gCNavigation_PS",
    "gCParty_PS",
    "gCScriptRoutine_PS",
    "gCSkills_PS",
];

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
        library: &EffectLibrary,
    ) -> Result<Self> {
        let before = before.ok_or_else(|| format!("{CLASS}: adding Effect is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: removing Effect is refused"))?;
        check_effect_values(&before.object, &after.object, strings, library)?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        for entry in entries {
            let class = entry.object.class(strings);
            if matches!(class, "gCItem_PS" | "gCProjectile2_PS") {
                return Err(format!("{CLASS}: Item/Projectile owners are refused"));
            }
            if !PEERS.contains(&class) {
                return Err(format!("{CLASS}: owner peer {class} is not reviewed"));
            }
        }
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
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
        library: &EffectLibrary,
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
            .ok_or_else(|| format!("{CLASS}: final save removes Effect"))?;
        check_effect_values(&self.before, object, &strings, library)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "effect_tests.rs"]
pub(super) mod tests;
