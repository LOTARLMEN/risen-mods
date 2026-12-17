//! Offline project-file registration graph. Registration, world selection and sector flags
//! are reported separately. Edits use the shared document transaction API.
//! This module does not simulate runtime loading.
mod edit;
mod structural;
mod entities;
mod creation;
mod persistence;
mod clock_binding;
pub(crate) use clock_binding::{ClockBinding, ClockRegistry};
mod files;
mod compatibility;
mod savegame;
mod saved_payloads;
pub use saved_payloads::{
    SavegamePayloadDiagnostics, SavegamePayloadRecord, SavegameSetImpact,
    SavegameProjectSet, SavegamePropertyImpact, SavegameProjectProperty,
    SavegameSectorImpact, SavegameSectorCandidate,
};
pub use savegame::{
    LOAD_MODEL_ASSUMPTIONS, SavegameLayerVisit, SavegameLoadDiagnostics, SavegameLoadLayer,
    SavegameLoadState, SavegameRecordLoad, SavegameRecordOutcome, SavegameRecordVisit,
    SavegameTargetSource, SavegameBlockImpact, SavegameIdImpact, SavegameIdentityDiagnostics, SavegameImpactReport,
    SavegameLayerBinding, SavegameLayerCandidate, SavegameRecordIdentity, SavegameRecordIssue,
    SavegameRecordLocation, SavegameSavedIdentity, SavegameWorldInputs,
};
pub use compatibility::{
    CompatibilityPolicy, CompatibilityReport, DocumentImpact, IdentityImpact, IdentityLocation,
    ReviewedSave, ScriptNameImpact,
};
pub use edit::{EditPlan, PROJECT_LIST};
pub use entities::NameReferencePolicy;
pub use creation::WorldDonors;
pub use persistence::PersistedSector;
pub(crate) use persistence::decode as decode_sector_persistence;
pub(crate) use edit::SaveGuard;
use crate::{
    document,
    vfs::{self, GameVfs},
    world::ProjectFile,
    wrldatasc::WorldData,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub type Result<T> = std::result::Result<T, String>;
const PROJECTS: &str = "data/common/projects";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FileKind {
    World,
    WorldData,
    Sector,
    Layer,
}
impl FileKind {
    pub fn extension(self) -> &'static str {
        match self {
            Self::World => ".wrl",
            Self::WorldData => ".wrldatasc",
            Self::Sector => ".sec",
            Self::Layer => ".lrent",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct FileNode {
    pub path: String,
    pub kind: FileKind,
    pub version: Option<u16>,
    pub sector_enabled: Option<u8>,
    pub sector_startup_enabled: Option<bool>,
    /// SEC `SaveGameRelevant` (gCSector +0x31); None when absent or malformed.
    pub sector_save_game_relevant: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Resolution {
    Unique(String),
    Missing,
    Ambiguous(Vec<String>),
    Invalid(String),
}
impl Resolution {
    fn contains(&self, path: &str) -> bool {
        match self {
            Self::Unique(p) => p == path,
            Self::Ambiguous(paths) => paths.iter().any(|p| p == path),
            _ => false,
        }
    }
    pub fn require(&self) -> Result<&str> {
        match self {
            Self::Unique(path) => Ok(path),
            other => Err(format!("registration target is not unique: {other:?}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EdgeKind {
    WorldData,
    LocalWorldData,
    Sector,
    Layer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Registration {
    pub source: String,
    pub field: String,
    pub kind: EdgeKind,
    pub spelling: String,
    pub resolution: Resolution,
    /// The saved list value, independent of registration and runtime processing.
    pub listed_value: Option<bool>,
    pub optional: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct CoverageGap {
    pub document: String,
    pub reason: String,
}

enum Contents {
    Project(ProjectFile),
    List(WorldData),
    Layer,
}
struct Document {
    node: FileNode,
    /// Native spelling of the virtual path; `node.path` is the ASCII-lowercase key.
    spelling: String,
    baseline: Arc<[u8]>,
    contents: Contents,
}

#[derive(Default)]
pub struct Builder {
    documents: BTreeMap<String, Document>,
    persistence: BTreeMap<String, Result<Vec<persistence::Entry>>>,
}
pub struct Index {
    documents: BTreeMap<String, Document>,
    registrations: Vec<Registration>,
    /// gCSectorPersistence_PS file-name dependencies, separate from registrations.
    persistence: Vec<PersistedSector>,
    gaps: Vec<CoverageGap>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SectorView {
    pub name: String,
    pub listed_value: bool,
    pub local_value: Option<bool>,
    /// Native gCWorld::OnRead starts true, then applies local values (missing local key=false).
    pub selected_by_world: bool,
    pub sector: Resolution,
    pub sector_enabled: Option<u8>,
    pub sector_startup_enabled: Option<bool>,
    pub sector_save_game_relevant: Option<bool>,
    pub layers: Vec<Registration>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct WorldView {
    pub world: String,
    pub world_data: String,
    pub local_world_data: Option<String>,
    pub sectors: Vec<SectorView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SelectedLayer {
    pub(crate) world: String,
    world_data: String,
    local_world_data: Option<String>,
    sector: String,
    sector_name: String,
    listed_value: bool,
    local_value: Option<bool>,
    sector_enabled: Option<u8>,
    sector_startup_enabled: Option<bool>,
    sector_save_game_relevant: Option<bool>,
    layer: Registration,
}

impl SelectedLayer {
    pub(crate) fn find(index: &Index, source: &str) -> Result<Self> {
        if !index.gaps().is_empty() {
            return Err("navigation edits require complete mounted registry coverage".into());
        }
        let mut binding = None;
        for world in index.files().filter(|node| node.kind == FileKind::World) {
            let view = index.world_view(&world.path)?;
            for sector in view.sectors.iter().filter(|sector| sector.selected_by_world) {
                for layer in &sector.layers {
                    match &layer.resolution {
                        Resolution::Ambiguous(paths) if paths.iter().any(|p| p == source) => {
                            return Err("navigation layer registration is ambiguous".into());
                        }
                        Resolution::Unique(path) if path == source => {
                            if binding.is_some() {
                                return Err("navigation layer must belong to one selected world and sector".into());
                            }
                            binding = Some(Self {
                                world: view.world.clone(),
                                world_data: view.world_data.clone(),
                                local_world_data: view.local_world_data.clone(),
                                sector: sector.sector.require()?.into(),
                                sector_name: sector.name.clone(),
                                listed_value: sector.listed_value,
                                local_value: sector.local_value,
                                sector_enabled: sector.sector_enabled,
                                sector_startup_enabled: sector.sector_startup_enabled,
                                sector_save_game_relevant: sector.sector_save_game_relevant,
                                layer: layer.clone(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }
        binding.ok_or_else(|| "navigation layer is absent from the selected worlds".into())
    }
}

pub struct RemovalAssessment<'a> {
    pub incoming: Vec<&'a Registration>,
    pub coverage_gaps: Vec<&'a CoverageGap>,
    pub missing_documents: Vec<String>,
}
impl RemovalAssessment<'_> {
    /// Only the known file-registration graph, not entity/script/resource dependencies.
    pub fn require_clear_registration_graph(&self) -> Result<()> {
        if !self.incoming.is_empty()
            || !self.coverage_gaps.is_empty()
            || !self.missing_documents.is_empty()
        {
            return Err(format!(
                "registration removal blocked: {} incoming, {} gaps, {} absent documents",
                self.incoming.len(),
                self.coverage_gaps.len(),
                self.missing_documents.len()
            ));
        }
        Ok(())
    }
}

fn project_path(path: &str) -> Result<String> {
    native_path(path).map(|p| p.to_ascii_lowercase())
}
/// Like `project_path`, but keeps the spelling: the engine compares some names
/// case-sensitively (gCWorld::GetSystemSector looks for "SysDyn" in the file base name).
fn native_path(path: &str) -> Result<String> {
    let path = vfs::normalize(path).map_err(|e| e.to_string())?;
    if !path.to_ascii_lowercase().starts_with(&format!("{PROJECTS}/")) {
        return Err("registry document must be under data/common/projects".into());
    }
    Ok(path)
}
fn kind(path: &str) -> Result<FileKind> {
    for kind in [
        FileKind::World,
        FileKind::WorldData,
        FileKind::Sector,
        FileKind::Layer,
    ] {
        if path.ends_with(kind.extension()) {
            return Ok(kind);
        }
    }
    Err("unsupported project registry document extension".into())
}
fn basename_spec(name: &str, extension: &str) -> Result<String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.chars().any(|c| c.is_control() || "/\\:".contains(c))
    {
        return Err(format!("unsupported registration basename: {name:?}"));
    }
    Ok(format!("{name}{extension}"))
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }
    /// Whole parse/readback validates the input before the builder is modified.
    pub fn add(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let spelling = vfs::normalize(path).map_err(|e| e.to_string())?;
        let path = project_path(path)?;
        if self.documents.contains_key(&path) {
            return Err(format!("duplicate registry document {path}"));
        }
        let kind = kind(&path)?;
        document::validate(&path, bytes).map_err(|e| format!("{path}: {e}"))?;
        let mut node = FileNode {
            path: path.clone(),
            kind,
            version: None,
            sector_enabled: None,
            sector_startup_enabled: None,
            sector_save_game_relevant: None,
        };
        let contents = match kind {
            FileKind::World | FileKind::Sector => {
                let file = ProjectFile::read(bytes).map_err(|e| e.to_string())?;
                node.version = file
                    .world()
                    .map(|w| w.version)
                    .or_else(|| file.sector().map(|s| s.version));
                node.sector_enabled = file.sector().and_then(|s| s.enabled);
                if file.sector().is_some() {
                    let flag = |name: &str| {
                        let found: Vec<_> = file
                            .root
                            .body
                            .as_ref()
                            .unwrap()
                            .props
                            .list
                            .iter()
                            .filter(|p| file.archive.str(p.name) == name)
                            .collect();
                        match found.as_slice() {
                            [p] if file.archive.str(p.ty) == "bool"
                                && p.value.len() == 1
                                && p.value[0] <= 1 =>
                            {
                                Some(p.value[0] != 0)
                            }
                            _ => None,
                        }
                    };
                    node.sector_startup_enabled = flag("EnabledOnStartup");
                    node.sector_save_game_relevant = flag("SaveGameRelevant");
                }
                Contents::Project(file)
            }
            FileKind::WorldData => {
                Contents::List(WorldData::read(bytes).map_err(|e| e.to_string())?)
            }
            FileKind::Layer => {
                self.persistence.insert(path.clone(), persistence::read(bytes));
                Contents::Layer
            }
        };
        self.documents.insert(
            path,
            Document {
                node,
                spelling,
                baseline: bytes.into(),
                contents,
            },
        );
        Ok(())
    }

    pub fn finish(self) -> Index {
        let mut index = Index {
            documents: self.documents,
            registrations: Vec::new(),
            persistence: Vec::new(),
            gaps: Vec::new(),
        };
        let mut edges = Vec::new();
        let mut gaps = Vec::new();
        for (path, document) in &index.documents {
            match &document.contents {
                Contents::Project(file) if file.world().is_some() => {
                    if let Some(reference) = file.world().unwrap().world_data_file {
                        let spelling = file.archive.str(reference).to_owned();
                        let resolution = index.resolve(FileKind::WorldData, &spelling);
                        if let Resolution::Unique(target) = &resolution {
                            let local = format!(
                                "{}_local.wrldatasc",
                                target.strip_suffix(".wrldatasc").unwrap()
                            );
                            edges.push(Registration {
                                source: path.clone(),
                                field: "world.local_world_data".into(),
                                kind: EdgeKind::LocalWorldData,
                                spelling: local.clone(),
                                resolution: index.resolve(FileKind::WorldData, &local),
                                listed_value: None,
                                optional: true,
                            });
                        }
                        edges.push(Registration {
                            source: path.clone(),
                            field: "world.world_data_file".into(),
                            kind: EdgeKind::WorldData,
                            spelling,
                            resolution,
                            listed_value: None,
                            optional: false,
                        });
                    } else {
                        gaps.push(CoverageGap { document: path.clone(), reason: "legacy world has no world-data reference; native Rev.2045 rejects world version <36".into() });
                    }
                }
                Contents::Project(file) => {
                    let sector = file.sector().unwrap();
                    if sector.version < 200 {
                        gaps.push(CoverageGap {
                            document: path.clone(),
                            reason: "legacy sector has no v200 layer list".into(),
                        });
                    }
                    let startup: Vec<_> = file
                        .root
                        .body
                        .as_ref()
                        .unwrap()
                        .props
                        .list
                        .iter()
                        .filter(|p| file.archive.str(p.name) == "EnabledOnStartup")
                        .collect();
                    if startup.len() > 1
                        || startup.len() == 1 && document.node.sector_startup_enabled.is_none()
                    {
                        gaps.push(CoverageGap {
                            document: path.clone(),
                            reason: "invalid/duplicate EnabledOnStartup metadata".into(),
                        });
                    }
                    for (i, reference) in sector.layers.iter().enumerate() {
                        let spelling = file.archive.str(*reference).to_owned();
                        let resolution = match basename_spec(&spelling, ".lrent") {
                            Ok(spec) => index.resolve(FileKind::Layer, &spec),
                            Err(e) => Resolution::Invalid(e),
                        };
                        edges.push(Registration {
                            source: path.clone(),
                            field: format!("sector.layers[{i}]"),
                            kind: EdgeKind::Layer,
                            spelling,
                            resolution,
                            listed_value: None,
                            optional: false,
                        });
                    }
                }
                Contents::List(list) => {
                    for (i, sector) in list.sectors().iter().enumerate() {
                        let resolution = match basename_spec(&sector.name, ".sec") {
                            Ok(spec) => index.resolve(FileKind::Sector, &spec),
                            Err(e) => Resolution::Invalid(e),
                        };
                        edges.push(Registration {
                            source: path.clone(),
                            field: format!("Sector.List[{i}]"),
                            kind: EdgeKind::Sector,
                            spelling: sector.name.clone(),
                            resolution,
                            listed_value: Some(sector.enabled),
                            optional: false,
                        });
                    }
                }
                Contents::Layer => {}
            }
        }
        for edge in &edges {
            if let Resolution::Invalid(reason) = &edge.resolution {
                gaps.push(CoverageGap {
                    document: edge.source.clone(),
                    reason: format!("{}: {reason}", edge.field),
                });
            }
            if edge.kind == EdgeKind::WorldData && !matches!(edge.resolution, Resolution::Unique(_))
            {
                gaps.push(CoverageGap {
                    document: edge.source.clone(),
                    reason:
                        "local world-data dependency cannot be derived without a unique main list"
                            .into(),
                });
            }
        }
        for (path, entries) in self.persistence {
            gaps.extend(index.add_persistence(&path, entries));
        }
        index.registrations = edges;
        index.gaps = gaps;
        index
    }
}

impl Index {
    pub fn from_vfs(vfs: &GameVfs) -> Result<Self> {
        Self::from_vfs_after(vfs, &[])
    }

    pub(crate) fn from_vfs_after(
        vfs: &GameVfs,
        changes: &[crate::document::FileChange],
    ) -> Result<Self> {
        use crate::references::{effective_after, reference_spelling};
        let mut entries: BTreeMap<_, _> = vfs
            .files(PROJECTS, "")
            .filter(|entry| kind(&entry.path.to_ascii_lowercase()).is_ok())
            .map(|entry| (entry.path.to_ascii_lowercase(), entry))
            .collect();
        let mut builder = Builder::new();
        let mut touched = BTreeSet::new();
        let prefix = format!("{PROJECTS}/");
        for change in changes {
            let Some(spelling) = reference_spelling(&vfs.root, change) else {
                continue;
            };
            let path = spelling.to_ascii_lowercase();
            if !path.starts_with(&prefix) || kind(&path).is_err() {
                continue;
            }
            if !touched.insert(path.clone()) {
                return Err(format!("transaction has multiple registry outputs for {path}"));
            }
            if let Some(bytes) = effective_after(vfs, &entries, &path, change)? {
                let entry = entries.get(&path);
                let spelling = if change.after.is_none() {
                    &vfs.revealed(entry.ok_or("removed registry source is missing")?)
                        .ok_or("revealed registry source is missing")?
                        .path
                } else {
                    entry.map_or(&spelling, |entry| &entry.path)
                };
                builder.add(spelling, &bytes)?;
            }
            entries.remove(&path);
        }
        for entry in entries.values() {
            builder.add(&entry.path, &vfs.read(entry).map_err(|error| error.to_string())?)?;
        }
        Ok(builder.finish())
    }

    /// Native spelling of a document key (the key itself when unknown).
    pub fn spelling<'a>(&'a self, path: &'a str) -> &'a str {
        self.documents.get(path).map_or(path, |d| d.spelling.as_str())
    }
    /// Spelled basename without the extension, as lists and sectors register it.
    fn stem<'a>(&'a self, path: &'a str, kind: FileKind) -> &'a str {
        let name = self.spelling(path).rsplit('/').next().unwrap();
        &name[..name.len() - kind.extension().len()]
    }
    pub fn files(&self) -> impl Iterator<Item = &FileNode> {
        self.documents.values().map(|d| &d.node)
    }

    pub(crate) fn baseline(&self, path: &str) -> Result<&[u8]> {
        self.documents
            .get(path)
            .map(|document| document.baseline.as_ref())
            .ok_or_else(|| format!("{path}: missing project baseline"))
    }

    pub fn registrations(&self) -> &[Registration] {
        &self.registrations
    }
    pub fn gaps(&self) -> &[CoverageGap] {
        &self.gaps
    }
    pub fn unresolved(&self) -> impl Iterator<Item = &Registration> {
        self.registrations.iter().filter(|e| {
            !matches!(e.resolution, Resolution::Unique(_))
                && !(e.optional && matches!(e.resolution, Resolution::Missing))
        })
    }
    /// Same explicit/full/unique-basename rules as GameVfs::find; paths ignore ASCII case.
    pub fn resolve(&self, expected: FileKind, spec: &str) -> Resolution {
        let explicit = spec.contains(['/', '\\']);
        let key = match vfs::normalize(spec) {
            Ok(key) => key.to_ascii_lowercase(),
            Err(e) => return Resolution::Invalid(e.to_string()),
        };
        let mut candidates = Vec::new();
        if explicit {
            for path in [key.clone(), format!("{PROJECTS}/{key}")] {
                if self.documents.contains_key(&path) {
                    candidates.push(path);
                    break;
                }
            }
        } else {
            candidates.extend(
                self.documents
                    .keys()
                    .filter(|p| p.rsplit('/').next() == Some(key.as_str()))
                    .cloned(),
            );
        }
        match candidates.as_slice() {
            [] => Resolution::Missing,
            [path] if self.documents[path].node.kind == expected => {
                Resolution::Unique(path.clone())
            }
            [_] => Resolution::Invalid(format!(
                "expected {expected:?}, got a different document kind"
            )),
            _ => Resolution::Ambiguous(candidates),
        }
    }
    pub fn incoming(&self, path: &str) -> Result<Vec<&Registration>> {
        let path = project_path(path)?;
        Ok(self
            .registrations
            .iter()
            .filter(|edge| edge.resolution.contains(&path))
            .collect())
    }
    pub fn verify_vfs(&self, vfs: &GameVfs) -> Result<()> {
        let entries: BTreeMap<_, _> = vfs
            .files(PROJECTS, "")
            .filter(|e| kind(&e.path.to_ascii_lowercase()).is_ok())
            .map(|e| (e.path.to_ascii_lowercase(), e))
            .collect();
        if entries.len() != self.documents.len() || entries.keys().ne(self.documents.keys()) {
            return Err("mounted project registry document set changed".into());
        }
        for (path, document) in &self.documents {
            if vfs.read(entries[path]).map_err(|e| e.to_string())? != document.baseline.as_ref() {
                return Err(format!("{path}: registry baseline changed"));
            }
        }
        Ok(())
    }
    pub fn world_view(&self, world: &str) -> Result<WorldView> {
        let spec = if world.to_ascii_lowercase().ends_with(".wrl") {
            world.to_owned()
        } else {
            format!("{world}.wrl")
        };
        let world = self.resolve(FileKind::World, &spec).require()?.to_owned();
        let edge = self
            .registrations
            .iter()
            .find(|e| e.source == world && e.kind == EdgeKind::WorldData)
            .ok_or("world has no world-data edge")?;
        let data = edge.resolution.require()?.to_owned();
        let Contents::List(list) = &self.documents[&data].contents else {
            unreachable!()
        };
        let local = self
            .registrations
            .iter()
            .find(|e| e.source == world && e.kind == EdgeKind::LocalWorldData)
            .and_then(|e| match &e.resolution {
                Resolution::Unique(path) => Some(path.clone()),
                _ => None,
            });
        let local_list = local.as_ref().map(|p| match &self.documents[p].contents {
            Contents::List(list) => list,
            _ => unreachable!(),
        });
        let mut sectors = Vec::new();
        for sector in list.sectors() {
            let edge = self
                .registrations
                .iter()
                .find(|e| e.source == data && e.spelling == sector.name)
                .unwrap();
            let target = match &edge.resolution {
                Resolution::Unique(p) => self.documents.get(p),
                _ => None,
            };
            let local_value = local_list.and_then(|list| {
                list.sectors()
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(&sector.name))
                    .map(|s| s.enabled)
            });
            sectors.push(SectorView {
                name: sector.name.clone(),
                listed_value: sector.enabled,
                local_value,
                selected_by_world: if local_list.is_some() {
                    local_value.unwrap_or(false)
                } else {
                    true
                },
                sector: edge.resolution.clone(),
                sector_enabled: target.and_then(|d| d.node.sector_enabled),
                sector_startup_enabled: target.and_then(|d| d.node.sector_startup_enabled),
                sector_save_game_relevant: target.and_then(|d| d.node.sector_save_game_relevant),
                layers: target.map_or_else(Vec::new, |d| {
                    self.registrations
                        .iter()
                        .filter(|e| e.source == d.node.path && e.kind == EdgeKind::Layer)
                        .cloned()
                        .collect()
                }),
            });
        }
        Ok(WorldView {
            world,
            world_data: data,
            local_world_data: local,
            sectors,
        })
    }
    pub fn assess_removal(&self, paths: &BTreeSet<String>) -> Result<RemovalAssessment<'_>> {
        let paths: BTreeSet<_> = paths
            .iter()
            .map(|p| project_path(p))
            .collect::<Result<_>>()?;
        Ok(RemovalAssessment {
            incoming: self
                .registrations
                .iter()
                .filter(|e| {
                    !paths.contains(&e.source) && paths.iter().any(|p| e.resolution.contains(p))
                })
                .collect(),
            coverage_gaps: self
                .gaps
                .iter()
                .filter(|g| !paths.contains(&g.document))
                .collect(),
            missing_documents: paths
                .iter()
                .filter(|p| !self.documents.contains_key(*p))
                .cloned()
                .collect(),
        })
    }
}
