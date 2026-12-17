//! Mounted IsClimbable profile census and staged real-layer save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    lrent::Lrent,
    property_sets::{Donor, Edit, collider as cl},
    references,
    vfs::GameVfs,
};
static CHECKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn object_mut(d: &mut Document, at: usize) -> &mut risen_formats::props::PropertyObject {
    let strings = d.strings().to_vec();
    match d {
        Document::Layer(l) => {
            &mut l.context_mut().unwrap().entities[at]
                .property_sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == cl::CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == cl::CLASS)
                .unwrap()
                .object
        }
    }
}
fn donor(d: &mut Document, at: usize, field: usize) -> Result<Donor, String> {
    object_mut(d, at).body.as_mut().unwrap().props.list[field].value[0] ^= 1;
    let result = d.donor(at, cl::CLASS);
    object_mut(d, at).body.as_mut().unwrap().props.list[field].value[0] ^= 1;
    result
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    let original = d.bytes();
    // Reuse one scratch document; changing a donor never mutates the opened baseline.
    let mut donor_source = d.clone();
    for at in d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == cl::CLASS))
    {
        let sample = format!("{path}#{at}");
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let edit = d.donor(at, cl::CLASS)?;
        let noop = d.plan(at, &[Edit::Replace(edit.clone())], vfs, Some((refs, path)));
        let eligible = noop.is_ok();
        let result = noop.map(|p| assert_eq!(p.after_bytes(), original));
        if !d.is_layer() {
            assert!(!eligible, "template {sample}");
        }
        check.record(format!("{}/noop", d.kind()), result, &sample);
        let flag = d
            .object(at, cl::CLASS)
            .body
            .as_ref()
            .unwrap()
            .props
            .list
            .iter()
            .position(|p| d.strings()[p.name.0 as usize] == "IsClimbable");
        if let Some(flag) = flag {
            let toggle = d.plan(
                at,
                &[Edit::Replace(donor(&mut donor_source, at, flag)?)],
                vfs,
                Some((refs, path)),
            );
            assert_eq!(
                toggle.is_ok(),
                eligible,
                "toggle eligibility {sample}: {toggle:?}"
            );
            let result = toggle.map(|p| {
                assert!(p.report().bounds.is_none());
                assert_ne!(p.after_bytes(), original);
                let mut changed = Document::Layer(Lrent::read(p.after_bytes()).unwrap());
                assert_eq!(changed.bytes(), p.after_bytes());
                // Reverting only the flag must restore the complete original document.
                object_mut(&mut changed, at)
                    .body
                    .as_mut()
                    .unwrap()
                    .props
                    .list[flag]
                    .value[0] ^= 1;
                assert_eq!(changed.bytes(), original);
            });
            check.record(format!("{}/toggle", d.kind()), result, &sample);
        }
        for (label, edits) in [
            ("remove", vec![Edit::Remove(cl::CLASS.into())]),
            ("add", vec![Edit::Add(edit.clone())]),
            (
                "mixed",
                vec![
                    Edit::Replace(edit.clone()),
                    Edit::Remove("eCMesh_PS".into()),
                ],
            ),
            (
                "frozen",
                vec![Edit::Replace(donor(&mut donor_source, at, 2)?)],
            ),
        ] {
            let result = d.plan(at, &edits, vfs, Some((refs, path))).map(|_| ());
            assert!(result.is_err(), "{sample}: {label}");
            check.record(format!("{}/{label}", d.kind()), result, &sample);
        }
        let result = d.plan(at, &[Edit::Replace(edit)], vfs, None).map(|_| ());
        assert!(result.is_err(), "{sample}: no context");
        check.record(format!("{}/no_context", d.kind()), result, &sample);
        let checked = CHECKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if checked.is_multiple_of(1000) {
            eprintln!("Collider owners checked: {checked}/20228");
        }
    }
    assert_eq!(donor_source.bytes(), original);
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_collider_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |v, p, d| owners(v, &refs, p, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert_eq!(check.owners["layer"], 18936);
    assert_eq!(check.owners["template"], 1292);
    assert!(check.count("layer/noop") > 0);
    assert_eq!(check.count("layer/noop"), check.count("layer/toggle"));
    if let Some(stage) = stage {
        let mut saved = std::collections::BTreeSet::new();
        for (path, d) in &docs {
            if !d.is_layer() {
                continue;
            }
            let mut donor_source = d.clone();
            for at in d
                .owners()
                .filter(|&at| d.classes(at).iter().any(|c| c == cl::CLASS))
            {
                let shape = cl::check_collider_schema(&d.object(at, cl::CLASS), d.strings())?;
                let kind = if shape.shapes.iter().any(|s| matches!(s.kind, 1 | 6)) {
                    "mesh"
                } else {
                    "primitive"
                };
                if saved.contains(kind) {
                    continue;
                }
                let Some(flag) = d
                    .object(at, cl::CLASS)
                    .body
                    .as_ref()
                    .unwrap()
                    .props
                    .list
                    .iter()
                    .position(|p| d.strings()[p.name.0 as usize] == "IsClimbable")
                else {
                    continue;
                };
                let Ok(plan) = d.plan(
                    at,
                    &[Edit::Replace(donor(&mut donor_source, at, flag)?)],
                    &mut vfs,
                    Some((&refs, path)),
                ) else {
                    continue;
                };
                let out = stage.join(format!("collider-{kind}.lrent"));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let result = plan.save_plan(&target, Some(&out))?.apply()?;
                let bytes = std::fs::read(&out)?;
                assert_eq!(bytes, plan.after_bytes());
                assert_eq!(Lrent::read(&bytes)?.write(), bytes);
                risen_formats::project::restore_documents(
                    &result.backup.ok_or("no backup")?,
                    false,
                )?;
                assert!(!out.exists());
                check.record(
                    format!("layer/staged_{kind}_save_restore"),
                    Ok(()),
                    &format!("{path}#{at}"),
                );
                saved.insert(kind);
            }
            if saved.len() == 2 {
                break;
            }
        }
        assert_eq!(saved.len(), 2);
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
