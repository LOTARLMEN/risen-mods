use super::*;
use crate::{
    collision::{self, Primitive},
    document::FileChange,
    resource::compiled_name,
    vfs::GameVfs,
    xcom::{CollisionMesh, Kind},
};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

#[derive(Debug)]
pub(crate) struct Asset {
    request: String,
    path: String,
    bytes: Arc<[u8]>,
    mesh: CollisionMesh,
}
pub(crate) struct Assets {
    root: PathBuf,
    mountlist: Vec<u8>,
    vfs: GameVfs,
    cache: Mutex<BTreeMap<String, Result<Arc<Asset>, String>>>,
}
impl std::fmt::Debug for Assets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ColliderAssets")
            .field("root", &self.root)
            .finish()
    }
}
impl Assets {
    pub(crate) fn load(vfs: GameVfs) -> Result<Self, String> {
        Ok(Self {
            root: vfs.root.clone(),
            mountlist: std::fs::read(vfs.root.join("bin/mountlist_packed.ini"))
                .map_err(|e| e.to_string())?,
            vfs,
            cache: Mutex::new(BTreeMap::new()),
        })
    }
    fn get(&self, name: &str) -> Result<Arc<Asset>, String> {
        let request = compiled_name(name, "_xcom");
        let mut cache = self
            .cache
            .lock()
            .map_err(|_| "collider asset cache poisoned")?;
        cache
            .entry(request.to_ascii_lowercase())
            .or_insert_with(|| {
                let entry = self
                    .vfs
                    .find("data/common/physics", &request)
                    .map_err(|e| e.to_string())?;
                let bytes = self.vfs.read(entry).map_err(|e| e.to_string())?;
                let mesh = CollisionMesh::read(&bytes).map_err(|e| e.to_string())?;
                Ok(Arc::new(Asset {
                    request: request.clone(),
                    path: entry.path.to_ascii_lowercase(),
                    bytes: bytes.into(),
                    mesh,
                }))
            })
            .clone()
    }
    pub(crate) fn geometry(
        &self,
        object: &PropertyObject,
        strings: &[String],
        world: &[f32; 16],
        dependencies: &mut BTreeMap<String, Arc<Asset>>,
    ) -> Result<(), String> {
        let data = check_collider_schema(object, strings)?;
        if data.shapes.is_empty() || data.shapes.iter().any(|s| !s.nonfinite.is_empty()) {
            return Err("collider empty/nonfinite geometry remains read-only".into());
        }
        let scale = crate::collider::scale(world)?;
        for s in collision::shapes(object, strings).map_err(|e| e.to_string())? {
            if s.adapt_mode != Some(0) || s.adapt_to_aabb == Some(true) {
                return Err("collider runtime AABB adaptation remains read-only".into());
            }
            if s.outer_box.is_none() {
                return Err("collider invalid outer AABB remains read-only".into());
            }
            if let Some(name) = s.mesh {
                if s.kind == 1 && (scale - 1.).abs() > 0.0001 {
                    return Err("collider scaled triangle remains read-only".into());
                }
                let asset = self.get(&name)?;
                let kind = if s.kind == 1 {
                    Kind::Triangle
                } else {
                    Kind::Convex
                };
                let mesh = asset
                    .mesh
                    .get(kind, s.resource_index.unwrap_or(0) as usize)
                    .ok_or("collider cooked kind/index is missing")?;
                mesh.mesh.validate().map_err(|e| e.to_string())?;
                if mesh.mesh.triangles.is_empty() {
                    return Err("collider empty cooked geometry remains read-only".into());
                }
                dependencies.insert(asset.path.clone(), asset);
            } else {
                match s.primitive.ok_or("collider unsupported primitive")? {
                    Primitive::Box {
                        extent,
                        orientation,
                        ..
                    } => {
                        if extent.iter().any(|v| !v.is_finite() || *v <= 0.) {
                            return Err("collider invalid box extent remains read-only".into());
                        }
                        crate::collider::orientation(orientation)?;
                    }
                    Primitive::Sphere { radius, .. } => {
                        if !radius.is_finite() || radius <= 0. {
                            return Err("collider invalid sphere remains read-only".into());
                        }
                    }
                    Primitive::Capsule {
                        height,
                        radius,
                        orientation,
                        ..
                    } => {
                        if !height.is_finite() || height < 0. || !radius.is_finite() || radius <= 0.
                        {
                            return Err("collider invalid capsule remains read-only".into());
                        }
                        crate::collider::orientation(orientation)?;
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn validate(
        &self,
        assets: &[Arc<Asset>],
        changes: &[FileChange],
    ) -> Result<(), String> {
        let fresh = GameVfs::open(&self.root).map_err(|e| e.to_string())?;
        if std::fs::read(self.root.join("bin/mountlist_packed.ini")).map_err(|e| e.to_string())?
            != self.mountlist
        {
            return Err("collider asset mount configuration changed".into());
        }
        let entries: BTreeMap<_, _> = fresh
            .files("data/common/physics", "._xcom")
            .map(|e| (e.path.to_ascii_lowercase(), e))
            .collect();
        for asset in assets {
            let entry = fresh
                .find("data/common/physics", &asset.request)
                .map_err(|e| e.to_string())?;
            if entry.path.to_ascii_lowercase() != asset.path
                || fresh.read(entry).map_err(|e| e.to_string())?.as_slice() != asset.bytes.as_ref()
            {
                return Err("collider resource baseline changed".into());
            }
            let mut touched = false;
            for change in changes {
                if crate::references::reference_document(&self.root, change).as_deref()
                    != Some(asset.path.as_str())
                {
                    continue;
                }
                if touched {
                    return Err("duplicate collider resource source outputs".into());
                }
                touched = true;
                let after =
                    crate::references::effective_after(&fresh, &entries, &asset.path, change)?;
                if after.as_deref() != Some(asset.bytes.as_ref()) {
                    return Err("collider composed save changes a frozen resource".into());
                }
            }
        }
        Ok(())
    }
}
