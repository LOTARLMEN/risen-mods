//! Mounted-corpus Damage/Door operations; never writes game files.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, Merge, same_outside};
use risen_formats::{
    property_sets::{Donor, Edit, damage_door as policy, interaction_script_names},
    references,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
const CLASSES: &[&str] = &["gCDamage_PS", "gCDoor_PS"];
#[derive(Default, Serialize)]
struct Extra {
    donor_policy: BTreeMap<String, usize>,
    addition_candidates: BTreeMap<String, usize>,
}
impl Merge for Extra {
    fn absorb(&mut self, o: Self) {
        self.donor_policy.absorb(o.donor_policy);
        self.addition_candidates.absorb(o.addition_candidates);
    }
}
#[derive(Clone)]
struct Candidate {
    donor: Donor,
    amount: Value,
}
type Pool = BTreeMap<String, Vec<Candidate>>;
fn binding(d: &Document, at: usize, class: &str) -> String {
    let o = d.object(at, class);
    if class == "gCDamage_PS" {
        format!(
            "{class}/{:?}/{:?}",
            o.typed(d.strings(), "DamageType").unwrap(),
            o.typed(d.strings(), "DamageScript").unwrap()
        )
    } else {
        format!("{class}/{:?}", o.typed(d.strings(), "Status").unwrap())
    }
}
fn amount(d: &Document, at: usize, class: &str) -> Value {
    d.object(at, class)
        .typed(
            d.strings(),
            if class == "gCDamage_PS" {
                "DamageAmount"
            } else {
                "Status"
            },
        )
        .unwrap()
}
fn unnamed(d: &Document, at: usize) -> bool {
    let name = match d {
        Document::Layer(l) => l.entities()[at].name,
        Document::Template(t) => t.entities[at].name,
    };
    d.strings()[name.0 as usize].is_empty()
}
fn neutral(d: &Document, at: usize) -> bool {
    let classes = d.classes(at);
    unnamed(d, at)
        && classes
            .iter()
            .all(|c| policy::NEUTRAL_PEERS.contains(&c.as_str()))
        && classes.iter().any(|c| c == "gCInteraction_PS")
        && interaction_script_names(&d.object(at, "gCInteraction_PS"), d.strings())
            .is_ok_and(|v| v.iter().all(|s| s.is_empty()))
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    pool: &Pool,
    neutral_donors: &BTreeMap<String, Donor>,
) -> Result<Check<Extra>, String> {
    let mut check = Check::<Extra>::default();
    let before = d.bytes();
    let kind = d.kind();
    for at in d.owners() {
        let classes = d.classes(at);
        let sample = format!("{path}#{at}");
        if neutral(d, at) {
            for &class in CLASSES {
                *check
                    .extra
                    .addition_candidates
                    .entry(format!("{kind}/{class}"))
                    .or_default() += 1;
                let result = d
                    .plan(
                        at,
                        &[Edit::Add(neutral_donors[class].clone())],
                        vfs,
                        Some((refs, path)),
                    )
                    .and_then(|p| {
                        assert!(p.report().bounds.is_none());
                        let changed = d.applied(p)?;
                        assert!(same_outside(d, &changed, at, class));
                        // Full guarded add/remove saves run in isolated fixtures; this pass
                        // checks each stock addition without installing the staged document.
                        Ok(())
                    });
                check.record(format!("{kind}/{class}/add"), result, &sample);
            }
        }
        for &class in CLASSES.iter().filter(|c| classes.iter().any(|s| s == **c)) {
            *check.owners.entry(format!("{kind}/{class}")).or_default() += 1;
            let own = d.donor(at, class)?;
            let result = d
                .plan(at, &[Edit::Replace(own)], vfs, Some((refs, path)))
                .and_then(|p| {
                    (p.after_bytes() == before)
                        .then_some(())
                        .ok_or("no-op changed bytes".into())
                });
            check.record(format!("{kind}/{class}/noop"), result, &sample);
            if class == "gCDamage_PS"
                && policy::check_damage_schema(&d.object(at, class), d.strings())?
                    == policy::DamageLayout::LegacyWithoutMultiplier
            {
                let result = pool
                    .get(&binding(d, at, class))
                    .and_then(|v| v.iter().find(|v| v.amount == amount(d, at, class)))
                    .ok_or_else(|| {
                        "no current stock donor preserves legacy bindings and amount".to_string()
                    })
                    .and_then(|candidate| {
                        d.plan(
                            at,
                            &[Edit::Replace(candidate.donor.clone())],
                            vfs,
                            Some((refs, path)),
                        )
                    })
                    .and_then(|p| {
                        let changed = d.applied(p)?;
                        assert!(same_outside(d, &changed, at, class));
                        assert_eq!(amount(&changed, at, class), amount(d, at, class));
                        assert_eq!(binding(&changed, at, class), binding(d, at, class));
                        assert_eq!(
                            policy::check_damage_schema(
                                &changed.object(at, class),
                                changed.strings()
                            )?,
                            policy::DamageLayout::Current
                        );
                        Ok(())
                    });
                check.record(format!("{kind}/{class}/legacy_upgrade"), result, &sample);
            }
            let result = d
                .plan(at, &[Edit::Remove(class.into())], vfs, Some((refs, path)))
                .and_then(|p| {
                    assert!(p.report().bounds.is_none());
                    (p.after_bytes() == d.without(at, class).bytes())
                        .then_some(())
                        .ok_or("removal changed unrelated bytes".into())
                });
            check.record(format!("{kind}/{class}/remove"), result, &sample);
            let result = if let Some(candidate) = pool
                .get(&binding(d, at, class))
                .and_then(|v| v.iter().find(|v| v.amount != amount(d, at, class)))
            {
                d.plan(
                    at,
                    &[Edit::Replace(candidate.donor.clone())],
                    vfs,
                    Some((refs, path)),
                )
                .and_then(|p| {
                    assert!(p.report().bounds.is_none());
                    let changed = d.applied(p)?;
                    assert!(same_outside(d, &changed, at, class));
                    assert_eq!(amount(&changed, at, class), candidate.amount);
                    (changed.bytes() != before)
                        .then_some(())
                        .ok_or("replacement was unchanged".into())
                })
            } else {
                Err("no distinct stock value with the same bindings".into())
            };
            check.record(format!("{kind}/{class}/replace"), result, &sample);
        }
    }
    assert_eq!(d.bytes(), before);
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_damage_door_check GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let docs = census::documents(&vfs)?;
    let mut check = Check::<Extra> {
        files: docs.len(),
        ..Default::default()
    };
    let mut pool = Pool::new();
    let mut seen = BTreeMap::<String, BTreeSet<String>>::new();
    let mut neutral_donors = BTreeMap::<String, Donor>::new();
    for (_, d) in &docs {
        for at in d.owners() {
            let classes = d.classes(at);
            for &class in CLASSES.iter().filter(|c| classes.iter().any(|s| s == **c)) {
                let o = d.object(at, class);
                let result = if class == "gCDamage_PS" {
                    policy::validate_damage_donor(&o, d.strings())
                } else {
                    policy::validate_door_donor(&o, d.strings())
                };
                match result {
                    Ok(()) => {
                        *check
                            .extra
                            .donor_policy
                            .entry(format!("{class}/valid"))
                            .or_default() += 1;
                        let binding = binding(d, at, class);
                        let authored = amount(d, at, class);
                        if seen
                            .entry(binding.clone())
                            .or_default()
                            .insert(format!("{authored:?}"))
                        {
                            pool.entry(binding).or_default().push(Candidate {
                                donor: d.donor(at, class)?,
                                amount: authored,
                            });
                        }
                        let neutral = class == "gCDoor_PS"
                            || (matches!(
                                o.typed(d.strings(), "DamageType")?,
                                Value::Enum { value: 0, .. }
                            ) && o.typed(d.strings(), "DamageScript")?
                                == Value::StringProxy(None)
                                && amount(d, at, class) == Value::Integer(0));
                        if neutral && !neutral_donors.contains_key(class) {
                            neutral_donors.insert(class.into(), d.donor(at, class)?);
                        }
                    }
                    Err(e) => {
                        *check
                            .extra
                            .donor_policy
                            .entry(format!("{class}/{e}"))
                            .or_default() += 1;
                    }
                }
            }
        }
    }
    assert_eq!(neutral_donors.len(), 2);
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &pool, &neutral_donors)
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
