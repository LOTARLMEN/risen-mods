//! Full mounted ordinary-Item TotalMass operation census and staged real-source saves.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    lrent::Lrent,
    property_sets::{Donor, Edit, rigid_body as rb},
    references,
    tple::Tple,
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
                .find(|s| s.object.class(&strings) == rb::CLASS)
                .unwrap()
                .object
        }
        Document::Template(t) => {
            &mut t.entities[at]
                .sets
                .iter_mut()
                .find(|s| s.object.class(&strings) == rb::CLASS)
                .unwrap()
                .object
        }
    }
}
fn mass_donor(d: &mut Document, at: usize, mass: f32) -> Result<Donor, String> {
    let original = object_mut(d, at).body.as_ref().unwrap().props.list[0]
        .value
        .clone();
    object_mut(d, at).body.as_mut().unwrap().props.list[0].value = mass.to_le_bytes().to_vec();
    let result = d.donor(at, rb::CLASS);
    object_mut(d, at).body.as_mut().unwrap().props.list[0].value = original;
    result
}
fn frozen_donor(d: &mut Document, at: usize) -> Result<Donor, String> {
    object_mut(d, at).body.as_mut().unwrap().props.list[7].value[0] ^= 1;
    let result = d.donor(at, rb::CLASS);
    object_mut(d, at).body.as_mut().unwrap().props.list[7].value[0] ^= 1;
    result
}
fn new_mass(d: &Document, at: usize) -> f32 {
    let original = d.object(at, rb::CLASS).body.unwrap().props.list[0]
        .value
        .clone();
    if original == 150f32.to_le_bytes() {
        100.
    } else {
        150.
    }
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    let original = d.bytes();
    let mut scratch = d.clone();
    for at in d
        .owners()
        .filter(|&at| d.classes(at).iter().any(|c| c == rb::CLASS))
    {
        let sample = format!("{path}#{at}");
        *check.owners.entry(d.kind().into()).or_default() += 1;
        let donor = d.donor(at, rb::CLASS)?;
        let noop = d.plan(at, &[Edit::Replace(donor.clone())], vfs, Some((refs, path)));
        let eligible = noop.is_ok();
        check.record(
            format!("{}/noop", d.kind()),
            noop.map(|p| assert_eq!(p.after_bytes(), original)),
            &sample,
        );
        let changed = d.plan(
            at,
            &[Edit::Replace(mass_donor(
                &mut scratch,
                at,
                new_mass(d, at),
            )?)],
            vfs,
            Some((refs, path)),
        );
        assert_eq!(
            changed.is_ok(),
            eligible,
            "replacement eligibility {sample}: {changed:?}"
        );
        let result = changed.map(|p| {
            assert!(p.report().bounds.is_none());
            assert_ne!(p.after_bytes(), original);
            let mut after = if d.is_layer() {
                Document::Layer(Lrent::read(p.after_bytes()).unwrap())
            } else {
                Document::Template(Tple::read(p.after_bytes()).unwrap())
            };
            assert_eq!(after.bytes(), p.after_bytes());
            object_mut(&mut after, at).body.as_mut().unwrap().props.list[0].value =
                d.object(at, rb::CLASS).body.unwrap().props.list[0]
                    .value
                    .clone();
            assert_eq!(after.bytes(), original);
        });
        check.record(format!("{}/replacement", d.kind()), result, &sample);
        for (label, edits) in [
            ("remove", vec![Edit::Remove(rb::CLASS.into())]),
            ("add", vec![Edit::Add(donor.clone())]),
            (
                "mixed",
                vec![
                    Edit::Replace(donor.clone()),
                    Edit::Remove("gCItem_PS".into()),
                ],
            ),
            (
                "frozen",
                vec![Edit::Replace(frozen_donor(&mut scratch, at)?)],
            ),
            (
                "bad_mass",
                vec![Edit::Replace(mass_donor(&mut scratch, at, 301.)?)],
            ),
        ] {
            let result = d.plan(at, &edits, vfs, Some((refs, path))).map(|_| ());
            assert!(result.is_err(), "{sample}: {label}");
            check.record(format!("{}/{label}", d.kind()), result, &sample);
        }
        let result = d.plan(at, &[Edit::Replace(donor)], vfs, None).map(|_| ());
        assert!(result.is_err(), "{sample}: no context");
        check.record(format!("{}/no_context", d.kind()), result, &sample);
        let n = CHECKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        if n.is_multiple_of(500) {
            eprintln!("RigidBody owners checked: {n}/5917");
        }
    }
    assert_eq!(scratch.bytes(), original);
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_rigidbody_check GAME STAGE")?;
    let stage = std::path::PathBuf::from(std::env::args().nth(2).ok_or("STAGE required")?);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |v, p, d| owners(v, &refs, p, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert_eq!(check.owners["layer"], 4919);
    assert_eq!(check.owners["template"], 998);
    for kind in ["layer", "template"] {
        assert!(check.count(&format!("{kind}/noop")) > 0);
        assert_eq!(
            check.count(&format!("{kind}/noop")),
            check.count(&format!("{kind}/replacement"))
        );
    }
    let mut saved = std::collections::BTreeSet::new();
    for (path, d) in &docs {
        if saved.contains(d.kind()) {
            continue;
        }
        let mut scratch = d.clone();
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == rb::CLASS))
        {
            let Ok(p) = d.plan(
                at,
                &[Edit::Replace(mass_donor(
                    &mut scratch,
                    at,
                    new_mass(d, at),
                )?)],
                &mut vfs,
                Some((&refs, path)),
            ) else {
                continue;
            };
            let out = stage.join(format!(
                "rigidbody-{}.{}",
                d.kind(),
                if d.is_layer() { "lrent" } else { "tple" }
            ));
            assert!(!out.exists(), "use a fresh stage");
            let target = Target::mounted(&vfs, vfs.find("data/common", path)?, &d.bytes())?;
            let result = p.save_plan(&target, Some(&out))?.apply()?;
            let bytes = std::fs::read(&out)?;
            assert_eq!(bytes, p.after_bytes());
            if d.is_layer() {
                assert_eq!(Lrent::read(&bytes)?.write(), bytes)
            } else {
                assert_eq!(Tple::read(&bytes)?.write(), bytes)
            }
            risen_formats::project::restore_documents(
                &result.backup.ok_or("missing backup")?,
                false,
            )?;
            assert!(!out.exists());
            check.record(
                format!("{}/staged_save_restore", d.kind()),
                Ok(()),
                &format!("{path}#{at}"),
            );
            saved.insert(d.kind());
            break;
        }
        if saved.len() == 2 {
            break;
        }
    }
    assert_eq!(saved.len(), 2);
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
