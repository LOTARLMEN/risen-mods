//! Physical removal of project documents. A loose override is only removed: original PAK
//! files are never touched, so removing an override of a packed file reveals that copy.
use super::*;

impl Index {
    /// Delete a loose-only project document (no packed copy) from the mounted game.
    /// The final transaction must leave every untouched registration resolving as before,
    /// so unregister the file first (`then`); a nonempty layer gets the GUID/name assessment.
    pub fn delete_file(&self, vfs: &GameVfs, spec: &str) -> Result<EditPlan> {
        let (path, revealed) = self.mounted_override(vfs, spec)?;
        if revealed.is_some() {
            return Err(format!(
                "{path}: a packed copy exists; removing the override reveals it (revert_override)"
            ));
        }
        self.removal(&path, None)
    }

    /// Remove a loose override of a packed document, so the game serves the archive copy.
    /// The revealed copy is assessed like an edit to the override's contents: a reference
    /// already missing at the same owner/field may stay, a newly unresolved one refuses.
    pub fn revert_override(&self, vfs: &GameVfs, spec: &str) -> Result<EditPlan> {
        let (path, revealed) = self.mounted_override(vfs, spec)?;
        let revealed = revealed.ok_or(format!("{path}: no packed copy behind the override"))?;
        document::validate(&path, &revealed).map_err(|e| format!("{path}: packed copy: {e}"))?;
        let mut plan = self.removal(&path, Some(revealed.into()))?;
        plan.preserve_missing();
        Ok(plan)
    }

    fn mounted_override(&self, vfs: &GameVfs, spec: &str) -> Result<(String, Option<Vec<u8>>)> {
        let path = self.unique(kind(&spec.to_ascii_lowercase())?, spec)?;
        let entry = vfs.find(PROJECTS, &path).map_err(|e| e.to_string())?;
        if !matches!(entry.source, vfs::Source::Loose(_)) {
            return Err(format!("{path}: archive-only file; PAK contents are never removed"));
        }
        if vfs.read(entry).map_err(|e| e.to_string())? != self.documents[&path].baseline.as_ref() {
            return Err(format!("{path}: registry baseline differs from the mounted file"));
        }
        let revealed = vfs
            .revealed(entry)
            .map(|e| vfs.read(e))
            .transpose()
            .map_err(|e| e.to_string())?;
        Ok((path, revealed))
    }
}
