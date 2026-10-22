//! Composable registration edits with one final graph/reference assessment.
use super::{persistence, *};
use crate::{lrent::Lrent, props::ClassData, references};
use std::path::PathBuf;

fn same_destination(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b
        || cfg!(windows)
            && a.to_str()
                .zip(b.to_str())
                .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn checked_destination(
    vfs: &GameVfs,
    path: &str,
    destination: &std::path::Path,
) -> document::Result<()> {
    let candidates = vfs.loose_destinations(path)?;
    if candidates.is_empty() {
        return Err("project destination has no active loose mount".into());
    }
    for candidate in candidates {
        if !same_destination(&document::resolve_path(&candidate)?, destination) {
            return Err("project destination has remapped/conflicting loose mounts".into());
        }
    }
    Ok(())
}

/// A reviewable offline edit. `save` binds it to fresh mounted registry and reference
/// snapshots before handing it to the common transaction/backup/restore API.
pub struct EditPlan {
    baseline: BTreeMap<String, Arc<[u8]>>,
    template_baseline: Option<BTreeMap<String, Arc<[u8]>>>,
    // Only identity-preserving name edits and checked deletions opt into this assessment.
    preserve_missing: bool,
    /// Explicit set_sector_persistence targets: (world, lowercase sector name).
    persistence: BTreeSet<(String, String)>,
    /// Mounted Projects.prj bound by `list_world`; its edit lives in `changes`.
    project_list: Option<Arc<[u8]>>,
    changes: BTreeMap<String, Vec<u8>>,
    /// Native spelling of registry document keys that are not all lowercase; new files are
    /// written with it, because the engine compares some file names case-sensitively.
    spellings: BTreeMap<String, String>,
    /// Removed loose overrides: the packed copy they reveal, or None when the file disappears.
    removals: BTreeMap<String, Option<Arc<[u8]>>>,
}

/// Registry-style key of the project list (`gCProject`); not a registry document.
pub const PROJECT_LIST: &str = "data/common/projects/projects.prj";

impl Index {
    pub(super) fn unique(&self, kind: FileKind, spec: &str) -> Result<String> {
        let spec = if spec.to_ascii_lowercase().ends_with(kind.extension()) {
            spec.to_owned()
        } else {
            format!("{spec}{}", kind.extension())
        };
        self.resolve(kind, &spec).require().map(str::to_owned)
    }

    pub(super) fn checked_edges(&self, source: &str) -> Result<Vec<&Registration>> {
        if self.gaps.iter().any(|g| g.document == source) {
            return Err(format!("{source}: registry coverage is incomplete"));
        }
        let edges: Vec<_> = self
            .registrations
            .iter()
            .filter(|e| e.source == source)
            .collect();
        let mut seen = BTreeSet::new();
        for edge in &edges {
            if edge.optional && edge.resolution == Resolution::Missing {
                continue;
            }
            let target = edge.resolution.require()?;
            if !seen.insert(target) {
                return Err(format!("{source}: duplicate registration of {target}"));
            }
        }
        Ok(edges)
    }

    /// `changes` keys are registry keys or, for new documents, their native spelling.
    pub(super) fn edit(&self, changes: BTreeMap<String, Vec<u8>>) -> Result<EditPlan> {
        let mut spellings: BTreeMap<_, _> = self
            .documents
            .iter()
            .filter(|(p, d)| **p != d.spelling)
            .map(|(p, d)| (p.clone(), d.spelling.clone()))
            .collect();
        let mut keyed = BTreeMap::new();
        for (path, bytes) in changes {
            let key = path.to_ascii_lowercase();
            if key != path && kind(&key).is_ok() && key.starts_with(&format!("{PROJECTS}/")) {
                if spellings.get(&key).is_some_and(|old| *old != path) {
                    return Err(format!("{path}: document exists with another spelling"));
                }
                spellings.insert(key.clone(), path);
                keyed.insert(key, bytes);
            } else {
                keyed.insert(path, bytes);
            }
        }
        let changes = keyed;
        let plan = EditPlan {
            spellings,
            template_baseline: None,
            project_list: None,
            preserve_missing: false,
            persistence: BTreeSet::new(),
            removals: BTreeMap::new(),
            baseline: self
                .documents
                .iter()
                .map(|(p, d)| (p.clone(), d.baseline.clone()))
                .collect(),
            changes,
        };
        plan.after()?;
        Ok(plan)
    }

    /// Remove one loose override; `revealed` is the packed copy the mounted VFS then serves.
    pub(super) fn removal(&self, path: &str, revealed: Option<Arc<[u8]>>) -> Result<EditPlan> {
        let mut plan = self.edit(BTreeMap::new())?;
        plan.removals.insert(path.to_owned(), revealed);
        plan.after()?;
        Ok(plan)
    }

    /// Register an existing mounted layer by its unique basename. Sector flags are preserved.
    pub fn register_layer(&self, sector: &str, layer: &str) -> Result<EditPlan> {
        self.layer_edit(sector, layer, true)
    }

    /// Remove a SEC list entry, keeping the LRENT file (including its PAK copy) intact.
    pub fn unregister_layer(&self, sector: &str, layer: &str) -> Result<EditPlan> {
        self.layer_edit(sector, layer, false)
    }

    fn layer_edit(&self, sector: &str, layer: &str, add: bool) -> Result<EditPlan> {
        let sector = self.unique(FileKind::Sector, sector)?;
        let layer = self.unique(FileKind::Layer, layer)?;
        let name = self.stem(&layer, FileKind::Layer);
        // Serialized lists cannot express a directory, even when the caller supplied one.
        if self.unique(FileKind::Layer, name)? != layer {
            return Err("layer basename resolves to a different file".into());
        }
        basename_spec(name, ".lrent")?;
        let edges = self.checked_edges(&sector)?;
        let found = edges
            .iter()
            .position(|e| e.resolution == Resolution::Unique(layer.clone()));
        if add == found.is_some() {
            return Err(if add {
                "layer is already registered"
            } else {
                "layer is not registered"
            }
            .into());
        }
        let Contents::Project(file) = &self.documents[&sector].contents else {
            unreachable!()
        };
        let mut file = file.clone();
        let new_ref = if add {
            let spelling = file
                .archive
                .strings
                .iter()
                .find(|s| s.eq_ignore_ascii_case(name))
                .cloned()
                .unwrap_or_else(|| name.to_owned());
            if file.archive.strings.len() >= 65536
                && !file.archive.strings.iter().any(|s| s == &spelling)
            {
                return Err("sector string table is full".into());
            }
            Some(file.archive.intern(&spelling))
        } else {
            None
        };
        let ClassData::Sector(data) = &mut file.root.body.as_mut().unwrap().data else {
            unreachable!()
        };
        if let Some(reference) = new_ref {
            data.layers.push(reference);
        } else {
            data.layers.remove(found.unwrap());
        }
        self.edit([(sector, file.write())].into())
    }

    /// Add an existing sector to a world's main list. A present local list requires an
    /// explicit selection value; with no local list pass None. SEC processing flags stay intact.
    pub fn register_sector(
        &self,
        world: &str,
        sector: &str,
        listed: bool,
        local: Option<bool>,
    ) -> Result<EditPlan> {
        self.sector_edit(world, sector, Some((listed, local)))
    }

    /// Remove the main and optional local entries atomically, preserving SEC/LRENT files.
    pub fn unregister_sector(&self, world: &str, sector: &str) -> Result<EditPlan> {
        self.sector_edit(world, sector, None)
    }

    fn sector_edit(
        &self,
        world: &str,
        sector: &str,
        add: Option<(bool, Option<bool>)>,
    ) -> Result<EditPlan> {
        let view = self.world_view(world)?;
        self.checked_edges(&view.world)?;
        // Shared main/local lists would implicitly edit another world's registrations.
        for path in std::iter::once(&view.world_data).chain(view.local_world_data.iter()) {
            if self.incoming(path)?.iter().any(|e| e.source != view.world) {
                return Err("world-data is shared by other worlds".into());
            }
        }
        let sector = self.unique(FileKind::Sector, sector)?;
        self.checked_edges(&sector)?;
        let name = self.stem(&sector, FileKind::Sector);
        if self.unique(FileKind::Sector, name)? != sector {
            return Err("sector basename resolves to a different file".into());
        }
        let present = view
            .sectors
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(name));
        if add.is_some() == present {
            return Err(if present {
                "sector is already registered"
            } else {
                "sector is not registered"
            }
            .into());
        }
        if let Some((_, local)) = add
            && local.is_some() != view.local_world_data.is_some()
        {
            return Err("local selection must be explicit exactly when a local list exists".into());
        }
        let mut changes = BTreeMap::new();
        for (path, is_local) in std::iter::once((&view.world_data, false))
            .chain(view.local_world_data.iter().map(|p| (p, true)))
        {
            let Contents::List(list) = &self.documents[path].contents else {
                unreachable!()
            };
            let mut list = list.clone();
            if let Some((listed, local)) = add {
                list.set_sector(name, if is_local { local.unwrap() } else { listed })
                    .map_err(|e| e.to_string())?;
            } else {
                list.remove_sector(name).map_err(|e| e.to_string())?;
            }
            if list.write() != self.documents[path].baseline.as_ref() {
                changes.insert(path.clone(), list.write());
            }
        }
        if add.is_none() {
            changes.extend(self.drop_persistence(&view.world, name)?.0);
        }
        self.edit(changes)
    }

    /// Disabled entries count; local lists select processing and cannot introduce sectors.
    fn registered_layers(&self) -> BTreeSet<String> {
        let data: BTreeSet<_> = self
            .registrations
            .iter()
            .filter(|e| e.kind == EdgeKind::WorldData)
            .filter_map(|e| e.resolution.require().ok())
            .collect();
        let sectors: BTreeSet<_> = self
            .registrations
            .iter()
            .filter(|e| data.contains(e.source.as_str()) && e.kind == EdgeKind::Sector)
            .filter_map(|e| e.resolution.require().ok())
            .collect();
        self.registrations
            .iter()
            .filter(|e| sectors.contains(e.source.as_str()) && e.kind == EdgeKind::Layer)
            .filter_map(|e| e.resolution.require().ok().map(str::to_owned))
            .collect()
    }
}

impl EditPlan {
    pub(super) fn preserve_missing(&mut self) {
        self.preserve_missing = true;
    }
    pub(super) fn allow_persistence(&mut self, world: &str, sector: &str) {
        self.persistence
            .insert((world.to_owned(), sector.to_ascii_lowercase()));
    }
    pub(super) fn bind_templates(
        &mut self,
        baseline: BTreeMap<String, Arc<[u8]>>,
        edits: BTreeMap<String, Vec<u8>>,
    ) -> Result<()> {
        let mut changes = self.changes.clone();
        changes.extend(edits);
        self.replace(changes, self.removals.clone(), Some(baseline), self.project_list.clone())
    }

    /// Add `name` to the mounted Projects.prj in this plan, so New Game can find the world.
    /// The world's `<name>.wrl` must be a unique world document of the final registry; the
    /// list file is bound to its current mounted bytes and written as a loose override.
    pub fn list_world(&mut self, vfs: &GameVfs, name: &str) -> Result<()> {
        let mounted: Arc<[u8]> = vfs
            .read(vfs.find(PROJECTS, PROJECT_LIST).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?
            .into();
        if self.project_list.as_ref().is_some_and(|b| *b != mounted) {
            return Err("mounted project list differs from the plan baseline".into());
        }
        let current = self
            .changes
            .get(PROJECT_LIST)
            .map_or(mounted.as_ref(), Vec::as_slice);
        let list = crate::project_list::ProjectList::read(current)
            .map_err(|e| e.to_string())?
            .with_world(name)?;
        let mut changes = self.changes.clone();
        changes.insert(PROJECT_LIST.to_owned(), list.write());
        let templates = self.template_baseline.clone();
        self.replace(changes, self.removals.clone(), templates, Some(mounted))
    }

    fn side_baseline(&self, path: &str) -> Option<&Arc<[u8]>> {
        if path == PROJECT_LIST {
            return self.project_list.as_ref();
        }
        self.template_baseline.as_ref().and_then(|b| b.get(path))
    }

    /// Final reference graph for planning subsequent edits; the original mounted
    /// reference snapshot is still required at save.
    pub fn preview_references(&self, refs: &references::Index) -> Result<references::Index> {
        let before = self.index(false)?;
        for (path, doc) in &before.documents {
            if doc.node.kind == FileKind::Layer {
                refs.verify_layer(
                    path,
                    &Lrent::read(&doc.baseline).map_err(|e| e.to_string())?,
                )?;
            }
        }
        self.verify_templates(refs)?;
        refs.with_document_edits(&self.effective(), &self.deleted())
    }

    /// Written documents plus packed copies revealed by removed overrides.
    fn effective(&self) -> BTreeMap<String, Vec<u8>> {
        let mut out = self.changes.clone();
        for (path, revealed) in &self.removals {
            if let Some(bytes) = revealed {
                out.insert(path.clone(), bytes.to_vec());
            }
        }
        out
    }
    fn deleted(&self) -> BTreeSet<String> {
        self.removals
            .iter()
            .filter(|(_, r)| r.is_none())
            .map(|(p, _)| p.clone())
            .collect()
    }
    fn touches(&self, path: &str) -> bool {
        self.changes.contains_key(path) || self.removals.contains_key(path)
    }

    fn verify_templates(&self, refs: &references::Index) -> Result<()> {
        if self
            .template_baseline
            .as_ref()
            .is_some_and(|b| *b != refs.template_baselines())
        {
            return Err("template reference snapshot differs from the plan baseline".into());
        }
        Ok(())
    }

    pub fn changes(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.changes
    }
    /// Removed loose overrides; true when removal reveals a packed copy.
    pub fn removals(&self) -> impl Iterator<Item = (&str, bool)> {
        self.removals.iter().map(|(p, r)| (p.as_str(), r.is_some()))
    }

    /// Final virtual registry, without touching the mounted game. Use it to plan a
    /// subsequent operation against the result of this one, then combine using `then`.
    pub fn preview(&self) -> Result<Index> {
        self.after()
    }

    pub(super) fn preview_baseline(&self) -> Result<Index> {
        self.index(false)
    }

    pub(super) fn original_bytes(&self, path: &str) -> Option<&[u8]> {
        self.baseline
            .get(path)
            .or_else(|| self.side_baseline(path))
            .map(AsRef::as_ref)
    }

    pub(super) fn final_bytes(&self, path: &str) -> Option<&[u8]> {
        match self.removals.get(path) {
            Some(revealed) => revealed.as_deref(),
            None => self.changes.get(path).map(Vec::as_slice)
                .or_else(|| self.original_bytes(path)),
        }
    }

    /// Combine independent edits of the exact same read snapshot. Conflicting outputs
    /// refuse atomically; use preview/then for sequential edits of the same document.
    pub fn merge(&mut self, other: Self) -> Result<()> {
        let preserve_missing = self.preserve_missing && other.preserve_missing;
        if self.baseline != other.baseline {
            return Err("registry plans have different baselines".into());
        }
        if let (Some(a), Some(b)) = (&self.template_baseline, &other.template_baseline)
            && a != b
        {
            return Err("registry plans have different template baselines".into());
        }
        let templates = self.template_baseline.clone().or(other.template_baseline);
        if let (Some(a), Some(b)) = (&self.project_list, &other.project_list)
            && a != b
        {
            return Err("registry plans have different project list baselines".into());
        }
        let project_list = self.project_list.clone().or(other.project_list);
        let mut changes = self.changes.clone();
        for (path, bytes) in other.changes {
            if changes.get(&path).is_some_and(|old| *old != bytes) {
                return Err(format!("conflicting registry output {path}"));
            }
            changes.insert(path, bytes);
        }
        let mut removals = self.removals.clone();
        for (path, revealed) in other.removals {
            if removals.get(&path).is_some_and(|old| *old != revealed) {
                return Err(format!("conflicting registry removal {path}"));
            }
            removals.insert(path, revealed);
        }
        if removals.keys().any(|p| changes.contains_key(p)) {
            return Err("registry plans both write and remove one document".into());
        }
        self.add_spellings(other.spellings)?;
        self.replace(changes, removals, templates, project_list)?;
        self.preserve_missing = preserve_missing;
        self.persistence.extend(other.persistence);
        Ok(())
    }

    /// Append an edit planned on this plan's preview. Dependency assessment happens only
    /// for the combined result at save, so an intermediate detach need not be installed.
    pub fn then(&mut self, next: Self) -> Result<()> {
        let preserve_missing = self.preserve_missing && next.preserve_missing;
        let final_snapshot: BTreeMap<_, _> = self
            .preview()?
            .documents
            .into_iter()
            .map(|(p, d)| (p, d.baseline))
            .collect();
        if final_snapshot != next.baseline {
            return Err("next registry plan is not based on this preview".into());
        }
        if let (Some(old), Some(new)) = (&self.template_baseline, &next.template_baseline) {
            let mut expected = old.clone();
            for (path, bytes) in self.changes.iter().filter(|(p, _)| p.ends_with(".tple")) {
                expected.insert(path.clone(), Arc::from(bytes.as_slice()));
            }
            if expected != *new {
                return Err("next template plan is not based on this preview".into());
            }
        }
        let templates = self.template_baseline.clone().or(next.template_baseline);
        // The next plan must see this plan's list output, like a later template edit.
        if let Some(new) = &next.project_list {
            let expected = self
                .changes
                .get(PROJECT_LIST)
                .map(Vec::as_slice)
                .or(self.project_list.as_deref());
            if expected.is_some_and(|e| e != new.as_ref()) {
                return Err("next project list plan is not based on this preview".into());
            }
        }
        let project_list = self.project_list.clone().or(next.project_list);
        let mut changes = self.changes.clone();
        let mut removals = self.removals.clone();
        for (path, bytes) in next.changes {
            // Writing over a revealed packed copy is an ordinary replacement of the override.
            if let Some(revealed) = removals.remove(&path)
                && revealed.is_none()
            {
                return Err(format!("{path}: deleted document cannot be written again"));
            }
            changes.insert(path, bytes);
        }
        for (path, revealed) in next.removals {
            if !self.baseline.contains_key(&path) {
                return Err(format!("{path}: only mounted overrides can be removed"));
            }
            changes.remove(&path);
            removals.insert(path, revealed);
        }
        self.add_spellings(next.spellings)?;
        self.replace(changes, removals, templates, project_list)?;
        self.preserve_missing = preserve_missing;
        self.persistence.extend(next.persistence);
        Ok(())
    }

    fn add_spellings(&mut self, other: BTreeMap<String, String>) -> Result<()> {
        for (key, spelling) in other {
            if self.spellings.get(&key).is_some_and(|old| *old != spelling) {
                return Err(format!("{spelling}: registry plans spell one document differently"));
            }
            self.spellings.insert(key, spelling);
        }
        Ok(())
    }

    fn replace(
        &mut self,
        mut changes: BTreeMap<String, Vec<u8>>,
        removals: BTreeMap<String, Option<Arc<[u8]>>>,
        templates: Option<BTreeMap<String, Arc<[u8]>>>,
        project_list: Option<Arc<[u8]>>,
    ) -> Result<()> {
        changes.retain(|p, bytes| {
            self.baseline
                .get(p)
                .or_else(|| templates.as_ref().and_then(|t| t.get(p)))
                .or_else(|| project_list.as_ref().filter(|_| p == PROJECT_LIST))
                .is_none_or(|old| old.as_ref() != bytes)
        });
        let candidate = Self {
            baseline: self.baseline.clone(),
            template_baseline: templates,
            project_list,
            preserve_missing: self.preserve_missing,
            persistence: self.persistence.clone(),
            changes,
            spellings: self.spellings.clone(),
            removals,
        };
        candidate.after()?;
        *self = candidate;
        Ok(())
    }

    pub(super) fn spelling<'a>(&'a self, path: &'a str) -> &'a str {
        self.spellings.get(path).map_or(path, String::as_str)
    }

    fn index(&self, edited: bool) -> Result<Index> {
        let mut builder = Builder::new();
        for (path, baseline) in &self.baseline {
            let bytes = match (edited, self.removals.get(path)) {
                (false, _) => baseline,
                (true, Some(None)) => continue,
                (true, Some(Some(revealed))) => revealed,
                (true, None) => self.changes.get(path).map(Vec::as_slice).unwrap_or(baseline),
            };
            builder.add(self.spelling(path), bytes)?;
        }
        if edited {
            for (path, bytes) in &self.changes {
                if !self.baseline.contains_key(path) && !path.ends_with(".tple") && path != PROJECT_LIST {
                    builder.add(self.spelling(path), bytes)?;
                }
            }
        }
        Ok(builder.finish())
    }

    fn after(&self) -> Result<Index> {
        let index = self.index(true)?;
        let before = self.index(false)?;
        if self
            .changes
            .keys()
            .any(|path| !self.baseline.contains_key(path))
        {
            for old in before
                .registrations
                .iter()
                .filter(|e| !self.changes.contains_key(&e.source))
            {
                if !index.registrations.iter().any(|e| {
                    e.source == old.source
                        && e.field == old.field
                        && e.spelling == old.spelling
                        && e.resolution == old.resolution
                }) {
                    return Err("new project file would capture an existing registration".into());
                }
            }
        }
        for path in self.removals.keys() {
            if !self.baseline.contains_key(path) {
                return Err(format!("{path}: only mounted overrides can be removed"));
            }
        }
        if !self.deleted().is_empty() {
            // A file that disappears must not change how any untouched document resolves,
            // including a former ambiguity that would silently become unique.
            for edge in &index.registrations {
                if self.touches(&edge.source) {
                    continue;
                }
                let old = before
                    .registrations
                    .iter()
                    .find(|o| o.source == edge.source && o.field == edge.field);
                if old.map(|o| &o.resolution) != Some(&edge.resolution) {
                    return Err(format!(
                        "deleting a project file changes registration {} {}",
                        edge.source, edge.field
                    ));
                }
            }
        }
        // Revealed packed copies are checked like written documents.
        for (path, bytes) in &self.effective() {
            if path.ends_with(".tple") {
                if !self
                    .template_baseline
                    .as_ref()
                    .is_some_and(|b| b.contains_key(path))
                {
                    return Err("template edits require an existing bound template baseline".into());
                }
                crate::tple::Tple::read(bytes).map_err(|e| e.to_string())?;
                continue;
            }
            if path == PROJECT_LIST {
                let read = |b: &[u8]| {
                    crate::project_list::ProjectList::read(b).map_err(|e| e.to_string())
                };
                let old = read(self.project_list.as_deref().ok_or(
                    "project list edits require a bound mounted baseline",
                )?)?;
                // Native import resolves `<name>.wrl` by file name; a newly listed name must
                // reach exactly one world document of the final registry.
                for name in read(bytes)?.world_names() {
                    if !name.is_empty() && !old.lists(name) {
                        index
                            .resolve(FileKind::World, &format!("{name}.wrl"))
                            .require()?;
                    }
                }
                continue;
            }
            if matches!(index.documents[path].contents, Contents::List(_)) {
                // Existing unrelated missing stock entries remain byte-for-byte. A newly
                // introduced edge must resolve uniquely; text parsing rejects duplicates.
                for edge in index.registrations.iter().filter(|e| e.source == *path) {
                    if !before.registrations.iter().any(|old| {
                        old.source == *path
                            && old.spelling == edge.spelling
                            && old.resolution == edge.resolution
                    }) {
                        edge.resolution.require()?;
                    }
                }
            } else {
                index.checked_edges(path)?;
            }
        }
        Ok(index)
    }

    /// Validated offline authoring; no promise about scripts or existing saved state.
    /// For an explicit preservation scope use save_with_policy. No writes occur here;
    /// review files(), then apply(). Use an isolated game-shaped tree for staging.
    pub fn save(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
    ) -> document::Result<document::Plan> {
        let fresh = GameVfs::open(&vfs.root)?;
        if fresh.no_physical {
            return Err("NoPhysical=true: registration overrides would be ignored".into());
        }
        let before = self.index(false)?;
        before.verify_vfs(&fresh)?;
        refs.verify_registry_scope(&fresh)?;
        self.verify_templates(refs)?;
        for (path, doc) in &before.documents {
            if doc.node.kind == FileKind::Layer {
                refs.verify_layer(path, &Lrent::read(&doc.baseline)?)?;
            }
        }
        let after = self.after()?;
        persistence::verify(
            &before.persistence_state(),
            &after.persistence_state(),
            &self.persistence,
        )?;
        let effective = self.effective();
        let deleted_files = self.deleted();
        let updated_refs = if effective
            .keys()
            .chain(&deleted_files)
            .any(|p| p.ends_with(".lrent") || p.ends_with(".tple"))
        {
            Some(refs.with_document_edits(&effective, &deleted_files)?)
        } else {
            None
        };
        let final_refs = updated_refs.as_ref().unwrap_or(refs);
        let mut deleted = BTreeSet::new();
        if updated_refs.is_some() {
            // Compare identity multiplicities, not entity indices (which are renumbered).
            // This also catches deleting one occurrence of a previously duplicate GUID.
            let count = |resolution: references::Resolution<'_>| match resolution {
                references::Resolution::Missing => 0,
                references::Resolution::Unique(_) => 1,
                references::Resolution::Ambiguous(nodes) => nodes.len(),
            };
            deleted = refs
                .nodes()
                .filter(|n| count(final_refs.resolve(n.key)) < count(refs.resolve(n.key)))
                .map(|n| n.key)
                .collect();
            if !deleted.is_empty() {
                if !before.gaps.is_empty() {
                    return Err("entity deletion requires complete registration coverage".into());
                }
                refs.assess_deleted(&deleted, final_refs)
                    .require_clear_guid_graph()?;
            }
            let mut relocations = BTreeSet::new();
            for old in refs.nodes() {
                if let references::Resolution::Unique(new) = final_refs.resolve(old.key)
                    && new.document != old.document
                    && relocations.insert((old.document.clone(), new.document.clone()))
                {
                    // Whole-layer rename already has its registration/removal policy.
                    // Entity transfer retains the original DRE in its original document.
                    let root = Lrent::read(&before.documents[&old.document].baseline)?
                        .entities()
                        .first()
                        .map(|e| e.id.guid);
                    if root.is_some_and(|guid| {
                        matches!(final_refs.resolve(references::Key {
                        namespace: references::Namespace::Entity, guid,
                    }), references::Resolution::Unique(root) if root.document == new.document)
                    }) {
                        continue;
                    }
                    let worlds = before.entity_worlds(&old.document)?;
                    if worlds.is_empty() || worlds != after.entity_worlds(&new.document)? {
                        return Err(
                            "entity relocation must preserve a nonempty registered world set"
                                .into(),
                        );
                    }
                }
            }
            if refs.verify_name_edits(final_refs, &effective.keys().cloned().collect())?
                && !before.gaps.is_empty()
            {
                return Err("entity rename requires complete registration coverage".into());
            }
        }
        let before_layers = before.registered_layers();
        let after_layers = after.registered_layers();
        let mut added = after_layers
            .difference(&before_layers)
            .cloned()
            .collect::<BTreeSet<_>>();
        let mut removed = before_layers
            .difference(&after_layers)
            .cloned()
            .collect::<BTreeSet<_>>();
        for edge in &after.registrations {
            if edge.kind == EdgeKind::Layer
                && self.touches(&edge.source)
                && !before
                    .registrations
                    .iter()
                    .any(|old| old.source == edge.source && old.resolution == edge.resolution)
            {
                added.insert(edge.resolution.require()?.to_owned());
            }
        }
        let reviewed_layers: BTreeSet<_> = added
            .iter()
            .cloned()
            .chain(
                effective
                    .keys()
                    .filter(|p| p.ends_with(".lrent") || p.ends_with(".tple"))
                    .cloned(),
            )
            .collect();
        // Attaching existing files never changes identities. Refuse incomplete/ambiguous
        // dependencies in newly introduced layers rather than choosing a runtime instance.
        for node in final_refs
            .nodes()
            .filter(|n| reviewed_layers.contains(&n.document))
        {
            final_refs.require(node.key)?;
        }
        for reference in final_refs
            .references()
            .iter()
            .filter(|r| reviewed_layers.contains(&r.source.document))
        {
            if (self.preserve_missing && !added.contains(&reference.source.document)
                || references::Index::runtime_tolerates_missing(reference))
                && refs.retains_missing_reference(final_refs, reference)
            {
                continue;
            }
            // A revealed packed copy may bring owners the override lacked (OpenSpec 3.2). Their
            // runtime-tolerated navigation targets are accepted when the target was already
            // missing before this plan, so the plan itself never removes one.
            if matches!(self.removals.get(&reference.source.document), Some(Some(_)))
                && references::Index::runtime_tolerates_missing(reference)
                && matches!(refs.resolve(reference.target), references::Resolution::Missing)
                && matches!(final_refs.resolve(reference.target), references::Resolution::Missing)
            {
                continue;
            }
            final_refs.require(reference.target)?;
        }
        for reference in final_refs
            .name_references()
            .iter()
            .filter(|r| reviewed_layers.contains(&r.source.document))
        {
            // verify_name_edits already matched every retained site by owner and field,
            // including exact candidate records for an existing ambiguity.
            if self.preserve_missing && !added.contains(&reference.source.document) {
                continue;
            }
            if !matches!(
                final_refs.resolve_name(&reference.name),
                references::Resolution::Unique(_)
            ) {
                return Err("registration has a missing/ambiguous entity-name dependency".into());
            }
        }
        if final_refs
            .gaps()
            .iter()
            .any(|g| reviewed_layers.contains(&g.source.document))
        {
            return Err("registration dependency coverage is incomplete".into());
        }
        // Protect explicitly detached layers even in a currently unregistered sector.
        for edge in &before.registrations {
            if edge.kind == EdgeKind::Layer
                && self.touches(&edge.source)
                && let Resolution::Unique(layer) = &edge.resolution
                && after.incoming(layer)?.is_empty()
            {
                removed.insert(layer.clone());
            }
        }
        if !removed.is_empty() {
            if !before.gaps.is_empty() {
                return Err("unregistration blocked by incomplete registry coverage".into());
            }
            let targets: BTreeSet<_> = refs
                .nodes()
                .filter(|n| removed.contains(&n.document))
                .filter(|n| !deleted.contains(&n.key))
                .filter(|n| match final_refs.resolve(n.key) {
                    references::Resolution::Unique(final_node) => {
                        if before_layers.contains(&n.document) {
                            !after_layers.contains(&final_node.document)
                        } else {
                            after
                                .incoming(&final_node.document)
                                .map_or(true, |incoming| incoming.is_empty())
                        }
                    }
                    _ => true,
                })
                .map(|n| n.key)
                .collect();
            // Empty layers have no identities to reference. Nonempty layers use the strict
            // existing GUID/name assessment, including unknown coverage and ambiguities.
            let nonempty = removed.iter().any(|p| {
                !Lrent::read(&before.documents[p].baseline)
                    .unwrap()
                    .entities()
                    .is_empty()
            });
            if nonempty && !targets.is_empty() {
                final_refs
                    .assess_removal(&targets)
                    .require_clear_guid_graph()?;
            }
        }
        let mut result: Option<document::Plan> = None;
        let mut expected = BTreeMap::new();
        for (path, bytes) in &self.changes {
            let baseline = self.baseline.get(path).or_else(|| self.side_baseline(path));
            let scope = if path.ends_with(".tple") {
                "data/common/templates"
            } else {
                PROJECTS
            };
            // Keep the VFS entry's spelling for absent loose paths. A lowercased registry
            // key and the PAK's mixed-case path denote the same file on Windows.
            let dest = document::resolve_path(&if baseline.is_some() {
                fresh.find(scope, path)?.loose.clone()
            } else {
                fresh.root.join(self.spelling(path))
            })?;
            checked_destination(&fresh, path, &dest)?;
            let plan = if let Some(baseline) = baseline {
                let entry = fresh.find(scope, path)?;
                if document::resolve_path(&entry.loose)? != dest {
                    return Err("remapped project destinations require explicit staging".into());
                }
                document::Target::mounted(&fresh, entry, baseline)?.plan_from(
                    baseline,
                    bytes.clone(),
                    None,
                )?
            } else {
                match fresh.find(PROJECTS, path) {
                    Err(crate::vfs::VfsError::NotFound(_)) => {}
                    _ => return Err("new registry path already exists in mounted VFS".into()),
                }
                document::Plan::write(&fresh.root, &dest, None, bytes.clone(), true)?
            };
            expected.insert(dest, bytes.clone());
            if let Some(result) = &mut result {
                result.merge(plan)?;
            } else {
                result = Some(plan);
            }
        }
        let mut removed = BTreeMap::new();
        for (path, revealed) in &self.removals {
            let entry = fresh.find(PROJECTS, path)?;
            let dest = document::resolve_path(&entry.loose)?;
            if !matches!(&entry.source, crate::vfs::Source::Loose(p) if document::resolve_path(p)? == dest)
            {
                return Err("removed project override is not a mounted loose file".into());
            }
            checked_destination(&fresh, path, &dest)?;
            let actual = fresh.revealed(entry).map(|e| fresh.read(e)).transpose()?;
            if actual.as_deref() != revealed.as_deref() {
                return Err("packed copy behind a removed override changed".into());
            }
            let plan = document::Plan::remove_override(&fresh.root, &dest)?;
            removed.insert(dest, revealed.clone());
            if let Some(result) = &mut result {
                result.merge(plan)?;
            } else {
                result = Some(plan);
            }
        }
        let mut result = result.ok_or("registration edit has no changes")?;
        result.guard_references(refs.save_guard(&BTreeSet::new())?)?;
        result.guard_registry(SaveGuard {
            root: document::resolve_path(&fresh.root)?,
            baseline: self.baseline.clone(),
            expected,
            removed,
            mountlist: std::fs::read(fresh.root.join("bin/mountlist_packed.ini"))?,
            project_list: self
                .project_list
                .clone()
                .filter(|_| self.changes.contains_key(PROJECT_LIST)),
        })?;
        Ok(result)
    }
}

pub(crate) struct SaveGuard {
    pub root: PathBuf,
    baseline: BTreeMap<String, Arc<[u8]>>,
    expected: BTreeMap<PathBuf, Vec<u8>>,
    /// Removed overrides and the packed copy each must reveal.
    removed: BTreeMap<PathBuf, Option<Arc<[u8]>>>,
    mountlist: Vec<u8>,
    /// Mounted Projects.prj bytes the written list was planned from.
    project_list: Option<Arc<[u8]>>,
}
impl SaveGuard {
    pub(crate) fn validate(&self, changes: &[document::FileChange]) -> Result<()> {
        let fresh = GameVfs::open(&self.root).map_err(|e| e.to_string())?;
        if std::fs::read(self.root.join("bin/mountlist_packed.ini")).map_err(|e| e.to_string())?
            != self.mountlist
        {
            return Err("registration mount configuration changed".into());
        }
        let snapshot = EditPlan {
            baseline: self.baseline.clone(),
            template_baseline: None,
            project_list: None,
            preserve_missing: false,
            persistence: BTreeSet::new(),
            changes: BTreeMap::new(),
            spellings: BTreeMap::new(),
            removals: BTreeMap::new(),
        };
        snapshot.index(false)?.verify_vfs(&fresh)?;
        if let Some(list) = &self.project_list {
            let entry = fresh.find(PROJECTS, PROJECT_LIST).map_err(|e| e.to_string())?;
            if fresh.read(entry).map_err(|e| e.to_string())?.as_slice() != list.as_ref() {
                return Err("project list changed after planning".into());
            }
        }
        if fresh.no_physical {
            return Err("NoPhysical=true: registration overrides would be ignored".into());
        }
        for (path, revealed) in &self.removed {
            let virtual_path = path
                .strip_prefix(&self.root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            checked_destination(&fresh, &virtual_path, path).map_err(|e| e.to_string())?;
            let entry = fresh.find(PROJECTS, &virtual_path).map_err(|e| e.to_string())?;
            if !matches!(entry.source, crate::vfs::Source::Loose(_))
                || document::resolve_path(&entry.loose).map_err(|e| e.to_string())? != *path
            {
                return Err("removed override mount changed".into());
            }
            let actual = fresh
                .revealed(entry)
                .map(|e| fresh.read(e))
                .transpose()
                .map_err(|e| e.to_string())?;
            if actual.as_deref() != revealed.as_deref() {
                return Err("packed copy behind a removed override changed".into());
            }
        }
        for path in self.expected.keys() {
            let virtual_path = path
                .strip_prefix(&self.root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            checked_destination(&fresh, &virtual_path, path).map_err(|e| e.to_string())?;
            let is_template = virtual_path.to_ascii_lowercase().ends_with(".tple");
            let lower = virtual_path.to_ascii_lowercase();
            if is_template
                || self.baseline.contains_key(&lower)
                || (lower == PROJECT_LIST && self.project_list.is_some())
            {
                let mounted = fresh
                    .find(
                        if is_template {
                            "data/common/templates"
                        } else {
                            PROJECTS
                        },
                        &virtual_path,
                    )
                    .map_err(|e| e.to_string())?;
                if document::resolve_path(&mounted.loose).map_err(|e| e.to_string())? != *path {
                    return Err("registration destination mount changed".into());
                }
            } else if !matches!(
                fresh.find(PROJECTS, &virtual_path),
                Err(crate::vfs::VfsError::NotFound(_))
            ) {
                return Err("new registry destination appeared before save".into());
            }
        }
        for change in changes {
            if let Some(expected) = self.expected.get(&change.path) {
                if change.after.as_ref() != Some(expected) {
                    return Err("registration output changed after planning".into());
                }
            } else if self.removed.contains_key(&change.path) {
                if change.after.is_some() {
                    return Err("registration removal changed after planning".into());
                }
            } else {
                let name = change.path.to_string_lossy().to_ascii_lowercase();
                if [".wrl", ".wrldatasc", ".sec", ".lrent", ".tple"]
                    .iter()
                    .any(|ext| name.ends_with(ext))
                {
                    return Err(
                        "additional project/reference edits require a combined registry assessment"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
}
