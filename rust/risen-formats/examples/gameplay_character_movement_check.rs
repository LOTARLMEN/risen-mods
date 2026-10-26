//! Actual constrained movement plans and staged saves; never installs game data.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, same_outside};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, character_movement as movement},
    references,
    vfs::GameVfs,
};
use std::collections::{BTreeMap, BTreeSet};
const CLASS: &str = "gCCharacterMovement_PS";
const SPEEDS: &[&str] = &["ForwardSpeedMax", "StrafeSpeedMax", "BackwardSpeedMax"];
type Pool = BTreeMap<Vec<Vec<u8>>, Vec<(Vec<u8>, Donor)>>;
type UpgradePool = Vec<(BTreeMap<String, Vec<u8>>, Donor)>;
fn values(d: &Document, at: usize) -> BTreeMap<String, Vec<u8>> {
    d.object(at, CLASS)
        .body
        .unwrap()
        .props
        .list
        .into_iter()
        .map(|p| (d.strings()[p.name.0 as usize].clone(), p.value))
        .collect()
}
fn upgrade_donor<'a>(d: &Document, at: usize, pool: &'a UpgradePool) -> &'a Donor {
    let old = values(d, at);
    // Selection is diagnostic: ignore unmapped fields here; the public planner decides
    // about AniVelocityInertia itself. A nonmatching owner still gets a refused probe.
    &pool
        .iter()
        .find(|(current, _)| {
            old.iter()
                .all(|(n, v)| current.get(n).is_none_or(|c| c == v))
        })
        .unwrap_or(&pool[0])
        .1
}
/// Remove the added fields and put back the one dropped natively skipped field.
fn restore_only_added_fields(before: &Document, after: &Document, at: usize) -> Vec<u8> {
    let original = values(before, at);
    let dropped: Vec<_> = before
        .object(at, CLASS)
        .body
        .unwrap()
        .props
        .list
        .into_iter()
        .enumerate()
        .filter(|(_, p)| !values(after, at).contains_key(&before.strings()[p.name.0 as usize]))
        .collect();
    assert!(
        dropped
            .iter()
            .all(|(_, p)| before.strings()[p.name.0 as usize] == "AniVelocityInertia"),
        "upgrade dropped a registered field"
    );
    let mut restored = after.clone();
    let strings = restored.strings().to_vec();
    let objects = match &mut restored {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|p| p.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|p| p.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
    };
    let list = &mut objects.body.as_mut().unwrap().props.list;
    list.retain(|p| original.contains_key(&strings[p.name.0 as usize]));
    for (i, p) in dropped {
        list.insert(i, p);
    }
    restored.truncate_strings(before.strings().len());
    restored.bytes()
}
fn speeds(d: &Document, at: usize) -> Vec<u8> {
    d.object(at, CLASS)
        .body
        .unwrap()
        .props
        .list
        .iter()
        .filter(|p| SPEEDS.contains(&d.strings()[p.name.0 as usize].as_str()))
        .flat_map(|p| p.value.clone())
        .collect()
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    pool: &Pool,
    upgrades: &UpgradePool,
) -> Result<Check<()>, String> {
    let mut check = Check::<()>::default();
    for at in d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
    {
        let sample = format!("{path}#{at}");
        let kind = d.kind();
        *check.owners.entry(kind.into()).or_default() += 1;
        let own = d.donor(at, CLASS)?;
        let noop = d
            .plan(at, &[Edit::Replace(own)], vfs, Some((refs, path)))
            .and_then(|p| {
                if p.after_bytes() != d.bytes() {
                    return Err("no-op changed bytes".into());
                }
                Ok(())
            });
        check.record(format!("{kind}/noop"), noop, &sample);
        let removed = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(removed.is_err(), "unreviewed presence transition accepted");
        check.record(format!("{kind}/remove"), removed, &sample);
        if let Ok(key) = movement::tuning_key(&d.object(at, CLASS), d.strings()) {
            let speed = speeds(d, at);
            for (_, donor) in pool[&key].iter().filter(|(s, _)| *s != speed) {
                let result = d
                    .plan(at, &[Edit::Replace(donor.clone())], vfs, Some((refs, path)))
                    .and_then(|p| {
                        assert_ne!(p.after_bytes(), d.bytes());
                        assert!(p.report().bounds.is_none());
                        let changed = d.applied(p)?;
                        assert!(same_outside(d, &changed, at, CLASS));
                        assert_eq!(
                            movement::tuning_key(&changed.object(at, CLASS), changed.strings())?,
                            key
                        );
                        let parsed = if changed.is_layer() {
                            Document::Layer(
                                risen_formats::lrent::Lrent::read(&changed.bytes())
                                    .map_err(|e| e.to_string())?,
                            )
                        } else {
                            Document::Template(
                                risen_formats::tple::Tple::read(&changed.bytes())
                                    .map_err(|e| e.to_string())?,
                            )
                        };
                        assert_eq!(parsed.bytes(), changed.bytes());
                        Ok(())
                    });
                check.record(format!("{kind}/changed_replace"), result, &sample);
            }
        } else {
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(upgrade_donor(d, at, upgrades).clone())],
                    vfs,
                    Some((refs, path)),
                )
                .and_then(|p| {
                    assert_ne!(p.after_bytes(), d.bytes());
                    assert!(p.report().bounds.is_none());
                    let changed = d.applied(p)?;
                    assert!(same_outside(d, &changed, at, CLASS));
                    assert_eq!(restore_only_added_fields(d, &changed, at), d.bytes());
                    movement::validate_character_movement_donor(
                        &changed.object(at, CLASS),
                        changed.strings(),
                    )?;
                    let reparsed = if changed.is_layer() {
                        Document::Layer(
                            risen_formats::lrent::Lrent::read(&changed.bytes())
                                .map_err(|e| e.to_string())?,
                        )
                    } else {
                        Document::Template(
                            risen_formats::tple::Tple::read(&changed.bytes())
                                .map_err(|e| e.to_string())?,
                        )
                    };
                    assert_eq!(reparsed.bytes(), changed.bytes());
                    Ok(())
                });
            check.record(format!("{kind}/legacy_upgrade"), result, &sample);
        }
    }
    // Presence policy (step 3f): NPC owners without Movement, including the all-peer
    // construction candidate, must refuse an addition from an approved current donor.
    let donor = &pool.values().next().expect("approved donor")[0].1;
    for at in d.owners().filter(|&at| {
        let classes = d.classes(at);
        classes.iter().any(|c| c == "gCNPC_PS") && !classes.iter().any(|c| c == CLASS)
    }) {
        let added = d
            .plan(at, &[Edit::Add(donor.clone())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(added.is_err(), "movement addition accepted");
        check.record(format!("{}/add", d.kind()), added, &format!("{path}#{at}"));
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_character_movement_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut pool = Pool::new();
    let mut upgrades = UpgradePool::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            if let Ok(key) = movement::tuning_key(&d.object(at, CLASS), d.strings()) {
                let speed = speeds(d, at);
                let list = pool.entry(key).or_default();
                if !list.iter().any(|(s, _)| *s == speed) {
                    list.push((speed, d.donor(at, CLASS)?));
                    upgrades.push((values(d, at), d.donor(at, CLASS)?));
                }
            }
        }
    }
    assert_eq!(pool.values().map(Vec::len).sum::<usize>(), 22);
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &pool, &upgrades)
    })? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(
        check.count("layer/changed_replace") > 0,
        "no changed stock operations"
    );
    if let Some(stage) = stage {
        let mut kinds = BTreeSet::new();
        for upgrade in [false, true] {
            for (path, d) in &docs {
                if kinds.contains(&(d.kind(), upgrade)) {
                    continue;
                }
                for at in d
                    .owners()
                    .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
                {
                    let donor = if upgrade {
                        if movement::check_character_movement_schema(
                            &d.object(at, CLASS),
                            d.strings(),
                        )? == movement::MovementLayout::Current
                        {
                            continue;
                        }
                        upgrade_donor(d, at, &upgrades)
                    } else {
                        let Ok(key) = movement::tuning_key(&d.object(at, CLASS), d.strings())
                        else {
                            continue;
                        };
                        let Some((_, donor)) = pool[&key].iter().find(|(s, _)| *s != speeds(d, at))
                        else {
                            continue;
                        };
                        donor
                    };
                    let Ok(p) = d.plan(
                        at,
                        &[Edit::Replace(donor.clone())],
                        &mut vfs,
                        Some((&refs, path)),
                    ) else {
                        continue;
                    };
                    let out = stage.join(format!(
                        "{}-{}.{}",
                        d.kind(),
                        if upgrade { "upgrade" } else { "replace" },
                        if d.is_layer() { "lrent" } else { "tple" }
                    ));
                    assert!(!out.exists(), "use a fresh stage directory");
                    let entry = vfs.find("data/common", path)?;
                    let target = Target::mounted(&vfs, entry, &d.bytes())?;
                    let saved = p.save_plan(&target, Some(&out))?.apply()?;
                    assert_eq!(std::fs::read(&out)?, p.after_bytes());
                    risen_formats::project::restore_documents(
                        &saved.backup.ok_or("missing staged backup")?,
                        false,
                    )?;
                    assert!(!out.exists(), "staged restore did not remove output");
                    assert_eq!(vfs.read(entry)?, d.bytes());
                    check.record(
                        format!(
                            "{}/{}staged_save_restore",
                            d.kind(),
                            if upgrade { "upgrade_" } else { "" }
                        ),
                        Ok(()),
                        &format!("{path}#{at}"),
                    );
                    kinds.insert((d.kind(), upgrade));
                    break;
                }
            }
        }
        let expected: BTreeSet<_> = ["layer", "template"]
            .into_iter()
            .flat_map(|kind| [false, true].map(move |upgrade| (kind, upgrade)))
            .filter(|(kind, upgrade)| {
                check.count(&format!(
                    "{kind}/{}",
                    if *upgrade {
                        "legacy_upgrade"
                    } else {
                        "changed_replace"
                    }
                )) > 0
            })
            .collect();
        assert_eq!(
            kinds, expected,
            "every kind with a successful real operation needs a staged save"
        );
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(
            fresh.read(fresh.find("data/common", path)?)?,
            d.bytes(),
            "input changed"
        );
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
