//! Compare stock template predictions with captured Testlevel_Plane owners.
#[path = "template_owner_bounds/anchor.rs"]
mod anchor;
#[path = "census/mod.rs"]
mod census;
#[path = "template_owner_bounds/particle.rs"]
mod particle;

use std::{collections::BTreeMap, fs, path::Path};

use risen_formats::{
    bounds::{self, hierarchy},
    lrent::EMPTY_BOX,
    vfs::GameVfs,
};
use serde::{Deserialize, Serialize};

const FIXTURES: [&str; 6] = [
    "Obj_Dec_Crate_01",
    "Decal_Blood_Splatter_00",
    "Nav_Path_Door_Helper",
    "Anchor_Event",
    "Default_DynLight",
    "CollisionCircle_100",
];
const COMPOUND: &str = "MT_Nature_Stone_01";
const NESTED: [&str; 2] = ["Obj_Dec_Temple_Urn_01(2)", "Obj_Nat_Bone_Pile_01(2)"];

#[derive(Debug, Deserialize, PartialEq)]
struct Capture {
    ok: bool,
    nodes: Vec<Owner>,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Owner {
    parent: i32,
    creator: String,
    set_count: usize,
    collider: bool,
    local_matrix: [u32; 16],
    world_matrix: [u32; 16],
    local_box: [u32; 6],
    world_node: [u32; 6],
    world_tree: [u32; 6],
    mesh: Option<Mesh>,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Mesh {
    mesh_box: [u32; 6],
}

#[derive(Serialize)]
struct FixtureReport {
    template: String,
    classes: Vec<String>,
    local_box: [u32; 6],
    local_comparison: &'static str,
    world_node: [u32; 6],
    world_tree: [u32; 6],
}

fn read_capture<T: serde::de::DeserializeOwned>(
    path: &Path,
) -> Result<T, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    Ok(serde_json::from_slice(
        bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
    )?)
}

fn compound_nodes(
    vfs: &mut GameVfs,
    docs: &[(String, census::Document)],
    run: &Path,
    fixture: &str,
) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    let mut templates = BTreeMap::new();
    let mut compound = None;
    let suffix = format!("/Objects/_MultiTemplates/{fixture}.tple");
    for (path, doc) in docs {
        if let census::Document::Template(template) = doc {
            if path.ends_with(&suffix) {
                assert!(
                    compound.replace(template).is_none(),
                    "duplicate compound path"
                );
            }
            for node in &template.entities {
                templates
                    .entry(node.id.guid)
                    .or_insert_with(Vec::new)
                    .push((template, node));
            }
        }
    }
    let template = compound.ok_or("missing stock compound fixture")?;
    assert!(template.is_multi());
    assert_eq!(template.hierarchy.last(), Some(&(-1, -1)));
    let count = template.entities.len();
    assert!(
        (2..=16).contains(&count),
        "compound fixture exceeds capture bounds"
    );
    let mut children = vec![Vec::new(); count];
    let mut seen = vec![false; count];
    seen[0] = true;
    for &(parent, child) in &template.hierarchy[..template.hierarchy.len() - 1] {
        let (parent, child) = (usize::try_from(parent)?, usize::try_from(child)?);
        assert!(
            parent < count && child < count && !seen[child],
            "invalid fixture edge"
        );
        seen[child] = true;
        children[parent].push(child);
    }
    // The bridge reports breadth-first order, with siblings in attachment order.
    let mut order = vec![(0, -1)];
    for index in 0..count {
        let &(node, _) = order.get(index).ok_or("disconnected fixture")?;
        order.extend(children[node].iter().map(|&child| (child, index as i32)));
    }
    assert_eq!(order.len(), count, "disconnected fixture");
    assert_eq!(
        order.iter().any(|&(_, parent)| parent > 0),
        fixture != COMPOUND
    );

    let first: Capture = read_capture(&run.join(format!("{fixture}-first.json")))?;
    let repeat: Capture = read_capture(&run.join(format!("{fixture}-repeat.json")))?;
    assert!(first.ok);
    assert_eq!(first, repeat, "repeated compound capture");
    assert_eq!(first.nodes.len(), count);

    let mut reports = Vec::new();
    let mut world_nodes = vec![EMPTY_BOX; count];
    for (owner, &(index, parent)) in first.nodes.iter().zip(&order) {
        let node = &template.entities[index];
        let creator = node.ref_template.as_ref().unwrap_or(&node.id);
        let Some([(source, terminal)]) = templates.get(&creator.guid).map(Vec::as_slice) else {
            return Err(format!("expected one fixture creator {}", creator.text()).into());
        };
        assert!(
            terminal.ref_template.is_none(),
            "fixture expects a direct creator"
        );
        assert_eq!(owner.creator, creator.text());
        assert_eq!(owner.parent, parent, "{} parent", template.name(node));
        let objects: Vec<_> = terminal.sets.iter().map(|set| &set.object).collect();
        let classes: Vec<_> = objects
            .iter()
            .map(|object| object.class(source.strings()))
            .collect();
        assert_eq!(owner.set_count, classes.len());
        assert_eq!(owner.collider, classes.contains(&"eCCollisionShape_PS"));
        assert_eq!(owner.mesh.is_some(), classes.contains(&"eCMesh_PS"));

        let (local_box, comparison) = if index == 0 {
            assert!(node.ref_template.is_none());
            assert!(classes.is_empty());
            assert_eq!(owner.local_matrix, owner.world_matrix);
            (
                hierarchy::preview_dynamic_local_boundary(&[], node.position)?,
                "empty root fallback at construction pose",
            )
        } else {
            assert!(node.ref_template.is_some());
            assert_eq!(owner.local_matrix[12..15], node.position.map(f32::to_bits));
            let authored = bounds::object_bounds_with_loader(&objects, source.strings(), vfs)?;
            assert_eq!(authored.approximate, classes.contains(&"eCSpeedTree_PS"));
            let comparison = if authored.approximate {
                "partial authored resource preview"
            } else {
                "exact authored preview"
            };
            (authored.local_box, comparison)
        };
        assert_eq!(
            local_box.map(f32::to_bits),
            owner.local_box,
            "{} local box",
            owner.creator
        );
        if let Some(mesh) = &owner.mesh {
            assert_eq!(mesh.mesh_box, owner.local_box, "native mesh callback");
        }
        let world = hierarchy::preview_world_node_update(
            owner.local_box.map(f32::from_bits),
            &owner.world_matrix.map(f32::from_bits),
            EMPTY_BOX,
            false,
        )?;
        assert_eq!(
            world.world_box.map(f32::to_bits),
            owner.world_node,
            "{} world node",
            owner.creator
        );
        world_nodes[index] = world.world_box;
        reports.push(serde_json::json!({
            "name": template.name(node), "creator": owner.creator, "classes": classes,
            "local_comparison": comparison, "local_box": owner.local_box,
            "world_node": owner.world_node, "world_tree": owner.world_tree,
        }));
    }
    let mut trees = vec![EMPTY_BOX; count];
    for (owner, &(index, _)) in first.nodes.iter().zip(&order).rev() {
        let child_trees: Vec<_> = children[index].iter().map(|&child| trees[child]).collect();
        let tree = hierarchy::preview_parent_boundary_update(
            world_nodes[index],
            EMPTY_BOX,
            &child_trees,
            hierarchy::BoundaryParent::Detached,
        )?;
        assert_eq!(
            tree.world_tree.map(f32::to_bits),
            owner.world_tree,
            "{} world tree",
            owner.creator
        );
        trees[index] = tree.world_tree;
    }
    Ok(reports)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (game, run, mode) = match args.as_slice() {
        [game, run] => (game, run, ""),
        [game, run, flag] if flag == "--compound" => (game, run, "compound"),
        [game, run, flag] if flag == "--nested" => (game, run, "nested"),
        [game, run, flag] if flag == "--anchor" => (game, run, "anchor"),
        [game, run, flag] if flag == "--particle" => (game, run, "particle"),
        [game, run, flag] if flag == "--particle-master" => (game, run, "particle-master"),
        _ => {
            return Err(
                "usage: template_owner_bounds GAME CAPTURE_DIRECTORY [--compound|--nested|--anchor|--particle|--particle-master]".into(),
            );
        }
    };
    let mut vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;

    let mut fixtures = BTreeMap::new();
    let mut template_names = BTreeMap::new();
    for (path, doc) in &docs {
        if let census::Document::Template(template) = doc {
            for node in &template.entities {
                *template_names.entry(node.id.guid).or_insert(0usize) += 1;
            }
            if let Some(node) = template.template() {
                let name = template.name(node);
                if FIXTURES.contains(&name)
                    || (mode == "particle" && particle::FIXTURES.iter().any(|item| item.1 == name))
                    || (mode == "particle-master" && name == particle::MASTER_FIXTURE)
                {
                    assert!(
                        fixtures.insert(name, (path, template, node)).is_none(),
                        "{name}"
                    );
                }
            }
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", path)?)?,
            doc.bytes(),
            "{path}"
        );
    }

    let run = Path::new(run);
    if !mode.is_empty() {
        let mut report =
            serde_json::json!({"exact_documents": docs.len(), "captures_per_fixture": 2});
        if mode == "compound" {
            report["nodes"] = compound_nodes(&mut vfs, &docs, run, COMPOUND)?.into();
        } else if mode == "anchor" {
            let (_, template, node) = fixtures["Anchor_Event"];
            let [set] = node.sets.as_slice() else {
                return Err("expected a single Anchor_Event property set".into());
            };
            let authored =
                bounds::object_bounds_with_loader(&[&set.object], template.strings(), &mut vfs)?;
            assert!(
                authored.approximate,
                "authored Anchor bounds stay incomplete"
            );
            report["fixtures"] = anchor::verify(run, &set.object, template.strings())?;
        } else if mode == "particle" {
            for (coordinates, &(_, name)) in particle::FIXTURES.iter().enumerate() {
                let (_, template, node) = fixtures[name];
                assert_eq!(template_names[&node.id.guid], 1, "{name} creator");
                let [set] = node.sets.as_slice() else {
                    return Err(format!("expected a single {name} property set").into());
                };
                let object = &set.object;
                let strings = template.strings();
                assert_eq!(object.class(strings), "eCParticle_PS");
                assert_eq!(
                    bounds::enum_value(object, strings, "CoordinateSystem"),
                    Some(coordinates as u32)
                );
                assert_eq!(bounds::value(object, strings, "Instanced"), Some(&[0][..]));
                let authored = bounds::object_bounds_with_loader(&[object], strings, &mut vfs)?;
                assert!(
                    authored.approximate,
                    "{name} authored bounds stay incomplete"
                );
            }
            report["captures_per_fixture"] = 4.into();
            report["fixtures"] = particle::verify(run)?;
        } else if mode == "particle-master" {
            let (_, template, node) = fixtures[particle::MASTER_FIXTURE];
            assert_eq!(node.id.text(), particle::MASTER_CREATOR);
            assert_eq!(template_names[&node.id.guid], 1);
            let [set] = node.sets.as_slice() else {
                return Err("expected a single particle master fixture property set".into());
            };
            let object = &set.object;
            let strings = template.strings();
            assert_eq!(object.class(strings), "eCParticle_PS");
            assert_eq!(bounds::value(object, strings, "Instanced"), Some(&[1][..]));
            assert!(bounds::object_bounds_with_loader(&[object], strings, &mut vfs)?.approximate);
            report
                .as_object_mut()
                .unwrap()
                .remove("captures_per_fixture");
            report["master"] = particle::verify_master(run)?;
        } else {
            let mut fixtures = BTreeMap::new();
            for name in NESTED {
                fixtures.insert(name, compound_nodes(&mut vfs, &docs, run, name)?);
            }
            report["fixtures"] = serde_json::to_value(fixtures)?;
        }
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    let mut reports = BTreeMap::new();
    for name in FIXTURES {
        let (path, template, node) = fixtures[name];
        assert_eq!(template_names[&node.id.guid], 1, "{name} creator");
        let first: Capture = read_capture(&run.join(format!("{name}-first.json")))?;
        let repeat: Capture = read_capture(&run.join(format!("{name}-repeat.json")))?;
        assert!(first.ok);
        assert_eq!(first, repeat, "{name} repeated capture");
        let [owner] = first.nodes.as_slice() else {
            return Err(format!("{name} is not a single-owner fixture").into());
        };
        let objects: Vec<_> = node.sets.iter().map(|set| &set.object).collect();
        let classes: Vec<_> = objects
            .iter()
            .map(|object| object.class(template.strings()).to_owned())
            .collect();
        assert_eq!(owner.parent, -1, "{name}");
        assert_eq!(owner.creator, node.id.text(), "{name}");
        assert_eq!(owner.set_count, classes.len(), "{name}");
        assert_eq!(
            owner.collider,
            classes.iter().any(|class| class == "eCCollisionShape_PS"),
            "{name}"
        );
        assert_eq!(owner.local_matrix, owner.world_matrix, "{name} pose");

        let authored = bounds::object_bounds_with_loader(&objects, template.strings(), &mut vfs)?;
        let local_comparison = if name == "Anchor_Event" {
            assert!(authored.approximate, "{name} seed remains partial");
            "partial anchor seed"
        } else {
            assert!(
                !authored.approximate,
                "{name} authored bounds: {authored:?}"
            );
            "exact authored preview"
        };
        assert_eq!(
            authored.local_box.map(f32::to_bits),
            owner.local_box,
            "{name} local box"
        );
        if let Some(mesh) = &owner.mesh {
            assert_eq!(
                mesh.mesh_box, owner.local_box,
                "{name} native mesh callback"
            );
        }

        let world = hierarchy::preview_world_node_update(
            owner.local_box.map(f32::from_bits),
            &owner.world_matrix.map(f32::from_bits),
            EMPTY_BOX,
            false,
        )?;
        assert_eq!(
            world.world_box.map(f32::to_bits),
            owner.world_node,
            "{name} world node"
        );
        let tree = hierarchy::preview_parent_boundary_update(
            world.world_box,
            EMPTY_BOX,
            &[],
            hierarchy::BoundaryParent::Detached,
        )?;
        assert_eq!(
            tree.world_tree.map(f32::to_bits),
            owner.world_tree,
            "{name} world tree"
        );
        reports.insert(
            name,
            FixtureReport {
                template: path.clone(),
                classes,
                local_box: owner.local_box,
                local_comparison,
                world_node: owner.world_node,
                world_tree: owner.world_tree,
            },
        );
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "exact_documents": docs.len(), "captures_per_fixture": 2, "fixtures": reports,
        }))?
    );
    Ok(())
}
