use std::collections::BTreeMap;

use risen_formats::{
    bounds::hierarchy::{BoundaryParent, ParentBoundaryUpdate, preview_parent_boundary_update},
    lrent::{DynamicContext, EMPTY_BOX},
};
use serde::Serialize;

type BoxBits = [u32; 6];
type Counts = BTreeMap<&'static str, usize>;

#[derive(Serialize)]
pub(super) struct Report {
    cases: usize,
    actions: Counts,
    stored_tree: Counts,
    samples: BTreeMap<&'static str, Case>,
    differing_trees: Vec<Case>,
    fixtures: Vec<Case>,
}

#[derive(Serialize)]
struct Case {
    location: String,
    world_node: BoxBits,
    previous_tree: BoxBits,
    children: Vec<BoxBits>,
    parent: Parent,
    world_tree: Option<BoxBits>,
    action: &'static str,
    widened: Option<BoxBits>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Parent {
    Entity(BoxBits),
    ContextRoot,
    Detached,
}

impl Report {
    pub(super) fn new() -> Self {
        Self {
            cases: 0,
            actions: BTreeMap::new(),
            stored_tree: BTreeMap::new(),
            samples: BTreeMap::new(),
            differing_trees: Vec::new(),
            fixtures: fixtures(),
        }
    }

    pub(super) fn inspect_layer(
        &mut self,
        path: &str,
        context: &DynamicContext,
        parents: &[Option<usize>],
        children: &[Vec<usize>],
    ) {
        let entities = &context.entities;
        for (at, entity) in entities.iter().enumerate() {
            let parent = match parents[at] {
                Some(index) => BoundaryParent::Entity(entities[index].geo_box),
                None if context.context_box.is_some() => BoundaryParent::ContextRoot,
                None => BoundaryParent::Detached,
            };
            let children: Vec<_> = children[at]
                .iter()
                .map(|&index| entities[index].geo_box)
                .collect();
            let case = examine(
                format!("{path}#{at}"),
                entity.world_box,
                entity.geo_box,
                &children,
                parent,
            );
            self.cases += 1;
            *self.actions.entry(case.action).or_default() += 1;
            let comparison = match case.world_tree {
                None => "refused",
                Some(tree) if tree == case.previous_tree => "exact",
                Some(tree) if tree.map(f32::from_bits) == entity.geo_box => {
                    "signed_zero_difference"
                }
                Some(_) => "different",
            };
            *self.stored_tree.entry(comparison).or_default() += 1;
            if comparison == "different" {
                self.differing_trees.push(case);
            } else {
                self.samples.entry(case.action).or_insert(case);
            }
        }
    }
}

fn examine(
    location: String,
    world_node: [f32; 6],
    previous_tree: [f32; 6],
    children: &[[f32; 6]],
    parent: BoundaryParent,
) -> Case {
    let preview = preview_parent_boundary_update(world_node, previous_tree, children, parent);
    let (action, widened) = match preview.as_ref().map(|result| result.parent_update) {
        Ok(ParentBoundaryUpdate::Rebuild) => ("rebuild", None),
        Ok(ParentBoundaryUpdate::Retain) => ("retain", None),
        Ok(ParentBoundaryUpdate::Widen(box_)) => ("widen", Some(box_.map(f32::to_bits))),
        Ok(ParentBoundaryUpdate::SetContextBox) => ("set_context_box", None),
        Err(_) => ("refused", None),
    };
    Case {
        location,
        world_node: world_node.map(f32::to_bits),
        previous_tree: previous_tree.map(f32::to_bits),
        children: children
            .iter()
            .map(|child| child.map(f32::to_bits))
            .collect(),
        parent: match parent {
            BoundaryParent::Entity(box_) => Parent::Entity(box_.map(f32::to_bits)),
            BoundaryParent::ContextRoot => Parent::ContextRoot,
            BoundaryParent::Detached => Parent::Detached,
        },
        world_tree: preview
            .ok()
            .map(|result| result.world_tree.map(f32::to_bits)),
        action,
        widened,
    }
}

fn fixtures() -> Vec<Case> {
    let node = [1., -0., 1., 3., 4., 3.];
    let child = [-2., 0., 0., 5., 5., 2.];
    let enclosing = BoundaryParent::Entity([0., 0., 0., 6., 6., 6.]);
    [
        examine("interior".into(), node, [1.; 6], &[], enclosing),
        examine(
            "interior_growth".into(),
            node,
            [1.; 6],
            &[EMPTY_BOX, child],
            enclosing,
        ),
        examine(
            "exposed_shrink".into(),
            node,
            [0., 0., 0., 1., 1., 1.],
            &[],
            enclosing,
        ),
        examine(
            "exposed_growth".into(),
            node,
            [0., 0., 0., 1., 1., 1.],
            &[child],
            enclosing,
        ),
        examine(
            "reverse_zero".into(),
            EMPTY_BOX,
            node,
            &[child, node],
            enclosing,
        ),
        examine(
            "root_context".into(),
            EMPTY_BOX,
            node,
            &[node, child],
            BoundaryParent::ContextRoot,
        ),
        examine(
            "detached_empty".into(),
            EMPTY_BOX,
            node,
            &[],
            BoundaryParent::Detached,
        ),
        examine("nonfinite".into(), node, node, &[[f32::NAN; 6]], enclosing),
    ]
    .into()
}
