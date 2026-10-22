//! Read-only correspondence, not a simulation of native post-read hooks or saved values.
use super::*;
use crate::{
    bin_io::Writer, lrent::Lrent, props::PropertyObject, references, savegame::SaveGame, strs,
};
use std::ops::Range;

type CanonicalInput = (Vec<u8>, Vec<String>);

#[derive(Debug, Serialize)]
pub struct SavegamePayloadDiagnostics {
    pub records: Vec<SavegamePayloadRecord>,
    /// Includes malformed blocks: no silently omitted record family.
    pub header_issues: Vec<SavegameRecordIssue>,
}

#[derive(Debug, Serialize)]
pub struct SavegamePayloadRecord {
    pub layer: String,
    pub record: usize,
    pub range: Range<usize>,
    /// A formerly present project entity has no candidate in the final world's inputs.
    /// Runtime-spawned entities without a project self-ID do not meet this condition.
    pub orphaned_by_plan: bool,
    pub sets: Vec<SavegameSetImpact>,
    pub uncertainties: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameProjectProperty {
    pub index: usize,
    pub name: String,
    pub ty: String,
    pub version: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct SavegameProjectSet {
    pub document: String,
    pub entity: usize,
    pub set: usize,
    pub class_version: u16,
    pub properties: Vec<SavegameProjectProperty>,
    pub comparison_issues: Vec<String>,
    #[serde(skip)]
    canonical: Option<CanonicalInput>,
}

#[derive(Debug, Serialize)]
pub struct SavegamePropertyImpact {
    pub index: usize,
    pub name: String,
    pub ty: String,
    pub version: u16,
    pub range: Range<usize>,
    /// Indices in the corresponding project-set candidate's properties array.
    /// One list per candidate, preserving duplicates and empty matches.
    pub before: Vec<Vec<usize>>,
    pub after: Vec<Vec<usize>>,
    pub orphaned_by_plan: bool,
    pub uncertainties: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SavegameSectorCandidate {
    pub index: usize,
    pub name: String,
    pub resolution: Resolution,
    pub selected_by_world: bool,
    pub startup_enabled: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct SavegameSectorImpact {
    pub entry: usize,
    pub name: String,
    pub enabled: bool,
    pub range: Range<usize>,
    pub before: Vec<SavegameSectorCandidate>,
    pub after: Vec<SavegameSectorCandidate>,
    pub binding_changed: bool,
    pub orphaned_by_plan: bool,
    /// Authored persistence of this owner, separate from the saved enabled flag.
    pub project_entries_before: Vec<PersistedSector>,
    pub project_entries_after: Vec<PersistedSector>,
    pub project_entries_changed: bool,
    pub uncertainties: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct SavegameSetImpact {
    pub index: usize,
    pub type_id: u8,
    pub version: u16,
    pub class_name: Option<String>,
    pub range: Range<usize>,
    pub before: Vec<SavegameProjectSet>,
    pub after: Vec<SavegameProjectSet>,
    pub orphaned_by_plan: bool,
    /// Only unique, reviewed canonical project inputs can be compared. This compares
    /// baseline/final authoring inputs, never the save's historical project or native state.
    pub project_input_changed: Option<bool>,
    pub properties: Vec<SavegamePropertyImpact>,
    pub sector_entries: Vec<SavegameSectorImpact>,
    pub opaque_ranges: Vec<Range<usize>>,
    pub uncertainties: Vec<String>,
    /// Reviewed wire references only; presence does not certify native target resolution.
    pub reference_scan: Option<crate::savegame::SavedReferenceScan>,
}

type SetInputs = BTreeMap<([u8; 16], String), Vec<SavegameProjectSet>>;

fn canonical(
    object: &PropertyObject,
    strings: &[String],
) -> (Option<CanonicalInput>, Vec<String>) {
    let mut object = object.clone();
    let mut remap = strs::Remap::new(&[], strings);
    let mut f = |s: &mut crate::archive::StrRef| remap.remap(s);
    let mut walk = strs::StrWalk::new(strings, &mut f);
    walk.object(&mut object);
    let issues = walk.unknown;
    let mut issues: Vec<_> = issues.into_iter().map(|i| format!("{i:?}")).collect();
    let table = match remap.finish() {
        Ok(table) => table,
        Err(error) => {
            issues.push(error);
            Vec::new()
        }
    };
    let mut w = Writer::default();
    object.write(&mut w);
    (issues.is_empty().then_some((w.buf, table)), issues)
}

fn inputs(graph: &Index, scope: &[SavegameLayerCandidate]) -> Result<SetInputs> {
    let mut out = SetInputs::new();
    for candidate in scope {
        let layer = Lrent::read(&graph.documents[&candidate.document].baseline)
            .map_err(|e| e.to_string())?;
        for (entity, owner) in layer.entities().iter().enumerate() {
            if owner.id.guid == [0; 16] {
                continue;
            }
            for (set, value) in owner.property_sets.iter().enumerate() {
                let Some(body) = &value.object.body else {
                    continue;
                };
                let class = value.object.class(layer.strings()).to_owned();
                let (canonical, comparison_issues) = canonical(&value.object, layer.strings());
                let canonical = canonical.map(|(bytes, strings)| {
                    let mut w = Writer::default();
                    w.u16(value.unknown);
                    w.bytes(&bytes);
                    w.u32(value.magic);
                    (w.buf, strings)
                });
                let properties = body
                    .props
                    .list
                    .iter()
                    .enumerate()
                    .map(|(index, p)| SavegameProjectProperty {
                        index,
                        name: layer.archive.str(p.name).to_owned(),
                        ty: layer.archive.str(p.ty).to_owned(),
                        version: p.version,
                    })
                    .collect();
                out.entry((owner.id.guid, class))
                    .or_default()
                    .push(SavegameProjectSet {
                        document: candidate.document.clone(),
                        entity,
                        set,
                        class_version: body.class_version,
                        properties,
                        canonical,
                        comparison_issues,
                    });
            }
        }
    }
    Ok(out)
}

fn sectors(world: &SavegameWorldInputs, name: &str) -> Vec<SavegameSectorCandidate> {
    world
        .view
        .iter()
        .flat_map(|v| v.sectors.iter().enumerate())
        .filter(|(_, s)| s.name.eq_ignore_ascii_case(name))
        .map(|(index, s)| SavegameSectorCandidate {
            index,
            name: s.name.clone(),
            resolution: s.sector.clone(),
            selected_by_world: s.selected_by_world,
            startup_enabled: s.sector_startup_enabled,
        })
        .collect()
}

fn persistence_entries(
    graph: &Index,
    scope: &[SavegameLayerCandidate],
    owner: &str,
    name: &str,
) -> Vec<PersistedSector> {
    graph
        .sector_persistence()
        .iter()
        .filter(|e| {
            e.owner == owner
                && e.spelling.eq_ignore_ascii_case(name)
                && scope.iter().any(|s| s.document == e.layer)
        })
        .cloned()
        .collect()
}

fn entry_values(entries: &[PersistedSector]) -> Vec<(&str, bool)> {
    entries
        .iter()
        .map(|e| (e.spelling.as_str(), e.enabled))
        .collect()
}

impl EditPlan {
    /// Include every decoded envelope/set/property, plus explicit uncertainty for opaque,
    /// malformed, unbound or ambiguous data. Retains the existing baseline guards.
    /// The result does not certify runtime loading and never modifies a savegame.
    pub fn savegame_impact_with_payloads(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
        save: &SaveGame,
    ) -> Result<SavegameImpactReport> {
        let mut report = self.savegame_impact_with_identities(vfs, refs, save)?;
        let ids = report.identity_diagnostics.as_ref().unwrap();
        let baseline = self.preview_baseline()?;
        let final_graph = self.preview()?;
        let before = inputs(&baseline, &ids.scope_before)?;
        let after = inputs(&final_graph, &ids.scope_after)?;
        let mut records = Vec::new();
        let mut identity_index = 0;
        for layer in save.layers() {
            let Ok(Some(raw)) = save.entity_records(&layer.filename) else {
                continue;
            };
            for (record, raw) in raw.iter().enumerate() {
                let identity = &ids.records[identity_index];
                identity_index += 1;
                let orphaned_by_plan =
                    !identity.entity.before.is_empty() && identity.entity.after.is_empty();
                let mut item = SavegamePayloadRecord {
                    layer: layer.filename.clone(),
                    record,
                    range: raw.range(),
                    orphaned_by_plan,
                    sets: Vec::new(),
                    uncertainties: Vec::new(),
                };
                if !raw.native_savegame_entity {
                    item.uncertainties.push(
                        "spawned entity: creator/template and native post-read state not resolved"
                            .into(),
                    );
                }
                if identity.entity.before.len() != 1 || identity.entity.after.len() != 1 {
                    item.uncertainties.push("project owner missing or ambiguous before/after; saved-only and runtime targets not resolved".into());
                }
                if !report.world_before.issues.is_empty()
                    || !report.world_after.issues.is_empty()
                    || ids
                        .scope_before
                        .iter()
                        .chain(&ids.scope_after)
                        .any(|c| c.filename_uncertain)
                {
                    item.uncertainties.push("world registrations or filename scope uncertain; see world/identity diagnostics".into());
                }
                match raw.decode_payload() {
                    Err(e) => item
                        .uncertainties
                        .push(format!("entity payload undecoded: {e}")),
                    Ok(None) => item
                        .uncertainties
                        .push("empty saved entity payload (placeholder)".into()),
                    Ok(Some(payload)) => {
                        for (index, saved) in payload.sets.iter().enumerate() {
                            let class_name = saved.profile().map(|p| p.class_name.clone());
                            let key = (raw.id.guid, class_name.clone().unwrap_or_default());
                            let old = before.get(&key).cloned().unwrap_or_default();
                            let new = after.get(&key).cloned().unwrap_or_default();
                            let project_input_changed = match (old.as_slice(), new.as_slice()) {
                                ([a], [b]) => a
                                    .canonical
                                    .as_ref()
                                    .zip(b.canonical.as_ref())
                                    .map(|(a, b)| a != b),
                                _ => None,
                            };
                            let mut set = SavegameSetImpact {
                                index,
                                type_id: saved.type_id,
                                version: saved.version,
                                class_name,
                                range: saved.range(),
                                orphaned_by_plan: orphaned_by_plan
                                    || (!old.is_empty() && new.is_empty()),
                                before: old,
                                after: new,
                                project_input_changed,
                                properties: Vec::new(),
                                sector_entries: Vec::new(),
                                opaque_ranges: Vec::new(),
                                uncertainties: Vec::new(),
                                reference_scan: None,
                            };
                            match saved.references() {
                                Ok(scan) => set.reference_scan = Some(scan),
                                Err(error) => set.uncertainties.push(format!("saved references undecoded: {error}")),
                            }
                            if set.before.len() != 1
                                || set.after.len() != 1
                                || identity.entity.before.len() != 1
                                || identity.entity.after.len() != 1
                            {
                                set.uncertainties.push(
                                    "project owner/set missing or ambiguous before/after".into(),
                                );
                            }
                            if project_input_changed.is_none() {
                                set.uncertainties.push("project set input comparison unavailable; see candidate comparison issues".into());
                            }
                            if payload
                                .sets
                                .iter()
                                .filter(|s| s.type_id == saved.type_id)
                                .count()
                                > 1
                            {
                                set.uncertainties.push(
                                    "duplicate saved type ID; native dispatch order not resolved"
                                        .into(),
                                );
                            }
                            match saved.object() {
                                Err(e) => {
                                    set.uncertainties
                                        .push(format!("saved object undecoded: {e}"));
                                    set.opaque_ranges
                                        .push(saved.range().start + 7..saved.range().end);
                                }
                                Ok(None) => {
                                    set.uncertainties.push(
                                        "native or unknown saved encoding remains opaque".into(),
                                    );
                                    set.opaque_ranges
                                        .push(saved.range().start + 7..saved.range().end);
                                }
                                Ok(Some(accessor)) => {
                                    if let Some(object) = accessor.object {
                                        for (index, p) in object.properties.iter().enumerate() {
                                            let matches = |sets: &[SavegameProjectSet]| {
                                                sets.iter()
                                                    .map(|s| {
                                                        s.properties
                                                            .iter()
                                                            .filter(|q| {
                                                                q.name == p.name && q.ty == p.ty
                                                            })
                                                            .map(|q| q.index)
                                                            .collect::<Vec<_>>()
                                                    })
                                                    .collect::<Vec<_>>()
                                            };
                                            let old = matches(&set.before);
                                            let new = matches(&set.after);
                                            let mut uncertainties = vec!["saved value semantics not reviewed; input correspondence only".into()];
                                            if old.len() != 1
                                                || new.len() != 1
                                                || old.iter().chain(&new).any(|p| p.len() != 1)
                                            {
                                                uncertainties.push("project property missing or ambiguous before/after".into());
                                            }
                                            set.properties.push(SavegamePropertyImpact {
                                                index,
                                                name: p.name.clone(),
                                                ty: p.ty.clone(),
                                                version: p.version,
                                                range: p.range.clone(),
                                                orphaned_by_plan: set.orphaned_by_plan
                                                    || (old.iter().any(|x| !x.is_empty())
                                                        && new.iter().all(|x| x.is_empty())),
                                                before: old,
                                                after: new,
                                                uncertainties,
                                            });
                                        }
                                        match saved.sector_persistence() {
                                            Ok(Some(entries)) => {
                                                for (entry, e) in entries.iter().enumerate() {
                                                    let old =
                                                        sectors(&report.world_before, &e.name);
                                                    let new = sectors(&report.world_after, &e.name);
                                                    let project_entries_before =
                                                        persistence_entries(
                                                            &baseline,
                                                            &ids.scope_before,
                                                            &raw.id.text(),
                                                            &e.name,
                                                        );
                                                    let project_entries_after = persistence_entries(
                                                        &final_graph,
                                                        &ids.scope_after,
                                                        &raw.id.text(),
                                                        &e.name,
                                                    );
                                                    let mut uncertainties = Vec::new();
                                                    if old.len() != 1
                                                        || new.len() != 1
                                                        || old.iter().chain(&new).any(|s| {
                                                            !matches!(
                                                                s.resolution,
                                                                Resolution::Unique(_)
                                                            )
                                                        })
                                                    {
                                                        uncertainties.push("saved sector name missing, ambiguous or unresolved in world's main list".into());
                                                    }
                                                    if entries
                                                        .iter()
                                                        .filter(|q| {
                                                            q.name.eq_ignore_ascii_case(&e.name)
                                                        })
                                                        .count()
                                                        > 1
                                                    {
                                                        uncertainties.push("duplicate saved sector name; entries remain in saved order".into());
                                                    }
                                                    set.sector_entries.push(SavegameSectorImpact {
                                                        entry,
                                                        name: e.name.clone(),
                                                        enabled: e.enabled,
                                                        range: e.range.clone(),
                                                        binding_changed: old != new,
                                                        orphaned_by_plan: set.orphaned_by_plan
                                                            || (!old.is_empty() && new.is_empty()),
                                                        before: old,
                                                        after: new,
                                                        project_entries_changed: entry_values(
                                                            &project_entries_before,
                                                        ) != entry_values(
                                                            &project_entries_after,
                                                        ),
                                                        project_entries_before,
                                                        project_entries_after,
                                                        uncertainties,
                                                    });
                                                }
                                            }
                                            Err(e) => {
                                                set.uncertainties.push(format!(
                                                    "saved sector persistence undecoded: {e}"
                                                ));
                                                set.opaque_ranges.push(object.class_data_range);
                                            }
                                            Ok(None) => {
                                                set.uncertainties.push(
                                                    "saved class data semantics not reviewed"
                                                        .into(),
                                                );
                                                set.opaque_ranges.push(object.class_data_range);
                                            }
                                        }
                                    } else {
                                        set.uncertainties
                                            .push("empty saved accessor object".into());
                                    }
                                }
                            }
                            item.sets.push(set);
                        }
                    }
                }
                records.push(item);
            }
        }
        let header_issues = ids
            .header_issues
            .iter()
            .map(|e| SavegameRecordIssue {
                layer: e.layer.clone(),
                error: e.error.clone(),
            })
            .collect();
        report.payload_diagnostics = Some(SavegamePayloadDiagnostics {
            records,
            header_issues,
        });
        Ok(report)
    }
}
