//! Immediate cache transitions for an already registered MS02 mesh slot.

use super::MeshResourceSlot;

const FAILED: u32 = 0;
const HEADER: u32 = 1;
const PENDING: u32 = 2;
const LOADED: u32 = 3;

/// Outcome of opening a header-only resource in asynchronous mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshAsyncOpen {
    HardLimit,
    Queued,
    Failed,
}

/// Outcome of the data load, after any attempt to make room in the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshDataLoad {
    SoftLimit,
    Loaded,
    Failed,
}

/// A selected mesh resource or a later cache operation on that resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshCacheEvent {
    /// A mode 1 prefetch for an already failed, pending or loaded resource.
    PrefetchExisting,
    /// A mode 1 prefetch for a header-only resource.
    PrefetchAsync(MeshAsyncOpen),
    /// A prefetch whose effective load mode is synchronous.
    PrefetchDirect(MeshDataLoad),
    /// Process a queued completion for a pending resource.
    LoadQueued(MeshDataLoad),
    /// Unload the data of a loaded resource and retain its header.
    FlushLoaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshPrefetchAction {
    None,
    Defer,
    Dispatch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshCachePreview {
    pub slot: MeshResourceSlot,
    pub prefetch: MeshPrefetchAction,
}

/// Preview a cache event from the slot state and a supplied outcome. The stored
/// header box is retained. Feed the updated slot to
/// [`preview_mesh_boundary`](super::preview_mesh_boundary) to see its contribution
/// when the owner next requests a boundary.
///
/// Queue processing retains a pending completion after a soft limit. A later
/// prefetch replay reads the updated state and decides whether to defer or dispatch.
pub fn preview_mesh_cache_event(
    mut slot: MeshResourceSlot,
    event: MeshCacheEvent,
) -> Result<MeshCachePreview, &'static str> {
    if !slot.has_cache {
        return Err("mesh resource is not attached to a cache");
    }
    let (state, requests_prefetch) = match (slot.state, event) {
        (state @ (FAILED | PENDING | LOADED), MeshCacheEvent::PrefetchExisting) => (state, true),
        (HEADER, MeshCacheEvent::PrefetchAsync(outcome)) => {
            let state = match outcome {
                MeshAsyncOpen::HardLimit => HEADER,
                MeshAsyncOpen::Queued => PENDING,
                MeshAsyncOpen::Failed => FAILED,
            };
            (state, true)
        }
        (state @ (HEADER | PENDING), MeshCacheEvent::PrefetchDirect(outcome)) => {
            (loaded_state(state, outcome), true)
        }
        (PENDING, MeshCacheEvent::LoadQueued(outcome)) => (loaded_state(PENDING, outcome), false),
        (LOADED, MeshCacheEvent::FlushLoaded) => (HEADER, false),
        _ => return Err("mesh cache event does not match the resource state"),
    };
    slot.state = state;
    let prefetch = match (requests_prefetch, state) {
        (true, HEADER | PENDING) => MeshPrefetchAction::Defer,
        (true, LOADED) => MeshPrefetchAction::Dispatch,
        _ => MeshPrefetchAction::None,
    };
    Ok(MeshCachePreview { slot, prefetch })
}

fn loaded_state(before: u32, outcome: MeshDataLoad) -> u32 {
    match outcome {
        MeshDataLoad::SoftLimit => before,
        MeshDataLoad::Loaded => LOADED,
        MeshDataLoad::Failed => FAILED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bounds::mesh_lod::preview_mesh_boundary, lrent::EMPTY_BOX};

    const HEADER_SLOT: MeshResourceSlot = MeshResourceSlot {
        state: HEADER,
        has_cache: true,
        boundary: [-0.0, -1.0, -2.0, 3.0, 4.0, 5.0],
    };

    #[test]
    fn deferred_requests_retry_when_pending_data_exceeds_the_soft_limit() {
        let mut slot = HEADER_SLOT;
        for (event, state, prefetch) in [
            (
                MeshCacheEvent::PrefetchAsync(MeshAsyncOpen::HardLimit),
                HEADER,
                MeshPrefetchAction::Defer,
            ),
            (
                MeshCacheEvent::PrefetchAsync(MeshAsyncOpen::Queued),
                PENDING,
                MeshPrefetchAction::Defer,
            ),
            (
                MeshCacheEvent::LoadQueued(MeshDataLoad::SoftLimit),
                PENDING,
                MeshPrefetchAction::None,
            ),
            (
                MeshCacheEvent::PrefetchExisting,
                PENDING,
                MeshPrefetchAction::Defer,
            ),
            (
                MeshCacheEvent::LoadQueued(MeshDataLoad::Loaded),
                LOADED,
                MeshPrefetchAction::None,
            ),
            (
                MeshCacheEvent::PrefetchExisting,
                LOADED,
                MeshPrefetchAction::Dispatch,
            ),
            (
                MeshCacheEvent::FlushLoaded,
                HEADER,
                MeshPrefetchAction::None,
            ),
        ] {
            let preview = preview_mesh_cache_event(slot, event).unwrap();
            assert_eq!((preview.slot.state, preview.prefetch), (state, prefetch));
            slot = preview.slot;
            let bounds = preview_mesh_boundary(&[Some(slot), None, None, None]).unwrap();
            assert_eq!(
                bounds.map(f32::to_bits),
                HEADER_SLOT.boundary.map(f32::to_bits)
            );
        }
    }

    #[test]
    fn failed_open_or_load_excludes_the_slot_but_preserves_its_header_bits() {
        for (state, event) in [
            (HEADER, MeshCacheEvent::PrefetchAsync(MeshAsyncOpen::Failed)),
            (HEADER, MeshCacheEvent::PrefetchDirect(MeshDataLoad::Failed)),
            (PENDING, MeshCacheEvent::LoadQueued(MeshDataLoad::Failed)),
        ] {
            let slot = MeshResourceSlot {
                state,
                ..HEADER_SLOT
            };
            let failed = preview_mesh_cache_event(slot, event).unwrap();
            assert_eq!(
                (failed.slot.state, failed.prefetch),
                (FAILED, MeshPrefetchAction::None)
            );
            assert_eq!(
                failed.slot.boundary.map(f32::to_bits),
                slot.boundary.map(f32::to_bits)
            );
            assert_eq!(
                preview_mesh_boundary(&[Some(failed.slot), None, None, None]).unwrap(),
                EMPTY_BOX
            );
            assert_eq!(
                preview_mesh_cache_event(failed.slot, MeshCacheEvent::PrefetchExisting).unwrap(),
                failed
            );
        }
    }

    #[test]
    fn direct_prefetch_observes_load_result_before_deciding_to_dispatch() {
        for state in [HEADER, PENDING] {
            let slot = MeshResourceSlot {
                state,
                ..HEADER_SLOT
            };
            let deferred = preview_mesh_cache_event(
                slot,
                MeshCacheEvent::PrefetchDirect(MeshDataLoad::SoftLimit),
            )
            .unwrap();
            assert_eq!(
                (deferred.slot.state, deferred.prefetch),
                (state, MeshPrefetchAction::Defer)
            );
            let loaded = preview_mesh_cache_event(
                slot,
                MeshCacheEvent::PrefetchDirect(MeshDataLoad::Loaded),
            )
            .unwrap();
            assert_eq!(
                (loaded.slot.state, loaded.prefetch),
                (LOADED, MeshPrefetchAction::Dispatch)
            );
        }
    }

    #[test]
    fn cache_events_require_a_matching_attached_slot() {
        let detached = MeshResourceSlot {
            has_cache: false,
            ..HEADER_SLOT
        };
        let unknown = MeshResourceSlot {
            state: 4,
            ..HEADER_SLOT
        };
        let event = MeshCacheEvent::PrefetchAsync(MeshAsyncOpen::Queued);
        assert!(preview_mesh_cache_event(detached, event).is_err());
        assert!(preview_mesh_cache_event(unknown, event).is_err());
        assert!(preview_mesh_cache_event(HEADER_SLOT, MeshCacheEvent::PrefetchExisting).is_err());
        assert!(preview_mesh_cache_event(HEADER_SLOT, MeshCacheEvent::FlushLoaded).is_err());
        assert!(
            preview_mesh_cache_event(
                HEADER_SLOT,
                MeshCacheEvent::LoadQueued(MeshDataLoad::Loaded)
            )
            .is_err()
        );
    }
}
