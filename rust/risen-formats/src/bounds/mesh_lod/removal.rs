//! Read-only preview of the empty-name mesh removal dispatch.

const MESH_CLASS: &str = "eCMesh_PS";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshRemovalSet<'a> {
    pub class: &'a str,
    /// The effective `IsEntityListener` result, when available.
    pub is_listener: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshRemovalPreview {
    MissingClass,
    MissingTypeSlot,
    Remove {
        index: usize,
        /// Dispatch event 4 to this many old array entries in order before detaching.
        notification_count: usize,
        /// Dispatch owner cache-out before notifications and cache-in after removal.
        cycle_owner_cache: bool,
        /// The flag is recomputed from the remaining entries after cache-in.
        remaining_has_listener: Option<bool>,
    },
}

/// Preview empty-name `SetMeshVisual` for a stable property-set array and a supplied
/// type-2 index. The class search precedes the index lookup. The preview reports only
/// direct dispatch. Listener and cache callback effects require their own inputs.
pub fn preview_mesh_removal(
    sets: &[MeshRemovalSet<'_>],
    mesh_type_slot: Option<usize>,
    owner_cached: bool,
) -> Result<MeshRemovalPreview, &'static str> {
    if !sets.iter().any(|set| set.class == MESH_CLASS) {
        return Ok(MeshRemovalPreview::MissingClass);
    }
    let Some(index) = mesh_type_slot.filter(|&index| index < sets.len() && index < 255) else {
        return Ok(MeshRemovalPreview::MissingTypeSlot);
    };
    if sets[index].class != MESH_CLASS {
        return Err("mesh type slot does not refer to the mesh class");
    }

    let mut remaining_has_listener = Some(false);
    for listener in sets[..index]
        .iter()
        .chain(&sets[index + 1..])
        .map(|set| set.is_listener)
    {
        if listener == Some(true) {
            remaining_has_listener = Some(true);
            break;
        }
        if listener.is_none() {
            remaining_has_listener = None;
        }
    }
    Ok(MeshRemovalPreview::Remove {
        index,
        notification_count: sets.len(),
        cycle_owner_cache: owner_cached,
        remaining_has_listener,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESH: MeshRemovalSet<'_> = MeshRemovalSet {
        class: MESH_CLASS,
        is_listener: Some(false),
    };
    const LIGHT: MeshRemovalSet<'_> = MeshRemovalSet {
        class: "eCIlluminated_PS",
        is_listener: Some(true),
    };
    const UNKNOWN: MeshRemovalSet<'_> = MeshRemovalSet {
        class: "eCCollisionShape_PS",
        is_listener: None,
    };

    #[test]
    fn removal_dispatches_to_the_old_list_and_rechecks_the_retained_list() {
        for (sets, expected) in [
            (&[MESH][..], Some(false)),
            (&[MESH, UNKNOWN][..], None),
            (&[MESH, UNKNOWN, LIGHT][..], Some(true)),
        ] {
            assert_eq!(
                preview_mesh_removal(sets, Some(0), true).unwrap(),
                MeshRemovalPreview::Remove {
                    index: 0,
                    notification_count: sets.len(),
                    cycle_owner_cache: true,
                    remaining_has_listener: expected,
                }
            );
        }
    }

    #[test]
    fn removal_requires_a_class_and_consistent_registered_slot() {
        assert_eq!(
            preview_mesh_removal(&[LIGHT], Some(0), true).unwrap(),
            MeshRemovalPreview::MissingClass
        );
        for slot in [None, Some(255), Some(2)] {
            assert_eq!(
                preview_mesh_removal(&[LIGHT, MESH], slot, false).unwrap(),
                MeshRemovalPreview::MissingTypeSlot
            );
        }
        assert!(preview_mesh_removal(&[LIGHT, MESH], Some(0), false).is_err());
        let mut sets = vec![LIGHT; 256];
        sets[255] = MESH;
        assert_eq!(
            preview_mesh_removal(&sets, Some(255), false).unwrap(),
            MeshRemovalPreview::MissingTypeSlot
        );
    }
}
