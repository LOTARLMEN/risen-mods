//! Read-only previews for explicit native mesh resource snapshots.

use super::is_lod_name;
use crate::{
    bounds::{merge_native_box, valid_box},
    lrent::EMPTY_BOX,
};

/// One present resource pointer in the mesh property set's four slots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshResourceSlot {
    pub state: u32,
    pub has_cache: bool,
    pub boundary: [f32; 6],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshAssignmentPreview {
    pub slots: [Option<MeshResourceSlot>; 4],
    /// The setter's stored count. The single-resource path stores 1 even on failure.
    pub level_count: u8,
}

/// Preview the slot replacement in `eCMesh_PS::SetMeshFileName`.
/// Supply the lookups after their casts to mesh resources, in request order.
/// A missing resource, failed cast, or state zero stops the L01 chain. The
/// single-resource path reads only the first lookup. Boundary queries run separately.
pub fn preview_mesh_assignment(
    file: &str,
    resolved: [Option<MeshResourceSlot>; 4],
) -> MeshAssignmentPreview {
    let mut slots = [None; 4];
    if !is_lod_name(file) {
        slots[0] = resolved[0].filter(|slot| slot.state != 0);
        return MeshAssignmentPreview {
            slots,
            level_count: 1,
        };
    }

    let mut level_count = 0;
    for (slot, resource) in slots.iter_mut().zip(resolved) {
        let Some(resource) = resource.filter(|slot| slot.state != 0) else {
            break;
        };
        *slot = Some(resource);
        level_count += 1;
    }
    MeshAssignmentPreview { slots, level_count }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshPrefetchInput {
    /// Bit 0x10 in the property set's runtime flags.
    pub suppressed: bool,
    /// Center of the attached owner's world node sphere.
    pub owner_center: Option<[f32; 3]>,
    pub query_position: [f32; 3],
    pub level_count: u8,
    pub ranges: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeshPrefetchRequest {
    MissingResource,
    MissingCache,
    Submit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeshPrefetchPreview {
    pub squared_distance: f32,
    /// Zero-based resource slot selected by the backward range scan.
    pub slot: usize,
    pub request: MeshPrefetchRequest,
}

/// Preview the level selection and submission of a mode 1 prefetch request.
/// A suppressed or detached property set returns `None`. Equal squared distances
/// pass the range gate. The selected resource and its cache determine submission.
pub fn preview_mesh_prefetch(
    input: MeshPrefetchInput,
    slots: &[Option<MeshResourceSlot>; 4],
) -> Result<Option<MeshPrefetchPreview>, &'static str> {
    let Some(center) = input.owner_center.filter(|_| !input.suppressed) else {
        return Ok(None);
    };
    if usize::from(input.level_count) > slots.len() {
        return Err("mesh prefetch level count exceeds four slots");
    }
    if !center
        .iter()
        .chain(&input.query_position)
        .all(|value| value.is_finite())
    {
        return Err("nonfinite mesh prefetch position");
    }
    let [x, y, z] = std::array::from_fn(|axis| center[axis] - input.query_position[axis]);
    let squared_distance = (x * x + y * y) + z * z;

    let mut slot = usize::from(input.level_count.saturating_sub(1));
    for (index, &range) in input.ranges[..slot].iter().enumerate().rev() {
        if !range.is_finite() {
            return Err("nonfinite mesh prefetch range");
        }
        if range * range < squared_distance {
            break;
        }
        slot = index;
    }
    let request = match slots[slot] {
        None => MeshPrefetchRequest::MissingResource,
        Some(resource) if !resource.has_cache => MeshPrefetchRequest::MissingCache,
        Some(_) => MeshPrefetchRequest::Submit,
    };
    Ok(Some(MeshPrefetchPreview {
        squared_distance,
        slot,
        request,
    }))
}

/// Preview `eCMesh_PS::GetBoundary` from all four resource positions in order.
/// Present resources with nonzero state contribute independently of the prefetch
/// selection. The full empty sentinel is accepted and acts as an empty contribution.
pub fn preview_mesh_boundary(
    slots: &[Option<MeshResourceSlot>; 4],
) -> Result<[f32; 6], &'static str> {
    let mut bounds = EMPTY_BOX;
    for slot in slots.iter().flatten().filter(|slot| slot.state != 0) {
        if slot.boundary != EMPTY_BOX && !valid_box(slot.boundary) {
            return Err("invalid mesh resource boundary");
        }
        merge_native_box(&mut bounds, slot.boundary);
    }
    Ok(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignment_stops_the_lod_chain_on_first_failure() {
        let ready = MeshResourceSlot {
            state: 1,
            has_cache: false,
            boundary: [-1., -2., -3., 1., 2., 3.],
        };
        for unavailable in [None, Some(MeshResourceSlot { state: 0, ..ready })] {
            let resolved = [Some(ready), unavailable, Some(ready), Some(ready)];
            let lod = preview_mesh_assignment("mesh_L01.xmsh", resolved);
            assert_eq!(lod.level_count, 1);
            assert_eq!(lod.slots, [Some(ready), None, None, None]);

            let resolved = [unavailable, Some(ready), None, None];
            let lod = preview_mesh_assignment("mesh_L01.xmsh", resolved);
            let single = preview_mesh_assignment("mesh_l01.xmsh", resolved);
            assert_eq!(lod.level_count, 0);
            assert_eq!(single.level_count, 1);
            assert_eq!(lod.slots, [None; 4]);
            assert_eq!(single.slots, [None; 4]);
        }
    }
}
