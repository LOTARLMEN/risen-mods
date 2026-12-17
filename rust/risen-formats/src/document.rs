//! Validated document saves shared by the CLI and future editor.
//! A plan owns the read baseline; applying it refuses stale targets and keeps before/after snapshots.
use crate::{
    lrent::Lrent,
    project::{self, Scope},
    tab::Tab,
    tple::Tple,
    vfs::{GameVfs, Source, VfsEntry},
    world::ProjectFile,
    wrldatasc::WorldData,
};
use std::path::{Component, Path, PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Debug)]
pub struct FileChange {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    /// None removes a loose override, revealing a PAK copy if present; it does not hide a PAK asset.
    pub after: Option<Vec<u8>>,
    create_only: bool,
    /// Staged property-set output assessed as its opened source in the reference graph.
    pub(crate) reference_document: Option<String>,
}

#[derive(Debug)]
pub struct SaveReport {
    /// None when the requested bytes already equal the captured baseline.
    pub backup: Option<PathBuf>,
    pub files: Vec<FileChange>,
}

pub struct Plan {
    root: PathBuf,
    scope: Scope,
    files: Vec<FileChange>,
    reference_guards: Vec<crate::references::SaveGuard>,
    registry_guards: Vec<crate::registry::SaveGuard>,
    mesh_guards: Vec<crate::bounds::mesh_lod::Guard>,
}

/// An opened document's default target and its original loose-file baseline.
pub struct Target {
    game: PathBuf,
    path: PathBuf,
    before: Option<Vec<u8>>,
    writable: bool,
    mounted: bool,
    opened: Vec<u8>,
}

impl Target {
    pub fn mounted(vfs: &GameVfs, entry: &VfsEntry, bytes: &[u8]) -> Result<Self> {
        let before = if matches!(entry.source, Source::Loose(_)) {
            Some(bytes.to_vec())
        } else {
            None
        };
        Ok(Self {
            game: vfs.root.clone(),
            path: entry.loose.clone(),
            before,
            writable: !vfs.no_physical || matches!(entry.source, Source::Loose(_)),
            mounted: true,
            opened: bytes.to_vec(),
        })
    }

    pub fn file(vfs: &GameVfs, path: &Path, bytes: &[u8]) -> Self {
        Self {
            game: vfs.root.clone(),
            path: path.into(),
            before: Some(bytes.to_vec()),
            writable: !vfs.no_physical,
            mounted: false,
            opened: bytes.to_vec(),
        }
    }

    pub fn plan(&self, bytes: Vec<u8>, out: Option<&Path>) -> Result<Plan> {
        self.plan_inner(bytes, out, false)
    }

    fn plan_inner(&self, bytes: Vec<u8>, out: Option<&Path>, navigation_pair: bool) -> Result<Plan> {
        let dest = out.unwrap_or(&self.path);
        let same = resolve_path(dest)? == resolve_path(&self.path)?;
        let before = if same {
            self.before.clone()
        } else {
            snapshot(dest)?
        };
        let plan = Plan::new(&self.game, dest, before, Some(bytes), false, navigation_pair)?;
        if same && self.mounted && !plan.is_installed() {
            return Err("remapped physical document paths need an explicit staging output".into());
        }
        if plan.is_installed() && !self.writable {
            return Err("NoPhysical=true: use --out for staging or enable loose overrides".into());
        }
        Ok(plan)
    }

    /// Bind an operation result to the document actually opened, including archive-only input.
    pub fn plan_from(
        &self,
        expected_input: &[u8],
        bytes: Vec<u8>,
        out: Option<&Path>,
    ) -> Result<Plan> {
        if expected_input != self.opened {
            return Err("operation plan belongs to a different opened document".into());
        }
        self.plan(bytes, out)
    }
}

impl Plan {
    pub fn write(
        game: &Path,
        dest: &Path,
        before: Option<Vec<u8>>,
        bytes: Vec<u8>,
        create_only: bool,
    ) -> Result<Self> {
        Self::new(game, dest, before, Some(bytes), create_only, false)
    }

    /// Remove an existing physical override. An archive-only file cannot be removed this way.
    pub fn remove_override(game: &Path, dest: &Path) -> Result<Self> {
        let before =
            snapshot(dest)?.ok_or("no loose override to remove; archive files remain unchanged")?;
        let plan = Self::new(game, dest, Some(before), None, false, false)?;
        if !plan.is_installed() {
            return Err("remove_override requires an installed document path".into());
        }
        Ok(plan)
    }

    fn new(
        game: &Path,
        dest: &Path,
        before: Option<Vec<u8>>,
        after: Option<Vec<u8>>,
        create_only: bool,
        navigation_pair: bool,
    ) -> Result<Self> {
        let dest = resolve_path(dest)?;
        let game = installed_root(&dest).unwrap_or(resolve_path(game)?);
        let installed = dest.starts_with(&game) && !dest.starts_with(game.join("risen-mods"));
        let (root, scope) = if installed {
            (game, Scope::Documents)
        } else {
            (
                dest.parent()
                    .ok_or("document needs a parent directory")?
                    .to_path_buf(),
                Scope::File,
            )
        };
        let relative = relative(&root, &dest)?;
        if relative.to_ascii_lowercase().ends_with(".xnav") && !navigation_pair {
            return Err("XNAV writes require a guarded layer and cache pair".into());
        }
        project::scoped_path(&root, &relative, scope)?;
        if let Some(bytes) = &after {
            validate(&relative, bytes)?;
        }
        if let Some(bytes) = &before {
            validate(&relative, bytes)?;
        }
        if create_only && before.is_some() {
            return Err("document already exists; choose a different output".into());
        }
        Ok(Self {
            root,
            scope,
            reference_guards: Vec::new(),
            registry_guards: Vec::new(),
            mesh_guards: Vec::new(),
            files: vec![FileChange {
                path: dest,
                before,
                after,
                create_only,
                reference_document: None,
            }],
        })
    }

    pub(crate) fn navigation_pair(
        layer: (&Target, Vec<u8>),
        cache: (&Target, Vec<u8>),
        stage: Option<&Path>,
    ) -> Result<Self> {
        let output = |target: &Target| -> Result<Option<PathBuf>> {
            stage.map(|directory| {
                Ok(directory.join(target.path.file_name().ok_or("missing document filename")?))
            }).transpose()
        };
        let mut plan = layer.0.plan_inner(layer.1, output(layer.0)?.as_deref(), false)?;
        let cache = cache.0.plan_inner(cache.1, output(cache.0)?.as_deref(), true)?;
        if plan.is_installed() != stage.is_none() || cache.is_installed() != stage.is_none() {
            return Err("navigation staging must place both files outside the game data tree".into());
        }
        plan.merge(cache)?;
        Ok(plan)
    }

    /// Combine edits in the same transaction (e.g. a template and its TAB localisation).
    pub fn merge(&mut self, other: Self) -> Result<()> {
        if self.root != other.root || self.scope != other.scope {
            return Err("documents in one transaction must share their root and scope".into());
        }
        if other
            .files
            .iter()
            .any(|b| self.files.iter().any(|a| a.path == b.path))
        {
            return Err("duplicate document target".into());
        }
        self.files.extend(other.files);
        self.reference_guards.extend(other.reference_guards);
        self.registry_guards.extend(other.registry_guards);
        self.mesh_guards.extend(other.mesh_guards);
        Ok(())
    }

    pub(crate) fn guard_mesh(&mut self, guard: crate::bounds::mesh_lod::Guard) -> Result<()> {
        if self.is_installed() && resolve_path(guard.root())? != self.root {
            return Err("mesh snapshot and destination belong to different games".into());
        }
        self.mesh_guards.push(guard);
        Ok(())
    }

    pub(crate) fn guard_references(&mut self, guard: crate::references::SaveGuard) -> Result<()> {
        if self.is_installed() && resolve_path(&guard.root)? != self.root {
            return Err(
                "reference snapshot and installed destination belong to different games".into(),
            );
        }
        self.reference_guards.push(guard);
        Ok(())
    }
    pub(crate) fn stage_reference_document(&mut self, document: &str) -> Result<()> {
        if self.is_installed() || self.files.len() != 1 || self.files[0].after.is_none() {
            return Err("reference staging needs one standalone output document".into());
        }
        // Keep native spelling for consumers such as case-sensitive SysDyn detection.
        // Reference-graph keys are normalized separately by reference_document().
        self.files[0].reference_document = Some(document.replace('\\', "/"));
        Ok(())
    }

    pub(crate) fn guard_registry(&mut self, guard: crate::registry::SaveGuard) -> Result<()> {
        if !self.is_installed() || resolve_path(&guard.root)? != self.root {
            return Err("registry snapshot and destination belong to different games".into());
        }
        self.registry_guards.push(guard);
        Ok(())
    }

    pub fn files(&self) -> &[FileChange] {
        &self.files
    }
    pub fn is_installed(&self) -> bool {
        self.scope == Scope::Documents
    }

    pub fn apply(self) -> Result<SaveReport> {
        // Validate the entire plan before creating directories, backups or replacing any file.
        crate::bounds::mesh_lod::validate_all(&self.mesh_guards, &self.files)?;
        for guard in &self.registry_guards {
            guard.validate(&self.files)?;
        }
        for guard in &self.reference_guards {
            guard.validate(&self.files)?;
        }
        for file in &self.files {
            if resolve_path(&file.path)? != file.path {
                return Err("document target changed".into());
            }
            if snapshot(&file.path)? != file.before {
                return Err("document changed since it was opened".into());
            }
        }
        let files: Vec<_> = self
            .files
            .into_iter()
            .filter(|f| f.before != f.after)
            .collect();
        if files.is_empty() {
            return Ok(SaveReport {
                backup: None,
                files,
            });
        }
        let paths = files
            .iter()
            .map(|f| relative(&self.root, &f.path))
            .collect::<Result<Vec<_>>>()?;
        let edits = files
            .iter()
            .zip(&paths)
            .map(|(f, p)| project::Mutation {
                path: p,
                bytes: f.after.as_deref(),
                replace: !f.create_only,
            })
            .collect::<Vec<_>>();
        let expected = files.iter().map(|f| f.before.clone()).collect::<Vec<_>>();
        std::fs::create_dir_all(&self.root)?;
        let backup = project::apply_documents(&self.root, &edits, self.scope, &expected)?;
        Ok(SaveReport {
            backup: Some(backup),
            files,
        })
    }
}

/// Recognise a real installation even when an explicit file uses another CLI folder context.
pub(crate) fn installed_root(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|root| {
            root.join("bin/Risen.exe").is_file() && !path.starts_with(root.join("risen-mods"))
        })
        .map(Path::to_path_buf)
}

pub fn snapshot(path: &Path) -> Result<Option<Vec<u8>>> {
    let path = resolve_path(path)?;
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn relative(root: &Path, path: &Path) -> Result<String> {
    Ok(path
        .strip_prefix(root)?
        .to_str()
        .ok_or("document path is not UTF-8")?
        .replace('\\', "/"))
}

/// Resolve absent output components without creating them, rejecting reparse points first.
pub(crate) fn resolve_path(path: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    if absolute
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err("parent traversal in document path".into());
    }
    for parent in absolute.ancestors() {
        match std::fs::symlink_metadata(parent) {
            Ok(meta) if project::is_reparse(&meta) => {
                return Err("document path uses a symlink/reparse point".into());
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut ancestor = absolute.as_path();
    let mut tail = Vec::new();
    while !ancestor.exists() {
        tail.push(
            ancestor
                .file_name()
                .ok_or("document path has no filename")?
                .to_os_string(),
        );
        ancestor = ancestor
            .parent()
            .ok_or("document path has no existing ancestor")?;
    }
    let mut resolved = std::fs::canonicalize(ancestor)?;
    for name in tail.into_iter().rev() {
        resolved.push(name);
    }
    Ok(resolved)
}

/// Full parse/readback validation, including size/encoding checks on newly serialized documents.
pub fn validate(path: &str, bytes: &[u8]) -> Result<()> {
    let path = path.to_ascii_lowercase();
    let back = if path.ends_with(".lrent") {
        Lrent::read(bytes)?.write()
    } else if path.ends_with(".tple") {
        Tple::read(bytes)?.write()
    } else if path.ends_with(".tab") {
        Tab::read(bytes)?.write()
    } else if path.ends_with(".wrldatasc") {
        WorldData::read(bytes)?.write()
    } else if path.ends_with(".sec") || path.ends_with(".wrl") {
        let p = ProjectFile::read(bytes)?;
        if path.ends_with(".sec") && p.sector().is_none()
            || path.ends_with(".wrl") && p.world().is_none()
        {
            return Err("document class does not match its extension".into());
        }
        p.write()
    } else if path.ends_with(".prj") {
        crate::project_list::ProjectList::read(bytes)?.write()
    } else if path.ends_with(".xnav") {
        crate::xnav::validate_complete(bytes)?;
        return Ok(());
    } else {
        return Err("unsupported document extension".into());
    };
    if back != bytes {
        return Err("document does not round-trip exactly".into());
    }
    Ok(())
}
