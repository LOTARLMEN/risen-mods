//! Mounted save guards for layer-only navigation property replacements.

use super::{Entry, Result, nav_target};
use crate::{
    document::{FileChange, resolve_path},
    references::{Index, Key, Namespace, TemplateChainEnd, reference_document},
    registry,
    vfs::GameVfs,
};
use std::{path::Path, sync::Arc};

#[derive(Debug, Clone, Copy)]
pub(super) enum Profile {
    Guild,
    PathTarget(nav_target::PathTarget),
}

impl Profile {
    fn label(self) -> &'static str {
        match self {
            Self::Guild => "AIZone",
            Self::PathTarget(_) => "NavPath target flag",
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Guild => "Guild",
            Self::PathTarget(_) => "OnlyPlayerAsTarget",
        }
    }
}

fn cache(registration: &registry::SelectedLayer, vfs: &GameVfs) -> Result<Option<Vec<u8>>> {
    let expected = crate::xnav::cache_path(&registration.world);
    vfs.files("data/compiled/navigation", ".xnav")
        .find(|entry| entry.path.eq_ignore_ascii_case(&expected))
        .map(|entry| vfs.read(entry))
        .transpose()
        .map_err(|err| err.to_string())
}

#[derive(Debug, Clone)]
struct Creator {
    key: Key,
    document: String,
    extra: u32,
    frame: Vec<u8>,
    sets: Vec<Vec<u8>>,
    strings: Arc<[String]>,
}

fn creators(index: &Index, owner: Key, label: &str) -> Result<Vec<Creator>> {
    let chain = index.authored_template_chain(owner)?;
    if !matches!(chain.end, TemplateChainEnd::Direct(_)) || chain.links.is_empty() {
        return Err(format!("{label} owner requires a resolved creator chain"));
    }
    chain
        .links
        .into_iter()
        .map(|link| {
            let (_, strings, _, sets) = index.authored_owner(link.target)?;
            Ok(Creator {
                key: link.target,
                document: index.require(link.target)?.document.clone(),
                extra: link.extra,
                frame: index.owner_envelope_frame(link.target)?,
                sets,
                strings: strings.into(),
            })
        })
        .collect()
}

#[derive(Debug, Clone)]
struct Binding {
    owner_frame: Vec<u8>,
    source: String,
    creators: Vec<Creator>,
    registration: registry::SelectedLayer,
    cache: Option<Arc<[u8]>>,
    endpoints: Option<Box<[nav_target::Endpoint; 2]>>,
}

#[derive(Debug, Clone)]
pub(crate) struct SavePolicy {
    profile: Profile,
    planned_sets: Vec<Vec<u8>>,
    strings: Arc<[String]>,
    binding: Option<Binding>,
}

impl SavePolicy {
    pub(super) fn new(profile: Profile, entries: &[Entry], strings: &[String]) -> Self {
        Self {
            profile,
            planned_sets: entries.iter().map(|entry| entry.bytes(false)).collect(),
            strings: strings.into(),
            binding: None,
        }
    }

    pub(crate) fn bind(&mut self, index: &Index, key: Key, root: &Path, scope: &str) -> Result<()> {
        let label = self.profile.label();
        if scope != "data/common/projects" {
            return Err(format!(
                "{label} edits require the full mounted project reference snapshot"
            ));
        }
        let owner = index.require(key)?;
        if key.namespace != Namespace::Entity || !owner.document.ends_with(".lrent") {
            return Err(format!("{label} requires a layer entity"));
        }
        let vfs = GameVfs::open(root).map_err(|err| err.to_string())?;
        let registry = registry::Index::from_vfs(&vfs)?;
        let registration = registry::SelectedLayer::find(&registry, &owner.document)?;
        let creators = creators(index, key, label)?;
        let cache = cache(&registration, &vfs)?.map(Arc::from);
        let endpoints = match self.profile {
            Profile::Guild => None,
            Profile::PathTarget(path) => {
                path.check_creator(index, key, creators.last().unwrap().key)?;
                path.check_cache(&registration, cache.as_deref())?;
                Some(Box::new(path.endpoints(index, &registry)?))
            }
        };
        self.binding = Some(Binding {
            owner_frame: index.owner_envelope_frame(key)?,
            source: owner.document.clone(),
            creators,
            registration,
            cache,
            endpoints,
        });
        Ok(())
    }

    pub(crate) fn validate(
        &self,
        vfs: &GameVfs,
        index: &Index,
        key: Key,
        changes: &[FileChange],
    ) -> Result<()> {
        let label = self.profile.label();
        let binding = self
            .binding
            .as_ref()
            .ok_or_else(|| format!("{label} owner is unbound"))?;
        if index.require(key)?.document != binding.source {
            return Err(format!("{label} owner moved to another layer"));
        }
        let change = changes
            .iter()
            .find(|change| reference_document(&vfs.root, change).as_ref() == Some(&binding.source))
            .ok_or_else(|| format!("{label} save must include its bound layer"))?;
        if change.after.is_none() {
            return Err(format!("{label} save cannot remove its layer"));
        }
        if change.reference_document.is_none() {
            let mounted = vfs
                .find("data/common/projects", &binding.source)
                .map_err(|err| err.to_string())?;
            if vfs.no_physical
                || resolve_path(&mounted.loose).map_err(|err| err.to_string())? != change.path
            {
                return Err(format!(
                    "{label} save requires the active mounted layer override path"
                ));
            }
        }
        let (_, strings, _, sets) = index.authored_owner(key)?;
        if !strings.starts_with(&self.strings)
            || sets != self.planned_sets
            || index.owner_envelope_frame(key)? != binding.owner_frame
        {
            return Err(format!(
                "{label} final save changes planned {}, peers, string bindings or owner envelope",
                self.profile.field()
            ));
        }
        let actual = creators(index, key, label)?;
        if actual.len() != binding.creators.len()
            || actual.iter().zip(&binding.creators).any(|(a, b)| {
                a.key != b.key
                    || a.document != b.document
                    || a.extra != b.extra
                    || a.frame != b.frame
                    || a.sets != b.sets
                    || !a.strings.starts_with(&b.strings)
            })
        {
            return Err(format!(
                "{label} final save changes the resolved creator chain"
            ));
        }
        let registry = registry::Index::from_vfs_after(vfs, changes)?;
        if registry::SelectedLayer::find(&registry, &binding.source)? != binding.registration {
            return Err(format!(
                "{label} final save changes the selected world registration"
            ));
        }
        if cache(&binding.registration, vfs)?.as_deref() != binding.cache.as_deref() {
            return Err(format!(
                "{label} selected-world navigation cache changed before save"
            ));
        }
        if let (Profile::PathTarget(path), Some(before)) = (self.profile, &binding.endpoints) {
            let after = path.endpoints(index, &registry)?;
            if after.iter().zip(before.iter()).any(|(a, b)| !a.matches(b)) {
                return Err(format!(
                    "{label} final save changes an endpoint zone binding"
                ));
            }
        }
        Ok(())
    }
}
