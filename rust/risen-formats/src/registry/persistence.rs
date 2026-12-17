//! `gCSectorPersistence_PS`: per-world SEC basenames with a persisted enabled state.
//! Native Game `gCWorld::Activate` / `DoAfterWorldActivate` and `ReadSaveGame` call `UpdateSectors`
//! (`0x99aa20`): every entry is matched by `gCWorld::GetSectorIndex` (`0x998990`,
//! CompareNoCase over the current world's main-list sectors) and calls `gCSector::OnEnable`.
//! The calls are gated by world +0x90 (set during ReadSaveGame, clear on fresh construction).
//! Fresh activation first enables sectors using EnabledOnStartup (+0x30), not the SEC
//! serialized enabled byte (+0x33). Missing entries leave that prior state untouched.
//! UpdateSector switches the sector without modifying the stored list.
//! An unmatched entry is only logged. `CollectSectors` (`0x99a5d0`, from OnWrite) rebuilds
//! the list from the world's sectors. These are file-name dependencies, not entity names.
use super::*;
use crate::{archive::StrRef, lrent::Lrent, props::ClassData};

const CLASS: &str = "gCSectorPersistence_PS";
type Changes = BTreeMap<String, Vec<u8>>;

/// One saved entry. Indices belong to the exact snapshot; `owner` is the entity GUID.
#[derive(Debug, Clone, Serialize)]
pub struct PersistedSector {
    pub layer: String,
    pub entity: usize,
    pub owner: String,
    pub entry: usize,
    pub spelling: String,
    pub enabled: bool,
    /// The SEC file by unique basename. Runtime matching is by name within the world only.
    pub resolution: Resolution,
}

pub(super) struct Entry {
    entity: usize,
    owner: String,
    entry: usize,
    spelling: String,
    enabled: bool,
}

/// Strict Rev.2045 layout (OnRead `0x99a7d0`): u16 version 1, array header 1, u32 count,
/// then u16 version 1 + bCString index + bool per entry, consuming the whole class data.
pub(crate) fn decode(data: &[u8], strings: &[String]) -> Result<Vec<(StrRef, bool)>> {
    let u16_at = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
    if data.len() < 7 || u16_at(0) != 1 || data[2] != 1 {
        return Err("unreviewed sector persistence header".into());
    }
    let n = u32::from_le_bytes(data[3..7].try_into().unwrap()) as usize;
    if (data.len() - 7) / 5 != n || !(data.len() - 7).is_multiple_of(5) {
        return Err("sector persistence count differs from payload".into());
    }
    let mut seen = BTreeSet::new();
    let mut entries = Vec::with_capacity(n);
    for at in (7..data.len()).step_by(5) {
        let index = u16_at(at + 2);
        let name = strings
            .get(index as usize)
            .ok_or("invalid sector persistence string index")?;
        if u16_at(at) != 1 || data[at + 4] > 1 {
            return Err("unreviewed sector persistence entry".into());
        }
        // UpdateSectors would apply duplicates in order; this is not a reviewed state.
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(format!("duplicate sector persistence entry {name:?}"));
        }
        entries.push((StrRef(index), data[at + 4] != 0));
    }
    Ok(entries)
}

fn encode(entries: &[(StrRef, bool)]) -> Vec<u8> {
    let mut data = vec![1, 0, 1];
    data.extend((entries.len() as u32).to_le_bytes());
    for (name, enabled) in entries {
        data.extend([1, 0]);
        data.extend(name.0.to_le_bytes());
        data.push(*enabled as u8);
    }
    data
}

/// World_MCP environment sets a created world may copy from the donor: without them the world has
/// no sun or sky (OpenSpec 2.5: black ground, hero as a silhouette, overexposed default sky).
/// Scripts, routines, damage and the donor world's SpeedTree billboard mesh are never copied.
pub const ENVIRONMENT_SETS: &[&str] = &[
    "eCDirectionalLight_PS",
    "eCHemisphere_PS",
    "gCClock_PS",
    "eCSkydome_PS",
    "eCSpeedTreeWind_PS",
    "eCPhysicsScene_PS",
    "eCPrecipitation_PS",
];

/// A deliberately narrow donor profile: the stock two-entity system layer. Copy
/// the owner header, this set and the requested `environment` sets (each exactly once
/// in the donor, kept in donor order), with fresh IDs and a fresh string table.
/// Other World_MCP sets (scripts/routines/damage/billboards) are not donors here.
pub(super) fn new_layer(
    bytes: &[u8],
    entries: &[(&str, bool)],
    environment: &[&str],
) -> Result<Lrent> {
    use crate::{
        lrent::{new_guid, Creator, EntityProxy, IDENTITY},
        strs::Remap,
    };
    let donor = Lrent::read(bytes).map_err(|e| e.to_string())?;
    // Validate the original persistence payload before replacing its entries.
    read(bytes)?;
    let context = donor.context().ok_or("persistence donor has no context")?;
    if context.entities.len() != 2 || context.hierarchy != [(0, 1), (-1, -1)] {
        return Err("persistence donor needs a DRE and one direct World_MCP child".into());
    }
    let mut owner = context.entities[1].clone();
    if donor.archive.str(owner.name) != "World_MCP"
        || (
            owner.version,
            owner.geo_version,
            owner.entity_version,
            owner.node_version,
        ) != (214, 214, 217, 210)
        || owner.local_matrix != IDENTITY
        || owner.world_matrix != IDENTITY
        || !matches!(
            &owner.creator,
            Creator::Proxy(EntityProxy {
                version: 1,
                id: None
            })
        )
        || owner.enabled != 1
        || owner.save_game_relevant != Some(1)
        || owner.id.extra != 0
        || ![1e18, 1e10]
            .iter()
            .any(|&r| owner.local_box == [-r, -r, -r, r, r, r])
        || owner.world_box != owner.local_box
        || owner.geo_box != owner.local_box
        || owner.world_sphere != owner.geo_sphere
        || !owner.geo_sphere.iter().all(|v| v.is_finite())
    {
        return Err("unreviewed World_MCP donor header/pose/bounds".into());
    }
    if environment.iter().any(|c| !ENVIRONMENT_SETS.contains(c)) {
        return Err("unreviewed World_MCP environment set".into());
    }
    owner.property_sets.retain(|s| {
        let class = s.object.class(donor.strings());
        class == CLASS || environment.contains(&class)
    });
    let classes = owner.set_classes(donor.strings());
    for class in environment.iter().chain([&CLASS]) {
        if classes.iter().filter(|&&c| c == *class).count() != 1 {
            return Err(format!("persistence donor needs exactly one {class} set"));
        }
    }
    // The walker below refuses persistence class data; it goes back at its donor position.
    let at = classes.iter().position(|c| *c == CLASS).unwrap();
    let mut set = owner.property_sets.remove(at);
    let body = set
        .object
        .body
        .as_ref()
        .ok_or("empty persistence donor set")?;
    if set.unknown != 1 || body.class_version != 1 || !body.props.list.is_empty() {
        return Err("unreviewed sector persistence donor properties/version".into());
    }
    let mut layer = donor.clone();
    // Keep original header slots while replacing the context with a fresh empty
    // root. Remap the retained header/owner strings together below.
    let mut fresh_context = donor.empty_like()?.context().unwrap().clone();
    fresh_context.entities[0].name = donor.entities()[0].name;
    *layer.context_mut().unwrap() = fresh_context;
    owner.id.guid = new_guid();
    let context = layer.context_mut().unwrap();
    context.enabled = Some(1);
    context.entities[0].enabled = 1;
    context.entities.push(owner);
    context.hierarchy = vec![(0, 1), (-1, -1)];
    context.update_root_bounds();
    let strings = layer.strings().to_vec();
    let mut remap = Remap::new(&[], &strings);
    let unknown = layer.walk_strs(&mut |s| remap.remap(s));
    if !unknown.is_empty() {
        return Err(format!("unreviewed persistence donor strings: {unknown:?}"));
    }
    // The general transfer walker deliberately does not authorize this class.
    // Here its properties are empty and its only data strings are the new entries.
    let body = set.object.body.as_mut().unwrap();
    remap.remap(&mut body.class);
    layer.archive.strings = remap.finish()?;
    let mut encoded = Vec::with_capacity(entries.len());
    for (name, enabled) in entries {
        let slot = match layer.strings().iter().position(|s| s == name) {
            Some(slot) => slot,
            None => {
                let slot = layer.strings().len();
                u16::try_from(slot).map_err(|_| "new persistence string table is full")?;
                layer.archive.strings.push((*name).to_owned());
                slot
            }
        };
        encoded.push((StrRef(slot as u16), *enabled));
    }
    body.data = ClassData::Raw(encode(&encoded));
    layer.context_mut().unwrap().entities[1]
        .property_sets
        .insert(at, set);
    Ok(layer)
}

pub(super) fn read(bytes: &[u8]) -> Result<Vec<Entry>> {
    let layer = Lrent::read(bytes).map_err(|e| e.to_string())?;
    let strings = layer.strings();
    let mut out = Vec::new();
    for (i, entity) in layer.entities().iter().enumerate() {
        if entity
            .set_classes(strings)
            .iter()
            .filter(|c| **c == CLASS)
            .count()
            > 1
        {
            return Err("entity has several sector persistence sets".into());
        }
        for set in &entity.property_sets {
            if set.object.class(strings) != CLASS {
                continue;
            }
            let Some(ClassData::Raw(data)) = set.object.body.as_ref().map(|b| &b.data) else {
                return Err("unreviewed sector persistence object".into());
            };
            for (entry, (name, enabled)) in decode(data, strings)?.into_iter().enumerate() {
                out.push(Entry {
                    entity: i,
                    owner: entity.id.text(),
                    entry,
                    spelling: strings[name.0 as usize].clone(),
                    enabled,
                });
            }
        }
    }
    Ok(out)
}

/// Edit every persistence set of a layer in memory. String slots are reused by exact
/// spelling or appended; the table is never compacted.
fn edit_layer(
    bytes: &[u8],
    mut edit: impl FnMut(&[String], &mut Vec<(String, bool)>) -> Result<()>,
) -> Result<Vec<u8>> {
    let mut layer = Lrent::read(bytes).map_err(|e| e.to_string())?;
    let original = layer.strings().to_vec();
    let mut sets = Vec::new();
    for (i, entity) in layer.entities().iter().enumerate() {
        for (j, set) in entity.property_sets.iter().enumerate() {
            if set.object.class(&original) == CLASS {
                let Some(ClassData::Raw(data)) = set.object.body.as_ref().map(|b| &b.data) else {
                    return Err("unreviewed sector persistence object".into());
                };
                let entries = decode(data, &original)?
                    .into_iter()
                    .map(|(name, enabled)| (original[name.0 as usize].clone(), enabled))
                    .collect();
                sets.push((i, j, entries));
            }
        }
    }
    for (i, j, mut entries) in sets {
        edit(&original, &mut entries)?;
        let mut encoded = Vec::with_capacity(entries.len());
        for (name, enabled) in entries {
            let strings = &mut layer.archive.strings;
            let slot = match strings.iter().position(|s| *s == name) {
                Some(slot) => slot,
                None => {
                    strings.push(name);
                    strings.len() - 1
                }
            };
            let slot = u16::try_from(slot).map_err(|_| "layer string table is full")?;
            encoded.push((StrRef(slot), enabled));
        }
        let context = layer.context_mut().unwrap();
        let body = context.entities[i].property_sets[j]
            .object
            .body
            .as_mut()
            .unwrap();
        body.data = ClassData::Raw(encode(&encoded));
    }
    Ok(layer.write())
}

/// Native-like state per (world, lowercase sector name): ordered (owner GUID, enabled).
#[derive(Default)]
pub(super) struct State {
    registered: BTreeSet<(String, String)>,
    entries: BTreeMap<(String, String), Vec<(String, bool)>>,
}

impl Index {
    pub(super) fn add_persistence(
        &mut self,
        path: &str,
        entries: Result<Vec<Entry>>,
    ) -> Vec<CoverageGap> {
        let entries = match entries {
            Ok(entries) => entries,
            Err(reason) => {
                return vec![CoverageGap {
                    document: path.to_owned(),
                    reason: format!("{CLASS}: {reason}"),
                }];
            }
        };
        let mut gaps = Vec::new();
        for entry in entries {
            let resolution = match basename_spec(&entry.spelling, ".sec") {
                Ok(spec) => self.resolve(FileKind::Sector, &spec),
                Err(e) => Resolution::Invalid(e),
            };
            if let Resolution::Invalid(reason) = &resolution {
                gaps.push(CoverageGap {
                    document: path.to_owned(),
                    reason: format!("{CLASS}[{}]: {reason}", entry.entry),
                });
            }
            self.persistence.push(PersistedSector {
                layer: path.to_owned(),
                entity: entry.entity,
                owner: entry.owner,
                entry: entry.entry,
                spelling: entry.spelling,
                enabled: entry.enabled,
                resolution,
            });
        }
        gaps
    }

    pub fn sector_persistence(&self) -> &[PersistedSector] {
        &self.persistence
    }

    /// Register a sector and explicitly choose its persistence entry in one transaction.
    /// `Some` writes that value; `None` removes any retained entry, leaving restoration
    /// to the sector's prior state. Fresh activation uses SEC EnabledOnStartup either way.
    /// SEC flags/properties stay intact. This does not migrate existing savegame blocks.
    /// Ordinary `register_sector` never adds/removes persistence entries automatically.
    pub fn register_sector_with_persistence(
        &self,
        world: &str,
        sector: &str,
        listed: bool,
        local: Option<bool>,
        enabled: Option<bool>,
    ) -> Result<EditPlan> {
        let mut plan = self.register_sector(world, sector, listed, local)?;
        let after = plan.preview()?;
        if !after.gaps.is_empty() {
            return Err("sector persistence edit requires complete registration coverage".into());
        }
        let view = after.world_view(world)?;
        let sector = after.unique(FileKind::Sector, sector)?;
        let name = sector
            .rsplit('/')
            .next()
            .unwrap()
            .strip_suffix(".sec")
            .unwrap();
        // Resolve on the final graph: registering a system sector can also introduce
        // the world's persistence owner. Empty sets count; shared/multiple sets refuse.
        if let Some(layer) = after.persistence_layer(&view.world)? {
            let bytes = edit_layer(&after.documents[&layer].baseline, |_, entries| {
                let at = entries
                    .iter()
                    .position(|(n, _)| n.eq_ignore_ascii_case(name));
                match (at, enabled) {
                    (Some(at), Some(value)) => entries[at].1 = value,
                    (None, Some(value)) => entries.push((name.to_owned(), value)),
                    (Some(at), None) => {
                        entries.remove(at);
                    }
                    (None, None) => {}
                }
                Ok(())
            })?;
            if bytes != after.documents[&layer].baseline.as_ref() {
                plan.then(after.edit([(layer, bytes)].into())?)?;
            }
        } else if enabled.is_some() {
            return Err("world has no sector persistence set".into());
        }
        // Also needed when explicitly adopting a retained entry with the same value:
        // its bytes did not change, but capturing it is an intentional operation.
        plan.allow_persistence(&view.world, name);
        Ok(plan)
    }

    /// Main-list sectors and the layers registered through them, per world.
    fn world_layers(&self) -> BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)> {
        let mut worlds = BTreeMap::new();
        for file in self.files().filter(|f| f.kind == FileKind::World) {
            let Ok(view) = self.world_view(&file.path) else {
                continue;
            };
            let names = view
                .sectors
                .iter()
                .map(|s| s.name.to_ascii_lowercase())
                .collect();
            let layers = view
                .sectors
                .iter()
                .flat_map(|s| &s.layers)
                .filter_map(|e| e.resolution.require().ok().map(str::to_owned))
                .collect();
            worlds.insert(view.world, (names, layers));
        }
        worlds
    }

    pub(super) fn persistence_state(&self) -> State {
        let mut state = State::default();
        for (world, (names, layers)) in self.world_layers() {
            for name in names {
                state.registered.insert((world.clone(), name));
            }
            for entry in self
                .persistence
                .iter()
                .filter(|e| layers.contains(&e.layer))
            {
                state
                    .entries
                    .entry((world.clone(), entry.spelling.to_ascii_lowercase()))
                    .or_default()
                    .push((entry.owner.clone(), entry.enabled));
            }
        }
        state
    }

    /// The single persistence layer of a world, owned by that world only.
    fn persistence_layer(&self, world: &str) -> Result<Option<String>> {
        // An empty set has no entries, so count the sets in the decoded layers.
        let mut sets = BTreeSet::new();
        for layer in &self.world_layers()[world].1 {
            let decoded =
                Lrent::read(&self.documents[layer].baseline).map_err(|e| e.to_string())?;
            for entity in decoded.entities() {
                if entity.property_set(decoded.strings(), CLASS).is_some() {
                    sets.insert((layer.clone(), entity.id.text()));
                }
            }
        }
        match sets.len() {
            0 => Ok(None),
            1 => {
                let layer = sets.into_iter().next().unwrap().0;
                if self.entity_worlds(&layer)? != BTreeSet::from([world.to_owned()]) {
                    return Err("sector persistence layer is shared by other worlds".into());
                }
                Ok(Some(layer))
            }
            _ => Err("world has several sector persistence sets".into()),
        }
    }

    /// Remove one world's entries for `name`, if any. Used by unregister/transfer, matching
    /// native CollectSectors, which would drop them when the world is saved.
    pub(super) fn drop_persistence(
        &self,
        world: &str,
        name: &str,
    ) -> Result<(Changes, Option<bool>)> {
        let layers = &self.world_layers()[world].1;
        let matching: Vec<_> = self
            .persistence
            .iter()
            .filter(|e| layers.contains(&e.layer) && e.spelling.eq_ignore_ascii_case(name))
            .collect();
        let Some(first) = matching.first() else {
            return Ok((BTreeMap::new(), None));
        };
        let layer = self
            .persistence_layer(world)?
            .ok_or("world sector persistence is incomplete")?;
        if matching.len() != 1 || first.layer != layer {
            return Err("sector has several persistence entries".into());
        }
        let enabled = first.enabled;
        let bytes = edit_layer(&self.documents[&layer].baseline, |_, entries| {
            entries.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
            Ok(())
        })?;
        Ok((BTreeMap::from([(layer, bytes)]), Some(enabled)))
    }

    /// Set (`Some`) or remove (`None`) the persisted enabled state of a world's sector.
    /// Setting requires a main-list registration and the world's single persistence set;
    /// a new entry uses the list spelling. Removing also clears unregistered (inert) entries.
    pub fn set_sector_persistence(
        &self,
        world: &str,
        sector: &str,
        enabled: Option<bool>,
    ) -> Result<EditPlan> {
        let view = self.world_view(world)?;
        if !self.gaps.is_empty() {
            return Err("sector persistence edit requires complete registration coverage".into());
        }
        let name = sector.strip_suffix(".sec").unwrap_or(sector);
        let listed = view
            .sectors
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name));
        if enabled.is_some() && listed.is_none() {
            return Err("sector is not registered in the world".into());
        }
        let layer = self
            .persistence_layer(&view.world)?
            .ok_or("world has no sector persistence set")?;
        let mut found = false;
        let bytes = edit_layer(&self.documents[&layer].baseline, |_, entries| {
            let at = entries
                .iter()
                .position(|(n, _)| n.eq_ignore_ascii_case(name));
            found = at.is_some();
            match (at, enabled) {
                (Some(at), Some(value)) => entries[at].1 = value,
                (None, Some(value)) => entries.push((listed.unwrap().name.clone(), value)),
                (Some(at), None) => {
                    entries.remove(at);
                }
                (None, None) => return Err("sector has no persistence entry".into()),
            }
            Ok(())
        })?;
        if found && bytes == self.documents[&layer].baseline.as_ref() {
            return Err("sector persistence already has this state".into());
        }
        let mut plan = self.edit([(layer, bytes)].into())?;
        plan.allow_persistence(&view.world, name);
        Ok(plan)
    }

    /// Rewrite every entry naming the old sector, in all layers, keeping its enabled value.
    pub(super) fn rename_persistence(
        &self,
        old: &str,
        new: &str,
        changes: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<()> {
        let layers: BTreeSet<_> = self
            .persistence
            .iter()
            .filter(|e| e.spelling.eq_ignore_ascii_case(old))
            .map(|e| e.layer.clone())
            .collect();
        for layer in layers {
            let bytes = edit_layer(&self.documents[&layer].baseline, |_, entries| {
                for entry in entries
                    .iter_mut()
                    .filter(|(n, _)| n.eq_ignore_ascii_case(old))
                {
                    entry.0 = new.to_owned();
                }
                Ok(())
            })?;
            changes.insert(layer, bytes);
        }
        Ok(())
    }
}

/// Final-graph policy: a registered sector's persisted state never changes implicitly,
/// a newly registered sector never captures a retained entry, and an unregistered sector
/// leaves no retained entry behind. `allowed` names explicit set_sector_persistence edits.
pub(super) fn verify(
    before: &State,
    after: &State,
    allowed: &BTreeSet<(String, String)>,
) -> Result<()> {
    let none = Vec::new();
    let get = |s: &State, k: &(String, String)| s.entries.get(k).unwrap_or(&none).clone();
    for key in before.registered.union(&after.registered) {
        if allowed.contains(key) {
            continue;
        }
        let (old, new) = (get(before, key), get(after, key));
        let (was, is) = (
            before.registered.contains(key),
            after.registered.contains(key),
        );
        let message = if was && is && old != new {
            "persisted state of a registered sector would change"
        } else if !was && is && new.iter().any(|e| old.contains(e)) {
            "newly registered sector would capture a retained persistence entry"
        } else if was && !is && new.iter().any(|e| old.contains(e)) {
            "unregistered sector would keep its persistence entry"
        } else {
            continue;
        };
        return Err(format!("{message}: {} in {}", key.1, key.0));
    }
    Ok(())
}
