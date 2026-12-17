//! Mounted gravity-only values/operation census with exact restoration and staged saves.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    document::Target,
    lrent::Lrent,
    property_sets::{physics_scene as ps, Edit},
    props::PropertyObject,
    references,
    vfs::GameVfs,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: usize,
    operations: BTreeMap<String, usize>,
    refusals: BTreeMap<String, usize>,
    staged_restores: usize,
}
fn bump(c: &mut BTreeMap<String, usize>, key: &str) {
    *c.entry(key.into()).or_default() += 1;
}
fn object_mut(d: &mut Document, at: usize) -> &mut PropertyObject {
    let Document::Layer(l) = d else {
        panic!("scene is layer-only")
    };
    let i = l.entities()[at]
        .property_sets
        .iter()
        .position(|s| s.object.class(l.strings()) == ps::CLASS)
        .unwrap();
    &mut l.context_mut().unwrap().entities[at].property_sets[i].object
}
fn changed(d: &Document, at: usize, y: f32) -> Document {
    let mut d = d.clone();
    object_mut(&mut d, at).body.as_mut().unwrap().props.list[1].value[4..8]
        .copy_from_slice(&y.to_le_bytes());
    d
}
fn refuse(r: &mut Report, label: &str, result: Result<(), String>) {
    assert!(result.is_err(), "unexpected accepted {label}");
    bump(&mut r.refusals, label);
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let game = args
        .first()
        .ok_or("gameplay_physics_scene_check GAME [STAGE|--values]")?;
    let values = args.get(1).is_some_and(|s| s == "--values");
    let stage = args.get(1).filter(|_| !values).map(PathBuf::from);
    let mut vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
    let refs = if values {
        None
    } else {
        Some(references::Index::from_vfs(&vfs, "data/common/projects")?)
    };
    let mut r = Report {
        files: docs.len(),
        ..Report::default()
    };
    let mut source = None;
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == ps::CLASS))
        {
            r.owners += 1;
            source = Some((d, at));
            let before = d.bytes();
            let original = d.object(at, ps::CLASS);
            assert!(!ps::check_physics_scene_values(
                &original,
                &original,
                d.strings()
            )?);
            bump(&mut r.operations, "value_noop");
            if let Some(refs) = &refs {
                let p = d.plan(
                    at,
                    &[Edit::Replace(d.donor(at, ps::CLASS)?)],
                    &mut vfs,
                    Some((refs, path)),
                )?;
                assert_eq!(p.after_bytes(), before);
                bump(&mut r.operations, "plan_noop");
            }
            for y in [-981., -490.5, 0.] {
                let donor = changed(d, at, y);
                ps::check_physics_scene_values(
                    &original,
                    &donor.object(at, ps::CLASS),
                    d.strings(),
                )?;
                bump(&mut r.operations, "accepted_value");
                if let Some(refs) = &refs {
                    let p = d.plan(
                        at,
                        &[Edit::Replace(donor.donor(at, ps::CLASS)?)],
                        &mut vfs,
                        Some((refs, path)),
                    )?;
                    assert_eq!(p.after_bytes(), donor.bytes());
                    assert!(p.report().bounds.is_none());
                    let mut restored = Document::Layer(Lrent::read(p.after_bytes())?);
                    object_mut(&mut restored, at)
                        .body
                        .as_mut()
                        .unwrap()
                        .props
                        .list[1]
                        .value = original.body.as_ref().unwrap().props.list[1].value.clone();
                    assert_eq!(restored.bytes(), before);
                    bump(&mut r.operations, "plan_value_restore");
                }
            }
            for i in (0..10).filter(|&i| i != 1) {
                let mut donor = d.clone();
                object_mut(&mut donor, at).body.as_mut().unwrap().props.list[i].value[0] ^= 1;
                let result = if let Some(refs) = &refs {
                    donor.donor(at, ps::CLASS).and_then(|o| {
                        d.plan(at, &[Edit::Replace(o)], &mut vfs, Some((refs, path)))
                            .map(|_| ())
                    })
                } else {
                    ps::check_physics_scene_values(
                        &original,
                        &donor.object(at, ps::CLASS),
                        d.strings(),
                    )
                    .map(|_| ())
                };
                refuse(&mut r, "frozen_default", result);
            }
            for y in [-981.001, 0.001, f32::MIN, f32::MAX, f32::NAN, f32::INFINITY] {
                let donor = changed(d, at, y);
                let result = if let Some(refs) = &refs {
                    donor.donor(at, ps::CLASS).and_then(|o| {
                        d.plan(at, &[Edit::Replace(o)], &mut vfs, Some((refs, path)))
                            .map(|_| ())
                    })
                } else {
                    ps::check_physics_scene_values(
                        &original,
                        &donor.object(at, ps::CLASS),
                        d.strings(),
                    )
                    .map(|_| ())
                };
                refuse(&mut r, "bad_gravity", result);
            }
            for offset in [0, 8] {
                for x in [-0f32, 1.] {
                    let mut donor = d.clone();
                    object_mut(&mut donor, at).body.as_mut().unwrap().props.list[1].value
                        [offset..offset + 4]
                        .copy_from_slice(&x.to_le_bytes());
                    let result = if let Some(refs) = &refs {
                        donor.donor(at, ps::CLASS).and_then(|o| {
                            d.plan(at, &[Edit::Replace(o)], &mut vfs, Some((refs, path)))
                                .map(|_| ())
                        })
                    } else {
                        ps::check_physics_scene_values(
                            &original,
                            &donor.object(at, ps::CLASS),
                            d.strings(),
                        )
                        .map(|_| ())
                    };
                    refuse(&mut r, "horizontal_gravity", result);
                }
            }
            if let Some(refs) = &refs {
                for (label, edits) in [
                    ("add", vec![Edit::Add(d.donor(at, ps::CLASS)?)]),
                    ("remove", vec![Edit::Remove(ps::CLASS.into())]),
                    (
                        "mixed",
                        vec![
                            Edit::Replace(d.donor(at, ps::CLASS)?),
                            Edit::Remove("gCClock_PS".into()),
                        ],
                    ),
                ] {
                    refuse(
                        &mut r,
                        label,
                        d.plan(at, &edits, &mut vfs, Some((refs, path))).map(|_| ()),
                    );
                }
                refuse(
                    &mut r,
                    "unbound",
                    d.plan(
                        at,
                        &[Edit::Replace(d.donor(at, ps::CLASS)?)],
                        &mut vfs,
                        None,
                    )
                    .map(|_| ()),
                );
                let mut donor = d.clone();
                let Document::Layer(l) = &mut donor else {
                    unreachable!()
                };
                let i = l.entities()[at]
                    .property_sets
                    .iter()
                    .position(|s| s.object.class(l.strings()) == ps::CLASS)
                    .unwrap();
                l.context_mut().unwrap().entities[at].property_sets[i].magic ^= 1;
                refuse(
                    &mut r,
                    "wrapper",
                    donor.donor(at, ps::CLASS).and_then(|o| {
                        d.plan(at, &[Edit::Replace(o)], &mut vfs, Some((refs, path)))
                            .map(|_| ())
                    }),
                );
                if let Some(stage) = &stage {
                    let p = d.plan(
                        at,
                        &[Edit::Replace(changed(d, at, -490.5).donor(at, ps::CLASS)?)],
                        &mut vfs,
                        Some((refs, path)),
                    )?;
                    let out = stage.join(format!("scene-{}.lrent", r.staged_restores));
                    assert!(!out.exists());
                    let target = Target::mounted(&vfs, vfs.find("data/common", path)?, &before)?;
                    let saved = p.save_plan(&target, Some(&out))?.apply()?;
                    let bytes = std::fs::read(&out)?;
                    assert_eq!(bytes, p.after_bytes());
                    assert_eq!(Lrent::read(&bytes)?.write(), bytes);
                    risen_formats::project::restore_documents(
                        &saved.backup.ok_or("missing staged backup")?,
                        false,
                    )?;
                    assert!(!out.exists());
                    r.staged_restores += 1;
                }
            }
            assert_eq!(d.bytes(), before);
        }
    }
    if let Some(refs) = &refs {
        let (source, at) = source.ok_or("missing source scene")?;
        let donor = source.donor(at, ps::CLASS)?;
        let (path, t) = docs
            .iter()
            .find(|(_, d)| !d.is_layer() && !d.owners().is_empty())
            .ok_or("no template")?;
        refuse(
            &mut r,
            "template",
            t.plan(
                1,
                &[Edit::Replace(donor.clone())],
                &mut vfs,
                Some((refs, path)),
            )
            .map(|_| ()),
        );
        let (path, l) = docs
            .iter()
            .find(|(_, d)| {
                d.is_layer()
                    && d.owners().any(|i| {
                        d.classes(i).iter().any(|c| c == "gCClock_PS")
                            && !d.classes(i).iter().any(|c| c == ps::CLASS)
                    })
            })
            .ok_or("no missing-scene World_MCP")?;
        let at = l
            .owners()
            .find(|&i| l.classes(i).iter().any(|c| c == "gCClock_PS"))
            .unwrap();
        refuse(
            &mut r,
            "missing_scene_add",
            l.plan(at, &[Edit::Add(donor)], &mut vfs, Some((refs, path)))
                .map(|_| ()),
        );
    }
    assert_eq!(r.owners, 4);
    if stage.is_some() {
        assert_eq!(r.staged_restores, 4);
    }
    let fresh = GameVfs::open(game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
