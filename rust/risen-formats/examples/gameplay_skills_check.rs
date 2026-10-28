//! Mounted offline Skills operations and optional staged saves; never installs data.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, same_outside};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, skills},
    props::ClassData,
    references,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = skills::CLASS;
const STR: usize = 7;

/// Self-derived donor: the recipient's exact wrapper/state with one STR word changed.
fn with_strength(d: &Document, at: usize, value: impl Fn(i32) -> i32) -> Result<Donor, String> {
    let mut candidate = d.clone();
    let strings = d.strings().to_vec();
    let object = match &mut candidate {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == CLASS)
                .unwrap()
                .object
        }
    };
    let ClassData::Raw(raw) = &mut object.body.as_mut().unwrap().data else {
        return Err("non-raw Skills payload".into());
    };
    let at_word = 2 + STR * 4;
    let old = i32::from_le_bytes(raw[at_word..at_word + 4].try_into().unwrap());
    raw[at_word..at_word + 4].copy_from_slice(&value(old).to_le_bytes());
    candidate.donor(at, CLASS)
}
fn valid_strength(old: i32) -> i32 {
    if old < 200 { old + 1 } else { old - 1 }
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    any_donor: &Donor,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    for at in d.owners() {
        let classes = d.classes(at);
        let sample = format!("{path}#{at}");
        if !classes.iter().any(|c| c == CLASS) {
            if classes.iter().any(|c| c == "gCNPC_PS") {
                let result = d
                    .plan(at, &[Edit::Add(any_donor.clone())], vfs, Some((refs, path)))
                    .map(|_| ());
                assert!(result.is_err());
                check.record(format!("{}/add", d.kind()), result, &sample);
            }
            continue;
        }
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, CLASS)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| assert_eq!(p.after_bytes(), d.bytes()));
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let result = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err());
        check.record(format!("{}/remove", d.kind()), result, &sample);
        let result = d
            .plan(
                at,
                &[Edit::Replace(with_strength(d, at, |_| 201)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|_| ());
        assert!(result.is_err());
        check.record(format!("{}/refused_str_201", d.kind()), result, &sample);
        let result = d
            .plan(
                at,
                &[Edit::Replace(with_strength(d, at, valid_strength)?)],
                vfs,
                Some((refs, path)),
            )
            .and_then(|p| {
                assert_ne!(p.after_bytes(), d.bytes());
                assert_eq!(p.report().changes.len(), 1);
                assert!(p.report().bounds.is_none());
                let changed = d.applied(p)?;
                assert!(same_outside(d, &changed, at, CLASS));
                let before = skills::check_skills_schema(&d.object(at, CLASS), d.strings())?;
                let after =
                    skills::check_skills_schema(&changed.object(at, CLASS), changed.strings())?;
                let differing: Vec<_> = (0..skills::SKILL_COUNT)
                    .filter(|&i| before.base_values[i] != after.base_values[i])
                    .collect();
                assert_eq!(differing, [STR]);
                assert_eq!(before.version, after.version);
                let bytes = changed.bytes();
                let reparsed = if changed.is_layer() {
                    Document::Layer(
                        risen_formats::lrent::Lrent::read(&bytes).map_err(|e| e.to_string())?,
                    )
                } else {
                    Document::Template(
                        risen_formats::tple::Tple::read(&bytes).map_err(|e| e.to_string())?,
                    )
                };
                assert_eq!(reparsed.bytes(), bytes);
                Ok(())
            });
        check.record(format!("{}/changed_replace", d.kind()), result, &sample);
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_skills_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let (path, d, at) = docs
        .iter()
        .find_map(|(p, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (p, d, at))
        })
        .ok_or("no Skills owner")?;
    let any_donor = d
        .donor(at, CLASS)
        .map_err(|e| format!("{path}#{at}: {e}"))?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &any_donor)
    })? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(check.count("layer/changed_replace") > 0);
    assert!(check.count("template/changed_replace") > 0);
    if let Some(stage) = stage {
        let mut kinds = BTreeSet::new();
        for (path, d) in &docs {
            if kinds.contains(d.kind()) {
                continue;
            }
            for at in d
                .owners()
                .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
            {
                let Ok(p) = d.plan(
                    at,
                    &[Edit::Replace(with_strength(d, at, valid_strength)?)],
                    &mut vfs,
                    Some((&refs, path)),
                ) else {
                    continue;
                };
                let out = stage.join(format!(
                    "skills.{}",
                    if d.is_layer() { "lrent" } else { "tple" }
                ));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let saved = p.save_plan(&target, Some(&out))?.apply()?;
                assert_eq!(std::fs::read(&out)?, p.after_bytes());
                risen_formats::project::restore_documents(
                    &saved.backup.ok_or("no staged backup")?,
                    false,
                )?;
                assert!(!out.exists());
                check.record(
                    format!("{}/staged_save_restore", d.kind()),
                    Ok(()),
                    &format!("{path}#{at}"),
                );
                kinds.insert(d.kind());
                break;
            }
        }
        assert_eq!(kinds, BTreeSet::from(["layer", "template"]));
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
