//! Offline removal of the sole mesh from an independent layer entity.

use super::{Bounds, Edit, Result};
use crate::{
    bounds::{
        hierarchy::{WorldNodePreview, preview_dynamic_local_boundary, preview_world_node_update},
        valid_box,
    },
    lrent::{Creator, DynamicContext, EMPTY_BOX},
};
use std::collections::BTreeMap;

const MESH: &str = "eCMesh_PS";
const ILLUMINATION: &str = "eCIlluminated_PS";
pub(super) const UNSUPPORTED: &str = "property-set edit needs an independently reviewed exact bounds rule for an empty contribution set";

pub(super) fn is_mesh_removal(edits: &[Edit], before: &BTreeMap<String, usize>) -> bool {
    matches!(edits, [Edit::Remove(class)] if class == MESH)
        && before.len() == 2
        && before.contains_key(MESH)
        && before.contains_key(ILLUMINATION)
}

pub(super) fn prepare(
    context: &DynamicContext,
    at: usize,
    strings: &[String],
    bounds: &mut Bounds,
) -> Result<WorldNodePreview> {
    let owner = &context.entities[at];
    if !matches!(&owner.creator, Creator::Proxy(proxy) if proxy.version == 1 && proxy.id.is_none())
        || !strings
            .get(owner.name.0 as usize)
            .is_some_and(String::is_empty)
        || owner.save_game_relevant != Some(0)
        || context.parent(at) != Some(0)
        || !context.children(at).is_empty()
        || owner.unknown_b3 != 1
    {
        return Err(format!(
            "{UNSUPPORTED}; expected an unnamed, non-save-relevant top-level mesh leaf without a creator"
        ));
    }
    let root_box = context.entities[0].geo_box;
    if owner.geo_box != owner.world_box
        || !valid_box(owner.local_box)
        || !valid_box(owner.world_box)
        || !valid_box(root_box)
        || context.context_box != Some(root_box)
        || context.entities[1..]
            .iter()
            .any(|e| e.geo_box != EMPTY_BOX && !valid_box(e.geo_box))
        || root_box != context.computed_root_bounds().0
    {
        return Err(
            "last-source removal requires consistent owner, layer and context bounds".into(),
        );
    }
    let translation = [
        owner.local_matrix[12],
        owner.local_matrix[13],
        owner.local_matrix[14],
    ];
    let local_box = preview_dynamic_local_boundary(&[], translation)?;
    let world = preview_world_node_update(local_box, &owner.world_matrix, owner.world_box, true)?;
    bounds.local_box = local_box;
    bounds.approximate = false;
    bounds.sources = vec!["dynamic owner fallback at local translation (1 cm half-extent)".into()];
    Ok(world)
}
