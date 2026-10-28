//! Mounted offline CombatSystem operations and optional staged saves; never installs data.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, same_outside};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, combat_system as combat},
    references,
    vfs::GameVfs,
};
use std::collections::{BTreeMap, BTreeSet};
const CLASS: &str = "gCCombatSystem_PS";
fn names(d: &Document, at: usize) -> Vec<String> {
    ["CombatSpecies", "ActiveFightAI", "PassiveFightAI"]
        .into_iter()
        .map(
            |n| match d.object(at, CLASS).typed(d.strings(), n).unwrap() {
                risen_formats::value::Value::String(s) => s,
                _ => panic!("not a combat string"),
            },
        )
        .collect()
}
fn replacement(
    d: &Document,
    at: usize,
    pool: &BTreeMap<Vec<String>, Donor>,
) -> Result<Donor, String> {
    let original = names(d, at);
    let target = pool.keys().find(|key| **key != original).unwrap();
    // Prepare only the three permitted values on this recipient's exact wrapper/state.
    // A foreign entry may differ in retained wire bytes and is not a field-only probe.
    let mut candidate = d.clone();
    let mut strings = d.strings().to_vec();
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
    for (p, name) in object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .take(3)
        .zip(target)
    {
        p.set_typed(
            &mut strings,
            &risen_formats::value::Value::String(name.clone()),
            None,
        )
        .map_err(|e| e.to_string())?;
    }
    match &mut candidate {
        Document::Layer(l) => l.archive.strings = strings,
        Document::Template(t) => t.archive.strings = strings,
    }
    candidate.donor(at, CLASS)
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    pool: &BTreeMap<Vec<String>, Donor>,
    library: &combat::CombatLibrary,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    for at in d.owners() {
        let classes = d.classes(at);
        if !classes.iter().any(|c| c == CLASS) {
            if classes.iter().any(|c| c == "gCNPC_PS") {
                let result = d
                    .plan(
                        at,
                        &[Edit::Add(pool.values().next().unwrap().clone())],
                        vfs,
                        Some((refs, path)),
                    )
                    .map(|_| ());
                assert!(result.is_err());
                check.record(format!("{}/add", d.kind()), result, &format!("{path}#{at}"));
            }
            continue;
        }
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let sample = format!("{path}#{at}");
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, CLASS)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| {
                assert_eq!(p.after_bytes(), d.bytes());
            });
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let result = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err());
        check.record(format!("{}/remove", d.kind()), result, &sample);
        let result = d
            .plan(
                at,
                &[Edit::Replace(replacement(d, at, pool)?)],
                vfs,
                Some((refs, path)),
            )
            .and_then(|p| {
                assert_ne!(p.after_bytes(), d.bytes());
                assert_eq!(p.report().changes.len(), 1);
                assert!(p.report().bounds.is_none());
                let changed = d.applied(p)?;
                assert!(same_outside(d, &changed, at, CLASS));
                combat::check_combat_names(&changed.object(at, CLASS), changed.strings(), library)?;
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
        .ok_or("gameplay_combat_system_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let library = combat::CombatLibrary::load(&vfs)?;
    let library_entry = vfs.find(combat::LIBRARY_SCOPE, combat::LIBRARY_FILE)?;
    let library_before = vfs.read(library_entry)?;
    let mut pool = BTreeMap::new();
    for (_, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            if combat::validate_combat_donor(&d.object(at, CLASS), d.strings()).is_ok()
                && combat::check_combat_names(&d.object(at, CLASS), d.strings(), &library).is_ok()
            {
                pool.entry(names(d, at)).or_insert(d.donor(at, CLASS)?);
            }
        }
    }
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| {
        owners(vfs, &refs, path, d, &pool, &library)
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
                    &[Edit::Replace(replacement(d, at, &pool)?)],
                    &mut vfs,
                    Some((&refs, path)),
                ) else {
                    continue;
                };
                let out = stage.join(format!(
                    "combat.{}",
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
    assert_eq!(
        fresh.read(fresh.find(combat::LIBRARY_SCOPE, combat::LIBRARY_FILE)?)?,
        library_before
    );
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
