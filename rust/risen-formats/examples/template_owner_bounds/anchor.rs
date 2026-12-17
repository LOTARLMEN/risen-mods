use std::{collections::BTreeMap, error::Error, path::Path};

use risen_formats::{
    bounds::{anchor, hierarchy},
    lrent::EMPTY_BOX,
    props::PropertyObject,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Snapshot {
    members: usize,
    callback: [u32; 6],
    local: [u32; 6],
    world_node: [u32; 6],
    world_tree: [u32; 6],
    matrix: [u32; 16],
    point_position: [u32; 3],
    point_tree: [u32; 6],
}

impl Snapshot {
    fn stored_boxes(&self) -> [[u32; 6]; 3] {
        [self.local, self.world_node, self.world_tree]
    }
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Capture {
    ok: bool,
    before: Snapshot,
    attached: Snapshot,
    refreshed: Snapshot,
    detached: Snapshot,
    restored: Snapshot,
}

fn verify_box(
    snapshot: &Snapshot,
    object: &PropertyObject,
    strings: &[String],
    has_child: bool,
    refreshed: bool,
) -> Result<(), Box<dyn Error>> {
    assert_eq!(snapshot.members, usize::from(has_child));
    let position = snapshot.point_position.map(f32::from_bits);
    let members = if has_child {
        std::slice::from_ref(&position)
    } else {
        &[]
    };
    let callback = anchor::preview_runtime_boundary(object, strings, members)?;
    if has_child {
        assert_ne!(
            callback,
            anchor::seed_boundary(object, strings)?,
            "fixture must extend the seed"
        );
    }
    assert_eq!(
        callback.map(f32::to_bits),
        snapshot.callback,
        "native callback"
    );
    if refreshed {
        assert_eq!(snapshot.local, snapshot.callback, "stored local box");
        let world = hierarchy::preview_world_node_update(
            callback,
            &snapshot.matrix.map(f32::from_bits),
            EMPTY_BOX,
            false,
        )?;
        assert_eq!(
            world.world_box.map(f32::to_bits),
            snapshot.world_node,
            "world node"
        );
        let child_box = snapshot.point_tree.map(f32::from_bits);
        let child_trees = if has_child {
            std::slice::from_ref(&child_box)
        } else {
            &[]
        };
        let tree = hierarchy::preview_parent_boundary_update(
            world.world_box,
            EMPTY_BOX,
            child_trees,
            hierarchy::BoundaryParent::Detached,
        )?;
        assert_eq!(
            tree.world_tree.map(f32::to_bits),
            snapshot.world_tree,
            "world tree"
        );
    }
    Ok(())
}

pub(super) fn verify(
    run: &Path,
    object: &PropertyObject,
    strings: &[String],
) -> Result<serde_json::Value, Box<dyn Error>> {
    let mut cases = BTreeMap::new();
    for name in ["positive", "negative"] {
        let capture: Capture = super::read_capture(&run.join(format!("{name}-first.json")))?;
        let repeated: Capture = super::read_capture(&run.join(format!("{name}-repeat.json")))?;
        assert!(capture.ok, "{name}");
        assert_eq!(capture, repeated, "{name} repeated capture");
        verify_box(&capture.before, object, strings, false, true)?;
        verify_box(&capture.attached, object, strings, true, false)?;
        verify_box(&capture.refreshed, object, strings, true, true)?;
        verify_box(&capture.detached, object, strings, false, false)?;
        verify_box(&capture.restored, object, strings, false, true)?;
        assert_eq!(
            capture.attached.stored_boxes(),
            capture.before.stored_boxes(),
            "{name} attach retains stored boxes until refresh"
        );
        assert_eq!(
            capture.detached.stored_boxes(),
            capture.refreshed.stored_boxes(),
            "{name} detach retains stored boxes until refresh"
        );
        assert_eq!(capture.before, capture.restored, "{name} restored state");
        cases.insert(name, capture);
    }
    Ok(serde_json::to_value(cases)?)
}
