//! Read-only NPC operation census on every mounted owner. Stock actors retain their character
//! peers and appearance. Metadata add/remove is exercised by isolated integration fixtures;
//! stock metadata-add candidates, if any, are counted here, not assumed to exist.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, Merge, same_outside};
use risen_formats::{
    property_sets::{Donor, Edit, npc},
    references,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNPC_PS";
type Pool = BTreeMap<String, Vec<Donor>>;
#[derive(Default, Serialize)]
struct Extra {
    donor_policy: BTreeMap<String, usize>,
    addition_candidates: BTreeMap<String, usize>,
    outside_donors_refused: usize,
    /// Compatible replacements that change only the NPC wrapper/class version are not
    /// counted as changed gameplay replacements; try another donor instead.
    version_only_candidates: usize,
}
impl Merge for Extra {
    fn absorb(&mut self, other: Self) {
        self.donor_policy.absorb(other.donor_policy);
        self.addition_candidates.absorb(other.addition_candidates);
        self.outside_donors_refused += other.outside_donors_refused;
        self.version_only_candidates += other.version_only_candidates;
    }
}
fn fingerprint(d: &Document, at: usize) -> String {
    let o = d.object(at, CLASS);
    o.body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .map(|p| {
            format!(
                "{}={:?}",
                d.strings()[p.name.0 as usize],
                p.typed(d.strings()).unwrap()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    original: &Document,
    pool: &Pool,
    outside: &[Donor],
) -> Result<Check<Extra>, String> {
    let mut check = Check::<Extra>::default();
    let before = original.bytes();
    let kind = original.kind();
    let project = Some((refs, path));
    for at in original.owners() {
        let classes = original.classes(at);
        if !classes.iter().any(|c| c == CLASS) {
            if classes.iter().any(|c| c == "gCInventory_PS")
                && classes.iter().any(|c| c == "gCInteraction_PS")
                && !classes
                    .iter()
                    .any(|c| npc::CHARACTER_PEERS.contains(&c.as_str()))
            {
                *check
                    .extra
                    .addition_candidates
                    .entry(kind.into())
                    .or_default() += 1;
                let donor = pool.values().next().unwrap()[0].clone();
                let result = original
                    .plan(at, &[Edit::Add(donor)], vfs, project)
                    .and_then(|p| {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        assert!(
                            same_outside(original, &changed, at, CLASS),
                            "NPC replacement changed peers/geometry or unrelated bytes"
                        );
                        let mut expected = original.clone();
                        if let Some(flag) = expected.geometry_flag(at) {
                            *flag = 1;
                        }
                        same_outside(&expected, &changed, at, CLASS)
                            .then_some(())
                            .ok_or(
                                "addition changed more than NPC (or expected geometry flag)".into(),
                            )
                    });
                check.record(
                    format!("{kind}/{CLASS}/add"),
                    result,
                    &format!("{path}#{at}"),
                );
            }
            continue;
        }
        let sample = format!("{path}#{at}");
        *check.owners.entry(format!("{kind}/{CLASS}")).or_default() += 1;
        let own = original.donor(at, CLASS)?;
        let result = original
            .plan(at, &[Edit::Replace(own)], vfs, project)
            .and_then(|p| {
                (p.after_bytes() == before.as_slice())
                    .then_some(())
                    .ok_or("no-op replacement changed bytes".into())
            });
        check.record(format!("{kind}/{CLASS}/noop"), result, &sample);
        let result = original
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, project)
            .and_then(|p| {
                assert!(p.report().removed_npc && p.report().bounds.is_none());
                (p.after_bytes() == original.without(at, CLASS).bytes())
                    .then_some(())
                    .ok_or("removal changed more than NPC".into())
            });
        check.record(format!("{kind}/{CLASS}/remove"), result, &sample);
        for donor in outside {
            original
                .plan(at, &[Edit::Replace(donor.clone())], vfs, project)
                .expect_err("NPC donor outside the policy accepted");
            check.extra.outside_donors_refused += 1;
        }
        let object = original.object(at, CLASS);
        let key = npc::appearance_key(&object, original.strings());
        let donors = key.as_ref().ok().and_then(|k| pool.get(k));
        let mut result = Err("no compatible stock donor changes NPC metadata".into());
        if let Some(donors) = donors {
            for donor in donors {
                match original.plan(at, &[Edit::Replace(donor.clone())], vfs, project) {
                    Ok(p) if p.after_bytes() != before.as_slice() => {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        if fingerprint(original, at) == fingerprint(&changed, at) {
                            check.extra.version_only_candidates += 1;
                            continue;
                        }
                        result = Ok(());
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => result = Err(e),
                }
            }
        } else if let Err(e) = npc::validate_npc_donor(&object, original.strings()) {
            result = Err(e);
        }
        check.record(format!("{kind}/{CLASS}/replace"), result, &sample);
    }
    assert_eq!(original.bytes(), before);
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("gameplay_npc_check GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let docs = census::documents(&vfs)?;
    let mut check = Check::<Extra> {
        files: docs.len(),
        ..Default::default()
    };
    let mut pool = Pool::new();
    let mut fingerprints: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut outside = Vec::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&i| d.classes(i).iter().any(|c| c == CLASS))
        {
            let object = d.object(at, CLASS);
            match npc::validate_npc_donor(&object, d.strings()) {
                Ok(_) => {
                    *check.extra.donor_policy.entry("valid".into()).or_default() += 1;
                    let key = npc::appearance_key(&object, d.strings())?;
                    let list = pool.entry(key.clone()).or_default();
                    if list.len() < 4
                        && fingerprints
                            .entry(key)
                            .or_default()
                            .insert(fingerprint(d, at))
                    {
                        list.push(d.donor(at, CLASS)?);
                    }
                }
                Err(e) => {
                    *check.extra.donor_policy.entry(e).or_default() += 1;
                    if outside.len() < 4 {
                        outside.push(d.donor(at, CLASS)?);
                    }
                }
            }
        }
    }
    assert!(!pool.is_empty() && !outside.is_empty());
    // Corpus enum values are covered by the catalogue; no observed number enlarges it.
    assert!(!docs.is_empty());
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &pool, &outside)
    })? {
        check.merge(part);
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(
            fresh.read(fresh.find("data/common", path)?)?,
            d.bytes(),
            "{path}: input changed"
        );
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
