//! CharacterMovement wire schemas, constrained replacements and missing-field upgrades.
//! See notes/gameplay-character-movement-review.md.
//! Schema acceptance does not authorize donor edits, numeric domains or actor construction.
use crate::props::{ClassData, PropertyObject};

pub type Result<T> = std::result::Result<T, String>;
const CLASS: &str = "gCCharacterMovement_PS";
const CURRENT: &[&str] = &[
    "DoHeightCorrection",
    "FallVelocity",
    "IsQuadruped",
    "QuadrupedSlopeInertia",
    "StepHeight",
    "FallDownMinGroundDist",
    "ForwardSpeedMax",
    "StrafeSpeedMax",
    "BackwardSpeedMax",
    "TurnSpeedMax",
    "TurnSpeedModifier",
    "MoveAcceleration",
    "MoveDecceleration",
    "TurnAcceleration",
    "TurnDecceleration",
    "SlowModifier",
    "FastModifier",
    "SneakModifier",
    "LevitationModifier",
    "SteepGroundAngleMin",
    "SteepGroundAngleMax",
    "WalkDownSpeedScale",
    "SensorAdvanceDuration",
    "SensorAffectsDirection",
    "SensorMinSlideAngle",
    "SensorInertia",
    "GroundSlopeTransInertia",
    "ForceGroundAlignment",
    "FallSteerScaleFactor",
    "FallXZDecceleration",
    "FallXZDeccelerationWarmUpTime",
    "DontStopFallAngleMin",
    "WaterWadeDepth",
    "WaterDeathDepth",
    "CanBePushedWhileIdle",
    "LastFallVelocity",
    "TreatWaterAsSolid",
    "ClimbHeightMin",
    "ClimbHeightLow",
    "ClimbHeightMid",
    "ClimbHeightHigh",
    "ClimbFrontDepth1",
    "ClimbFrontDepth2",
    "ClimbFrontDepth3",
    "ClimbTargetGroundAngleMax",
    "ClimbFlightGravity",
    "ClimbFlightForwardTime",
    "JumpHeight",
    "JumpFrontSpeedFactor",
    "JumpFlightGravity",
    "JumpTranslationCtrlFactor",
    "JumpRotationCtrlFactor",
    "SlideSpeed",
    "LevitationFallVelo",
    "LevitationUpVelo",
    "LevitationMaxUpwardMove",
    "DisableTranslation",
    "DisableRotation",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MovementLayout {
    Current,
    /// Historical AniVelocityInertia, without the three newer fields. Not a native alias:
    /// the native reader skips it, and an explicit upgrade drops it.
    LegacyAnimationInertia,
    WithoutFallDampingAndLevitation,
    WithoutLevitationModifier,
}
const LAYOUTS: &[MovementLayout] = &[
    MovementLayout::Current,
    MovementLayout::LegacyAnimationInertia,
    MovementLayout::WithoutFallDampingAndLevitation,
    MovementLayout::WithoutLevitationModifier,
];
fn fields(layout: MovementLayout) -> Vec<&'static str> {
    let legacy_damping = matches!(
        layout,
        MovementLayout::LegacyAnimationInertia | MovementLayout::WithoutFallDampingAndLevitation
    );
    let mut out = Vec::new();
    for &name in CURRENT {
        if (name == "LevitationModifier" && layout != MovementLayout::Current)
            || (legacy_damping
                && matches!(
                    name,
                    "FallXZDecceleration" | "FallXZDeccelerationWarmUpTime"
                ))
        {
            continue;
        }
        out.push(name);
        if layout == MovementLayout::LegacyAnimationInertia && name == "GroundSlopeTransInertia" {
            out.push("AniVelocityInertia");
        }
    }
    out
}
fn field_type(name: &str) -> &'static str {
    match name {
        "DoHeightCorrection"
        | "IsQuadruped"
        | "SensorAffectsDirection"
        | "ForceGroundAlignment"
        | "CanBePushedWhileIdle"
        | "TreatWaterAsSolid"
        | "DisableTranslation"
        | "DisableRotation" => "bool",
        _ => "float",
    }
}

/// Match the four observed v79 lists, exact headers/u16 payload and scalar encodings.
/// Missing historical fields remain absent. Float signs/magnitudes are not edit domains;
/// in particular stock fall deceleration is negative. Runtime-only accessors are not fields.
pub fn check_character_movement_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<MovementLayout> {
    let b = object
        .body
        .as_ref()
        .ok_or("gCCharacterMovement_PS: empty property set")?;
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
    if b.class_version != 79 || !matches!(&b.data, ClassData::Raw(raw) if raw == &[79,0]) {
        return Err(format!("{CLASS}: unreviewed class version/data"));
    }
    let layout = LAYOUTS
        .iter()
        .copied()
        .find(|&layout| {
            let expected = fields(layout);
            expected.len() == b.props.list.len()
                && b.props.list.iter().zip(expected).all(|(p, name)| {
                    p.version == 30
                        && strings.get(p.name.0 as usize).map(String::as_str) == Some(name)
                        && strings.get(p.ty.0 as usize).map(String::as_str)
                            == Some(field_type(name))
                })
        })
        .ok_or_else(|| format!("{CLASS}: unreviewed property list/type/version"))?;
    for p in &b.props.list {
        let ty = &strings[p.ty.0 as usize];
        if (ty == "bool" && (p.value.len() != 1 || p.value[0] > 1))
            || (ty == "float" && p.value.len() != 4)
        {
            return Err(format!(
                "{CLASS}: invalid scalar encoding for {}",
                strings[p.name.0 as usize]
            ));
        }
    }
    super::validate_object(object, strings)?;
    Ok(layout)
}

/// Retained systems of reviewed movement owners. This permits no edits to those peers.
pub const PEERS: &[&str] = &[
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCIlluminated_PS",
    "eCRigidBody_PS",
    "gCCharacterMovement_PS",
    "gCCombatSystem_PS",
    "gCDamage_PS",
    "gCDialog_PS",
    "gCDynamicCollisionCircle_PS",
    "gCEffect_PS",
    "gCFocus_PS",
    "gCInteraction_PS",
    "gCInventory_PS",
    "gCMapInfo_PS",
    "gCNPC_PS",
    "gCNavigation_PS",
    "gCParty_PS",
    "gCScriptRoutine_PS",
    "gCSkills_PS",
];
const REQUIRED: &[&str] = &[
    "eCAnimation_PS",
    "eCCollisionShape_PS",
    "eCRigidBody_PS",
    "gCNPC_PS",
    "gCCombatSystem_PS",
    "gCNavigation_PS",
    "gCScriptRoutine_PS",
    "gCParty_PS",
    "gCSkills_PS",
    "gCInventory_PS",
    "gCInteraction_PS",
    "gCDamage_PS",
    "gCEffect_PS",
];
const SPEEDS: &[&str] = &["ForwardSpeedMax", "StrafeSpeedMax", "BackwardSpeedMax"];
// Concrete PostInitializeProperties, Game.dll+0x8db28e/+0x8db30f/+0x8db319.
// Checked by tools/check-gameplay-character-movement-transitions.py. These fill only
// omitted fields of the three historical lists; they do not define per-field edit domains.
const MISSING_DEFAULTS: &[(&str, u32)] = &[
    ("LevitationModifier", 0x3f400000),
    ("FallXZDecceleration", 0xc4fa0000),
    ("FallXZDeccelerationWarmUpTime", 0x3e4ccccd),
];

static PROFILES: std::sync::LazyLock<Vec<Vec<Vec<u8>>>> = std::sync::LazyLock::new(|| {
    #[derive(serde::Deserialize)]
    struct Catalogue {
        version: u16,
        class_version: u16,
        fields: Vec<String>,
        profiles: Vec<Profile>,
    }
    #[derive(serde::Deserialize)]
    struct Profile {
        values: Vec<String>,
    }
    let c: Catalogue = serde_json::from_str(include_str!(
        "../../data/character-movement-profiles-rev2045.json"
    ))
    .expect("checked movement profiles");
    assert_eq!((c.version, c.class_version), (1, 79));
    assert_eq!(c.fields, CURRENT);
    assert_eq!(c.profiles.len(), 22);
    c.profiles
        .into_iter()
        .map(|p| {
            assert_eq!(p.values.len(), CURRENT.len());
            p.values
                .iter()
                .map(|v| {
                    assert_eq!(v.len() % 2, 0);
                    (0..v.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&v[i..i + 2], 16).expect("checked profile hex"))
                        .collect()
                })
                .collect()
        })
        .collect()
});

/// Complete observed current/fresh tuples only. This deliberately defines no per-field
/// range, experimental scaling factors, historical aliases or runtime compatibility.
pub fn validate_character_movement_donor(
    object: &PropertyObject,
    strings: &[String],
) -> Result<()> {
    if check_character_movement_schema(object, strings)? != MovementLayout::Current {
        return Err(format!(
            "{CLASS}: donor requires current complete property list"
        ));
    }
    let list = &object.body.as_ref().unwrap().props.list;
    if !PROFILES
        .iter()
        .any(|p| p.iter().zip(list).all(|(v, field)| *v == field.value))
    {
        return Err(format!(
            "{CLASS}: unreviewed complete authored tuning profile"
        ));
    }
    Ok(())
}

/// Exact non-speed bytes, for selecting donors without transferring their bodies/voices.
pub fn tuning_key(object: &PropertyObject, strings: &[String]) -> Result<Vec<Vec<u8>>> {
    validate_character_movement_donor(object, strings)?;
    Ok(object
        .body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .filter(|p| !SPEEDS.contains(&strings[p.name.0 as usize].as_str()))
        .map(|p| p.value.clone())
        .collect())
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    template_bindings: Vec<TemplateBinding>,
}
#[derive(Debug, Clone)]
struct TemplateBinding {
    key: crate::references::Key,
    envelope: Vec<u8>,
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&super::Entry>,
        entries: &[super::Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self> {
        // Presence is refused by policy (user decision 2026-10-26, step 3f). CreateDependantPSets
        // only caches existing body/collider/NPC peers (Game+0x8e9cc0), so adding a set does
        // not assemble an actor: actors come from whole-entity/template copies. Combat, sensor
        // and navigation consumers use the type21 lookup without a local null test
        // (tools/check-gameplay-character-movement-consumers.py), so no actor may lose it.
        let before = before.ok_or_else(|| {
            format!(
                "{CLASS}: adding movement is refused; copy a whole actor entity/template instead"
            )
        })?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or_else(|| {
                format!("{CLASS}: removing movement is refused; native actor consumers require it")
            })?;
        let layout = check_character_movement_schema(&before.object, strings)?;
        validate_character_movement_donor(&after.object, strings)?;
        if layout == MovementLayout::Current {
            Self::check_current_replacement(before, after, strings, template)?;
        } else {
            Self::check_missing_field_upgrade(before, after, strings, template, layout)?;
        }
        let classes: std::collections::BTreeSet<_> =
            entries.iter().map(|e| e.object.class(strings)).collect();
        for class in &classes {
            if !PEERS.contains(class) {
                return Err(format!("{CLASS}: owner peer {class} is not reviewed"));
            }
        }
        for class in REQUIRED {
            if !classes.contains(class) {
                return Err(format!("{CLASS}: owner requires {class}"));
            }
        }
        Ok(Self {
            frames: entries.iter().map(|e| e.bytes(template)).collect(),
            strings: strings.into(),
            owner_frame: None,
            template_bindings: Vec::new(),
        })
    }
    fn check_missing_field_upgrade(
        before: &super::Entry,
        after: &super::Entry,
        strings: &[String],
        template: bool,
        layout: MovementLayout,
    ) -> Result<()> {
        let mut before = before.clone();
        if layout == MovementLayout::LegacyAnimationInertia {
            // ReadData resolves no property for this name and PropertyReadSkip discards
            // exactly its payload through the base deprecated handler (SharedBase+0x7bfeb,
            // +0xa813d; tools/check-gameplay-character-movement-transitions.py). The loaded
            // state equals the list without it, so the upgrade drops it: no alias, no value.
            before
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .retain(|p| strings[p.name.0 as usize] != "AniVelocityInertia");
        }
        let before = &before;
        let old = &before.object.body.as_ref().unwrap().props.list;
        let mut retained = after.clone();
        let list = &mut retained.object.body.as_mut().unwrap().props.list;
        for p in list
            .iter()
            .filter(|p| !old.iter().any(|o| o.name == p.name))
        {
            let name = &strings[p.name.0 as usize];
            if !MISSING_DEFAULTS
                .iter()
                .any(|(n, bits)| name == n && p.value == bits.to_le_bytes())
            {
                return Err(format!(
                    "{CLASS}: missing-field upgrade requires exact native default for {name}"
                ));
            }
        }
        list.retain(|p| old.iter().any(|o| o.name == p.name));
        if retained.bytes(template) != before.bytes(template) {
            return Err(format!(
                "{CLASS}: missing-field upgrade changes existing fields or wrapper/header"
            ));
        }
        Ok(())
    }
    fn check_current_replacement(
        before: &super::Entry,
        after: &super::Entry,
        strings: &[String],
        template: bool,
    ) -> Result<()> {
        if tuning_key(&before.object, strings)? != tuning_key(&after.object, strings)? {
            return Err(format!(
                "{CLASS}: replacement changes retained non-speed tuning"
            ));
        }
        let mut normalized = after.clone();
        for (old, new) in before
            .object
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .zip(&mut normalized.object.body.as_mut().unwrap().props.list)
        {
            if SPEEDS.contains(&strings[old.name.0 as usize].as_str()) {
                new.value.clone_from(&old.value);
            }
        }
        if normalized.bytes(template) != before.bytes(template) {
            return Err(format!(
                "{CLASS}: replacement changes retained movement wrapper/header"
            ));
        }
        // Current stock alternatives have unchanged forward speed; side/back maxima do
        // not exceed this existing cap. Preserve the entire observed tuple, not margins.
        use crate::value::Value;
        let float = |o: &PropertyObject, name| match o.typed(strings, name) {
            Ok(Value::Float(v)) => Ok(v),
            _ => Err(format!("{CLASS}: invalid {name}")),
        };
        let forward = float(&before.object, "ForwardSpeedMax")?;
        if float(&after.object, "ForwardSpeedMax")?.to_bits() != forward.to_bits()
            || SPEEDS
                .iter()
                .any(|name| !float(&after.object, name).is_ok_and(|v| v > 0.0 && v <= forward))
        {
            return Err(format!(
                "{CLASS}: replacement changes forward cap or exceeds it"
            ));
        }
        Ok(())
    }
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        let mut next = index.owner_template_binding(key)?;
        let mut seen = std::collections::BTreeSet::new();
        seen.insert(key);
        while let Some(key) = next {
            if !seen.insert(key) {
                return Err(format!("{CLASS}: cyclic template binding"));
            }
            let (_, strings, _, frames) = index.authored_owner(key)?;
            self.template_bindings.push(TemplateBinding {
                key,
                envelope: index.owner_envelope_frame(key)?,
                frames,
                strings: strings.into(),
            });
            next = index.owner_template_binding(key)?;
        }
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLASS}: final save changes planned tuning, peer frames or string bindings"
            ));
        }
        let movement = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or_else(|| format!("{CLASS}: final save removes movement"))?;
        validate_character_movement_donor(movement, &strings)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        for binding in &self.template_bindings {
            let (_, strings, _, frames) = index.authored_owner(binding.key)?;
            if !strings.starts_with(&binding.strings)
                || frames != binding.frames
                || index.owner_envelope_frame(binding.key)? != binding.envelope
            {
                return Err(format!(
                    "{CLASS}: final save changes a retained template binding"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "character_movement_tests.rs"]
mod tests;
