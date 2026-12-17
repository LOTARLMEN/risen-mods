use crate::lrent::EMPTY_BOX;

use super::{WorldNodePreview, merge_child_trees, world_node::preview_world_node};

/// State needed after entering the native dynamic matrix dependency callback.
pub enum MatrixDependencyInput<'a> {
    /// Supply child tree boxes after their recursive updates, in sibling order.
    Root { updated_child_trees: &'a [[f32; 6]] },
    Attached {
        parent_world: &'a [f32; 16],
        /// Supply the local box that is available after any world matrix callback.
        local_box: [f32; 6],
        previous_world_box: [f32; 6],
        tree_valid: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MatrixDependencyBounds {
    RootTree([f32; 6]),
    /// A node write also requests prefetch refresh and descendant dependency updates.
    AttachedNode(WorldNodePreview),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixDependencyPreview {
    /// Matrix used by the calculation. When no notification is dispatched, the stored matrix is retained.
    pub world_matrix: [f32; 16],
    pub notify_world_matrix: bool,
    pub bounds: MatrixDependencyBounds,
}

/// Preview one dynamic `UpdateChildDependencies` call from explicit snapshots.
/// The root copies its local matrix and always requests a world callback. The attached
/// branch composes the local and parent matrices and forces the node setter on a change.
pub fn preview_matrix_dependencies(
    local: &[f32; 16],
    previous_world: &[f32; 16],
    input: MatrixDependencyInput<'_>,
) -> Result<MatrixDependencyPreview, &'static str> {
    if !local.iter().chain(previous_world).all(|v| v.is_finite()) {
        return Err("nonfinite dynamic matrix input");
    }
    match input {
        MatrixDependencyInput::Root {
            updated_child_trees,
        } => Ok(MatrixDependencyPreview {
            world_matrix: *local,
            notify_world_matrix: true,
            bounds: MatrixDependencyBounds::RootTree(merge_child_trees(
                EMPTY_BOX,
                updated_child_trees,
            )?),
        }),
        MatrixDependencyInput::Attached {
            parent_world,
            local_box,
            previous_world_box,
            tree_valid,
        } => {
            if !parent_world.iter().all(|v| v.is_finite()) {
                return Err("nonfinite parent world matrix");
            }
            // Arrays use row vectors. The native accumulator starts at positive zero.
            let world_matrix = std::array::from_fn(|i| {
                (0..4).fold(0., |sum, j| {
                    sum + local[(i / 4) * 4 + j] * parent_world[j * 4 + i % 4]
                })
            });
            let notify_world_matrix = world_matrix != *previous_world;
            let node = preview_world_node(
                local_box,
                &world_matrix,
                previous_world_box,
                tree_valid,
                notify_world_matrix,
            )?;
            Ok(MatrixDependencyPreview {
                world_matrix,
                notify_world_matrix,
                bounds: MatrixDependencyBounds::AttachedNode(node),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lrent::IDENTITY;

    #[test]
    fn root_always_notifies_and_merges_children_from_the_empty_box() {
        let children = [[-0., 1., 2., 2., 3., 4.], [0., -2., 3., 5., 2., 8.]];
        let result = preview_matrix_dependencies(
            &IDENTITY,
            &IDENTITY,
            MatrixDependencyInput::Root {
                updated_child_trees: &children,
            },
        )
        .unwrap();
        assert!(result.notify_world_matrix);
        let MatrixDependencyBounds::RootTree(tree) = result.bounds else {
            panic!("expected root tree");
        };
        assert_eq!(
            tree.map(f32::to_bits),
            [-0., -2., 2., 5., 3., 8.].map(f32::to_bits)
        );
        let bare = preview_matrix_dependencies(
            &IDENTITY,
            &IDENTITY,
            MatrixDependencyInput::Root {
                updated_child_trees: &[],
            },
        )
        .unwrap();
        assert_eq!(bare.bounds, MatrixDependencyBounds::RootTree(EMPTY_BOX));
    }

    #[test]
    fn child_local_precedes_parent_and_a_matrix_change_forces_matching_node_bounds_to_write() {
        let mut local = IDENTITY;
        local[12] = 3.;
        let mut parent = IDENTITY;
        parent[0] = 2.;
        parent[12] = 5.;
        let inspect = |previous_world, previous_world_box| {
            preview_matrix_dependencies(
                &local,
                previous_world,
                MatrixDependencyInput::Attached {
                    parent_world: &parent,
                    local_box: [0.; 6],
                    previous_world_box,
                    tree_valid: true,
                },
            )
            .unwrap()
        };
        let changed = inspect(&IDENTITY, [11., 0., 0., 11., 0., 0.]);
        assert_eq!(
            [changed.world_matrix[0], changed.world_matrix[12]],
            [2., 11.]
        );
        assert!(changed.notify_world_matrix);
        let MatrixDependencyBounds::AttachedNode(node) = changed.bounds else {
            panic!("expected attached node");
        };
        assert_eq!(node.replacement_sphere, Some([0., 11., 0., 0.]));
        let equal = inspect(&changed.world_matrix, node.world_box);
        assert!(!equal.notify_world_matrix);
        let MatrixDependencyBounds::AttachedNode(node) = equal.bounds else {
            panic!("expected attached node");
        };
        assert_eq!(node.replacement_sphere, None);
        let stale_box = inspect(&changed.world_matrix, [0.; 6]);
        assert!(!stale_box.notify_world_matrix);
        let MatrixDependencyBounds::AttachedNode(node) = stale_box.bounds else {
            panic!("expected attached node");
        };
        assert_eq!(node.replacement_sphere, Some([0., 11., 0., 0.]));
    }
}
