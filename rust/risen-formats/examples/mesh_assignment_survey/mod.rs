use super::{Slot, census::Document};
use risen_formats::{
    bounds::{
        hierarchy::preview_dynamic_local_boundary,
        mesh_lod::{MeshResourceSlot, preview_mesh_assignment, preview_mesh_boundary},
    },
    lrent::EMPTY_BOX,
};
use serde::Serialize;

type Slots = [Option<MeshResourceSlot>; 4];
type BoxBits = [u32; 6];

#[derive(Serialize)]
pub(super) struct Assignments {
    mounted: Vec<Mounted>,
    slot_fixtures: Vec<SlotFixture>,
    owner_fixtures: Vec<OwnerFixture>,
}

#[derive(Serialize)]
struct Mounted {
    location: String,
    file: String,
    full: Assignment,
    missing_primary: Assignment,
    failed_last: Assignment,
    owner: Option<Owner>,
}

#[derive(Serialize)]
struct Assignment {
    level_count: u8,
    slots: [Option<Slot>; 4],
    mesh_box: BoxBits,
}

#[derive(Serialize)]
struct Owner {
    classes: Vec<String>,
    translation: [u32; 3],
    stored: BoxBits,
    full: BoxBits,
    missing_primary: BoxBits,
    failed_last: BoxBits,
}

#[derive(Serialize)]
struct SlotFixture {
    file: &'static str,
    resolved: [Option<Slot>; 4],
    output: Assignment,
}

#[derive(Serialize)]
struct OwnerFixture {
    contributions: Vec<BoxBits>,
    translation: [u32; 3],
    output: BoxBits,
}

impl Assignment {
    fn replay(file: &str, resolved: Slots) -> Result<Self, &'static str> {
        let result = preview_mesh_assignment(file, resolved);
        Ok(Self {
            level_count: result.level_count,
            slots: result.slots.map(|slot| slot.map(Slot::from)),
            mesh_box: preview_mesh_boundary(&result.slots)?.map(f32::to_bits),
        })
    }
}

impl Assignments {
    pub(super) fn new() -> Self {
        let ready = MeshResourceSlot {
            state: 1,
            has_cache: false,
            boundary: [-0.0, -1.0, -2.0, 3.0, 4.0, 5.0],
        };
        let failed = MeshResourceSlot { state: 0, ..ready };
        let positive_zero = [0.0, -1.0, -2.0, 3.0, 4.0, 5.0];
        let available = [Some(ready); 4];
        let gap = [Some(ready), None, Some(ready), Some(ready)];
        let slot_fixtures = [
            ("path/model.detail_L01.xmsh", available),
            ("model.detail_L01", available),
            ("model_l01.xmsh", available),
            ("model_L01.xmsh", gap),
            ("model_L01.xmsh", [Some(failed); 4]),
            ("single.xmsh", [Some(failed), Some(ready), None, None]),
            ("single.xmsh", [None, Some(ready), None, None]),
        ]
        .into_iter()
        .map(|(file, resolved)| SlotFixture {
            file,
            resolved: resolved.map(|slot| slot.map(Slot::from)),
            output: Assignment::replay(file, resolved).unwrap(),
        })
        .collect();
        let owner_fixtures = [
            (vec![ready.boundary, EMPTY_BOX, positive_zero], [0.0; 3]),
            (vec![positive_zero, ready.boundary], [0.0; 3]),
            (vec![EMPTY_BOX; 2], [12.5, -1.0, 16_777_216.0]),
            (vec![], [0.0; 3]),
        ]
        .into_iter()
        .map(|(boxes, translation)| OwnerFixture {
            contributions: boxes.iter().map(|b| b.map(f32::to_bits)).collect(),
            translation: translation.map(f32::to_bits),
            output: preview_dynamic_local_boundary(&boxes, translation)
                .unwrap()
                .map(f32::to_bits),
        })
        .collect();
        Self {
            mounted: Vec::new(),
            slot_fixtures,
            owner_fixtures,
        }
    }

    pub(super) fn record(
        &mut self,
        file: &str,
        location: &str,
        mut slots: Slots,
        document: &Document,
        at: usize,
        classes: &[String],
    ) -> Result<(), &'static str> {
        let full = Assignment::replay(file, slots)?;
        let last = slots
            .iter()
            .rposition(Option::is_some)
            .ok_or("empty mounted chain")?;
        slots[last].as_mut().unwrap().state = 0;
        let failed_last = Assignment::replay(file, slots)?;
        slots[0] = None;
        let missing_primary = Assignment::replay(file, slots)?;
        let owner = match document {
            Document::Layer(layer)
                if classes
                    .iter()
                    .all(|class| matches!(class.as_str(), "eCMesh_PS" | "eCIlluminated_PS")) =>
            {
                let entity = &layer.entities()[at];
                let translation = entity.local_matrix[12..15].try_into().unwrap();
                let update = |mesh_box: BoxBits| {
                    let boxes = classes
                        .iter()
                        .map(|class| {
                            if class == "eCMesh_PS" {
                                mesh_box.map(f32::from_bits)
                            } else {
                                EMPTY_BOX
                            }
                        })
                        .collect::<Vec<_>>();
                    preview_dynamic_local_boundary(&boxes, translation).map(|b| b.map(f32::to_bits))
                };
                Some(Owner {
                    classes: classes.to_vec(),
                    translation: translation.map(f32::to_bits),
                    stored: entity.local_box.map(f32::to_bits),
                    full: update(full.mesh_box)?,
                    missing_primary: update(missing_primary.mesh_box)?,
                    failed_last: update(failed_last.mesh_box)?,
                })
            }
            _ => None,
        };
        self.mounted.push(Mounted {
            location: location.to_owned(),
            file: file.to_owned(),
            full,
            missing_primary,
            failed_last,
            owner,
        });
        Ok(())
    }
}
