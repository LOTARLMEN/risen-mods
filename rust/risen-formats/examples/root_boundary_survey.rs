//! Inspect authored context roots without invoking any game callbacks.

#[path = "census/mod.rs"]
mod census;

use risen_formats::{
    bounds::hierarchy::{
        MatrixDependencyBounds, MatrixDependencyInput, preview_matrix_dependencies,
    },
    lrent::{Creator, EMPTY_BOX},
    vfs::GameVfs,
};
use serde::Serialize;

#[derive(Serialize)]
struct Root<'a> {
    location: String,
    context_version: u16,
    direct_children: usize,
    classes: Vec<&'a str>,
    has_creator: bool,
    local_node_empty: bool,
    world_node_empty: bool,
    validity_flags: Option<[u8; 3]>,
    context_matches_tree: Option<bool>,
    matrix_update_matches_tree: bool,
}

#[derive(Serialize)]
struct Survey<'a> {
    exact_documents: usize,
    roots: Vec<Root<'a>>,
}

fn box_bits(bounds: [f32; 6]) -> [u32; 6] {
    bounds.map(f32::to_bits)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("root_boundary_survey GAME")?;
    let vfs = GameVfs::open(game)?;
    let documents = census::documents(&vfs)?;
    let mut roots = Vec::new();
    for (path, document) in &documents {
        let census::Document::Layer(layer) = document else {
            continue;
        };
        let context = layer.context().ok_or("missing dynamic context")?;
        let root = context.entities.first().ok_or("missing context root")?;
        let mut child_trees = Vec::new();
        for &(parent, child) in &context.hierarchy {
            if child == 0 {
                return Err(format!("{path}: context root has a parent").into());
            }
            if parent == 0 {
                let entity = context
                    .entities
                    .get(usize::try_from(child)?)
                    .ok_or("root child index outside context")?;
                child_trees.push(entity.geo_box);
            }
        }
        let preview = preview_matrix_dependencies(
            &root.local_matrix,
            &root.world_matrix,
            MatrixDependencyInput::Root {
                updated_child_trees: &child_trees,
            },
        )
        .map_err(|error| format!("{path}: {error}"))?;
        let MatrixDependencyBounds::RootTree(matrix_tree) = preview.bounds else {
            unreachable!()
        };
        let tree = box_bits(root.geo_box);
        let empty = box_bits(EMPTY_BOX);
        roots.push(Root {
            location: path.clone(),
            context_version: context.version,
            direct_children: child_trees.len(),
            classes: root.set_classes(layer.strings()),
            has_creator: match &root.creator {
                Creator::Old { id, .. } => id.is_some(),
                Creator::Proxy(proxy) => proxy.id.is_some(),
            },
            local_node_empty: box_bits(root.local_box) == empty,
            world_node_empty: box_bits(root.world_box) == empty,
            validity_flags: root.flags_4000_8000_10000,
            context_matches_tree: context.context_box.map(|bounds| box_bits(bounds) == tree),
            matrix_update_matches_tree: box_bits(matrix_tree) == tree,
        });
    }
    let survey = Survey {
        exact_documents: documents.len(),
        roots,
    };
    println!("{}", serde_json::to_string_pretty(&survey)?);
    Ok(())
}
