//! Narrow initial-time Clock replacement: immutable owner/peer frames and mounted world binding.
use super::{
    system_owner::{self as so, CLOCK},
    *,
};

pub const PEER_SIGNATURES: [&[&str]; 3] = [
    &[
        "eCDirectionalLight_PS",
        "eCHemisphere_PS",
        "eCIlluminated_PS",
        "eCPhysicsScene_PS",
        "eCPrecipitation_PS",
        "eCSkydome_PS",
        "eCSpeedTreeBBMesh_PS",
        "eCSpeedTreeWind_PS",
        "gCDamage_PS",
        "gCGameScript_PS",
        "gCScriptRoutine_PS",
        "gCSectorPersistence_PS",
    ],
    &[
        "eCDirectionalLight_PS",
        "eCHemisphere_PS",
        "eCPhysicsScene_PS",
        "eCPrecipitation_PS",
        "eCSkydome_PS",
        "eCSpeedTreeWind_PS",
        "gCDamage_PS",
        "gCGameScript_PS",
        "gCScriptRoutine_PS",
        "gCSectorPersistence_PS",
    ],
    &[
        "eCPrecipitation_PS",
        "eCSkydome_PS",
        "eCSpeedTreeWind_PS",
        "gCDamage_PS",
        "gCGameScript_PS",
        "gCScriptRoutine_PS",
        "gCSectorPersistence_PS",
    ],
];
pub const PEERS: &[&str] = &[
    CLOCK,
    "eCDirectionalLight_PS",
    "eCHemisphere_PS",
    "eCIlluminated_PS",
    "eCPhysicsScene_PS",
    "eCPrecipitation_PS",
    "eCSkydome_PS",
    "eCSpeedTreeBBMesh_PS",
    "eCSpeedTreeWind_PS",
    "gCDamage_PS",
    "gCGameScript_PS",
    "gCScriptRoutine_PS",
    "gCSectorPersistence_PS",
];

pub(super) fn validate_retained_peer(entry: &Entry, strings: &[String]) -> Result<()> {
    match entry.object.class(strings) {
        so::PERSISTENCE => {
            so::check_system_owner_schema(&entry.object, strings)?;
            Ok(())
        }
        "eCSpeedTreeBBMesh_PS" => {
            // This reviewed peer's opaque payload stays at the same string indices and is
            // compared byte-for-byte by the planner and final-save policy. Validate its
            // properties without granting donor transfer or interpreting the retained bytes.
            let mut properties = entry.object.clone();
            let body = properties
                .body
                .as_mut()
                .ok_or("empty retained Clock peer")?;
            if !matches!(body.data, ClassData::Raw(_)) {
                return Err("retained Clock peer class data must be raw".into());
            }
            body.data = ClassData::Raw(Vec::new());
            validate_object(&properties, strings)
        }
        _ => validate_object(&entry.object, strings),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    frames: Vec<Vec<u8>>,
    strings: std::sync::Arc<[String]>,
    before: PropertyObject,
    owner_frame: Option<Vec<u8>>,
    binding: Option<(
        std::sync::Arc<crate::registry::ClockRegistry>,
        String,
        crate::registry::ClockBinding,
    )>,
}
impl SavePolicy {
    pub(super) fn new(
        before: Option<&Entry>,
        entries: &[Entry],
        strings: &[String],
        template: bool,
    ) -> Result<Self> {
        if template {
            return Err(format!("{CLOCK}: template owners are refused"));
        }
        let before = before.ok_or_else(|| format!("{CLOCK}: adding the set is refused"))?;
        let after = entries
            .iter()
            .find(|e| e.object.class(strings) == CLOCK)
            .ok_or_else(|| format!("{CLOCK}: removing the set is refused"))?;
        so::check_clock_values(&before.object, &after.object, strings)?;
        let mut retained = after.clone();
        retained.object.body.as_mut().unwrap().props =
            before.object.body.as_ref().unwrap().props.clone();
        if retained.bytes(false) != before.bytes(false) {
            return Err(format!("{CLOCK}: replacement changes wrapper/header bytes"));
        }
        let mut peers: Vec<_> = entries
            .iter()
            .map(|e| e.object.class(strings))
            .filter(|c| *c != CLOCK)
            .collect();
        peers.sort_unstable();
        if !PEER_SIGNATURES.iter().any(|s| s[..] == peers[..]) {
            return Err(format!("{CLOCK}: unreviewed owner peer signature"));
        }
        Ok(Self {
            frames: entries.iter().map(|e| e.bytes(false)).collect(),
            strings: strings.into(),
            before: before.object.clone(),
            owner_frame: None,
            binding: None,
        })
    }
    pub(crate) fn bind_owner(
        &mut self,
        index: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let node = index.require(key)?;
        if key.namespace != crate::references::Namespace::Entity || node.name != "World_MCP" {
            return Err(format!("{CLOCK}: owner must be layer World_MCP"));
        }
        let registry = index.clock_registry()?.clone();
        let source = node.document.to_ascii_lowercase();
        let binding = registry
            .binding(&source, index, key)
            .map_err(|e| format!("{CLOCK}: {e}"))?;
        self.binding = Some((registry, source, binding));
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        index: &crate::references::Index,
        key: crate::references::Key,
        changes: &[document::FileChange],
    ) -> Result<()> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLOCK}: final save changes planned sets, peers or string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLOCK)
            .ok_or_else(|| format!("{CLOCK}: final save removes Clock"))?;
        so::check_clock_values(&self.before, object, &strings)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLOCK}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        let (registry, source, binding) = self
            .binding
            .as_ref()
            .ok_or("Clock world binding is missing")?;
        registry
            .validate(changes, source, binding, index, key)
            .map_err(|e| format!("{CLOCK}: {e}"))
    }
}

#[cfg(test)]
#[path = "clock_save_tests.rs"]
pub(crate) mod save_tests;
