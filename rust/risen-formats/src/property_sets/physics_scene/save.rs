//! Accepted gravity-only World_MCP replacements. Reuse the checked Clock world registry.
use super::*;
use crate::{
    document::FileChange,
    property_sets::Entry,
    references::{Index, Key, Namespace},
};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    before: PropertyObject,
    frames: Vec<Vec<u8>>,
    strings: Arc<[String]>,
    owner_frame: Option<Vec<u8>>,
    binding: Option<(
        Arc<crate::registry::ClockRegistry>,
        String,
        crate::registry::ClockBinding,
    )>,
}
impl SavePolicy {
    pub(in crate::property_sets) fn new(
        before: &[Entry],
        after: &[Entry],
        strings: &[String],
    ) -> Result<Self, String> {
        let old = before
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("PhysicsScene replacement needs an existing set")?;
        let new = after
            .iter()
            .find(|e| e.object.class(strings) == CLASS)
            .ok_or("PhysicsScene replacement removes the set")?;
        check_physics_scene_values(&old.object, &new.object, strings)?;
        let mut restored = new.clone();
        restored.object.body.as_mut().unwrap().props =
            old.object.body.as_ref().unwrap().props.clone();
        if restored.bytes(false) != old.bytes(false) {
            return Err(format!("{CLASS}: replacement changes wrapper/header bytes"));
        }
        let mut signature: Vec<_> = after
            .iter()
            .map(|e| e.object.class(strings))
            .filter(|c| *c != CLASS)
            .collect();
        signature.sort_unstable();
        let reviewed = PEER_SIGNATURES
            .iter()
            .any(|peers| peers[..] == signature[..]);
        if !reviewed {
            return Err(format!("{CLASS}: unreviewed World_MCP peer signature"));
        }
        Ok(Self {
            before: old.object.clone(),
            frames: after.iter().map(|e| e.bytes(false)).collect(),
            strings: strings.into(),
            owner_frame: None,
            binding: None,
        })
    }
    pub(crate) fn bind_owner(&mut self, index: &Index, key: Key) -> Result<(), String> {
        let node = index.require(key)?;
        if key.namespace != Namespace::Entity || node.name != "World_MCP" {
            return Err(format!("{CLASS}: owner must be layer World_MCP"));
        }
        index.require_physics_scene_owner(key)?;
        let registry = index.clock_registry()?.clone();
        let source = node.document.to_ascii_lowercase();
        let binding = registry
            .binding(&source, index, key)
            .map_err(|e| format!("{CLASS}: {e}"))?;
        self.binding = Some((registry, source, binding));
        self.owner_frame = Some(index.owner_envelope_frame(key)?);
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        index: &Index,
        key: Key,
        changes: &[FileChange],
    ) -> Result<(), String> {
        let (objects, strings, _, frames) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings) || frames != self.frames {
            return Err(format!(
                "{CLASS}: final save changes planned sets/peers/string bindings"
            ));
        }
        let object = objects
            .iter()
            .find(|o| o.class(&strings) == CLASS)
            .ok_or("PhysicsScene final save removes the scene")?;
        check_physics_scene_values(&self.before, object, &strings)?;
        index.require_physics_scene_owner(key)?;
        if self.owner_frame.as_ref() != Some(&index.owner_envelope_frame(key)?) {
            return Err(format!(
                "{CLASS}: final save changes owner/ancestor envelope or hierarchy"
            ));
        }
        let (registry, source, binding) = self
            .binding
            .as_ref()
            .ok_or("PhysicsScene world binding is missing")?;
        registry
            .validate(changes, source, binding, index, key)
            .map_err(|e| format!("{CLASS}: {e}"))
    }
}
