//! Logical project renames and transfers. Original PAK files are never removed.
use super::*;
use crate::{archive::StrRef, lrent::Lrent, props::ClassData};

fn basename(path: &str, kind: FileKind) -> &str {
    path.rsplit('/')
        .next()
        .unwrap()
        .strip_suffix(kind.extension())
        .unwrap()
}

fn intern(file: &mut ProjectFile, name: &str) -> Result<StrRef> {
    let spelling = file
        .archive
        .strings
        .iter()
        .find(|s| s.eq_ignore_ascii_case(name))
        .cloned()
        .unwrap_or_else(|| name.to_owned());
    if file.archive.strings.len() >= 65536 && !file.archive.strings.contains(&spelling) {
        return Err("sector string table is full".into());
    }
    Ok(file.archive.intern(&spelling))
}

impl Index {
    fn rename_destination(&self, kind: FileKind, source: &str, name: &str) -> Result<String> {
        basename_spec(name, kind.extension())?;
        if name.trim() != name
            || name.ends_with('.')
            || name
                .chars()
                .any(|c| c as u32 > 255 || "<>\"|?*".contains(c))
            || name.to_ascii_lowercase().ends_with(kind.extension())
        {
            return Err(
                "rename needs a Latin-1 basename without an extension or Windows path syntax"
                    .into(),
            );
        }
        let stem = name.split('.').next().unwrap().to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ["COM", "LPT"].iter().any(|p| {
                stem.strip_prefix(p)
                    .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
            })
            || name.to_ascii_uppercase().starts_with("SYSDYN")
            || basename(source, kind)
                .to_ascii_uppercase()
                .starts_with("SYSDYN")
        {
            return Err("reserved/system project name cannot be renamed".into());
        }
        if !self.gaps.is_empty() {
            return Err("rename requires complete registration coverage".into());
        }
        if self.unique(kind, basename(source, kind))? != source {
            return Err("source basename is not unique".into());
        }
        if self.resolve(kind, &format!("{name}{}", kind.extension())) != Resolution::Missing {
            return Err("rename destination basename already exists".into());
        }
        let parent = self.spelling(source).rsplit_once('/').unwrap().0;
        native_path(&format!("{parent}/{name}{}", kind.extension()))
    }

    /// Rename all known SEC registrations. Entities retain GUIDs and names in the new
    /// LRENT. The old path receives a checked empty override to mask a possible PAK copy;
    /// restoring the document transaction removes/reverts both overrides together.
    pub fn rename_layer(&self, layer: &str, name: &str) -> Result<EditPlan> {
        let source = self.unique(FileKind::Layer, layer)?;
        let dest = self.rename_destination(FileKind::Layer, &source, name)?;
        let original = &self.documents[&source].baseline;
        let layer = Lrent::read(original).map_err(|e| e.to_string())?;
        let empty = if layer.entities().is_empty() {
            layer.clone()
        } else {
            layer.empty_like()?
        };
        let mut changes =
            BTreeMap::from([(source.clone(), empty.write()), (dest, original.to_vec())]);
        let parents: BTreeSet<_> = self
            .incoming(&source)?
            .iter()
            .map(|e| e.source.clone())
            .collect();
        for parent in parents {
            self.checked_edges(&parent)?;
            let Contents::Project(file) = &self.documents[&parent].contents else {
                return Err("layer has a non-sector incoming edge".into());
            };
            let mut file = file.clone();
            let refs: Vec<_> = file
                .sector()
                .unwrap()
                .layers
                .iter()
                .map(|r| file.archive.str(*r).to_owned())
                .collect();
            let replacement = intern(&mut file, name)?;
            let ClassData::Sector(sector) = &mut file.root.body.as_mut().unwrap().data else {
                unreachable!()
            };
            for (i, spelling) in refs.iter().enumerate() {
                if spelling.eq_ignore_ascii_case(basename(&source, FileKind::Layer)) {
                    sector.layers[i] = replacement;
                }
            }
            changes.insert(parent, file.write());
        }
        self.edit(changes)
    }

    /// Rename all main/local list keys, preserving flags, ordering and comments. The old
    /// SEC remains mounted but unregistered, so removing a loose file never reveals a PAK.
    pub fn rename_sector(&self, sector: &str, name: &str) -> Result<EditPlan> {
        let source = self.unique(FileKind::Sector, sector)?;
        let dest = self.rename_destination(FileKind::Sector, &source, name)?;
        self.checked_edges(&source)?;
        let mut changes = BTreeMap::from([(dest, self.documents[&source].baseline.to_vec())]);
        let parents: BTreeSet<_> = self
            .incoming(&source)?
            .iter()
            .map(|e| e.source.clone())
            .collect();
        // Reject invalid config keys even when the sector currently has no list entries.
        WorldData::read(b"[Sector.List]\n")
            .unwrap()
            .set_sector(name, false)
            .map_err(|e| e.to_string())?;
        for parent in parents {
            let Contents::List(list) = &self.documents[&parent].contents else {
                return Err("sector has a non-list incoming edge".into());
            };
            let mut list = list.clone();
            list.rename_sector(basename(&source, FileKind::Sector), name)
                .map_err(|e| e.to_string())?;
            changes.insert(parent, list.write());
        }
        self.rename_persistence(basename(&source, FileKind::Sector), name, &mut changes)?;
        self.edit(changes)
    }

    /// Reparent one layer registration without installing an intermediate detach.
    /// Additional parents remain unchanged; world/SEC flags are not inferred or altered.
    pub fn reparent_layer(
        &self,
        layer: &str,
        from_sector: &str,
        to_sector: &str,
    ) -> Result<EditPlan> {
        if self.unique(FileKind::Sector, from_sector)?
            == self.unique(FileKind::Sector, to_sector)?
        {
            return Err("source and destination sector are the same".into());
        }
        let mut plan = self.unregister_layer(from_sector, layer)?;
        let attach = plan.preview()?.register_layer(to_sector, layer)?;
        plan.then(attach)?;
        Ok(plan)
    }

    /// Transfer a sector registration between worlds, including local list removal and
    /// explicit destination selection. SEC/LRENT bytes and other worlds are retained.
    pub fn transfer_sector(
        &self,
        sector: &str,
        from_world: &str,
        to_world: &str,
        listed: bool,
        local: Option<bool>,
    ) -> Result<EditPlan> {
        if self.unique(FileKind::World, from_world)? == self.unique(FileKind::World, to_world)? {
            return Err("source and destination world are the same".into());
        }
        // The persisted enabled state moves with the sector to the destination world.
        let from = self.world_view(from_world)?.world;
        let name = self.stem(&self.unique(FileKind::Sector, sector)?, FileKind::Sector).to_owned();
        let persisted = self.drop_persistence(&from, &name)?.1;
        let mut plan = self.unregister_sector(from_world, sector)?;
        let attach = plan
            .preview()?
            .register_sector(to_world, sector, listed, local)?;
        plan.then(attach)?;
        if let Some(enabled) = persisted {
            let carry = plan
                .preview()?
                .set_sector_persistence(to_world, &name, Some(enabled))?;
            plan.then(carry)?;
        }
        Ok(plan)
    }
}
