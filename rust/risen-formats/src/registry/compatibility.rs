//! Explicit scope for offline authoring and preservation of existing project inputs.
//! A new game does not repair arbitrary script references. No mode migrates saves.
use super::*;
use crate::references;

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

#[derive(Debug, Clone, Serialize)]
pub struct CompatibilityReport {
    pub documents: Vec<DocumentImpact>,
    pub identities: Vec<IdentityImpact>,
    pub removed_registrations: Vec<Registration>,
    pub added_registrations: Vec<Registration>,
    /// The offline reference graph does not inspect arbitrary executable scripts.
    pub script_dependencies_checked: bool,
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

impl EditPlan {
    /// Compare the final composed transaction to its original snapshots, without
    /// changing the mounted game. Template baselines and layer inputs must match refs.
    pub fn compatibility(&self, refs: &references::Index) -> Result<CompatibilityReport> {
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
            savegame_migration_performed: false,
        })
    }

    /// Select the compatibility scope explicitly. A report alone does not authorize
    /// saving: the ordinary full graph/baseline guards still run at save and apply.
    pub fn save_with_policy(
        &self,
        vfs: &GameVfs,
        refs: &references::Index,
        policy: CompatibilityPolicy,
    ) -> document::Result<ReviewedSave> {
        let report = self.compatibility(refs)?;
        report.require(policy)?;
        let plan = self.save(vfs, refs)?;
        Ok(ReviewedSave {
            policy,
            report,
            plan,
        })
    }
}
