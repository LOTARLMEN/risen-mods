//! Read-only dynamic-entity world tree boundary propagation.

use crate::lrent::EMPTY_BOX;

use super::{merge_native_box, valid_box};

mod matrix_update;
mod prefetch;
mod propagation;
mod world_node;
pub use matrix_update::{
    MatrixDependencyBounds, MatrixDependencyInput, MatrixDependencyPreview,
    preview_matrix_dependencies,
};
pub use prefetch::{
    PrefetchInput, PrefetchRegistration, PrefetchSphere, PrefetchUpdate, preview_prefetch_update,
};
pub use propagation::{
    BoundaryAncestor, BoundaryPropagationPreview, TreeBoundaryWrite, preview_parent_boundary_chain,
};
pub(crate) use world_node::native_boundary_sphere;
pub(super) use world_node::transform_node_box;
pub use world_node::{WorldNodePreview, preview_world_node_update};

/// The parent state at entry to the entity's boundary update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BoundaryParent {
    Entity([f32; 6]),
    ContextRoot,
    Detached,
}

/// The immediate action for the parent or context during the native update.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParentBoundaryUpdate {
    Retain,
    Widen([f32; 6]),
    Rebuild,
    SetContextBox,
}

/// The world tree box proposed for this entity and the requested parent action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParentBoundaryPreview {
    pub world_tree: [f32; 6],
    pub parent_update: ParentBoundaryUpdate,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttachedBoundaryInput<'a> {
    pub world_matrix: &'a [f32; 16],
    pub previous_world_node: [f32; 6],
    pub previous_world_tree: [f32; 6],
    pub tree_valid: bool,
    /// The child's own immediate descendants, in sibling order.
    pub child_trees: &'a [[f32; 6]],
    pub parent_tree: [f32; 6],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttachedBoundaryPreview {
    pub node: WorldNodePreview,
    /// The stored owner tree box at entry to UpdateParentBoundaries.
    pub tree_before_parent_update: [f32; 6],
    pub parent: ParentBoundaryPreview,
}

/// Preview an attached exact dynamic owner's boundary refresh through the immediate
/// parent action. The world-node setter path writes the child union before the
/// separate parent callback reads the previous tree box. External notifications
/// and recursive parent updates require further inputs.
pub fn preview_attached_boundary_refresh(
    local_box: [f32; 6],
    input: AttachedBoundaryInput<'_>,
) -> Result<AttachedBoundaryPreview, &'static str> {
    let node = preview_world_node_update(
        local_box,
        input.world_matrix,
        input.previous_world_node,
        input.tree_valid,
    )?;
    let node_written = node.replacement_sphere.is_some();
    let stored_world_node = if node_written {
        node.world_box
    } else {
        input.previous_world_node
    };
    let world_tree = merge_child_trees(stored_world_node, input.child_trees)?;
    let tree_before_parent_update = if node_written {
        world_tree
    } else {
        input.previous_world_tree
    };
    let parent = parent_boundary_for_tree(
        world_tree,
        tree_before_parent_update,
        BoundaryParent::Entity(input.parent_tree),
    )?;
    Ok(AttachedBoundaryPreview {
        node,
        tree_before_parent_update,
        parent,
    })
}

/// Copy the box that an exact `eCDynamicEntity` would store in `OnUpdateBoundary`.
/// Supply effective `GetBoundary(false)` output boxes in native property-set
/// array order. The owner merges them in reverse order. An empty union uses a
/// one-centimeter half-extent at the owner's local translation.
pub fn preview_dynamic_local_boundary(
    contributions: &[[f32; 6]],
    local_translation: [f32; 3],
) -> Result<[f32; 6], &'static str> {
    let mut bounds = EMPTY_BOX;
    for &part in contributions.iter().rev() {
        check_box(part)?;
        merge_native_box(&mut bounds, part);
    }
    dynamic_local_boundary_from_union(bounds, local_translation)
}

pub(super) fn dynamic_local_boundary_from_union(
    mut bounds: [f32; 6],
    local_translation: [f32; 3],
) -> Result<[f32; 6], &'static str> {
    if bounds == EMPTY_BOX {
        let [x, y, z] = local_translation;
        bounds = [x - 1.0, y - 1.0, z - 1.0, x + 1.0, y + 1.0, z + 1.0];
        check_box(bounds)?;
    }
    Ok(bounds)
}

/// Preview one `eCDynamicEntity::UpdateParentBoundaries` call for explicit inputs.
/// Supply the current world node box, the tree box at entry and child tree boxes
/// in sibling order. A shared parent face requests a rebuild regardless of whether
/// the new bounds fit. A context root requests the resulting world tree box.
/// Descendant calculations and setter notifications require their own inputs.
pub fn preview_parent_boundary_update(
    world_node: [f32; 6],
    previous_tree: [f32; 6],
    children: &[[f32; 6]],
    parent: BoundaryParent,
) -> Result<ParentBoundaryPreview, &'static str> {
    let world_tree = merge_child_trees(world_node, children)?;
    parent_boundary_for_tree(world_tree, previous_tree, parent)
}

fn parent_boundary_for_tree(
    world_tree: [f32; 6],
    previous_tree: [f32; 6],
    parent: BoundaryParent,
) -> Result<ParentBoundaryPreview, &'static str> {
    check_box(previous_tree)?;
    let parent_update = match parent {
        BoundaryParent::Detached => ParentBoundaryUpdate::Retain,
        BoundaryParent::ContextRoot => ParentBoundaryUpdate::SetContextBox,
        BoundaryParent::Entity(mut parent_box) => {
            check_box(parent_box)?;
            if parent_box.iter().zip(previous_tree).any(|(&a, b)| a == b) {
                ParentBoundaryUpdate::Rebuild
            } else if (0..3)
                .all(|i| parent_box[i] <= world_tree[i] && parent_box[i + 3] >= world_tree[i + 3])
            {
                ParentBoundaryUpdate::Retain
            } else {
                merge_native_box(&mut parent_box, world_tree);
                ParentBoundaryUpdate::Widen(parent_box)
            }
        }
    };
    Ok(ParentBoundaryPreview {
        world_tree,
        parent_update,
    })
}

fn merge_child_trees<'a>(
    mut bounds: [f32; 6],
    children: impl IntoIterator<Item = &'a [f32; 6]>,
) -> Result<[f32; 6], &'static str> {
    check_box(bounds)?;
    for &child in children {
        check_box(child)?;
        merge_native_box(&mut bounds, child);
    }
    Ok(bounds)
}

pub(super) fn check_box(bounds: [f32; 6]) -> Result<(), &'static str> {
    if bounds == EMPTY_BOX
        || (valid_box(bounds)
            && !bounds[..3].contains(&f32::MAX)
            && !bounds[3..].contains(&-f32::MAX))
    {
        return Ok(());
    }
    Err("unsupported world boundary box")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parent_reads_the_tree_stored_by_the_node_refresh() {
        let old_tree = [-10., -2., -2., 2., 2., 2.];
        let parent = [-10., -10., -10., 10., 10., 10.];
        let local = [-1., -1., -1., 1., 1., 1.];
        let desc = [[-3., -2., -2., 4., 2., 2.]];
        let input = AttachedBoundaryInput {
            world_matrix: &crate::lrent::IDENTITY,
            previous_world_node: old_tree,
            previous_world_tree: old_tree,
            tree_valid: true,
            child_trees: &desc,
            parent_tree: parent,
        };
        let changed = preview_attached_boundary_refresh(local, input).unwrap();
        assert!(changed.node.replacement_sphere.is_some());
        assert_eq!(changed.tree_before_parent_update, desc[0]);
        assert_eq!(changed.parent.world_tree, desc[0]);
        assert_eq!(changed.parent.parent_update, ParentBoundaryUpdate::Retain);

        let retained = preview_attached_boundary_refresh(
            local,
            AttachedBoundaryInput {
                previous_world_node: local,
                ..input
            },
        )
        .unwrap();
        assert!(retained.node.replacement_sphere.is_none());
        assert_eq!(retained.tree_before_parent_update, old_tree);
        assert_eq!(retained.parent.parent_update, ParentBoundaryUpdate::Rebuild);
    }

    #[test]
    fn dynamic_local_boundary_merges_in_reverse_and_falls_back_only_for_an_empty_union() {
        let first = [-0.0, -1., -2., 2., 3., 4.];
        let last = [0.0, -1., -2., 1., 3., 4.];
        let bounds =
            preview_dynamic_local_boundary(&[first, EMPTY_BOX, last], [f32::NAN; 3]).unwrap();
        assert_eq!(bounds, first);
        assert_eq!(bounds[0].to_bits(), 0);
        assert_eq!(
            preview_dynamic_local_boundary(&[EMPTY_BOX], [7., -13., 4.]).unwrap(),
            [6., -14., 3., 8., -12., 5.]
        );
        assert!(preview_dynamic_local_boundary(&[], [f32::INFINITY; 3]).is_err());
        assert!(preview_dynamic_local_boundary(&[[f32::MAX; 6]], [0.; 3]).is_err());
    }

    #[test]
    fn shared_old_face_takes_precedence_over_containment_and_growth() {
        let parent = BoundaryParent::Entity([0., -10., -10., 10., 10., 10.]);
        let previous = [-0., -1., -1., 1., 1., 1.];
        for world_node in [[2., -2., -2., 3., 2., 2.], [-3., -2., -2., 3., 2., 2.]] {
            let preview =
                preview_parent_boundary_update(world_node, previous, &[], parent).unwrap();
            assert_eq!(preview.parent_update, ParentBoundaryUpdate::Rebuild);
            assert_eq!(preview.world_tree, world_node);
        }
    }

    #[test]
    fn aggregate_preserves_child_order_and_parent_growth_keeps_equal_endpoints() {
        let node = [1., -0., 1., 3., 4., 3.];
        let child = [-2., 0., 0., 5., 5., 2.];
        let previous = [1.; 6];
        let parent = BoundaryParent::Entity([0., 0., 0., 6., 6., 6.]);
        let preview =
            preview_parent_boundary_update(node, previous, &[EMPTY_BOX, child], parent).unwrap();
        assert_eq!(preview.world_tree, [-2., -0., 0., 5., 5., 3.]);
        assert_eq!(preview.world_tree[1].to_bits(), (-0.0_f32).to_bits());
        let ParentBoundaryUpdate::Widen(expanded) = preview.parent_update else {
            panic!("expected direct parent growth");
        };
        assert_eq!(expanded, [-2., 0., 0., 6., 6., 6.]);
        assert_eq!(expanded[1].to_bits(), 0);
        let retained = preview_parent_boundary_update(node, previous, &[], parent).unwrap();
        assert_eq!(retained.parent_update, ParentBoundaryUpdate::Retain);
    }

    #[test]
    fn root_actions_and_unsupported_inputs_are_explicit() {
        let good = [-1., -1., -1., 1., 1., 1.];
        let root =
            preview_parent_boundary_update(EMPTY_BOX, good, &[good], BoundaryParent::ContextRoot)
                .unwrap();
        assert_eq!(
            root,
            ParentBoundaryPreview {
                world_tree: good,
                parent_update: ParentBoundaryUpdate::SetContextBox
            }
        );
        let detached =
            preview_parent_boundary_update(EMPTY_BOX, good, &[], BoundaryParent::Detached).unwrap();
        assert_eq!(
            detached,
            ParentBoundaryPreview {
                world_tree: EMPTY_BOX,
                parent_update: ParentBoundaryUpdate::Retain
            }
        );
        for invalid in [[f32::NAN; 6], [f32::MAX; 6], [1., 1., 1., 0., 0., 0.]] {
            assert!(
                preview_parent_boundary_update(good, good, &[invalid], BoundaryParent::Detached)
                    .is_err()
            );
            assert!(
                preview_parent_boundary_update(good, good, &[], BoundaryParent::Entity(invalid))
                    .is_err()
            );
        }
    }
}
