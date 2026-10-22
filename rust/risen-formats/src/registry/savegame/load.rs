//! Native savegame load order (Game gCWorld::ReadSaveGame 0x995b80) replayed over the
//! original and final graphs of an EditPlan. Each record gets the branch the native reader
//! would take for the known inputs. Anything this model cannot see is reported as uncertain:
//! the result is a diagnosis, not proof that a save loads or behaves the same.
use super::*;

/// Fixed for every report; each line names the native evidence or the unverified condition.
pub const LOAD_MODEL_ASSUMPTIONS: &[&str] = &[
    "removed IDs are killed before any layer is read (0x995e70..0x995ec4, KillEntities flush)",
    "only sectors with SaveGameRelevant=true are visited, in world order (0x995f30..0x995f82)",
    "world order: main [Sector.List] order, first name containing 'SysDyn' moved to front (OnRead 0x995755..0x9959ac)",
    "layers follow SEC order; names containing 'SysDynTemp' are skipped (gCDynamicLayer::ReadSaveGame 0x8cfb30)",
    "a layer without an exact saved filename key is skipped silently (0x8cfb5d..0x8cfbaa)",
    "flag=1 applies the payload only when the self GUID is in the global ID map, otherwise skips it",
    "flag=0 resolves parent and creator in the same global map; a missing parent leaves the spawned entity unattached",
    "flag=0 without a creator kills the new entity and skips the payload (Engine 0x69c0ce)",
    // In-game trace 2026-10-22 (save_trace, Risen_Save_0004/0000): all 9438 records matched.
    "in game: every visited layer had an entity context (layer +0x30), incl. runtime SysDynTemp",
    "in game: GetFileName = SEC spelling + '.lrent' and equals the saved key for every read block",
    "in game: the ID map held every project parent and template creator the model predicted",
    "in game: SetID of a spawned entity made its saved GUID findable after its record",
    "unverified: ID map content for SaveGameRelevant sectors not selected by the world (none in World)",
    "unverified: GetFileName where VFS and SEC spellings differ (no such layer in World)",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum SavegameLayerVisit {
    Read {
        block: String,
    },
    NoSavedBlock,
    SectorNotSaveGameRelevant,
    SysTempLayer,
    /// Native visits or skips it depending on an input the model does not know.
    Uncertain(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameLoadLayer {
    pub sector: String,
    pub spelling: String,
    pub document: Option<String>,
    pub visit: SavegameLayerVisit,
}

/// Where a parent/creator lookup lands at the moment its record is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SavegameTargetSource {
    Null,
    Project,
    Template,
    /// Spawned by an earlier record of this load.
    SavedEarlier,
    /// Project entity killed by the removed-ID phase.
    Removed,
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SavegameRecordOutcome {
    Applied,
    MissingSelf,
    Spawned {
        attached: bool,
    },
    MissingCreator,
    /// The creator is an object the model cannot classify for CreateFromTemplate.
    UncertainCreator,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameRecordVisit {
    /// Index into SavegameLoadState::layers.
    pub step: usize,
    pub outcome: SavegameRecordOutcome,
    pub parent: SavegameTargetSource,
    pub creator: SavegameTargetSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameRecordLoad {
    pub layer: String,
    pub record: usize,
    pub native_savegame_entity: bool,
    /// Empty: the block is never read. Several: more than one layer reads the same block.
    pub before: Vec<SavegameRecordVisit>,
    pub after: Vec<SavegameRecordVisit>,
    /// Some visit depends on an uncertain layer.
    pub uncertain: bool,
}

#[derive(Debug, Serialize)]
pub struct SavegameLoadState {
    pub layers: Vec<SavegameLoadLayer>,
    /// Removed-ID entries that kill a project entity before layers are read.
    pub removed_kills: Vec<usize>,
    /// Indexed blocks no visited layer reads; their records are ignored by the game.
    pub unread_blocks: Vec<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SavegameLoadDiagnostics {
    pub assumptions: &'static [&'static str],
    pub before: SavegameLoadState,
    pub after: SavegameLoadState,
    /// Save-index order; malformed blocks are listed in identity header issues instead.
    pub records: Vec<SavegameRecordLoad>,
    pub changed_records: usize,
}

struct Inputs<'a> {
    entities: BTreeSet<[u8; 16]>,
    templates: BTreeSet<[u8; 16]>,
    candidates: &'a [SavegameLayerCandidate],
}

type Records<'a> = Vec<(&'a str, Vec<crate::savegame::EntityRecord<'a>>)>;
/// Visits per (block, record); the flag marks a visit through an uncertain layer.
type Visits = BTreeMap<(String, usize), Vec<(SavegameRecordVisit, bool)>>;

fn order(view: &WorldView) -> Vec<&SectorView> {
    let mut sectors: Vec<_> = view.sectors.iter().collect();
    if let Some(first) = sectors.first()
        && !first.name.contains("SysDyn")
        && let Some(i) = sectors.iter().position(|s| s.name.contains("SysDyn"))
    {
        let sys = sectors.remove(i);
        sectors.insert(0, sys);
    }
    sectors
}

fn layers(
    inputs: &SavegameWorldInputs,
    ctx: &Inputs,
    save: &SaveGame,
) -> (Vec<SavegameLoadLayer>, Vec<String>) {
    let mut out = Vec::new();
    let mut issues = Vec::new();
    let Some(view) = &inputs.view else {
        issues.push("savegame world has no unique view; no layer is visited".into());
        return (out, issues);
    };
    let mut seen = Vec::<&str>::new();
    for sector in order(view) {
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&sector.name)) {
            issues.push(format!(
                "duplicate main-list sector {}: native import not modeled",
                sector.name
            ));
            continue;
        }
        seen.push(&sector.name);
        let sector_visit = match (&sector.sector, sector.sector_save_game_relevant) {
            (Resolution::Unique(_), Some(true)) if sector.selected_by_world => None,
            (Resolution::Unique(_), Some(true)) => Some(SavegameLayerVisit::Uncertain(
                "sector not selected by world; context presence unverified".into(),
            )),
            (Resolution::Unique(_), Some(false)) => {
                Some(SavegameLayerVisit::SectorNotSaveGameRelevant)
            }
            (Resolution::Unique(_), None) => Some(SavegameLayerVisit::Uncertain(
                "SEC SaveGameRelevant absent or malformed".into(),
            )),
            (other, _) => {
                issues.push(format!("sector {} not imported: {other:?}", sector.name));
                continue;
            }
        };
        for edge in &sector.layers {
            let document = match &edge.resolution {
                Resolution::Unique(path) => Some(path.clone()),
                _ => None,
            };
            let visit = if let Some(visit) = &sector_visit {
                visit.clone()
            } else if edge.spelling.contains("SysDynTemp") {
                SavegameLayerVisit::SysTempLayer
            } else if let Some(path) = &document {
                let candidate = ctx.candidates.iter().find(|c| c.document == *path);
                let names = candidate.map_or_else(Vec::new, |c| c.filenames.clone());
                let found: Vec<_> = names
                    .iter()
                    .filter(|n| save.layer_bytes(n).is_some())
                    .collect();
                match found.as_slice() {
                    [] if candidate.is_some_and(|c| !c.filename_uncertain) => {
                        SavegameLayerVisit::NoSavedBlock
                    }
                    [name]
                        if found.len() == names.len() || !candidate.unwrap().filename_uncertain =>
                    {
                        SavegameLayerVisit::Read {
                            block: (*name).clone(),
                        }
                    }
                    _ => SavegameLayerVisit::Uncertain(format!(
                        "native file name not proven among {names:?}; saved keys {found:?}"
                    )),
                }
            } else {
                SavegameLayerVisit::Uncertain(format!("layer registration {:?}", edge.resolution))
            };
            out.push(SavegameLoadLayer {
                sector: sector.name.clone(),
                spelling: edge.spelling.clone(),
                document,
                visit,
            });
        }
    }
    (out, issues)
}

fn replay(
    inputs: &SavegameWorldInputs,
    ctx: &Inputs,
    save: &SaveGame,
    records: &Records,
) -> (SavegameLoadState, Visits) {
    let (layers, issues) = layers(inputs, ctx, save);
    let mut live = ctx.entities.clone();
    let mut removed = BTreeSet::new();
    let mut removed_kills = Vec::new();
    for (entry, id) in save.removed_entities().iter().enumerate() {
        if id.guid != [0; 16] && ctx.entities.contains(&id.guid) {
            removed_kills.push(entry);
            live.remove(&id.guid);
            removed.insert(id.guid);
        }
    }
    let mut spawned = BTreeSet::new();
    let mut visits = Visits::new();
    let mut read = BTreeSet::new();
    for (step, layer) in layers.iter().enumerate() {
        let (block, uncertain) = match &layer.visit {
            SavegameLayerVisit::Read { block } => (Some(block.as_str()), false),
            SavegameLayerVisit::Uncertain(_) => (
                layer
                    .document
                    .as_ref()
                    .and_then(|d| ctx.candidates.iter().find(|c| c.document == *d))
                    .and_then(|c| c.filenames.iter().find(|n| save.layer_bytes(n).is_some()))
                    .map(String::as_str),
                true,
            ),
            _ => (None, false),
        };
        let Some(block) = block else { continue };
        if !uncertain {
            read.insert(block.to_owned());
        }
        let Some((_, decoded)) = records.iter().find(|(name, _)| *name == block) else {
            continue; // Malformed block: header issues already report it.
        };
        for (index, r) in decoded.iter().enumerate() {
            let source = |guid: [u8; 16], spawned: &BTreeSet<[u8; 16]>| {
                if guid == [0; 16] {
                    SavegameTargetSource::Null
                } else if spawned.contains(&guid) {
                    SavegameTargetSource::SavedEarlier
                } else if live.contains(&guid) {
                    SavegameTargetSource::Project
                } else if ctx.templates.contains(&guid) {
                    SavegameTargetSource::Template
                } else if removed.contains(&guid) {
                    SavegameTargetSource::Removed
                } else {
                    SavegameTargetSource::Missing
                }
            };
            let parent = source(r.parent_id.guid, &spawned);
            let creator = source(r.creator_id.guid, &spawned);
            let outcome = if r.native_savegame_entity {
                match source(r.id.guid, &spawned) {
                    SavegameTargetSource::Project | SavegameTargetSource::SavedEarlier => {
                        SavegameRecordOutcome::Applied
                    }
                    _ => SavegameRecordOutcome::MissingSelf,
                }
            } else {
                match creator {
                    SavegameTargetSource::Template => SavegameRecordOutcome::Spawned {
                        attached: matches!(
                            parent,
                            SavegameTargetSource::Project | SavegameTargetSource::SavedEarlier
                        ),
                    },
                    SavegameTargetSource::Project | SavegameTargetSource::SavedEarlier => {
                        SavegameRecordOutcome::UncertainCreator
                    }
                    _ => SavegameRecordOutcome::MissingCreator,
                }
            };
            if matches!(outcome, SavegameRecordOutcome::Spawned { .. }) && r.id.guid != [0; 16] {
                spawned.insert(r.id.guid);
            }
            visits.entry((block.to_owned(), index)).or_default().push((
                SavegameRecordVisit {
                    step,
                    outcome,
                    parent,
                    creator,
                },
                uncertain,
            ));
        }
    }
    let unread_blocks = save
        .layers()
        .iter()
        .filter(|l| !read.contains(&l.filename))
        .map(|l| l.filename.clone())
        .collect();
    (
        SavegameLoadState {
            layers,
            removed_kills,
            unread_blocks,
            issues,
        },
        visits,
    )
}

impl EditPlan {
    /// Replays the native load order of `save` over the original and final graphs.
    /// Builds on identity diagnostics; never writes or migrates the save.
    pub fn savegame_impact_with_load_order(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
        save: &SaveGame,
    ) -> Result<SavegameImpactReport> {
        let mut report = self.savegame_impact_with_identities(vfs, refs, save)?;
        let final_refs = self.preview_references(refs)?;
        let ids = report.identity_diagnostics.as_ref().unwrap();
        let guids = |ids: EntityIds| ids.into_keys().collect::<BTreeSet<_>>();
        let before = Inputs {
            entities: guids(scoped_ids(refs, &ids.scope_before)),
            templates: guids(template_ids(refs)),
            candidates: &ids.scope_before,
        };
        let after = Inputs {
            entities: guids(scoped_ids(&final_refs, &ids.scope_after)),
            templates: guids(template_ids(&final_refs)),
            candidates: &ids.scope_after,
        };
        let records: Records = save
            .layers()
            .iter()
            .filter_map(|l| match save.entity_records(&l.filename) {
                Ok(Some(r)) => Some((l.filename.as_str(), r)),
                _ => None,
            })
            .collect();
        let (state_before, mut visits_before) =
            replay(&report.world_before, &before, save, &records);
        let (state_after, mut visits_after) = replay(&report.world_after, &after, save, &records);
        let mut out = Vec::new();
        for (layer, decoded) in &records {
            for (record, r) in decoded.iter().enumerate() {
                let key = ((*layer).to_owned(), record);
                let (b, a) = (
                    visits_before.remove(&key).unwrap_or_default(),
                    visits_after.remove(&key).unwrap_or_default(),
                );
                out.push(SavegameRecordLoad {
                    layer: (*layer).to_owned(),
                    record,
                    native_savegame_entity: r.native_savegame_entity,
                    uncertain: b.iter().chain(&a).any(|(_, u)| *u),
                    before: b.into_iter().map(|(v, _)| v).collect(),
                    after: a.into_iter().map(|(v, _)| v).collect(),
                });
            }
        }
        let outcomes = |v: &[SavegameRecordVisit]| {
            v.iter()
                .map(|v| (v.outcome, v.parent, v.creator))
                .collect::<Vec<_>>()
        };
        let changed_records = out
            .iter()
            .filter(|r| outcomes(&r.before) != outcomes(&r.after))
            .count();
        report.load_diagnostics = Some(SavegameLoadDiagnostics {
            assumptions: LOAD_MODEL_ASSUMPTIONS,
            before: state_before,
            after: state_after,
            records: out,
            changed_records,
        });
        Ok(report)
    }
}
