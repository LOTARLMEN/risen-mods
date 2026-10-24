//! Read-only gCLock_PS operation census over the mounted corpus. No installation writes.
//! Every real owner gets a no-op replacement, a removal and a changed replacement, each compared
//! byte for byte with the expected document; up to LIMIT (second argument, default 40) non-owners
//! with an Interaction per kind get an addition that must undo exactly through a real removal.
//! Inconsistent stock combinations must be refused as donors (notes/gameplay-lock-review.md).
//! Parallel runner: examples/census/mod.rs.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, Merge, same_outside};
use risen_formats::{
    property_sets::{self as ps, Donor, Edit},
    references,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASSES: &[&str] = &["gCLock_PS"];
/// Distinct donors per class tried for a changed replacement.
const DONORS: usize = 4;

#[derive(Default, Serialize)]
struct Extra {
    /// Inconsistent stock Lock combinations refused as donors.
    inconsistent_donors_refused: usize,
}
impl Merge for Extra {
    fn absorb(&mut self, other: Self) {
        self.inconsistent_donors_refused += other.inconsistent_donors_refused;
    }
}

/// No-op, removal, inconsistent donors and a changed replacement for every real owner.
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    original: &Document,
    donors: &BTreeMap<&str, Vec<Donor>>,
    inconsistent: &[Donor],
) -> Result<Check<Extra>, String> {
    let mut check = Check::<Extra>::default();
    let before = original.bytes();
    let kind = original.kind();
    let project = Some((refs, path));
    for at in original.owners() {
        let classes = original.classes(at);
        let sample = format!("{path}#{at}");
        for &class in CLASSES {
            if !classes.iter().any(|c| c == class) {
                continue;
            }
            *check.owners.entry(format!("{kind}/{class}")).or_default() += 1;
            let d = original.donor(at, class)?;
            let result = original
                .plan(at, &[Edit::Replace(d)], vfs, project)
                .and_then(|p| {
                    (p.after_bytes() == before.as_slice())
                        .then_some(())
                        .ok_or("no-op replacement changed bytes".into())
                });
            check.record(format!("{kind}/{class}/noop"), result, &sample);

            let result = original
                .plan(at, &[Edit::Remove(class.into())], vfs, project)
                .and_then(|p| {
                    assert!(p.report().bounds.is_none());
                    assert!(!p.report().removed_item);
                    (p.after_bytes() == original.without(at, class).bytes())
                        .then_some(())
                        .ok_or("removal changed more than the set".into())
                });
            check.record(format!("{kind}/{class}/remove"), result, &sample);

            for donor in inconsistent {
                let error = original
                    .plan(at, &[Edit::Replace(donor.clone())], vfs, project)
                    .map(|_| ())
                    .expect_err("inconsistent Lock donor accepted");
                assert!(error.contains("combination"), "{error}");
                check.extra.inconsistent_donors_refused += 1;
            }
            let mut result = Err("no donor changes the bytes".to_owned());
            for donor in &donors[class] {
                match original.plan(at, &[Edit::Replace(donor.clone())], vfs, project) {
                    Ok(p) if p.after_bytes() != before.as_slice() => {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        result = same_outside(original, &changed, at, class)
                            .then_some(())
                            .ok_or("replacement changed more than the set".into());
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => result = Err(e),
                }
            }
            check.record(format!("{kind}/{class}/replace"), result, &sample);
        }
    }
    assert_eq!(original.bytes(), before);
    Ok(check)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_lock_check GAME [LIMIT]")?;
    let limit: usize = std::env::args().nth(2).map_or(Ok(40), |a| a.parse())?;
    let mut vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let documents = census::documents(&vfs)?;
    let mut check = Check::<Extra> {
        files: documents.len(),
        ..Default::default()
    };
    let mut inconsistent = Vec::new();
    let donors = census::pick_donors(&documents, CLASSES, DONORS, |document, at, class| {
        if ps::check_lock_schema(&document.object(at, class), document.strings())? {
            return Ok(true);
        }
        inconsistent.push(document.donor(at, class)?);
        Ok(false)
    })?;
    assert_eq!(inconsistent.len(), 3, "stock inconsistent Lock templates");
    for part in census::parallel(&game, &documents, |vfs, path, original| {
        owners(vfs, &refs, path, original, &donors, &inconsistent)
    })? {
        check.merge(part);
    }
    // Additions stop after LIMIT successes per kind, so they run sequentially in document order.
    for (path, original) in &documents {
        let before = original.bytes();
        let kind = original.kind();
        let project = Some((&refs, path.as_str()));
        for at in original.owners() {
            let classes = original.classes(at);
            for &class in CLASSES {
                let key = format!("{kind}/{class}/add");
                if classes.iter().any(|c| c == class)
                    || check.count(&key) >= limit
                    || !classes.iter().any(|c| c == "gCInteraction_PS")
                {
                    continue;
                }
                let donor = donors[class][check.count(&key) % DONORS].clone();
                let result = original
                    .plan(at, &[Edit::Add(donor)], &mut vfs, project)
                    .and_then(|p| {
                        assert!(p.report().bounds.is_none());
                        let mut changed = original.applied(p)?;
                        let p = changed.plan(at, &[Edit::Remove(class.into())], &mut vfs, None)?;
                        changed = changed.applied(p)?;
                        changed.truncate_strings(original.strings().len());
                        (changed.bytes() == before)
                            .then_some(())
                            .ok_or("add/remove cycle differs".into())
                    });
                check.record(key, result, &format!("{path}#{at}"));
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
