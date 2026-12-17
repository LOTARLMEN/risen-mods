//! Native static-mesh LOD chains. A checked result owns its mounted resource dependencies.
use crate::{
    archive::Archive,
    bin_io::Reader,
    document::FileChange,
    lrent::{EMPTY_BOX, box_union},
    props::PropertyObject,
    resource,
    vfs::{GameVfs, VfsEntry},
};
use std::{collections::BTreeMap, path::{Path, PathBuf}, sync::{Arc, Mutex}};

mod cache;
mod removal;
mod runtime;
pub use cache::{
    MeshAsyncOpen, MeshCacheEvent, MeshCachePreview, MeshDataLoad, MeshPrefetchAction,
    preview_mesh_cache_event,
};
pub use removal::{MeshRemovalPreview, MeshRemovalSet, preview_mesh_removal};
pub use runtime::{
    MeshAssignmentPreview, MeshPrefetchInput, MeshPrefetchPreview, MeshPrefetchRequest,
    MeshResourceSlot, preview_mesh_assignment, preview_mesh_boundary, preview_mesh_prefetch,
};

const SCOPE: &str = "data/common/meshes";
const CACHE: &str = "compiled_meshes.bin";
type Result<T> = std::result::Result<T, String>;
type MeshEntries = BTreeMap<String, Vec<VfsEntry>>;

fn mesh_entries(vfs: &GameVfs) -> MeshEntries {
    let mut entries: MeshEntries = BTreeMap::new();
    for entry in vfs.files(SCOPE, "._xmsh") {
        let name = entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        entries.entry(name).or_default().push(entry.clone());
    }
    entries
}
fn find_mesh<'a>(entries: &'a MeshEntries, request: &str) -> Result<Option<&'a VfsEntry>> {
    match entries.get(&request.to_ascii_lowercase()).map(Vec::as_slice).unwrap_or(&[]) {
        [] => Ok(None),
        [entry] => Ok(Some(entry)),
        [first, second, ..] => Err(format!("{request}: ambiguous mesh resource: {}, {}",first.path,second.path)),
    }
}

/// The native suffix comparison is case-sensitive even though resource lookup is not.
pub fn is_lod_name(file: &str) -> bool {
    mesh_stem(file).ends_with("L01")
}
fn mesh_stem(file: &str) -> &str {
    let base = file.rsplit(['/', '\\']).next().unwrap_or(file);
    base.rsplit_once('.').map_or(base, |(stem, _)| stem)
}
/// SplitVirtualPath removes the last source extension; mesh loading forces ._xmsh.
pub fn compiled_mesh_name(file: &str) -> String {
    format!("{}._xmsh", mesh_stem(file))
}

struct Asset {
    request: String,
    path: String,
    bytes: Arc<[u8]>,
    boundary: [f32; 6],
}
impl std::fmt::Debug for Asset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshLodAsset").field("request", &self.request).field("path", &self.path)
            .field("bytes", &self.bytes.len()).field("boundary", &self.boundary).finish()
    }
}

pub(crate) struct Catalogue {
    root: PathBuf,
    mountlist: Vec<u8>,
    cache_path: String,
    cache_bytes: Arc<[u8]>,
    entries: BTreeMap<String, [f32; 6]>,
    meshes: MeshEntries,
    assets: Mutex<BTreeMap<String, Result<Option<Arc<Asset>>>>>,
}
impl std::fmt::Debug for Catalogue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshLodCatalogue").field("root", &self.root)
            .field("cache_path", &self.cache_path).field("entries", &self.entries.len()).finish()
    }
}

/// Constructed only after the native chain and its mounted prerequisites have been checked.
#[derive(Debug, Clone)]
pub struct MeshLods {
    pub(super) local_box: [f32; 6],
    pub(super) sources: Vec<String>,
    pub(crate) guard: Guard,
}

/// A mounted inline mesh boundary and the resource snapshot used to compute it.
pub struct InlineMeshBounds {
    pub(crate) local_box: [f32; 6],
    pub(crate) path: String,
    pub(crate) guard: Guard,
}

impl InlineMeshBounds {
    pub(crate) fn read(vfs: &GameVfs, request: &str) -> Result<Option<Self>> {
        let entry = match vfs.find(SCOPE, request) {
            Ok(entry) => entry,
            Err(crate::vfs::VfsError::NotFound(_)) => return Ok(None),
            Err(err) => return Err(err.to_string()),
        };
        let bytes = vfs.read(entry).map_err(|err| err.to_string())?;
        let local_box = resource::static_mesh_boundary(&bytes)
            .map_err(|err| format!("{}: {err}", entry.path))?;
        let cache_key = request.to_ascii_lowercase();
        let cache_key = cache_key
            .strip_suffix("._xmsh")
            .ok_or("inline mesh name lacks the compiled extension")?
            .to_owned();
        let cached_boundary = cache_boundary(vfs.mesh_catalogue()?, &cache_key);
        if cached_boundary.is_some_and(|cached| cached != local_box.map(f32::to_bits)) {
            return Err(format!("{}: cached and inline mesh boundaries disagree", entry.path));
        }
        let guard = Guard {
            source: GuardSource::Inline {
                root: vfs.root.clone(),
                mountlist: std::fs::read(&vfs.mountlist).map_err(|err| err.to_string())?,
                cache_key,
                cached_boundary,
            },
            assets: vec![Arc::new(Asset {
                request: request.into(),
                path: entry.path.to_ascii_lowercase(),
                bytes: bytes.into(),
                boundary: local_box,
            })],
        };
        Ok(Some(Self {
            local_box,
            path: entry.path.clone(),
            guard,
        }))
    }
}
impl MeshLods {
    pub fn local_box(&self) -> [f32; 6] { self.local_box }
    pub fn primary_box(&self) -> [f32; 6] { self.guard.assets[0].boundary }
    pub fn sources(&self) -> &[String] { &self.sources }
    /// Header boundaries in resource registration order for the checked chain.
    pub fn level_boundaries(&self) -> impl Iterator<Item = [f32; 6]> + '_ {
        self.guard.assets.iter().map(|asset| asset.boundary)
    }
    pub fn verify_sources(&self) -> Result<()> { self.guard.validate(&[]) }
}

/// Check many independent proofs against one freshly opened VFS per source game.
pub fn verify_sources<'a>(proofs: impl IntoIterator<Item = &'a MeshLods>) -> Result<()> {
    let guards: Vec<_> = proofs.into_iter().map(|p| p.guard.clone()).collect();
    validate_all(&guards, &[])
}

pub(crate) fn validate_all(guards: &[Guard], changes: &[FileChange]) -> Result<()> {
    let mut games = BTreeMap::new();
    let mut checked_catalogues: Vec<Arc<Catalogue>> = Vec::new();
    for guard in guards {
        let root = guard.root();
        let (vfs, meshes) = match games.entry(root.to_owned()) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                let vfs=GameVfs::open(root).map_err(|e|e.to_string())?;
                let meshes=mesh_entries(&vfs);
                entry.insert((vfs,meshes))
            },
        };
        match &guard.source {
            GuardSource::Lod { catalogue, .. } => {
                if !checked_catalogues.iter().any(|c| Arc::ptr_eq(c, catalogue)) {
                    catalogue.validate(vfs)?;
                    checked_catalogues.push(catalogue.clone());
                }
            }
            GuardSource::Inline {
                mountlist,
                cache_key,
                cached_boundary,
                ..
            } => {
                check_mountlist(vfs, mountlist)?;
                if cache_boundary(vfs.mesh_catalogue()?, cache_key) != *cached_boundary {
                    return Err(format!("{cache_key}: cached mesh boundary changed"));
                }
            }
        }
        guard.validate_with(vfs, meshes, changes)?;
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(crate) struct Guard {
    source: GuardSource,
    assets: Vec<Arc<Asset>>,
}

#[derive(Debug, Clone)]
enum GuardSource {
    Lod {
        catalogue: Arc<Catalogue>,
        absent: Option<String>,
    },
    Inline {
        root: PathBuf,
        mountlist: Vec<u8>,
        cache_key: String,
        cached_boundary: Option<[u32; 6]>,
    },
}

fn cache_boundary(catalogue: Option<&Arc<Catalogue>>, key: &str) -> Option<[u32; 6]> {
    catalogue?.entries.get(key).map(|box_| box_.map(f32::to_bits))
}

/// Read-only GH04/MS02 header observations. A matching cache/file box alone does not
/// establish native loaded state, spatial topology reconstruction or edit eligibility.
pub fn cache_boundaries(bytes: &[u8]) -> Result<BTreeMap<String, [f32; 6]>> {
    let archive = Archive::read(bytes).map_err(|e| e.to_string())?;
    let mut r = Reader::new(&archive.body);
    if r.bytes(4).map_err(|e| e.to_string())? != b"GH04" {
        return Err("mesh LOD cache has an unreviewed magic".into());
    }
    let count = r.u32().map_err(|e| e.to_string())? as usize;
    if count > r.remaining() / 27 { return Err("mesh LOD cache count exceeds its framing".into()); }
    let mut entries = BTreeMap::new();
    for _ in 0..count {
        if r.bytes(4).map_err(|e| e.to_string())? != b"MS02" {
            return Err("mesh LOD cache has an unreviewed resource revision".into());
        }
        let object = PropertyObject::read(&mut r, &archive.strings).map_err(|e| e.to_string())?;
        if object.class(&archive.strings) != "eCMeshResource2" {
            return Err("mesh LOD cache has an unexpected resource class".into());
        }
        let fields: Vec<_> = object.body.as_ref().ok_or("empty mesh cache object")?.props.list.iter()
            .filter(|p| archive.strings.get(p.name.0 as usize).is_some_and(|s| s == "Boundary")).collect();
        let [field] = fields.as_slice() else { return Err("mesh cache needs one Boundary".into()); };
        if archive.strings.get(field.ty.0 as usize).is_none_or(|s| s != "bCBox") || field.value.len() != 24 {
            return Err("mesh cache Boundary has an unreviewed encoding".into());
        }
        let boundary = Reader::new(&field.value).f32s::<6>().map_err(|e| e.to_string())?;
        if !super::valid_box(boundary) { return Err("mesh cache has invalid Boundary".into()); }
        let name_index = r.u16().map_err(|e| e.to_string())?;
        let name = archive.strings.get(name_index as usize).ok_or("invalid mesh cache resource name")?;
        if name.is_empty() || !name.is_ascii() || name.contains(['%', '/', '\\', ':', '\0']) {
            return Err("mesh cache has an unreviewed resource key".into());
        }
        if entries.insert(name.to_ascii_lowercase(), boundary).is_some() {
            return Err("duplicate mesh cache resource key".into());
        }
        r.bytes(20).map_err(|e| e.to_string())?; // native resource flags and two opaque date values
    }
    if r.remaining() != 0 || archive.write() != bytes {
        return Err("mesh cache framing/round trip differs".into());
    }
    Ok(entries)
}

impl Catalogue {
    pub(crate) fn load(vfs: &GameVfs) -> Result<Option<Self>> {
        let entry = match vfs.find(SCOPE, CACHE) {
            Ok(entry) => entry,
            Err(crate::vfs::VfsError::NotFound(_)) => return Ok(None),
            Err(err) => return Err(err.to_string()),
        };
        let bytes = vfs.read(entry).map_err(|e| e.to_string())?;
        Ok(Some(Self {
            root: vfs.root.clone(),
            mountlist: std::fs::read(&vfs.mountlist).map_err(|e| e.to_string())?,
            cache_path: entry.path.to_ascii_lowercase(),
            entries: cache_boundaries(&bytes)?,
            meshes: mesh_entries(vfs),
            cache_bytes: bytes.into(),
            assets: Mutex::new(BTreeMap::new()),
        }))
    }
    fn asset(&self, vfs: &GameVfs, request: &str) -> Result<Option<Arc<Asset>>> {
        let mut assets = self.assets.lock().map_err(|_| "mesh LOD asset cache poisoned")?;
        assets.entry(request.to_ascii_lowercase()).or_insert_with(|| {
            let Some(entry)=find_mesh(&self.meshes,request)? else {return Ok(None)};
            let bytes = vfs.read(entry).map_err(|e| e.to_string())?;
            let boundary = resource::static_mesh_boundary(&bytes)
                .map_err(|err| format!("{}: {err}", entry.path))?;
            Ok(Some(Arc::new(Asset { request: request.into(), path: entry.path.to_ascii_lowercase(), bytes: bytes.into(), boundary })))
        }).clone()
    }
    pub(crate) fn resolve(self: &Arc<Self>, vfs: &GameVfs, file: &str) -> Result<MeshLods> {
        if !is_lod_name(file) { return Err("mesh name is not a native L01 chain".into()); }
        let compiled = compiled_mesh_name(file);
        let stem = compiled.strip_suffix("L01._xmsh").ok_or("invalid LOD stem")?;
        if !stem.is_ascii() || stem.contains(['%', ':', '\0']) {
            return Err("unreviewed mesh LOD stem".into());
        }
        let mut b = EMPTY_BOX;
        let mut assets = Vec::new();
        let mut absent = None;
        for level in 1..=4 {
            let name = format!("{stem}L{level:02}");
            let request = format!("{name}._xmsh");
            let cached = self.entries.get(&name.to_ascii_lowercase());
            let asset = self.asset(vfs, &request)?;
            match (cached, asset) {
                (None, None) => { absent = Some(request); break; }
                (Some(cached), Some(asset)) if cached.map(f32::to_bits) == asset.boundary.map(f32::to_bits) => {
                    b = box_union(b, *cached);
                    assets.push(asset);
                }
                _ => return Err(format!("mesh LOD {request}: cache/file missing or boundaries disagree")),
            }
        }
        if assets.is_empty() || !super::valid_box(b) { return Err("mesh LOD chain has no valid primary resource".into()); }
        Ok(MeshLods { local_box: b, sources: assets.iter().map(|a| a.path.clone()).collect(),
            guard: Guard {
                source: GuardSource::Lod { catalogue: self.clone(), absent },
                assets,
            } })
    }

    fn validate(&self, vfs: &GameVfs) -> Result<()> {
        check_mountlist(vfs, &self.mountlist)?;
        let entry = vfs.find(SCOPE, CACHE).map_err(|e| e.to_string())?;
        if entry.path.to_ascii_lowercase() != self.cache_path || vfs.read(entry).map_err(|e| e.to_string())?.as_slice() != self.cache_bytes.as_ref() {
            return Err("mesh LOD cache baseline changed".into());
        }
        Ok(())
    }
}

fn check_mountlist(vfs: &GameVfs, expected: &[u8]) -> Result<()> {
    if std::fs::read(&vfs.mountlist).map_err(|e| e.to_string())? != expected {
        return Err("mesh mount configuration changed".into());
    }
    Ok(())
}

impl Guard {
    pub(crate) fn root(&self) -> &Path {
        match &self.source {
            GuardSource::Lod { catalogue, .. } => &catalogue.root,
            GuardSource::Inline { root, .. } => root,
        }
    }
    pub(crate) fn validate(&self, changes: &[FileChange]) -> Result<()> {
        validate_all(std::slice::from_ref(self), changes)
    }
    fn validate_with(&self, vfs: &GameVfs, meshes: &MeshEntries, changes: &[FileChange]) -> Result<()> {
        for asset in &self.assets {
            let entry = find_mesh(meshes,&asset.request)?.ok_or("mesh resource is no longer present")?;
            if entry.path.to_ascii_lowercase() != asset.path || vfs.read(entry).map_err(|e| e.to_string())?.as_slice() != asset.bytes.as_ref() {
                return Err(format!("{}: mesh resource baseline changed", asset.request));
            }
        }
        let (cache_path, absent) = match &self.source {
            GuardSource::Lod { catalogue, absent } => (Some(catalogue.cache_path.as_str()), absent.as_deref()),
            GuardSource::Inline { .. } => (None, None),
        };
        if let Some(absent) = absent {
            match find_mesh(meshes, absent) {
                Ok(None) => {},
                _ => return Err("mesh LOD stopping resource is no longer uniquely absent".into()),
            }
        }
        for change in changes {
            let Some(path) = crate::references::reference_document(self.root(), change) else { continue };
            if cache_path == Some(path.as_str()) || self.assets.iter().any(|a| a.path == path)
                || absent.is_some_and(|name| path.starts_with("data/common/meshes/")
                    && path.rsplit('/').next().is_some_and(|p| p.eq_ignore_ascii_case(name))) {
                return Err("mesh resource/cache changes are outside this document transaction".into());
            }
        }
        Ok(())
    }
}
