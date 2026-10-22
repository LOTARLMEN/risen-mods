//! Diagnostic correspondence of an EditPlan to a concrete save's layers and IDs.
//! Registered inputs are candidates, not proof of native context loading or compatibility.
use super::*;
use crate::{lrent::PropertyId, references, savegame::SaveGame};
mod load;
pub use load::{
    LOAD_MODEL_ASSUMPTIONS, SavegameLayerVisit, SavegameLoadDiagnostics, SavegameLoadLayer,
    SavegameLoadState, SavegameRecordLoad, SavegameRecordOutcome, SavegameRecordVisit,
    SavegameTargetSource,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameLayerCandidate {
    pub document: String,
    /// Mounted basename and SEC spellings. A disagreement is explicit, not normalized away.
    pub filenames: Vec<String>,
    pub filename_uncertain: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameLayerBinding {
    pub exact_candidates: Vec<SavegameLayerCandidate>,
    /// Informational only: native saved-block lookup does not fold case.
    pub case_variant_candidates: Vec<SavegameLayerCandidate>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SavegameWorldInputs {
    pub resolution: Resolution,
    pub view: Option<WorldView>,
    /// Missing/ambiguous registrations, unresolved world inputs and relevant coverage gaps.
    pub issues: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SavegameBlockImpact {
    pub filename: String,
    pub payload_size: u32,
    pub record_count: u32,
    pub before: SavegameLayerBinding,
    pub after: SavegameLayerBinding,
    pub binding_changed: bool,
    /// Compare effective project bytes at any exact/case-variant candidate path.
    /// An unchanged filename does not imply unchanged project input.
    pub project_input_changed: bool,
}

#[derive(Debug, Serialize)]
pub struct SavegameImpactReport {
    pub world_name: String,
    pub world_before: SavegameWorldInputs,
    pub world_after: SavegameWorldInputs,
    /// Selection, startup/SEC flags, registry edges or resolution/coverage changed.
    pub registration_context_changed: bool,
    pub blocks: Vec<SavegameBlockImpact>,
    pub project_layers_without_exact_block: Vec<SavegameLayerCandidate>,
    pub changed_documents: Vec<String>,
    pub removed_id_count: usize,
    pub unindexed_world_ranges: Vec<std::ops::Range<usize>>,
    /// Full entity/property-set contents, beyond the optional checked record headers.
    pub saved_entity_contents_checked: bool,
    /// Full runtime targets, beyond optional project/template/saved GUID candidates.
    pub removed_id_targets_checked: bool,
    pub runtime_compatibility_checked: bool,
    pub savegame_migration_performed: bool,
    /// Opt-in GUID comparison; None for the layer-index-only API.
    pub identity_diagnostics: Option<SavegameIdentityDiagnostics>,
    /// Opt-in set/property correspondence. Opaque semantics remain explicitly uncertain.
    pub payload_diagnostics: Option<super::saved_payloads::SavegamePayloadDiagnostics>,
    /// Opt-in replay of the native load order; assumptions are listed in the result.
    pub load_diagnostics: Option<SavegameLoadDiagnostics>,
}

/// GUID equality ignores PropertyId.extra, as native bCPropertyID equality does.
/// Locations are candidate project entities, not the observed runtime entity map.
#[derive(Debug, Serialize)]
pub struct SavegameIdImpact {
    pub guid: String,
    pub extra: u32,
    pub is_null: bool,
    /// World-scoped project entities; never merged with the template namespace.
    pub before: Vec<IdentityLocation>,
    pub after: Vec<IdentityLocation>,
    pub templates_before: Vec<IdentityLocation>,
    pub templates_after: Vec<IdentityLocation>,
    /// Index into diagnostics.saved_identities, not a runtime lookup result.
    pub saved_identity: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct SavegameRecordLocation {
    pub layer: String,
    pub record: usize,
    pub native_savegame_entity: bool,
}

/// Each non-null saved GUID occurs once here. Keeping matches shared avoids quadratic
/// output for repeated IDs. Record order is file-index order, not native load order.
#[derive(Debug, Serialize)]
pub struct SavegameSavedIdentity {
    pub guid: String,
    pub records: Vec<SavegameRecordLocation>,
    pub removed_entries: Vec<usize>,
}

#[derive(Debug, Serialize)]
pub struct SavegameRecordIdentity {
    pub layer: String,
    pub record: usize,
    pub native_savegame_entity: bool,
    pub payload_size: usize,
    pub entity: SavegameIdImpact,
    /// Native flag=false consumes parent/creator during the template-spawn branch.
    /// Candidates alone do not prove that either target exists at that load step.
    pub parent: SavegameIdImpact,
    pub creator: SavegameIdImpact,
}

#[derive(Debug, Serialize)]
pub struct SavegameRecordIssue {
    pub layer: String,
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct SavegameIdentityDiagnostics {
    /// All main-list layer candidates of this save's world, including unselected ones.
    /// Native existing-ID lookup is global; a transfer need not lose the ID.
    pub scope_before: Vec<SavegameLayerCandidate>,
    pub scope_after: Vec<SavegameLayerCandidate>,
    pub records: Vec<SavegameRecordIdentity>,
    pub removed_ids: Vec<SavegameIdImpact>,
    pub saved_identities: Vec<SavegameSavedIdentity>,
    /// A malformed block yields no partial records and does not suppress other blocks.
    pub header_issues: Vec<SavegameRecordIssue>,
}

type EntityIds = BTreeMap<[u8; 16], Vec<IdentityLocation>>;

fn scoped_ids(refs: &references::Index, scope: &[SavegameLayerCandidate]) -> EntityIds {
    let paths: BTreeSet<_> = scope.iter().map(|c| c.document.as_str()).collect();
    let mut ids = EntityIds::new();
    for node in refs.nodes().filter(|n| paths.contains(n.document.as_str())) {
        ids.entry(node.key.guid)
            .or_default()
            .push(IdentityLocation {
                document: node.document.clone(),
                name: node.name.clone(),
            });
    }
    for locations in ids.values_mut() {
        locations.sort(); // Preserve duplicates; never choose a runtime winner.
    }
    ids
}

fn template_ids(refs: &references::Index) -> EntityIds {
    let mut ids = EntityIds::new();
    for node in refs
        .nodes()
        .filter(|n| n.key.namespace == references::Namespace::Template)
    {
        ids.entry(node.key.guid)
            .or_default()
            .push(IdentityLocation {
                document: node.document.clone(),
                name: node.name.clone(),
            });
    }
    for locations in ids.values_mut() {
        locations.sort();
    }
    ids
}

struct IdCandidates {
    before: EntityIds,
    after: EntityIds,
    templates_before: EntityIds,
    templates_after: EntityIds,
    saved_indices: BTreeMap<[u8; 16], usize>,
}
impl IdCandidates {
    fn impact(&self, id: PropertyId) -> SavegameIdImpact {
        let is_null = id.guid == [0; 16];
        let locations = |ids: &EntityIds| {
            if is_null {
                Vec::new()
            } else {
                ids.get(&id.guid).cloned().unwrap_or_default()
            }
        };
        SavegameIdImpact {
            guid: id.text(),
            extra: id.extra,
            is_null,
            before: locations(&self.before),
            after: locations(&self.after),
            templates_before: locations(&self.templates_before),
            templates_after: locations(&self.templates_after),
            saved_identity: self.saved_indices.get(&id.guid).copied(),
        }
    }
}

fn world_inputs(graph: &Index, name: &str) -> SavegameWorldInputs {
    let spec = if name.to_ascii_lowercase().ends_with(".wrl") {
        name.to_owned()
    } else {
        format!("{name}.wrl")
    };
    let resolution = graph.resolve(FileKind::World, &spec);
    let mut issues = Vec::new();
    let view = match &resolution {
        Resolution::Unique(path) => match graph.world_view(path) {
            Ok(view) => Some(view),
            Err(error) => {
                issues.push(error);
                None
            }
        },
        other => {
            issues.push(format!("savegame world is not unique: {other:?}"));
            None
        }
    };
    let mut paths = BTreeSet::new();
    if let Resolution::Unique(path) = &resolution {
        paths.insert(path.clone());
        for edge in graph.registrations().iter().filter(|e| e.source == *path) {
            match &edge.resolution {
                Resolution::Unique(target) => {
                    paths.insert(target.clone());
                }
                Resolution::Missing if edge.optional => {}
                other => issues.push(format!("world registration {}: {other:?}", edge.spelling)),
            }
        }
    }
    if let Some(view) = &view {
        paths.insert(view.world_data.clone());
        paths.extend(view.local_world_data.iter().cloned());
        for sector in &view.sectors {
            match &sector.sector {
                Resolution::Unique(path) => {
                    paths.insert(path.clone());
                }
                other => issues.push(format!("sector {}: {other:?}", sector.name)),
            }
            for layer in &sector.layers {
                match &layer.resolution {
                    Resolution::Unique(path) => {
                        paths.insert(path.clone());
                    }
                    other => issues.push(format!("layer {}: {other:?}", layer.spelling)),
                }
            }
        }
    }
    issues.extend(
        graph
            .gaps()
            .iter()
            .filter(|g| paths.contains(&g.document))
            .map(|g| format!("{}: {}", g.document, g.reason)),
    );
    SavegameWorldInputs {
        resolution,
        view,
        issues,
    }
}

fn candidates(
    vfs: &GameVfs,
    inputs: &SavegameWorldInputs,
    baseline: &Index,
) -> Result<Vec<SavegameLayerCandidate>> {
    let mut by_path = BTreeMap::<String, (BTreeSet<String>, bool)>::new();
    for sector in inputs.view.iter().flat_map(|v| &v.sectors) {
        for edge in &sector.layers {
            let paths = match &edge.resolution {
                Resolution::Unique(p) => vec![p],
                Resolution::Ambiguous(paths) => paths.iter().collect(),
                _ => Vec::new(),
            };
            for path in paths {
                // Existing files keep mounted spelling. A newly planned file has no
                // mounted entry yet, so retain its planned path and SEC spelling as candidates.
                let filename = if baseline.documents.contains_key(path) {
                    vfs.find(PROJECTS, path)
                        .map_err(|e| e.to_string())?
                        .path
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .to_owned()
                } else {
                    path.rsplit('/').next().unwrap().to_owned()
                };
                let registered = format!("{}.lrent", edge.spelling);
                let (names, uncertain) = by_path.entry(path.clone()).or_default();
                *uncertain |=
                    filename != registered || !matches!(edge.resolution, Resolution::Unique(_));
                names.extend([filename, registered]);
            }
        }
    }
    Ok(by_path
        .into_iter()
        .map(
            |(document, (names, filename_uncertain))| SavegameLayerCandidate {
                document,
                filenames: names.into_iter().collect(),
                filename_uncertain,
            },
        )
        .collect())
}

fn bind(candidates: &[SavegameLayerCandidate], filename: &str) -> SavegameLayerBinding {
    let mut exact_candidates = Vec::new();
    let mut case_variant_candidates = Vec::new();
    for candidate in candidates {
        if candidate.filenames.iter().any(|name| name == filename) {
            exact_candidates.push(candidate.clone());
        } else if candidate
            .filenames
            .iter()
            .any(|name| name.eq_ignore_ascii_case(filename))
        {
            case_variant_candidates.push(candidate.clone());
        }
    }
    SavegameLayerBinding {
        exact_candidates,
        case_variant_candidates,
    }
}

impl EditPlan {
    /// Read-only layer-index diagnosis against this plan's original and final graphs.
    /// Verifies the mounted project baseline; normal reference/save guards are still
    /// required independently. This does not certify entity state, scripts or save loading.
    pub fn savegame_impact(&self, vfs: &GameVfs, save: &SaveGame) -> Result<SavegameImpactReport> {
        let (baseline, final_graph) = (self.preview_baseline()?, self.preview()?);
        baseline.verify_vfs(vfs)?;
        let world_name = save.metadata().world_name.clone();
        let world_before = world_inputs(&baseline, &world_name);
        let world_after = world_inputs(&final_graph, &world_name);
        let before = candidates(vfs, &world_before, &baseline)?;
        let after = candidates(vfs, &world_after, &baseline)?;
        let mut blocks = Vec::new();
        for block in save.layers() {
            let (old, new) = (
                bind(&before, &block.filename),
                bind(&after, &block.filename),
            );
            let project_input_changed = old
                .exact_candidates
                .iter()
                .chain(&old.case_variant_candidates)
                .chain(&new.exact_candidates)
                .chain(&new.case_variant_candidates)
                .any(|c| self.original_bytes(&c.document) != self.final_bytes(&c.document));
            blocks.push(SavegameBlockImpact {
                filename: block.filename.clone(),
                payload_size: block.payload_size,
                record_count: block.record_count,
                binding_changed: old != new,
                before: old,
                after: new,
                project_input_changed,
            });
        }
        let project_layers_without_exact_block = after
            .into_iter()
            .filter(|c| {
                c.filenames
                    .iter()
                    .all(|name| save.layer_bytes(name).is_none())
            })
            .collect();
        let paths: BTreeSet<_> = self
            .changes()
            .keys()
            .map(String::as_str)
            .chain(self.removals().map(|(p, _)| p))
            .collect();
        let changed_documents = paths
            .into_iter()
            .filter(|p| self.original_bytes(p) != self.final_bytes(p))
            .map(str::to_owned)
            .collect();
        Ok(SavegameImpactReport {
            world_name,
            registration_context_changed: world_before != world_after,
            world_before,
            world_after,
            blocks,
            project_layers_without_exact_block,
            changed_documents,
            removed_id_count: save.removed_entities().len(),
            unindexed_world_ranges: save.unindexed_world_ranges().to_vec(),
            saved_entity_contents_checked: false,
            removed_id_targets_checked: false,
            runtime_compatibility_checked: false,
            savegame_migration_performed: false,
            identity_diagnostics: None,
            payload_diagnostics: None,
            load_diagnostics: None,
        })
    }

    /// Also compare self/parent/creator/removed GUIDs with world entities, mounted
    /// templates and a shared saved-record/removed-ID index. Requires the full mounted
    /// reference snapshot. Property sets and actual runtime loading remain unchecked.
    pub fn savegame_impact_with_identities(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
        save: &SaveGame,
    ) -> Result<SavegameImpactReport> {
        let mut report = self.savegame_impact(vfs, save)?;
        refs.verify_registry_scope(vfs)?;
        let final_refs = self.preview_references(refs)?;
        let baseline = self.preview_baseline()?;
        let scope_before = candidates(vfs, &report.world_before, &baseline)?;
        let scope_after = candidates(vfs, &report.world_after, &baseline)?;
        let mut decoded_records = Vec::new();
        let mut header_issues = Vec::new();
        for layer in save.layers() {
            match save.entity_records(&layer.filename) {
                Ok(Some(decoded)) => {
                    decoded_records.extend(
                        decoded
                            .into_iter()
                            .enumerate()
                            .map(|(record, r)| (layer.filename.as_str(), record, r)),
                    );
                }
                Err(error) => header_issues.push(SavegameRecordIssue {
                    layer: layer.filename.clone(),
                    error: error.to_string(),
                }),
                Ok(None) => unreachable!("layer came from the same immutable SaveGame"),
            }
        }
        let mut saved = BTreeMap::<[u8; 16], SavegameSavedIdentity>::new();
        for (layer, record, r) in &decoded_records {
            if r.id.guid != [0; 16] {
                saved
                    .entry(r.id.guid)
                    .or_insert_with(|| SavegameSavedIdentity {
                        guid: r.id.text(),
                        records: Vec::new(),
                        removed_entries: Vec::new(),
                    })
                    .records
                    .push(SavegameRecordLocation {
                        layer: (*layer).to_owned(),
                        record: *record,
                        native_savegame_entity: r.native_savegame_entity,
                    });
            }
        }
        for (entry, id) in save.removed_entities().iter().enumerate() {
            if id.guid != [0; 16] {
                saved
                    .entry(id.guid)
                    .or_insert_with(|| SavegameSavedIdentity {
                        guid: id.text(),
                        records: Vec::new(),
                        removed_entries: Vec::new(),
                    })
                    .removed_entries
                    .push(entry);
            }
        }
        let ids = IdCandidates {
            before: scoped_ids(refs, &scope_before),
            after: scoped_ids(&final_refs, &scope_after),
            templates_before: template_ids(refs),
            templates_after: template_ids(&final_refs),
            saved_indices: saved
                .keys()
                .enumerate()
                .map(|(i, &guid)| (guid, i))
                .collect(),
        };
        let records = decoded_records
            .into_iter()
            .map(|(layer, record, r)| SavegameRecordIdentity {
                layer: layer.to_owned(),
                record,
                native_savegame_entity: r.native_savegame_entity,
                payload_size: r.payload.len(),
                entity: ids.impact(r.id),
                parent: ids.impact(r.parent_id),
                creator: ids.impact(r.creator_id),
            })
            .collect();
        let removed_ids = save
            .removed_entities()
            .iter()
            .map(|&id| ids.impact(id))
            .collect();
        report.identity_diagnostics = Some(SavegameIdentityDiagnostics {
            scope_before,
            scope_after,
            records,
            removed_ids,
            saved_identities: saved.into_values().collect(),
            header_issues,
        });
        Ok(report)
    }
}
