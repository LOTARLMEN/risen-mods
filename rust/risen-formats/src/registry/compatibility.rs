//! Explicit scope for offline authoring and preservation of existing project inputs.
//! A new game does not repair arbitrary script references. No mode migrates saves.
use super::*;
use crate::{
    references,
    script_refs::{Rule, ScriptNames},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum CompatibilityPolicy {
    /// Validated offline authoring. Runtime scripts and existing saved state are not certified.
    OfflineAuthoring,
    /// Keep every existing registry document and bound TPLE byte-identical as served
    /// by the VFS. New files are allowed subject to the usual final graph guards.
    /// This guarantees preservation of those inputs, not arbitrary script behaviour.
    PreserveExistingProject,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DocumentImpact {
    pub path: String,
    pub existed_before: bool,
    pub exists_after: bool,
    /// Compares effective mounted bytes, including the PAK copy a removal reveals.
    pub effective_changed: bool,
    pub removes_override: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct IdentityLocation {
    pub document: String,
    pub name: String,
}

/// Compared by GUID/namespace, independent of entity-array indices. Candidate lists
/// retain duplicate identities rather than choosing one entity by runtime load order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IdentityImpact {
    pub target: references::Key,
    pub before: Vec<IdentityLocation>,
    pub after: Vec<IdentityLocation>,
}

/// A name used by scripts/libraries/native modules whose number of carriers changes: it
/// disappears (`after == 0`), becomes ambiguous (`after > 1`) or is newly captured
/// (`before == 0`); for a same-name group (`Rule::SameNameGroup`) every count change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScriptNameImpact {
    /// The `.wrl` whose loaded entities are counted, or `TEMPLATE_SCOPE`.
    pub scope: String,
    pub name: String,
    /// Carriers of the name within `scope`, compared case-insensitively.
    pub before: usize,
    pub after: usize,
    pub sources: Vec<String>,
    /// How the sources refer to the name (literal, pattern, template property, group).
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompatibilityReport {
    pub documents: Vec<DocumentImpact>,
    pub identities: Vec<IdentityImpact>,
    pub removed_registrations: Vec<Registration>,
    pub added_registrations: Vec<Registration>,
    /// Always false: runtime names beyond the reviewed patterns/rules are not covered.
    pub script_dependencies_checked: bool,
    /// Scanned script modules and compiled libraries; empty when none were given.
    pub script_literal_sources: Vec<String>,
    pub script_names: Vec<ScriptNameImpact>,
    pub savegame_migration_performed: bool,
}

impl CompatibilityReport {
    pub fn existing_project_unchanged(&self) -> bool {
        !self
            .documents
            .iter()
            .any(|d| d.existed_before && d.effective_changed)
    }

    pub fn require(&self, policy: CompatibilityPolicy) -> Result<()> {
        if policy == CompatibilityPolicy::PreserveExistingProject {
            let changed: Vec<_> = self
                .documents
                .iter()
                .filter(|d| d.existed_before && d.effective_changed)
                .map(|d| d.path.as_str())
                .collect();
            if !changed.is_empty() {
                return Err(format!(
                    "PreserveExistingProject refuses changed existing project/template documents: {}. \
                     OfflineAuthoring requires separate script/savegame review; no save migration is available",
                    changed.join(", ")
                ));
            }
            if !self.script_names.is_empty() {
                let names: Vec<_> = self
                    .script_names
                    .iter()
                    .map(|n| format!("{} ({}→{})", n.name, n.before, n.after))
                    .collect();
                return Err(format!(
                    "PreserveExistingProject refuses changed carriers of names used by scripts/libraries: {}",
                    names.join(", ")
                ));
            }
        }
        Ok(())
    }
}

/// Review the report and apply the guarded document plan. All registry/reference
/// guards remain attached when the plan is merged into another document transaction.
pub struct ReviewedSave {
    pub policy: CompatibilityPolicy,
    pub report: CompatibilityReport,
    pub plan: document::Plan,
}

fn identities(index: &references::Index) -> BTreeMap<references::Key, Vec<IdentityLocation>> {
    let mut out = BTreeMap::<_, Vec<_>>::new();
    for node in index.nodes() {
        out.entry(node.key).or_default().push(IdentityLocation {
            document: node.document.clone(),
            name: node.name.clone(),
        });
    }
    for candidates in out.values_mut() {
        candidates.sort();
    }
    out
}

/// Scope of all templates: template names are resolved independently of the loaded world.
pub const TEMPLATE_SCOPE: &str = "<templates>";

/// Worlds that reach each layer through any registration path (ambiguous ones included).
fn layer_worlds(graph: &Index) -> BTreeMap<String, BTreeSet<String>> {
    let mut out = BTreeMap::<String, BTreeSet<String>>::new();
    let layers: BTreeSet<String> = graph
        .files()
        .filter(|f| f.kind == FileKind::Layer)
        .map(|f| f.path.to_ascii_lowercase())
        .collect();
    for world in graph.files().filter(|f| f.kind == FileKind::World) {
        let world = world.path.to_ascii_lowercase();
        let mut seen = BTreeSet::from([world.clone()]);
        let mut frontier = vec![world.clone()];
        while let Some(source) = frontier.pop() {
            for edge in graph
                .registrations()
                .iter()
                .filter(|e| e.source.eq_ignore_ascii_case(&source))
            {
                let targets = match &edge.resolution {
                    Resolution::Unique(p) => vec![p.clone()],
                    Resolution::Ambiguous(paths) => paths.clone(),
                    _ => Vec::new(),
                };
                for target in targets {
                    let target = target.to_ascii_lowercase();
                    if seen.insert(target.clone()) {
                        frontier.push(target);
                    }
                }
            }
        }
        for layer in seen.intersection(&layers) {
            out.entry(layer.clone()).or_default().insert(world.clone());
        }
    }
    out
}

/// Carriers of one name within one scope.
struct Carriers {
    spelling: String,
    count: usize,
    /// Union of the carriers' property set classes.
    classes: BTreeSet<String>,
}

/// (scope, lowercase name) -> carriers. Layers no world reaches are not loaded.
fn name_counts(index: &references::Index, graph: &Index) -> BTreeMap<(String, String), Carriers> {
    let worlds = layer_worlds(graph);
    let mut out = BTreeMap::<_, Carriers>::new();
    for node in index.nodes() {
        let scopes: Vec<String> = if node.key.namespace == references::Namespace::Template {
            vec![TEMPLATE_SCOPE.into()]
        } else {
            worlds
                .get(&node.document.to_ascii_lowercase())
                .into_iter()
                .flatten()
                .cloned()
                .collect()
        };
        for scope in scopes {
            let carriers = out
                .entry((scope, node.name.to_lowercase()))
                .or_insert_with(|| Carriers {
                    spelling: node.name.clone(),
                    count: 0,
                    classes: BTreeSet::new(),
                });
            carriers.count += 1;
            carriers.classes.extend(node.classes.iter().cloned());
        }
    }
    out
}

fn script_impacts(
    before: &references::Index,
    after: &references::Index,
    graphs: (&Index, &Index),
    scripts: &ScriptNames,
) -> Vec<ScriptNameImpact> {
    let (old, new) = (name_counts(before, graphs.0), name_counts(after, graphs.1));
    let keys: BTreeSet<&(String, String)> = old.keys().chain(new.keys()).collect();
    keys.into_iter()
        .filter_map(|key| {
            let (b, a) = (old.get(key), new.get(key));
            let (before, after) = (b.map_or(0, |v| v.count), a.map_or(0, |v| v.count));
            if before == after {
                return None;
            }
            let mut mentions = Vec::new();
            for class in b.into_iter().chain(a).flat_map(|c| &c.classes) {
                mentions.extend(scripts.same_name_group(class));
            }
            if mentions.is_empty() && before > 1 && after > 1 {
                return None; // Ambiguous already: no new single-entity resolution.
            }
            mentions.extend(scripts.matches(&key.1));
            mentions.sort();
            mentions.dedup();
            let sources: BTreeSet<String> = mentions.iter().map(|m| m.source.path.clone()).collect();
            let rules: BTreeSet<Rule> = mentions.iter().map(|m| m.rule).collect();
            (!mentions.is_empty()).then(|| ScriptNameImpact {
                scope: key.0.clone(),
                name: b.or(a).unwrap().spelling.clone(),
                before,
                after,
                sources: sources.into_iter().collect(),
                rules: rules.into_iter().collect(),
            })
        })
        .collect()
}

impl EditPlan {
    /// Compare the final composed transaction to its original snapshots, without
    /// changing the mounted game. Template baselines and layer inputs must match refs.
    /// No script sources are consulted; see `compatibility_with_scripts`.
    pub fn compatibility(&self, refs: &references::Index) -> Result<CompatibilityReport> {
        self.compatibility_with_scripts(refs, &ScriptNames::default())
    }

    /// Also report names used as literals by `scripts` whose carriers disappear,
    /// become ambiguous or are newly captured by the final transaction.
    pub fn compatibility_with_scripts(
        &self,
        refs: &references::Index,
        scripts: &ScriptNames,
    ) -> Result<CompatibilityReport> {
        let final_refs = self.preview_references(refs)?;
        let (before, after) = (self.preview_baseline()?, self.preview()?);
        let mut documents = Vec::new();
        let paths: BTreeSet<&str> = self
            .changes()
            .keys()
            .map(String::as_str)
            .chain(self.removals().map(|(p, _)| p))
            .collect();
        for path in paths {
            let original = self.original_bytes(path);
            let final_bytes = self.final_bytes(path);
            documents.push(DocumentImpact {
                path: path.to_owned(),
                existed_before: original.is_some(),
                exists_after: final_bytes.is_some(),
                effective_changed: original != final_bytes,
                removes_override: self.removals().any(|(p, _)| p == path),
            });
        }
        let script_names = script_impacts(refs, &final_refs, (&before, &after), scripts);
        let old = identities(refs);
        let new = identities(&final_refs);
        let keys: BTreeSet<_> = old.keys().chain(new.keys()).copied().collect();
        let identities = keys
            .into_iter()
            .filter_map(|target| {
                let before = old.get(&target).cloned().unwrap_or_default();
                let after = new.get(&target).cloned().unwrap_or_default();
                (before != after).then_some(IdentityImpact {
                    target,
                    before,
                    after,
                })
            })
            .collect();
        Ok(CompatibilityReport {
            documents,
            identities,
            removed_registrations: before
                .registrations()
                .iter()
                .filter(|r| !after.registrations().contains(r))
                .cloned()
                .collect(),
            added_registrations: after
                .registrations()
                .iter()
                .filter(|r| !before.registrations().contains(r))
                .cloned()
                .collect(),
            script_dependencies_checked: false,
            script_literal_sources: scripts.sources().iter().map(|s| s.path.clone()).collect(),
            script_names,
            savegame_migration_performed: false,
        })
    }

    /// Select the compatibility scope explicitly. A report alone does not authorize
    /// saving: the ordinary full graph/baseline guards still run at save and apply.
    /// Mounted script modules and compiled libraries are indexed for the report;
    /// PreserveExistingProject refuses script-name impacts, OfflineAuthoring reports them.
    pub fn save_with_policy(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
        policy: CompatibilityPolicy,
    ) -> document::Result<ReviewedSave> {
        let scripts = ScriptNames::mounted(vfs)?;
        let report = self.compatibility_with_scripts(refs, &scripts)?;
        report.require(policy)?;
        let plan = self.save(vfs, refs)?;
        Ok(ReviewedSave {
            policy,
            report,
            plan,
        })
    }
}
