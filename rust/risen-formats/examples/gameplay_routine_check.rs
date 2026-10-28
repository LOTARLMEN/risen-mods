//! Mounted offline ScriptRoutine operations and staged save/restore; never installs data.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document, same_outside};
use risen_formats::{
    document::Target,
    property_sets::{Donor, Edit, script_routine as sr},
    props::PropertyObject,
    references,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASS: &str = sr::CLASS;

fn edited_document(
    d: &Document,
    at: usize,
    edit: impl FnOnce(&mut PropertyObject, &mut Vec<String>),
) -> Document {
    let mut candidate = d.clone();
    let mut strings = d.strings().to_vec();
    let object = match &mut candidate {
        Document::Layer(l) => {
            let sets = &mut l.context_mut().unwrap().entities[at].property_sets;
            &mut sets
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
    edit(object, &mut strings);
    match &mut candidate {
        Document::Layer(l) => l.archive.strings = strings,
        Document::Template(t) => t.archive.strings = strings,
    }
    candidate
}
fn edited(
    d: &Document,
    at: usize,
    edit: impl FnOnce(&mut PropertyObject, &mut Vec<String>),
) -> Result<Donor, String> {
    edited_document(d, at, edit).donor(at, CLASS)
}
fn with_routine(d: &Document, at: usize, name: Option<&str>) -> Result<Donor, String> {
    edited(d, at, |o, strings| {
        let p = &mut o.body.as_mut().unwrap().props.list[0];
        let mut value = p.value[..2].to_vec();
        value.push(u8::from(name.is_some()));
        if let Some(name) = name {
            let i = match strings.iter().position(|s| s == name) {
                Some(i) => i,
                None => {
                    strings.push(name.into());
                    strings.len() - 1
                }
            };
            value.extend(
                u16::try_from(i)
                    .expect("string table overflow")
                    .to_le_bytes(),
            );
        }
        p.value = value;
    })
}
fn next_name(old: Option<&str>) -> &'static str {
    if old == Some("ContinueRoutine") {
        "Rtn_Player"
    } else {
        "ContinueRoutine"
    }
}
fn reparsed(d: &Document) -> Result<(), String> {
    let bytes = d.bytes();
    let again = if d.is_layer() {
        Document::Layer(risen_formats::lrent::Lrent::read(&bytes).map_err(|e| e.to_string())?)
    } else {
        Document::Template(risen_formats::tple::Tple::read(&bytes).map_err(|e| e.to_string())?)
    };
    assert_eq!(again.bytes(), bytes);
    Ok(())
}
fn changed_replace(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    at: usize,
    target: &str,
) -> Result<(), String> {
    let p = d.plan(
        at,
        &[Edit::Replace(with_routine(d, at, Some(target))?)],
        vfs,
        Some((refs, path)),
    )?;
    assert_ne!(p.after_bytes(), d.bytes());
    assert_eq!(p.report().changes.len(), 1);
    assert!(p.report().bounds.is_none());
    let changed = d.applied(p)?;
    assert!(same_outside(d, &changed, at, CLASS));
    let before = d.object(at, CLASS);
    let after = changed.object(at, CLASS);
    let old = sr::check_script_routine_schema(&before, d.strings())?;
    let new = sr::check_script_routine_schema(&after, changed.strings())?;
    assert_eq!(old.layout, new.layout);
    assert_eq!(new.routine.as_deref(), Some(target));
    assert_ne!(old.routine, new.routine);
    // Restore exactly the one changed proxy and prove that the whole document returns to its input.
    let old_value = before.body.as_ref().unwrap().props.list[0].value.clone();
    let mut restored = edited_document(&changed, at, |o, _| {
        o.body.as_mut().unwrap().props.list[0].value = old_value;
    });
    restored.truncate_strings(d.strings().len());
    assert_eq!(restored.bytes(), d.bytes());
    reparsed(&changed)
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    for at in d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
    {
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let sample = format!("{path}#{at}");
        let object = d.object(at, CLASS);
        let data = sr::check_script_routine_schema(&object, d.strings())?;
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, CLASS)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| assert_eq!(p.after_bytes(), d.bytes()));
        assert!(result.is_ok(), "{sample}: {result:?}");
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let eligible = !data.layout.is_legacy()
            && data.routine.as_ref().is_some_and(|s| !s.is_empty())
            && d.classes(at).iter().any(|c| c == "gCNPC_PS");
        let result = changed_replace(vfs, refs, path, d, at, next_name(data.routine.as_deref()));
        assert_eq!(result.is_ok(), eligible, "{sample}: {result:?}");
        check.record(format!("{}/changed_routine", d.kind()), result, &sample);
        for (label, name) in [
            ("refused_nonroutine", Some("GetXPNext")),
            ("refused_empty", Some("")),
            ("refused_clear", None),
        ] {
            if data.routine.as_deref() == name {
                continue;
            }
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(with_routine(d, at, name)?)],
                    vfs,
                    Some((refs, path)),
                )
                .map(|_| ());
            assert!(result.is_err(), "{sample}: {label}");
            check.record(format!("{}/{label}", d.kind()), result, &sample);
        }
        let runtime = edited(d, at, |o, strings| {
            let p = o
                .body
                .as_mut()
                .unwrap()
                .props
                .list
                .iter_mut()
                .find(|p| strings[p.name.0 as usize] == "TaskTime")
                .unwrap();
            let old = f32::from_le_bytes(p.value.as_slice().try_into().unwrap());
            p.value = (old + 1.).to_le_bytes().to_vec();
        })?;
        let result = d
            .plan(at, &[Edit::Replace(runtime)], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err(), "{sample}: runtime edit");
        check.record(
            format!("{}/refused_runtime_state", d.kind()),
            result,
            &sample,
        );
        let result = d
            .plan(at, &[Edit::Remove(CLASS.into())], vfs, Some((refs, path)))
            .map(|_| ());
        assert!(result.is_err(), "{sample}: removal");
        check.record(format!("{}/remove", d.kind()), result, &sample);
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_routine_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert!(check.count("layer/changed_routine") > 0);
    assert!(check.count("template/changed_routine") > 0);
    let (source, at) = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == CLASS))
                .map(|at| (d, at))
        })
        .ok_or("no ScriptRoutine owner")?;
    let donor = source.donor(at, CLASS)?;
    let mut additions = 0;
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| !d.classes(at).iter().any(|c| c == CLASS))
        {
            let result = d
                .plan(
                    at,
                    &[Edit::Add(donor.clone())],
                    &mut vfs,
                    Some((&refs, path)),
                )
                .map(|_| ());
            assert!(result.is_err());
            check.record(format!("{}/add", d.kind()), result, &format!("{path}#{at}"));
            additions += 1;
            if additions == 3 {
                break;
            }
        }
        if additions == 3 {
            break;
        }
    }
    assert_eq!(additions, 3);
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
                let data = sr::check_script_routine_schema(&d.object(at, CLASS), d.strings())?;
                let Ok(p) = d.plan(
                    at,
                    &[Edit::Replace(with_routine(
                        d,
                        at,
                        Some(next_name(data.routine.as_deref())),
                    )?)],
                    &mut vfs,
                    Some((&refs, path)),
                ) else {
                    continue;
                };
                let out = stage.join(format!(
                    "routine.{}",
                    if d.is_layer() { "lrent" } else { "tple" }
                ));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let saved = p.save_plan(&target, Some(&out))?.apply()?;
                let bytes = std::fs::read(&out)?;
                assert_eq!(bytes, p.after_bytes());
                reparsed(&d.applied(p)?)?;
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
