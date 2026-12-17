use crate::{
    document::{self, FileChange, Plan, Result, SaveReport, Target},
    lrent::{PropertyId, transform_vector},
    props::PropertyObject,
    references::{self, Key, Namespace},
    registry,
    value::Value,
    vfs::{GameVfs, VfsEntry},
};
use std::path::{Path, PathBuf};

pub(super) const PROJECTS: &str = "data/common/projects";
pub(super) const NAVIGATION: &str = "data/compiled/navigation";

/// One guarded LRENT and XNAV write. Both outputs share a backup and a restore.
pub struct CostPlan {
    plan: Plan,
    root: PathBuf,
    layer: String,
    cache: String,
    cache_before: Vec<u8>,
    refs: references::Index,
    registry: registry::Index,
}

pub(super) struct Edit<'a> {
    pub entry: &'a VfsEntry,
    pub before: Vec<u8>,
    pub after: Vec<u8>,
}

impl CostPlan {
    pub(super) fn new(
        vfs: &GameVfs,
        layer: Edit<'_>,
        cache: Edit<'_>,
        refs: references::Index,
        registry: registry::Index,
        stage: Option<&Path>,
    ) -> Result<Self> {
        if stage.is_none() && vfs.no_physical {
            return Err(
                "NoPhysical=true prevents an installed navigation override; use staging".into(),
            );
        }
        let layer_target = Target::mounted(vfs, layer.entry, &layer.before)?;
        let cache_target = Target::mounted(vfs, cache.entry, &cache.before)?;
        let plan = Plan::navigation_pair(
            (&layer_target, layer.after),
            (&cache_target, cache.after),
            stage,
        )?;
        Ok(Self {
            plan,
            root: vfs.root.clone(),
            layer: layer.entry.path.clone(),
            cache: cache.entry.path.clone(),
            cache_before: cache.before,
            refs,
            registry,
        })
    }

    /// The exact layer and cache outputs that will be saved.
    pub fn files(&self) -> &[FileChange] {
        self.plan.files()
    }

    pub fn is_installed(&self) -> bool {
        self.plan.is_installed()
    }

    pub fn apply(self) -> Result<SaveReport> {
        let vfs = GameVfs::open(&self.root)?;
        let layer = vfs.find(PROJECTS, &self.layer)?;
        let cache = vfs.find(NAVIGATION, &self.cache)?;
        if self.plan.is_installed()
            && (vfs.no_physical
                || document::resolve_path(&layer.loose)? != self.plan.files()[0].path
                || document::resolve_path(&cache.loose)? != self.plan.files()[1].path)
        {
            return Err("active navigation layer or cache override destination changed".into());
        }
        if vfs.read(cache)? != self.cache_before {
            return Err("mounted navigation cache changed since planning".into());
        }
        self.refs.verify_vfs(&vfs)?;
        self.registry.verify_vfs(&vfs)?;
        self.plan.apply()
    }
}

pub(super) fn entity_key(id: PropertyId) -> Key {
    Key {
        namespace: Namespace::Entity,
        guid: id.guid,
    }
}

pub(super) fn has_guid(candidate: Option<PropertyId>, expected: PropertyId) -> bool {
    candidate.is_some_and(|id| id.guid == expected.guid)
}

pub(super) fn field(object: &PropertyObject, strings: &[String], name: &str) -> Result<usize> {
    object
        .body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .position(|p| strings[p.name.0 as usize] == name)
        .ok_or_else(|| format!("missing navigation field {name}").into())
}

pub(super) fn set_factor(
    layer: &mut crate::lrent::Lrent,
    entity: usize,
    set: usize,
    field: usize,
    factor: f32,
) -> Result<()> {
    let mut strings = layer.strings().to_vec();
    let updated = &mut layer.context_mut().unwrap().entities[entity].property_sets[set].object;
    updated.body.as_mut().unwrap().props.list[field].set_typed(
        &mut strings,
        &Value::Float(factor),
        None,
    )?;
    if strings != layer.strings() {
        return Err("CostFactor unexpectedly changed string indices".into());
    }
    Ok(())
}

pub(super) fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let [x, y, z] = std::array::from_fn(|axis| a[axis] - b[axis]);
    (x * x + y * y + z * z).sqrt()
}

pub(super) fn affine(matrix: &[f32; 16]) -> bool {
    matrix.iter().all(|value| value.is_finite())
        && [matrix[3], matrix[7], matrix[11], matrix[15]] == [0., 0., 0., 1.]
}

pub(super) fn matches_projection(center: [f32; 3], matrix: &[f32; 16], position: [f32; 3]) -> bool {
    let projected = project_point(center, matrix);
    projected.iter().all(|value| value.is_finite())
        && projected.map(f32::to_bits) == position.map(f32::to_bits)
}

pub(super) fn project_point(center: [f32; 3], matrix: &[f32; 16]) -> [f32; 3] {
    let transformed = transform_vector(center, matrix);
    std::array::from_fn(|axis| transformed[axis] + matrix[12 + axis])
}
