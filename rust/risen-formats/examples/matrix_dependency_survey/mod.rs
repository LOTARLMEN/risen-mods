use std::collections::BTreeMap;

use risen_formats::{
    bounds::hierarchy::{
        MatrixDependencyBounds, MatrixDependencyInput, preview_matrix_dependencies,
    },
    lrent::{DynamicContext, EMPTY_BOX, IDENTITY},
};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Report {
    roots: Vec<RootCase>,
    attached: usize,
    decisions: BTreeMap<&'static str, usize>,
    root_archived_tree: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, AttachedCase>,
    samples: Vec<AttachedCase>,
    root_fixtures: Vec<RootCase>,
    attached_fixtures: Vec<AttachedCase>,
}

#[derive(Serialize)]
struct RootCase {
    location: String,
    local: [u32; 16],
    previous_world: [u32; 16],
    children: Vec<[u32; 6]>,
    previous_tree: [u32; 6],
    world_matrix: [u32; 16],
    notify: bool,
    world_tree: [u32; 6],
}

#[derive(Clone, Serialize)]
struct AttachedCase {
    location: String,
    local: [u32; 16],
    previous_world: [u32; 16],
    parent: [u32; 16],
    matrix: [u32; 16],
    notify: bool,
    local_box: [u32; 6],
    previous_box: [u32; 6],
    tree_valid: bool,
    world_box: [u32; 6],
    replacement_sphere: Option<[u32; 4]>,
}

impl Report {
    pub(super) fn new() -> Self {
        let (root_fixtures, attached_fixtures) = fixtures();
        Self {
            roots: Vec::new(),
            attached: 0,
            decisions: BTreeMap::new(),
            root_archived_tree: BTreeMap::new(),
            examples: BTreeMap::new(),
            samples: Vec::new(),
            root_fixtures,
            attached_fixtures,
        }
    }

    pub(super) fn inspect_layer(
        &mut self,
        path: &str,
        context: &DynamicContext,
        parents: &[Option<usize>],
        children: &[Vec<usize>],
    ) -> Result<(), String> {
        let entities = &context.entities;
        let owner = &entities[0];
        let child_trees: Vec<_> = children[0].iter().map(|&i| entities[i].geo_box).collect();
        let root = root_case(
            path.into(),
            &owner.local_matrix,
            &owner.world_matrix,
            owner.geo_box,
            &child_trees,
        )
        .map_err(|error| format!("{path}: {error}"))?;
        let root_compare = if root.world_tree == root.previous_tree {
            "exact"
        } else {
            "different"
        };
        *self.root_archived_tree.entry(root_compare).or_default() += 1;
        self.roots.push(root);

        for (index, entity) in entities.iter().enumerate().skip(1) {
            let parent_index = parents[index].ok_or("missing validated parent")?;
            let parent = &entities[parent_index].world_matrix;
            let location = format!("{path}#{index}");
            let Some([_, _, valid @ 0..=1]) = entity.flags_4000_8000_10000 else {
                return Err(format!("{location}: missing archived tree validity flag"));
            };
            let row = attached_case(
                location.clone(),
                &entity.local_matrix,
                &entity.world_matrix,
                parent,
                entity.local_box,
                entity.world_box,
                valid == 1,
            )
            .map_err(|error| format!("{location}: {error}"))?;
            self.attached += 1;
            let decision = if row.notify {
                if row.world_box == row.previous_box {
                    "matrix_changed_same_box"
                } else {
                    "matrix_changed_box_differs"
                }
            } else if row.replacement_sphere.is_some() {
                "bounds_only"
            } else {
                "retained"
            };
            *self.decisions.entry(decision).or_default() += 1;
            self.examples.entry(decision).or_insert_with(|| row.clone());
            if self.attached.is_multiple_of(97) {
                self.samples.push(row);
            }
        }
        Ok(())
    }
}

fn root_case(
    location: String,
    local: &[f32; 16],
    previous_world: &[f32; 16],
    previous_tree: [f32; 6],
    children: &[[f32; 6]],
) -> Result<RootCase, &'static str> {
    let preview = preview_matrix_dependencies(
        local,
        previous_world,
        MatrixDependencyInput::Root {
            updated_child_trees: children,
        },
    )?;
    let MatrixDependencyBounds::RootTree(world_tree) = preview.bounds else {
        unreachable!()
    };
    Ok(RootCase {
        location,
        local: local.map(f32::to_bits),
        previous_world: previous_world.map(f32::to_bits),
        children: children.iter().map(|b| b.map(f32::to_bits)).collect(),
        previous_tree: previous_tree.map(f32::to_bits),
        world_matrix: preview.world_matrix.map(f32::to_bits),
        notify: preview.notify_world_matrix,
        world_tree: world_tree.map(f32::to_bits),
    })
}

fn attached_case(
    location: String,
    local: &[f32; 16],
    previous_world: &[f32; 16],
    parent: &[f32; 16],
    local_box: [f32; 6],
    previous_world_box: [f32; 6],
    tree_valid: bool,
) -> Result<AttachedCase, &'static str> {
    let preview = preview_matrix_dependencies(
        local,
        previous_world,
        MatrixDependencyInput::Attached {
            parent_world: parent,
            local_box,
            previous_world_box,
            tree_valid,
        },
    )?;
    let MatrixDependencyBounds::AttachedNode(node) = preview.bounds else {
        unreachable!()
    };
    Ok(AttachedCase {
        location,
        local: local.map(f32::to_bits),
        previous_world: previous_world.map(f32::to_bits),
        parent: parent.map(f32::to_bits),
        matrix: preview.world_matrix.map(f32::to_bits),
        notify: preview.notify_world_matrix,
        local_box: local_box.map(f32::to_bits),
        previous_box: previous_world_box.map(f32::to_bits),
        tree_valid,
        world_box: node.world_box.map(f32::to_bits),
        replacement_sphere: node.replacement_sphere.map(|s| s.map(f32::to_bits)),
    })
}

fn fixtures() -> (Vec<RootCase>, Vec<AttachedCase>) {
    let children = [[-0., 1., 2., 2., 3., 4.], [0., -2., 3., 5., 2., 8.]];
    let roots = vec![
        root_case(
            "root_unchanged".into(),
            &IDENTITY,
            &IDENTITY,
            EMPTY_BOX,
            &children,
        )
        .unwrap(),
        root_case(
            "root_no_children".into(),
            &IDENTITY,
            &IDENTITY,
            EMPTY_BOX,
            &[],
        )
        .unwrap(),
    ];
    let mut child = IDENTITY;
    child[12] = 3.;
    let mut parent = IDENTITY;
    parent[0] = 2.;
    parent[12] = 5.;
    let mut world = parent;
    world[12] = 11.;
    let box_at_world = [11., 0., 0., 11., 0., 0.];
    let cases = vec![
        attached_case(
            "matrix_only".into(),
            &child,
            &IDENTITY,
            &parent,
            [0.; 6],
            box_at_world,
            true,
        )
        .unwrap(),
        attached_case(
            "unchanged".into(),
            &child,
            &world,
            &parent,
            [0.; 6],
            box_at_world,
            true,
        )
        .unwrap(),
        attached_case(
            "box_only".into(),
            &child,
            &world,
            &parent,
            [0.; 6],
            [0.; 6],
            true,
        )
        .unwrap(),
        attached_case(
            "validity_only".into(),
            &child,
            &world,
            &parent,
            [0.; 6],
            box_at_world,
            false,
        )
        .unwrap(),
        attached_case(
            "equal_zero_bits".into(),
            &[-0.; 16],
            &[-0.; 16],
            &[1.; 16],
            EMPTY_BOX,
            EMPTY_BOX,
            false,
        )
        .unwrap(),
    ];
    (roots, cases)
}
