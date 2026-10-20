//! Identity-preserving entity edits planned on exact registry layer baselines.
use super::*;
use crate::lrent::Lrent;

/// Schema-backed references only. Arbitrary scripts and existing savegames are outside this policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameReferencePolicy {
    RejectIncoming,
    /// Rewrite exact name sites in mounted project LRENTs. Incoming TPLE sites refuse at save.
    RewriteLayers,
}

impl Index {
    /// Rewrite incoming schema-backed name sites in both layers and templates.
    /// Bind `references` to the same planning snapshot; for sequential edits use
    /// EditPlan::preview_references together with EditPlan::preview.
    pub fn rename_entity_with_templates(
        &self,
        layer: &str,
        entity: usize,
        name: &str,
        references: &crate::references::Index,
    ) -> Result<EditPlan> {
        let (_, owner) = self.entity_layer(layer)?;
        let old = owner
            .entities()
            .get(entity)
            .ok_or("entity index out of range")?;
        let old = owner
            .strings()
            .get(old.name.0 as usize)
            .ok_or("invalid entity-name index")?;
        for (path, document) in &self.documents {
            if document.node.kind == FileKind::Layer {
                references.verify_layer(
                    path,
                    &Lrent::read(&document.baseline).map_err(|e| e.to_string())?,
                )?;
            }
        }
        let mut plan =
            self.rename_entity(layer, entity, name, NameReferencePolicy::RewriteLayers)?;
        let templates = references.template_baselines();
        let mut changes = BTreeMap::new();
        for (path, bytes) in &templates {
            let mut template = crate::tple::Tple::read(bytes).map_err(|e| e.to_string())?;
            if crate::lrent::names::rewrite_template_references(&mut template, old, name)? != 0 {
                changes.insert(path.clone(), template.write());
            }
        }
        plan.bind_templates(templates, changes)?;
        Ok(plan)
    }

    /// Rename one non-root entity, optionally updating known incoming name sites in all layers.
    /// All dependency, ambiguity and coverage checks run on the combined final plan at save.
    pub fn rename_entity(
        &self,
        layer: &str,
        entity: usize,
        name: &str,
        policy: NameReferencePolicy,
    ) -> Result<EditPlan> {
        let (path, mut layer) = self.entity_layer(layer)?;
        let owner = layer
            .entities()
            .get(entity)
            .ok_or("entity index out of range")?;
        let old = layer
            .strings()
            .get(owner.name.0 as usize)
            .ok_or("invalid entity-name index")?
            .clone();
        if old == name {
            return Err("entity already has this name".into());
        }
        layer.set_entity_name(entity, name)?;
        let mut changes = BTreeMap::new();
        for (document_path, document) in &self.documents {
            if document.node.kind != FileKind::Layer {
                continue;
            }
            let mut current = if *document_path == path {
                layer.clone()
            } else {
                Lrent::read(&document.baseline).map_err(|e| e.to_string())?
            };
            let count = crate::lrent::names::rewrite_references(&mut current, &old, name)?;
            if count != 0 && policy == NameReferencePolicy::RejectIncoming {
                return Err(
                    "entity rename has incoming name references; choose RewriteLayers explicitly"
                        .into(),
                );
            }
            if count != 0 || *document_path == path {
                changes.insert(document_path.clone(), current.write());
            }
        }
        let mut plan = self.edit(changes)?;
        plan.preserve_missing();
        Ok(plan)
    }

    fn entity_layer(&self, spec: &str) -> Result<(String, Lrent)> {
        let path = self.unique(FileKind::Layer, spec)?;
        let layer = Lrent::read(&self.documents[&path].baseline).map_err(|e| e.to_string())?;
        Ok((path, layer))
    }

    /// Change an entity's parent within a layer, preserving its entire subtree's world pose.
    /// Indices refer to this snapshot, including the DRE at index zero.
    pub fn reparent_entity(&self, layer: &str, entity: usize, parent: usize) -> Result<EditPlan> {
        let (path, mut layer) = self.entity_layer(layer)?;
        layer.reparent(entity, parent)?;
        self.edit([(path, layer.write())].into())
    }

    /// Delete a non-root entity and all descendants. Indices belong to this snapshot.
    /// The layer remains mounted, including an override hiding the original PAK entities.
    /// Save assesses incoming GUID/name references and coverage on the combined final plan.
    pub fn delete_entity(&self, layer: &str, entity: usize) -> Result<EditPlan> {
        let (path, mut layer) = self.entity_layer(layer)?;
        layer.remove_subtree(entity)?;
        let mut plan = self.edit([(path, layer.write())].into())?;
        plan.preserve_missing();
        Ok(plan)
    }

    /// Transfer a subtree to an existing layer and parent, without allocating new GUIDs.
    /// Save assesses the final GUID/name graph and requires the same registered world set.
    pub fn transfer_entity(
        &self,
        source: &str,
        entity: usize,
        destination: &str,
        parent: usize,
    ) -> Result<EditPlan> {
        let (source_path, mut source) = self.entity_layer(source)?;
        let (destination_path, mut destination) = self.entity_layer(destination)?;
        if source_path == destination_path {
            return Err("use reparent_entity within one layer".into());
        }
        source.transfer_subtree(entity, &mut destination, parent)?;
        self.edit(
            [
                (source_path, source.write()),
                (destination_path, destination.write()),
            ]
            .into(),
        )
    }

    /// Disabled registrations still belong to the world. Local lists only select processing.
    pub(super) fn entity_worlds(&self, layer: &str) -> Result<BTreeSet<String>> {
        if !self.gaps.is_empty() {
            return Err("entity transfer requires complete registration coverage".into());
        }
        let mut worlds = BTreeSet::new();
        for sector in self.incoming(layer)? {
            sector.resolution.require()?;
            self.checked_edges(&sector.source)?;
            for list in self.incoming(&sector.source)? {
                list.resolution.require()?;
                for world in self.incoming(&list.source)? {
                    if world.kind == EdgeKind::WorldData {
                        world.resolution.require()?;
                        self.checked_edges(&world.source)?;
                        worlds.insert(world.source.clone());
                    }
                }
            }
        }
        Ok(worlds)
    }
}
