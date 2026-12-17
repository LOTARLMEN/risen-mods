use risen_formats::bounds::mesh_lod::{
    MeshAsyncOpen, MeshCacheEvent, MeshDataLoad, MeshPrefetchAction, MeshResourceSlot,
    preview_mesh_boundary, preview_mesh_cache_event,
};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Cycle {
    location: String,
    slot: usize,
    steps: Vec<Step>,
}

#[derive(Serialize)]
struct Step {
    event: &'static str,
    state: u32,
    prefetch: &'static str,
    bounds: [u32; 6],
}

pub(super) fn replay(
    location: String,
    mut slots: [Option<MeshResourceSlot>; 4],
    slot: usize,
) -> Result<Cycle, &'static str> {
    use MeshCacheEvent::{FlushLoaded, LoadQueued, PrefetchAsync, PrefetchExisting};
    let mut steps = Vec::new();
    for (label, event) in [
        ("hard_limit", PrefetchAsync(MeshAsyncOpen::HardLimit)),
        ("open", PrefetchAsync(MeshAsyncOpen::Queued)),
        ("soft_limit", LoadQueued(MeshDataLoad::SoftLimit)),
        ("replay_pending", PrefetchExisting),
        ("load", LoadQueued(MeshDataLoad::Loaded)),
        ("replay_loaded", PrefetchExisting),
        ("evict", FlushLoaded),
        ("open", PrefetchAsync(MeshAsyncOpen::Queued)),
        ("load_failure", LoadQueued(MeshDataLoad::Failed)),
        ("replay_failed", PrefetchExisting),
    ] {
        let resource = slots[slot].ok_or("missing cache replay slot")?;
        let result = preview_mesh_cache_event(resource, event)?;
        slots[slot] = Some(result.slot);
        steps.push(Step {
            event: label,
            state: result.slot.state,
            prefetch: match result.prefetch {
                MeshPrefetchAction::None => "none",
                MeshPrefetchAction::Defer => "defer",
                MeshPrefetchAction::Dispatch => "dispatch",
            },
            bounds: preview_mesh_boundary(&slots)?.map(f32::to_bits),
        });
    }
    Ok(Cycle {
        location,
        slot,
        steps,
    })
}
