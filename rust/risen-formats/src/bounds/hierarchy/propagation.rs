use super::{
    BoundaryParent, ParentBoundaryUpdate, check_box, merge_child_trees, native_boundary_sphere,
    parent_boundary_for_tree,
};

/// Stored bounds for an exact dynamic ancestor. Split the sibling list at the
/// child on the update path, retaining the engine's sibling order.
#[derive(Debug, Clone, Copy)]
pub struct BoundaryAncestor<'a> {
    pub world_node: [f32; 6],
    pub previous_tree: [f32; 6],
    pub siblings_before: &'a [[f32; 6]],
    pub siblings_after: &'a [[f32; 6]],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeBoundaryWrite {
    /// Zero for the starting owner, one for its parent, and so on.
    pub depth: usize,
    pub world_tree: [f32; 6],
    pub sphere: [f32; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryPropagationPreview {
    /// Tree setter calls in native order, including calls for equal boxes.
    pub writes: Vec<TreeBoundaryWrite>,
    pub context_box: Option<[f32; 6]>,
}

/// Replay `UpdateParentBoundaries` from a computed owner tree and the stored
/// tree at callback entry. Supply the complete chain of exact dynamic ancestors,
/// nearest first, and the attachment state of the topmost entity. This preview
/// assumes that notifications and context callbacks leave the supplied snapshot stable.
pub fn preview_parent_boundary_chain(
    mut world_tree: [f32; 6],
    mut previous_tree: [f32; 6],
    ancestors: &[BoundaryAncestor<'_>],
    context_attached: bool,
) -> Result<BoundaryPropagationPreview, &'static str> {
    check_box(world_tree)?;
    let mut writes = Vec::new();
    for (depth, ancestor) in ancestors.iter().enumerate() {
        let action = parent_boundary_for_tree(
            world_tree,
            previous_tree,
            BoundaryParent::Entity(ancestor.previous_tree),
        )?
        .parent_update;
        // Direct widening invokes the parent setter first and ends propagation.
        if let ParentBoundaryUpdate::Widen(widened) = action {
            writes.push(tree_write(depth + 1, widened)?);
        }
        writes.push(tree_write(depth, world_tree)?);
        if action != ParentBoundaryUpdate::Rebuild {
            return Ok(BoundaryPropagationPreview {
                writes,
                context_box: None,
            });
        }
        let children = ancestor
            .siblings_before
            .iter()
            .chain([&world_tree])
            .chain(ancestor.siblings_after);
        world_tree = merge_child_trees(ancestor.world_node, children)?;
        previous_tree = ancestor.previous_tree;
    }
    check_box(previous_tree)?;
    writes.push(tree_write(ancestors.len(), world_tree)?);
    Ok(BoundaryPropagationPreview {
        writes,
        context_box: context_attached.then_some(world_tree),
    })
}

fn tree_write(depth: usize, world_tree: [f32; 6]) -> Result<TreeBoundaryWrite, &'static str> {
    let sphere = native_boundary_sphere(world_tree);
    if sphere.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite world tree sphere");
    }
    Ok(TreeBoundaryWrite {
        depth,
        world_tree,
        sphere,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lrent::EMPTY_BOX;

    #[test]
    fn rebuilding_replaces_the_child_in_sibling_order_and_reaches_context() {
        let old = [-8., -8., -8., 8., 8., 8.];
        let owner = [0., 2., 2., 2., 3., 3.];
        let earlier = [-0., 0., 0., 1., 1., 1.];
        let later = [0., 4., 4., 1., 5., 5.];
        let ancestors = [
            BoundaryAncestor {
                world_node: EMPTY_BOX,
                previous_tree: old,
                siblings_before: &[earlier],
                siblings_after: &[later],
            },
            BoundaryAncestor {
                world_node: EMPTY_BOX,
                previous_tree: old,
                siblings_before: &[],
                siblings_after: &[],
            },
        ];
        let result = preview_parent_boundary_chain(owner, old, &ancestors, true).unwrap();
        let expected = [-0.0_f32, 0., 0., 2., 5., 5.].map(f32::to_bits);
        assert_eq!(
            result.writes.iter().map(|w| w.depth).collect::<Vec<_>>(),
            [0, 1, 2]
        );
        assert_eq!(result.writes[0].world_tree, owner);
        for write in &result.writes[1..] {
            assert_eq!(write.world_tree.map(f32::to_bits), expected);
            assert_eq!(write.sphere, [54_f32.sqrt() * 0.5, 1., 2.5, 2.5]);
        }
        assert_eq!(result.context_box.unwrap().map(f32::to_bits), expected);
    }

    #[test]
    fn widening_writes_parent_first_and_containment_writes_only_the_owner() {
        let old = [1., 1., 1., 2., 2., 2.];
        let grown = [-4., 1., 1., 2., 2., 2.];
        let parent = [0., 0., 0., 4., 4., 4.];
        let ancestor = BoundaryAncestor {
            world_node: [f32::NAN; 6],
            previous_tree: parent,
            siblings_before: &[],
            siblings_after: &[],
        };
        let result = preview_parent_boundary_chain(grown, old, &[ancestor], true).unwrap();
        assert_eq!(
            result.writes.iter().map(|w| w.depth).collect::<Vec<_>>(),
            [1, 0]
        );
        assert_eq!(result.writes[0].world_tree, [-4., 0., 0., 4., 4., 4.]);
        assert_eq!(result.writes[1].world_tree, grown);
        assert_eq!(result.context_box, None);

        let result = preview_parent_boundary_chain(old, old, &[ancestor], true).unwrap();
        assert_eq!(result.writes, [tree_write(0, old).unwrap()]);
        assert_eq!(result.context_box, None);
        assert!(preview_parent_boundary_chain(old, parent, &[ancestor], true).is_err());
    }

    #[test]
    fn detached_empty_tree_has_native_sphere_and_overflow_refuses() {
        let result = preview_parent_boundary_chain(EMPTY_BOX, EMPTY_BOX, &[], false).unwrap();
        assert_eq!(result.writes[0].sphere, [-f32::MAX, 0., 0., 0.]);
        assert_eq!(result.context_box, None);
        assert_eq!(
            preview_parent_boundary_chain([-1.0e20, 0., 0., 1.0e20, 0., 0.], EMPTY_BOX, &[], true),
            Err("nonfinite world tree sphere")
        );
    }
}
