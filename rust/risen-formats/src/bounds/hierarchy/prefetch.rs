//! The immediate spatial-index action after a dynamic world node update.

/// Snapshot supplied to `eCPrefetchAdmin::UpdateEntity` after the node setter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrefetchInput {
    pub enabled: bool,
    pub world_node_valid: bool,
    /// Radius followed by the three center coordinates.
    pub world_node_sphere: [f32; 4],
    pub cache_in_range: f32,
    pub view_range: f32,
    pub default_cache_in_range: f32,
}

/// Presence of runtime entries in the prefetch and scene trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefetchRegistration {
    Absent,
    Registered { has_scene_entry: bool },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrefetchSphere {
    /// Radius followed by the unchanged center of the world node sphere.
    pub sphere: [f32; 4],
    pub warns_below_view_range: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PrefetchUpdate {
    Retain,
    /// Remove the entry from the prefetch tree and clear the prefetch handle.
    Remove,
    Add(PrefetchSphere),
    Refresh {
        prefetch: PrefetchSphere,
        /// The scene entry, when present, uses the original world node sphere.
        scene_sphere: Option<[f32; 4]>,
    },
}

/// Preview the immediate add, refresh or removal from explicit runtime inputs.
/// The two admission flags gate all sphere arithmetic. On admission, all used
/// values and the calculated radius must be finite. Runtime traversal and
/// resource requests occur after this decision in separate callbacks.
pub fn preview_prefetch_update(
    input: PrefetchInput,
    registration: PrefetchRegistration,
) -> Result<PrefetchUpdate, &'static str> {
    if !input.enabled || !input.world_node_valid {
        return Ok(match registration {
            PrefetchRegistration::Absent => PrefetchUpdate::Retain,
            PrefetchRegistration::Registered { .. } => PrefetchUpdate::Remove,
        });
    }

    let mut sphere = input.world_node_sphere;
    if !input.cache_in_range.is_finite() || !input.view_range.is_finite() {
        return Err("nonfinite prefetch range");
    }
    let warns_below_view_range = if input.cache_in_range > 0.0 {
        sphere[0] = input.cache_in_range;
        input.view_range > input.cache_in_range
    } else {
        let range = if input.view_range > 0.0 {
            input.view_range
        } else {
            input.default_cache_in_range
        };
        sphere[0] += range;
        false
    };
    if !sphere.iter().all(|component| component.is_finite()) {
        return Err("nonfinite prefetch sphere");
    }

    let prefetch = PrefetchSphere {
        sphere,
        warns_below_view_range,
    };
    Ok(match registration {
        PrefetchRegistration::Absent => PrefetchUpdate::Add(prefetch),
        PrefetchRegistration::Registered { has_scene_entry } => {
            let scene_sphere = has_scene_entry.then_some(input.world_node_sphere);
            if scene_sphere.is_some_and(|sphere| !sphere[0].is_finite()) {
                return Err("nonfinite scene sphere");
            }
            PrefetchUpdate::Refresh {
                prefetch,
                scene_sphere,
            }
        }
    })
}
