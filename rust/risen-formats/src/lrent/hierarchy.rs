//! Identity-preserving hierarchy edits. Work on clones until every check succeeds.
use super::*;
use crate::strs::{Remap, StrWalk};
use std::collections::{BTreeSet, HashMap};
type EditResult<T> = std::result::Result<T, String>;

impl DynamicContext {
    fn checked_order(&self) -> EditResult<Vec<usize>> {
        let n = self.entities.len();
        if n == 0 || self.hierarchy.last() != Some(&(-1, -1)) {
            return Err("hierarchy needs a root and terminator".into());
        }
        let mut parents = vec![false; n];
        let mut children = vec![vec![]; n];
        for &(p, c) in &self.hierarchy[..self.hierarchy.len() - 1] {
            if p < 0 || c <= 0 || p as usize >= n || c as usize >= n {
                return Err("invalid hierarchy pair".into());
            }
            if std::mem::replace(&mut parents[c as usize], true) {
                return Err("entity has multiple parents".into());
            }
            children[p as usize].push(c as usize);
        }
        let mut order = vec![];
        let mut stack = vec![0];
        while let Some(i) = stack.pop() {
            order.push(i);
            stack.extend(children[i].iter().rev());
        }
        if order.len() != n {
            return Err("disconnected entity or cycle in hierarchy".into());
        }
        if !self.entities.iter().all(finite_geometry) {
            return Err("nonfinite entity geometry".into());
        }
        Ok(order)
    }

    fn ancestors(&self, mut i: usize) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        loop {
            out.insert(i);
            if i == 0 {
                break;
            }
            i = self.parent(i).unwrap();
        }
        out
    }

    fn authored_bounds(&self, affected: &BTreeSet<usize>) -> HashMap<usize, [f32; 6]> {
        affected
            .iter()
            .copied()
            .filter(|&i| i != 0 && self.entities[i].geo_box != self.node_bounds(i))
            .map(|i| (i, self.entities[i].geo_box))
            .collect()
    }

    fn checked_pose(&self, i: usize) -> EditResult<()> {
        if let Some(parent) = self.parent(i) {
            let e = &self.entities[i];
            if !matching_pose(
                &matrix_product(&e.local_matrix, &self.entities[parent].world_matrix),
                &e.world_matrix,
            ) {
                return Err("stored local/world poses disagree in the affected hierarchy".into());
            }
        }
        Ok(())
    }

    fn checked_parent_pose(&self, mut i: usize) -> EditResult<()> {
        while i != 0 {
            self.checked_pose(i)?;
            i = self.parent(i).unwrap();
        }
        Ok(())
    }

    fn refresh_hierarchy_bounds(
        &mut self,
        affected: &BTreeSet<usize>,
        extras: &HashMap<usize, [f32; 6]>,
    ) -> EditResult<()> {
        let order = self.checked_order()?;
        for &i in order
            .iter()
            .rev()
            .filter(|&&i| i != 0 && affected.contains(&i))
        {
            self.update_node_bounds(i, extras.get(&i).copied(), box_sphere);
        }
        self.update_root_bounds();
        if !self.entities.iter().all(finite_geometry) {
            return Err("hierarchy edit overflows bounds".into());
        }
        Ok(())
    }

    /// Change parent without moving the entity or any descendant in world space.
    /// Stored world poses, local boxes and property-set pose copies remain exact.
    pub fn reparent(&mut self, entity: usize, parent: usize) -> EditResult<()> {
        self.checked_order()?;
        let (old_parent, tree) = self.transform_tree(entity)?;
        if parent >= self.entities.len() || tree.contains(&parent) {
            return Err("new parent is absent or inside the moved subtree".into());
        }
        if self.parent(entity) == Some(parent) {
            return Err("entity already has this parent".into());
        }
        self.checked_parent_pose(parent)?;
        for &i in tree.iter().skip(1) {
            self.checked_pose(i)?;
        }
        let local = relative_pose(
            &self.entities[entity].world_matrix,
            &self.entities[parent].world_matrix,
        )?;
        let mut affected = self.ancestors(old_parent);
        affected.extend(self.ancestors(parent));
        let extras = self.authored_bounds(&affected);
        let mut next = self.clone();
        next.entities[entity].local_matrix = local;
        next.hierarchy
            .iter_mut()
            .find(|(_, c)| *c == entity as i32)
            .unwrap()
            .0 = parent as i32;
        next.refresh_hierarchy_bounds(&affected, &extras)?;
        *self = next;
        Ok(())
    }
}

fn relative_pose(world: &[f32; 16], parent: &[f32; 16]) -> EditResult<[f32; 16]> {
    if [world[3], world[7], world[11]] != [0., 0., 0.] || world[15] == 0. {
        return Err("entity world matrix must be affine".into());
    }
    let local = matrix_product(world, &inverse_affine(parent)?);
    let restored = matrix_product(&local, parent);
    if !local.iter().all(|v| v.is_finite()) || !matching_pose(&restored, world) {
        return Err("new local pose cannot preserve world pose accurately".into());
    }
    Ok(local)
}

fn matching_pose(a: &[f32; 16], b: &[f32; 16]) -> bool {
    a.iter()
        .zip(b)
        .all(|(a, b)| a.is_finite() && b.is_finite() && (a - b).abs() <= 0.001 + b.abs() * 0.000002)
}

impl Lrent {
    /// Remove a complete non-root subtree at any depth, preserving retained payloads and
    /// string indices. This only edits memory; registry::Index::delete_entity checks project
    /// dependencies and provides transactional saving.
    pub fn remove_subtree(&mut self, entity: usize) -> EditResult<Vec<DynamicEntity>> {
        let source = self.context().ok_or("layer has no entity context")?;
        source.checked_order()?;
        let (parent, tree) = source.transform_tree(entity)?;
        let affected = source.ancestors(parent);
        let extras = source.authored_bounds(&affected);
        let removed: BTreeSet<_> = tree.iter().copied().collect();
        let group = tree.iter().map(|&i| source.entities[i].clone()).collect();
        let mut map = vec![None; source.entities.len()];
        let mut next_index = 0;
        for (i, slot) in map.iter_mut().enumerate() {
            if !removed.contains(&i) {
                *slot = Some(next_index);
                next_index += 1;
            }
        }
        let mut next = self.clone();
        let c = next.context_mut().unwrap();
        c.hierarchy = source
            .hierarchy
            .iter()
            .filter_map(|&(p, ch)| {
                if (p, ch) == (-1, -1) {
                    Some((p, ch))
                } else {
                    Some((map[p as usize]? as i32, map[ch as usize]? as i32))
                }
            })
            .collect();
        c.entities = source
            .entities
            .iter()
            .enumerate()
            .filter(|(i, _)| !removed.contains(i))
            .map(|(_, e)| e.clone())
            .collect();
        let affected = affected.into_iter().map(|i| map[i].unwrap()).collect();
        let extras = extras
            .into_iter()
            .map(|(i, b)| (map[i].unwrap(), b))
            .collect();
        c.refresh_hierarchy_bounds(&affected, &extras)?;
        *self = next;
        Ok(group)
    }

    pub fn reparent(&mut self, entity: usize, parent: usize) -> EditResult<()> {
        self.context_mut()
            .ok_or("layer has no entity context")?
            .reparent(entity, parent)
    }

    /// Move a complete subtree to another layer, preserving GUIDs, names and world poses.
    /// Both layers remain unchanged on refusal. This is an in-memory operation; use
    /// registry::Index::transfer_entity for project-aware transactional saving.
    pub fn transfer_subtree(
        &mut self,
        entity: usize,
        destination: &mut Lrent,
        parent: usize,
    ) -> EditResult<usize> {
        let source = self.context().ok_or("source has no entity context")?;
        let target = destination
            .context()
            .ok_or("destination has no entity context")?;
        source.checked_order()?;
        target.checked_order()?;
        let (old_parent, tree) = source.transform_tree(entity)?;
        let parent_entity = target
            .entities
            .get(parent)
            .ok_or("destination parent is absent")?;
        target.checked_parent_pose(parent)?;
        for &i in tree.iter().skip(1) {
            source.checked_pose(i)?;
        }
        let local = relative_pose(
            &source.entities[entity].world_matrix,
            &parent_entity.world_matrix,
        )?;
        let mut ids = BTreeSet::new();
        for e in source.entities.iter().chain(&target.entities) {
            if !ids.insert(e.id.guid) {
                return Err("duplicate entity GUID in transfer layers".into());
            }
        }
        let mut group: Vec<_> = tree.iter().map(|&i| source.entities[i].clone()).collect();
        let mut remap = Remap::new(destination.strings(), self.strings());
        for e in &mut group {
            let mut f = |s: &mut StrRef| remap.remap(s);
            let mut walker = StrWalk::for_transfer(self.strings(), &mut f);
            walker.entity(e);
            if !walker.unknown.is_empty() {
                return Err(format!(
                    "unreadable transfer string layout: {:?}",
                    walker.unknown
                ));
            }
        }
        let strings = remap.finish()?;
        group[0].local_matrix = local;
        let pairs = group_pairs(source, &tree);
        let source_affected = source.ancestors(old_parent);
        let target_affected = target.ancestors(parent);
        let source_extras = source.authored_bounds(&source_affected);
        let target_extras = target.authored_bounds(&target_affected);
        let base = target.entities.len();
        if base
            .checked_add(group.len())
            .is_none_or(|n| n > i32::MAX as usize)
        {
            return Err("destination entity index overflow".into());
        }
        let mut from = self.clone();
        let mut to = destination.clone();
        let c = from.context_mut().unwrap();
        let removed: BTreeSet<_> = tree.iter().copied().collect();
        let mut map = vec![None; c.entities.len()];
        let mut next = 0;
        for (i, slot) in map.iter_mut().enumerate() {
            if !removed.contains(&i) {
                *slot = Some(next);
                next += 1;
            }
        }
        c.hierarchy = c
            .hierarchy
            .iter()
            .filter_map(|&(p, ch)| {
                if (p, ch) == (-1, -1) {
                    Some((p, ch))
                } else {
                    Some((map[p as usize]? as i32, map[ch as usize]? as i32))
                }
            })
            .collect();
        c.entities = c
            .entities
            .iter()
            .enumerate()
            .filter(|(i, _)| !removed.contains(i))
            .map(|(_, e)| e.clone())
            .collect();
        let extras = source_extras
            .into_iter()
            .filter_map(|(i, b)| Some((map[i]?, b)))
            .collect();
        let affected = source_affected
            .into_iter()
            .map(|i| map[i].unwrap())
            .collect();
        c.refresh_hierarchy_bounds(&affected, &extras)?;
        to.archive.strings = strings;
        let c = to.context_mut().unwrap();
        c.append_group(group, &pairs);
        c.hierarchy
            .iter_mut()
            .find(|(_, ch)| *ch == base as i32)
            .unwrap()
            .0 = parent as i32;
        c.refresh_hierarchy_bounds(&target_affected, &target_extras)?;
        *self = from;
        *destination = to;
        Ok(base)
    }
}
