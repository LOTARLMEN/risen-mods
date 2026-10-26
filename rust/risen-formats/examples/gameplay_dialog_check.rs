//! Read-only Dialog operations on every mounted owner; no writes to the installation.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, Merge, same_outside};
use risen_formats::{
    property_sets::{Donor, Edit, dialog, interaction_script_names},
    references,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCDialog_PS";
#[derive(Default, Serialize)]
struct Extra {
    donor_policy: BTreeMap<String, usize>,
    addition_candidates: BTreeMap<String, usize>,
    outside_donors_refused: usize,
    layout_only_candidates: usize,
    observed_teach_ranges: BTreeSet<(u32, i32, i32)>,
}
impl Merge for Extra {
    fn absorb(&mut self, o: Self) {
        self.donor_policy.absorb(o.donor_policy);
        self.addition_candidates.absorb(o.addition_candidates);
        self.outside_donors_refused += o.outside_donors_refused;
        self.layout_only_candidates += o.layout_only_candidates;
        self.observed_teach_ranges.extend(o.observed_teach_ranges);
    }
}
#[derive(Clone)]
struct Candidate {
    donor: Donor,
    fingerprint: String,
    teaching: bool,
}
type Pool = BTreeMap<String, Vec<Candidate>>;
fn binding_key(d: &Document, at: usize) -> String {
    let o = d.object(at, CLASS);
    ["PartyEnabled", "MobEnabled", "SlaveryEnabled"]
        .iter()
        .map(|n| format!("{:?}", o.typed(d.strings(), n).unwrap()))
        .collect::<Vec<_>>()
        .join("/")
}
fn fingerprint(d: &Document, at: usize) -> String {
    let o = d.object(at, CLASS);
    let data = dialog::check_dialog_schema(&o, d.strings()).unwrap();
    // Legacy TradeCategory is ignored by the current engine; missing modifiers initialize to 1.
    let sale = o
        .typed(d.strings(), "SaleModifier")
        .unwrap_or(Value::Float(1.0));
    let purchase = o
        .typed(d.strings(), "PurchaseModifier")
        .unwrap_or(Value::Float(1.0));
    format!(
        "{sale:?}/{purchase:?}/{:?}/{:?}/{}",
        o.typed(d.strings(), "TeachEnabled").unwrap(),
        data.teach_skills,
        binding_key(d, at)
    )
}
fn unnamed(d: &Document, at: usize) -> bool {
    let name = match d {
        Document::Layer(l) => l.entities()[at].name,
        Document::Template(t) => t.entities[at].name,
    };
    d.strings()[name.0 as usize].is_empty()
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
        let sample = format!("{path}#{at}");
        if !classes.iter().any(|c| c == CLASS) {
            if classes.iter().any(|c| c == "gCInteraction_PS")
                && unnamed(original, at)
                && !classes
                    .iter()
                    .any(|c| dialog::CHARACTER_PEERS.contains(&c.as_str()))
                && interaction_script_names(
                    &original.object(at, "gCInteraction_PS"),
                    original.strings(),
                )?
                .iter()
                .all(|s| s.is_empty())
            {
                *check
                    .extra
                    .addition_candidates
                    .entry(kind.into())
                    .or_default() += 1;
                let donor = pool
                    .values()
                    .flatten()
                    .find(|d| !d.teaching)
                    .ok_or("missing neutral donor")?;
                let result = original
                    .plan(at, &[Edit::Add(donor.donor.clone())], vfs, project)
                    .and_then(|p| {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        same_outside(original, &changed, at, CLASS)
                            .then_some(())
                            .ok_or("Dialog addition changed unrelated bytes".into())
                    });
                check.record(format!("{kind}/{CLASS}/add"), result, &sample);
            }
            continue;
        }
        *check.owners.entry(format!("{kind}/{CLASS}")).or_default() += 1;
        let own = original.donor(at, CLASS)?;
        let result = original
            .plan(at, &[Edit::Replace(own)], vfs, project)
            .and_then(|p| {
                (p.after_bytes() == before.as_slice())
                    .then_some(())
                    .ok_or("Dialog no-op changed bytes".into())
            });
        check.record(format!("{kind}/{CLASS}/noop"), result, &sample);
        let result = original
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, project)
            .and_then(|p| {
                assert!(p.report().removed_dialog && p.report().bounds.is_none());
                (p.after_bytes() == original.without(at, CLASS).bytes())
                    .then_some(())
                    .ok_or("Dialog removal changed unrelated bytes".into())
            });
        check.record(format!("{kind}/{CLASS}/remove"), result, &sample);
        for donor in outside {
            original
                .plan(at, &[Edit::Replace(donor.clone())], vfs, project)
                .expect_err("outside-policy Dialog donor accepted");
            check.extra.outside_donors_refused += 1;
        }
        let mut result = Err("no compatible stock donor changes Dialog metadata".into());
        let current = fingerprint(original, at);
        if let Some(donors) = pool.get(&binding_key(original, at)) {
            for donor in donors {
                match original.plan(at, &[Edit::Replace(donor.donor.clone())], vfs, project) {
                    Ok(p) if p.after_bytes() != before.as_slice() => {
                        assert!(p.report().bounds.is_none());
                        let changed = original.applied(p)?;
                        assert!(
                            same_outside(original, &changed, at, CLASS),
                            "Dialog replacement changed retained peers/geometry"
                        );
                        let actual = fingerprint(&changed, at);
                        assert_eq!(
                            actual, donor.fingerprint,
                            "replacement does not match donor metadata"
                        );
                        if actual == current {
                            check.extra.layout_only_candidates += 1;
                            continue;
                        }
                        result = Ok(());
                        break;
                    }
                    Ok(_) => {}
                    Err(e) => result = Err(e),
                }
            }
        }
        check.record(format!("{kind}/{CLASS}/replace"), result, &sample);
    }
    assert_eq!(original.bytes(), before);
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_dialog_check GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let docs = census::documents(&vfs)?;
    let mut check = Check::<Extra> {
        files: docs.len(),
        ..Default::default()
    };
    let mut pool = Pool::new();
    let mut seen = BTreeMap::<String, BTreeSet<String>>::new();
    let mut outside = Vec::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&i| d.classes(i).iter().any(|c| c == CLASS))
        {
            let o = d.object(at, CLASS);
            let data = dialog::check_dialog_schema(&o, d.strings())?;
            check
                .extra
                .observed_teach_ranges
                .extend(data.teach_skills.iter().map(|r| (r.skill, r.min, r.max)));
            match dialog::validate_dialog_donor(&o, d.strings()) {
                Ok(data) => {
                    *check.extra.donor_policy.entry("valid".into()).or_default() += 1;
                    let key = binding_key(d, at);
                    let fp = fingerprint(d, at);
                    if seen.entry(key.clone()).or_default().insert(fp.clone()) {
                        let teaching = !data.teach_skills.is_empty()
                            || o.typed(d.strings(), "TeachEnabled")? == Value::Bool(true);
                        pool.entry(key).or_default().push(Candidate {
                            donor: d.donor(at, CLASS)?,
                            fingerprint: fp,
                            teaching,
                        });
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
    assert_eq!(
        check.extra.observed_teach_ranges,
        dialog::TEACH_RANGES.iter().copied().collect(),
        "reviewed range table differs from corpus"
    );
    assert!(!pool.is_empty() && !outside.is_empty());
    for donors in pool.values_mut() {
        donors.sort_by(|a, b| (a.teaching, &a.fingerprint).cmp(&(b.teaching, &b.fingerprint)));
    }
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
            "input changed: {path}"
        );
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
