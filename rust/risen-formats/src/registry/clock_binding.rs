//! Mounted registry preconditions and final world/source binding for initial Clock-time edits.
use super::*;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClockBinding {
    world: String,
    world_data: String,
    local: Option<String>,
    sector: String,
    selected: bool,
    listed: bool,
    local_value: Option<bool>,
    enabled: Option<u8>,
    startup: Option<bool>,
    layer_edge: Registration,
    system_sector: bool,
}

#[derive(Clone)]
pub(crate) struct ClockRegistry {
    baseline: BTreeMap<String, Arc<[u8]>>,
    root: PathBuf,
    mountlist: Vec<u8>,
    bindings: BTreeMap<String, Vec<ClockBinding>>,
    spellings: BTreeMap<String, String>,
}
impl std::fmt::Debug for ClockRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClockRegistry")
            .field("root", &self.root)
            .field("documents", &self.baseline.len())
            .finish()
    }
}

fn bindings(index: &Index) -> Result<BTreeMap<String, Vec<ClockBinding>>> {
    if !index.gaps().is_empty() {
        return Err("Clock world registry coverage is incomplete".into());
    }
    let mut result: BTreeMap<String, Vec<ClockBinding>> = BTreeMap::new();
    for world in index.files().filter(|n| n.kind == FileKind::World) {
        let view = index.world_view(&world.path)?;
        let system_sectors: Vec<_> = view
            .sectors
            .iter()
            .filter_map(|s| match &s.sector {
                Resolution::Unique(p)
                    if index
                        .spelling(p)
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .contains("SysDyn") =>
                {
                    Some(p)
                }
                _ => None,
            })
            .collect();
        for s in &view.sectors {
            // Native GetSystemSector matches SysDyn case-sensitively (creation.rs).
            // Keep all registrations in the map: duplicates/shared sources must refuse.
            let sector = match &s.sector {
                Resolution::Unique(p) => p,
                _ => continue,
            };
            for edge in &s.layers {
                let source = match &edge.resolution {
                    Resolution::Unique(p) => p,
                    _ => continue,
                };
                result
                    .entry(source.clone())
                    .or_default()
                    .push(ClockBinding {
                        world: view.world.clone(),
                        world_data: view.world_data.clone(),
                        local: view.local_world_data.clone(),
                        sector: sector.clone(),
                        selected: s.selected_by_world,
                        listed: s.listed_value,
                        local_value: s.local_value,
                        enabled: s.sector_enabled,
                        startup: s.sector_startup_enabled,
                        layer_edge: edge.clone(),
                        system_sector: system_sectors.len() == 1 && system_sectors[0] == sector,
                    });
            }
        }
    }
    Ok(result)
}
fn checked_binding(
    all: &BTreeMap<String, Vec<ClockBinding>>,
    source: &str,
) -> Result<ClockBinding> {
    let candidates = all
        .get(source)
        .ok_or("Clock source layer is not registered in a world")?;
    let [binding] = candidates.as_slice() else {
        return Err("Clock source layer world binding is ambiguous/shared".into());
    };
    if !binding.selected || !binding.system_sector {
        return Err("Clock owner needs a selected SysDyn system sector".into());
    }
    Ok(binding.clone())
}
impl ClockRegistry {
    pub(crate) fn load(vfs: &GameVfs) -> Result<Self> {
        let index = Index::from_vfs(vfs)?;
        Ok(Self {
            baseline: index
                .documents
                .iter()
                .map(|(p, d)| (p.clone(), d.baseline.clone()))
                .collect(),
            root: vfs.root.clone(),
            mountlist: std::fs::read(vfs.root.join("bin/mountlist_packed.ini"))
                .map_err(|e| e.to_string())?,
            bindings: bindings(&index)?,
            spellings: index
                .documents
                .iter()
                .map(|(p, d)| (p.clone(), d.spelling.clone()))
                .collect(),
        })
    }
    pub(crate) fn binding(
        &self,
        source: &str,
        refs: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<ClockBinding> {
        let binding = checked_binding(&self.bindings, source)?;
        check_owner(&self.bindings, refs, source, &binding, key)?;
        Ok(binding)
    }
    fn index(
        &self,
        documents: &BTreeMap<String, Arc<[u8]>>,
        spellings: &BTreeMap<String, String>,
    ) -> Result<Index> {
        let mut builder = Builder::new();
        for (path, bytes) in documents {
            builder.add(spellings.get(path).unwrap_or(path), bytes)?;
        }
        Ok(builder.finish())
    }
    pub(crate) fn validate(
        &self,
        changes: &[document::FileChange],
        source: &str,
        expected: &ClockBinding,
        refs: &crate::references::Index,
        key: crate::references::Key,
    ) -> Result<()> {
        let vfs = GameVfs::open(&self.root).map_err(|e| e.to_string())?;
        if std::fs::read(self.root.join("bin/mountlist_packed.ini")).map_err(|e| e.to_string())?
            != self.mountlist
        {
            return Err("Clock registry mount configuration changed".into());
        }
        self.index(&self.baseline, &self.spellings)?
            .verify_vfs(&vfs)?;
        let entries: BTreeMap<_, _> = vfs
            .files(PROJECTS, "")
            .filter(|e| kind(&e.path.to_ascii_lowercase()).is_ok())
            .map(|e| (e.path.to_ascii_lowercase(), e))
            .collect();
        for path in [source, &expected.sector] {
            if entries[path].path != self.spellings[path] {
                return Err("Clock system source/sector spelling changed".into());
            }
        }
        let mut final_documents = self.baseline.clone();
        let mut final_spellings = self.spellings.clone();
        let mut touched = BTreeSet::new();
        for change in changes {
            let Some(path) = crate::references::reference_document(&self.root, change) else {
                continue;
            };
            if !path.starts_with(&format!("{PROJECTS}/")) || kind(&path).is_err() {
                continue;
            }
            if !touched.insert(path.clone()) {
                return Err("Clock transaction has duplicate registry source outputs".into());
            }
            match crate::references::effective_after(&vfs, &entries, &path, change)? {
                Some(bytes) => {
                    if change.after.is_none() {
                        let revealed = entries
                            .get(&path)
                            .and_then(|entry| vfs.revealed(entry))
                            .ok_or("Clock revealed registry source spelling is missing")?;
                        final_spellings.insert(path.clone(), revealed.path.clone());
                    } else if !final_spellings.contains_key(&path) {
                        let spelling = crate::references::reference_spelling(&self.root, change)
                            .ok_or("Clock registry source spelling is missing")?;
                        final_spellings.insert(path.clone(), spelling);
                    }
                    final_documents.insert(path, Arc::from(bytes));
                }
                None => {
                    final_documents.remove(&path);
                    final_spellings.remove(&path);
                }
            }
        }
        let final_index = self.index(&final_documents, &final_spellings)?;
        let all = bindings(&final_index)?;
        let actual = checked_binding(&all, source)?;
        if &actual != expected {
            return Err("Clock final world/source binding changed".into());
        }
        check_owner(&all, refs, source, &actual, key)?;
        Ok(())
    }
}

fn check_owner(
    all: &BTreeMap<String, Vec<ClockBinding>>,
    refs: &crate::references::Index,
    source: &str,
    binding: &ClockBinding,
    key: crate::references::Key,
) -> Result<()> {
    let owners: Vec<_> = refs
        .nodes()
        .filter(|n| n.name == "World_MCP")
        .filter(|n| {
            all.get(&n.document.to_ascii_lowercase())
                .is_some_and(|bs| bs.iter().any(|b| b.world == binding.world && b.selected))
        })
        .collect();
    if owners.len() != 1 || owners[0].key != key || !owners[0].document.eq_ignore_ascii_case(source)
    {
        return Err("Clock requires a unique World_MCP in its world".into());
    }
    Ok(())
}
