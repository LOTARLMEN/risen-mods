//! A separate empty project; no donor sector registrations or world identities are copied.
use super::*;
use crate::{lrent::Lrent, project, value::Value};

fn layer_metadata(layer: &mut Lrent, bounds: [f32; 6]) -> Result<()> {
    fn header(
        object: &mut crate::props::PropertyObject,
        strings: &mut Vec<String>,
        context: bool,
        bounds: [f32; 6],
    ) -> Result<()> {
        let body = object.body.as_mut().ok_or("empty layer donor header")?;
        let mut seen = BTreeSet::new();
        for property in &mut body.props.list {
            let name = strings
                .get(property.name.0 as usize)
                .ok_or("invalid layer metadata name")?
                .clone();
            if !seen.insert(name.clone()) {
                return Err("duplicate layer donor metadata".into());
            }
            let ty = strings
                .get(property.ty.0 as usize)
                .ok_or("invalid layer metadata type")?
                .clone();
            match (
                context,
                name.as_str(),
                ty.as_str(),
                property.typed(strings).map_err(|e| e.to_string())?,
            ) {
                (
                    false,
                    "EntityType",
                    "bTPropertyContainer<enum gEEntityType>",
                    Value::Enum { value: 0, .. },
                ) => (),
                (false, "OriginImportName", "bCString", Value::String(name)) if name.is_empty() => {
                }
                (false, "IsPersistable", "bool", Value::Bool(_)) => property.value[0] = 1,
                (true, "ID", "bCGuid", Value::Guid { valid: false, .. }) => (), // invalid payload remains exact
                // Rev.2045 Context.ID is an own context ID, not an entity target.
                // All 232 valid stock values use this null placeholder; retain it.
                (true, "ID", "bCGuid", Value::Guid { valid: true, guid }) if guid == [0; 16] => (),
                (true, "ContextBox", "bCBox", Value::Box(_)) => {
                    property
                        .set_typed(strings, &Value::Box(bounds), None)
                        .map_err(|e| e.to_string())?;
                }
                _ => {
                    return Err(format!(
                        "unreviewed empty-layer donor metadata: {name} ({ty})"
                    ));
                }
            }
        }
        match &mut body.data {
            crate::props::ClassData::DynamicLayer(layer) if !context => {
                header(&mut layer.context, strings, true, bounds)
            }
            crate::props::ClassData::DynamicContext(_) if context => Ok(()),
            _ => Err("unexpected empty layer/context class".into()),
        }
    }
    header(&mut layer.root, &mut layer.archive.strings, false, bounds)
}

#[derive(Debug, Clone, Copy)]
pub struct WorldDonors<'a> {
    pub world: &'a str,
    pub sector: &'a str,
    pub layer: &'a str,
}

// World/sector properties are not part of the entity reference graph. Accept only the
// observed Rev.2045 metadata profile, instead of copying unclassified dependencies.
fn donor_metadata(file: &ProjectFile, sector: bool) -> Result<()> {
    let body = file.root.body.as_ref().ok_or("empty project donor")?;
    let mut seen = BTreeSet::new();
    for property in &body.props.list {
        let name = file.archive.str(property.name);
        if !seen.insert(name) {
            return Err("duplicate donor project property".into());
        }
        let ty = file.archive.str(property.ty);
        match (
            name,
            ty,
            property
                .typed(&file.archive.strings)
                .map_err(|e| e.to_string())?,
        ) {
            ("IsPersistable", "bool", Value::Bool(_)) => (),
            ("EnabledOnStartup" | "SaveGameRelevant", "bool", Value::Bool(_)) if sector => (),
            (
                "EntityLayers",
                "bTRefPtrArray<class gCDynamicLayer *>",
                Value::ReferenceArray(items),
            ) if sector && items.is_empty() => (),
            (
                "GeometryLayers",
                "bTRefPtrArray<class gCGeometryLayer *>",
                Value::ReferenceArray(items),
            ) if sector && items.is_empty() => (),
            _ => return Err(format!("unreviewed project donor metadata: {name} ({ty})")),
        }
    }
    let required: &[&str] = if sector {
        &["EnabledOnStartup", "SaveGameRelevant", "IsPersistable"]
    } else {
        &["IsPersistable"]
    };
    if required.iter().any(|name| !seen.contains(name)) {
        return Err("project donor lacks required persistence/startup metadata".into());
    }
    Ok(())
}

impl Index {
    /// Create a new empty world under projects/<name>. local_selection explicitly selects
    /// whether a fresh local list exists; Some(false) leaves the new sector unselected.
    /// No gameplay content/hero/startup scripts are synthesized. Review changes, then save.
    pub fn create_world(
        &self,
        name: &str,
        donors: WorldDonors<'_>,
        local_selection: Option<bool>,
    ) -> Result<EditPlan> {
        project::validate_name(name).map_err(|e| e.to_string())?;
        if !self.gaps.is_empty() {
            return Err("world creation requires complete registration coverage".into());
        }
        let world_path = self.unique(FileKind::World, donors.world)?;
        let sector_path = self.unique(FileKind::Sector, donors.sector)?;
        let layer_path = self.unique(FileKind::Layer, donors.layer)?;
        // The source world may have unrelated missing stock sectors, but its main/local
        // lists and the donor sector must be well-defined.
        self.world_view(&world_path)?;
        self.checked_edges(&sector_path)?;
        let Contents::Project(world) = &self.documents[&world_path].contents else {
            unreachable!()
        };
        let Contents::Project(sector) = &self.documents[&sector_path].contents else {
            unreachable!()
        };
        donor_metadata(world, false)?;
        donor_metadata(sector, true)?;
        let stem = format!("{name}_Main");
        // New documents keep the requested spelling (see native_path).
        let base = native_path(&format!("{PROJECTS}/{name}"))?;
        let destination = |suffix: &str| native_path(&format!("{base}/{name}{suffix}"));
        let world_dest = destination(".wrl")?;
        let list_dest = destination(".wrldatasc")?;
        let local_dest = destination("_local.wrldatasc")?;
        let sector_dest = native_path(&format!("{base}/{stem}.sec"))?;
        let layer_dest = native_path(&format!("{base}/{stem}.lrent"))?;
        // Reserve even an omitted optional local basename: it must not attach an old list.
        for (kind, path) in [
            (FileKind::World, &world_dest),
            (FileKind::WorldData, &list_dest),
            (FileKind::WorldData, &local_dest),
            (FileKind::Sector, &sector_dest),
            (FileKind::Layer, &layer_dest),
        ] {
            if self.resolve(kind, path.rsplit('/').next().unwrap()) != Resolution::Missing {
                return Err(format!(
                    "new world destination basename already exists: {path}"
                ));
            }
        }
        let mut world = world.world_like(&format!("#G3:/{list_dest}"))?;
        for p in &mut world.root.body.as_mut().unwrap().props.list {
            p.value[0] = 1;
        } // reviewed bool only
        let sector = sector.sector_like(&[&stem])?;
        let mut layer = Lrent::read(&self.documents[&layer_path].baseline)
            .map_err(|e| e.to_string())?
            .empty_like()?;
        layer_metadata(&mut layer, crate::lrent::EMPTY_BOX)?;
        let context = layer.context_mut().unwrap();
        if let Some(enabled) = &mut context.enabled {
            *enabled = 1;
        }
        context.entities[0].enabled = 1;
        let mut references = crate::references::Builder::new();
        references.add_layer(&layer_dest, &layer)?;
        let references = references.finish();
        if !references.references().is_empty()
            || !references.name_references().is_empty()
            || !references.gaps().is_empty()
        {
            return Err("empty world layer donor carries unreviewed/external dependencies".into());
        }
        let mut main = WorldData::read(b"[Sector.List]\n").unwrap();
        main.set_sector(&stem, true).map_err(|e| e.to_string())?;
        let mut changes = BTreeMap::from([
            (world_dest, world.write()),
            (list_dest, main.write()),
            (sector_dest, sector.write()),
            (layer_dest, layer.write()),
        ]);
        if let Some(selected) = local_selection {
            let mut local = WorldData::read(b"[Sector.List]\n").unwrap();
            local
                .set_sector(&stem, selected)
                .map_err(|e| e.to_string())?;
            changes.insert(local_dest, local.write());
        }
        self.edit(changes)
    }

    /// Create an empty world plus a fresh SysDyn sector and World_MCP with only a
    /// reviewed gCSectorPersistence_PS copied from `persistence_donor` (a layer).
    /// Initial Main/SysDyn states are explicitly true; SysDyn is selected even when
    /// local_selection is false for Main. No donor gameplay/weather/scripts are copied.
    /// This is an offline profile, not a claim of playable startup or save migration.
    pub fn create_world_with_persistence(
        &self,
        name: &str,
        donors: WorldDonors<'_>,
        local_selection: Option<bool>,
        persistence_donor: &str,
    ) -> Result<EditPlan> {
        self.create_world_with_sets(name, donors, local_selection, persistence_donor, &[])
    }

    /// [`Self::create_world_with_persistence`] whose World_MCP also copies the donor's
    /// environment sets ([`persistence::ENVIRONMENT_SETS`]: sun, hemisphere, sky, clock, wind,
    /// physics scene, precipitation), so the created world is lit. Still no donor scripts.
    pub fn create_world_with_environment(
        &self,
        name: &str,
        donors: WorldDonors<'_>,
        local_selection: Option<bool>,
        persistence_donor: &str,
    ) -> Result<EditPlan> {
        let sets = persistence::ENVIRONMENT_SETS;
        self.create_world_with_sets(name, donors, local_selection, persistence_donor, sets)
    }

    fn create_world_with_sets(
        &self,
        name: &str,
        donors: WorldDonors<'_>,
        local_selection: Option<bool>,
        persistence_donor: &str,
        environment: &[&str],
    ) -> Result<EditPlan> {
        let base_plan = self.create_world(name, donors, local_selection)?;
        let donor = self.unique(FileKind::Layer, persistence_donor)?;
        let stem = format!(
            "SysDyn_{}",
            crate::props::format_guid(&crate::lrent::new_guid(), true)
        );
        for kind in [FileKind::Sector, FileKind::Layer] {
            if self.resolve(kind, &format!("{stem}{}", kind.extension())) != Resolution::Missing {
                return Err("new system sector basename already exists".into());
            }
        }
        let base = native_path(&format!("{PROJECTS}/{name}"))?;
        let main_stem = format!("{name}_Main");
        let sector_path = native_path(&format!("{base}/{stem}.sec"))?;
        let layer_path = native_path(&format!("{base}/{stem}.lrent"))?;
        let mut layer = persistence::new_layer(
            &self.documents[&donor].baseline,
            &[(&main_stem, true), (&stem, true)],
            environment,
        )?;
        let bounds = layer.context().unwrap().entities[0].geo_box;
        layer_metadata(&mut layer, bounds)?;
        let mut refs = crate::references::Builder::new();
        refs.add_layer(&layer_path, &layer)?;
        let refs = refs.finish();
        if !refs.references().is_empty()
            || !refs.name_references().is_empty()
            || !refs.gaps().is_empty()
        {
            return Err("new persistence layer has unreviewed dependencies".into());
        }
        // Re-key by native spelling so the rebuilt plan keeps the base world's file names.
        let mut changes: BTreeMap<_, _> = base_plan
            .changes()
            .iter()
            .map(|(p, b)| (base_plan.spelling(p).to_owned(), b.clone()))
            .collect();
        let main_sector_path = native_path(&format!("{base}/{main_stem}.sec"))?;
        let mut sector = ProjectFile::read(&changes[&main_sector_path])
            .map_err(|e| e.to_string())?
            .sector_like(&[])?;
        // sector_like's public normal-name profile deliberately excludes system names.
        // This internal path uses only the freshly generated native SysDyn_{GUID} name.
        let reference = sector.archive.intern(&stem);
        let crate::props::ClassData::Sector(data) = &mut sector.root.body.as_mut().unwrap().data
        else {
            unreachable!()
        };
        data.layers.push(reference);
        changes.insert(sector_path.clone(), sector.write());
        changes.insert(layer_path.clone(), layer.write());
        for suffix in [".wrldatasc", "_local.wrldatasc"] {
            let path = native_path(&format!("{base}/{name}{suffix}"))?;
            if let Some(bytes) = changes.get_mut(&path) {
                let mut list = WorldData::read(bytes).map_err(|e| e.to_string())?;
                list.set_sector(&stem, true).map_err(|e| e.to_string())?;
                *bytes = list.write();
            }
        }
        let plan = self.edit(changes)?;
        // gCWorld::GetSystemSector matches ms_strDynamicEntitySector ("SysDyn") in the file
        // base name case-sensitively; a lowercased file loses the system sector at unload.
        for path in [&sector_path, &layer_path] {
            let key = path.to_ascii_lowercase();
            if !plan.spelling(&key).rsplit('/').next().unwrap().contains("SysDyn") {
                return Err(format!("{key}: system sector file lost its native SysDyn spelling"));
            }
        }
        Ok(plan)
    }
}
