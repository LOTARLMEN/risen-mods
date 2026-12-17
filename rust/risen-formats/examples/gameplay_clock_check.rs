//! Mounted Clock operation census, disabled system-set probes and isolated save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    lrent::Lrent,
    property_sets::{Donor, Edit, system_owner as so},
    references,
    vfs::GameVfs,
};
use std::collections::BTreeSet;

fn clock_mut(d: &mut Document, at: usize) -> &mut risen_formats::props::PropertyObject {
    let Document::Layer(l) = d else {
        panic!("Clock is layer-only")
    };
    let index = l.entities()[at]
        .property_sets
        .iter()
        .position(|s| s.object.class(l.strings()) == so::CLOCK)
        .unwrap();
    &mut l.context_mut().unwrap().entities[at].property_sets[index].object
}
fn donor(d: &Document, at: usize, values: &[(usize, i32)]) -> Result<Donor, String> {
    let mut changed = d.clone();
    let props = &mut clock_mut(&mut changed, at)
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    for &(i, v) in values {
        props[i].value = v.to_le_bytes().to_vec();
    }
    changed.donor(at, so::CLOCK)
}
fn time_values(d: &Document, at: usize) -> Vec<(usize, i32)> {
    let object = d.object(at, so::CLOCK);
    let props = &object.body.as_ref().unwrap().props.list;
    (4..7)
        .map(|i| {
            let old = i32::from_le_bytes(props[i].value[..].try_into().unwrap());
            (i, (old + 1) % if i == 4 { 24 } else { 60 })
        })
        .collect()
}
fn reparse(bytes: &[u8]) -> Result<Document, String> {
    let d = Document::Layer(Lrent::read(bytes).map_err(|e| e.to_string())?);
    assert_eq!(d.bytes(), bytes);
    Ok(d)
}
fn changed_replace(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    at: usize,
    values: &[(usize, i32)],
) -> Result<(), String> {
    let plan = d.plan(
        at,
        &[Edit::Replace(donor(d, at, values)?)],
        vfs,
        Some((refs, path)),
    )?;
    assert_ne!(plan.after_bytes(), d.bytes());
    assert_eq!(plan.report().changes.len(), 1);
    assert!(plan.report().bounds.is_none());
    let mut changed = reparse(plan.after_bytes())?;
    let old = d.object(at, so::CLOCK);
    let old_list = &old.body.as_ref().unwrap().props.list;
    let list = &mut clock_mut(&mut changed, at)
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    let different: BTreeSet<_> = old_list
        .iter()
        .zip(list.iter())
        .enumerate()
        .filter_map(|(i, (a, b))| (a.value != b.value).then_some(i))
        .collect();
    assert_eq!(different, values.iter().map(|(i, _)| *i).collect());
    // Restore only value payloads: the whole original document must then be exact.
    // This also checks strings, peers, wrappers, pose, bounds and other entities.
    for i in different {
        list[i].value = old_list[i].value.clone();
    }
    assert_eq!(changed.bytes(), d.bytes());
    Ok(())
}
fn refusal(
    check: &mut Check<()>,
    label: String,
    result: Result<(), String>,
    sample: &str,
    expected: &str,
) {
    assert!(
        result.as_ref().is_err_and(|e| e.contains(expected)),
        "{sample}: {label}: {result:?}"
    );
    check.record(label, result, sample);
}
fn owners(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
) -> Result<Check<()>, String> {
    let mut check = Check::default();
    for at in d.owners() {
        let classes = d.classes(at);
        if !classes.iter().any(|c| c == so::CLOCK) {
            continue;
        }
        assert!(d.is_layer());
        let sample = format!("{path}#{at}");
        for class in so::CLASSES {
            assert!(classes.iter().any(|c| c == class));
            *check.owners.entry(format!("layer/{class}")).or_default() += 1;
        }
        let result = d
            .plan(
                at,
                &[Edit::Replace(d.donor(at, so::CLOCK)?)],
                vfs,
                Some((refs, path)),
            )
            .map(|p| assert_eq!(p.after_bytes(), d.bytes()));
        assert!(result.is_ok(), "{sample}: {result:?}");
        check.record("Clock/noop".into(), result, &sample);
        let values = time_values(d, at);
        for (label, values) in [
            ("combined", values.clone()),
            ("hour", vec![values[0]]),
            ("minute", vec![values[1]]),
            ("second", vec![values[2]]),
        ] {
            let result = changed_replace(vfs, refs, path, d, at, &values);
            assert!(result.is_ok(), "{sample}: {label}: {result:?}");
            check.record(format!("Clock/changed_{label}"), result, &sample);
        }
        for (label, time) in [("minimum", [0, 0, 0]), ("maximum", [23, 59, 59])] {
            let values: Vec<_> = time
                .into_iter()
                .enumerate()
                .map(|(i, v)| (i + 4, v))
                .collect();
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(donor(d, at, &values)?)],
                    vfs,
                    Some((refs, path)),
                )
                .and_then(|p| {
                    let after = reparse(p.after_bytes())?;
                    let object = after.object(at, so::CLOCK);
                    let props = &object.body.as_ref().unwrap().props.list;
                    for (i, v) in values {
                        assert_eq!(props[i].value, v.to_le_bytes());
                    }
                    Ok(())
                });
            assert!(result.is_ok(), "{sample}: {label}: {result:?}");
            check.record(format!("Clock/{label}"), result, &sample);
        }
        let object = d.object(at, so::CLOCK);
        let props = &object.body.as_ref().unwrap().props.list;
        let mut probes = vec![
            (4, -1, "Hour"),
            (4, 24, "Hour"),
            (5, -1, "Minute"),
            (5, 60, "Minute"),
            (6, -1, "Second"),
            (6, 60, "Second"),
        ];
        for (i, p) in props.iter().enumerate().take(4) {
            probes.push((
                i,
                i32::from_le_bytes(p.value[..].try_into().unwrap()).wrapping_add(1),
                "frozen",
            ));
        }
        let factor = if props[7].value == 6f32.to_le_bytes() {
            12f32
        } else {
            6f32
        };
        probes.push((7, factor.to_bits() as i32, "frozen"));
        for (i, value, expected) in probes {
            let result = d
                .plan(
                    at,
                    &[Edit::Replace(donor(d, at, &[(i, value)])?)],
                    vfs,
                    Some((refs, path)),
                )
                .map(|_| ());
            refusal(
                &mut check,
                format!("Clock/refused_{}_{}", so::CLOCK_FIELDS[i].0, value),
                result,
                &sample,
                expected,
            );
        }
        let clock = d.donor(at, so::CLOCK)?;
        let result = d
            .plan(at, &[Edit::Replace(clock.clone())], vfs, None)
            .map(|_| ());
        refusal(
            &mut check,
            "Clock/no_reference_scope".into(),
            result,
            &sample,
            "snapshot",
        );
        let result = d
            .plan(
                at,
                &[Edit::Replace(clock), Edit::Remove("gCDamage_PS".into())],
                vfs,
                Some((refs, path)),
            )
            .map(|_| ());
        refusal(&mut check, "Clock/mixed".into(), result, &sample, "mixed");
        for class in so::CLASSES {
            let result = d
                .plan(at, &[Edit::Remove(class.into())], vfs, Some((refs, path)))
                .map(|_| ());
            refusal(
                &mut check,
                format!("{class}/remove"),
                result,
                &sample,
                if class == so::CLOCK {
                    "adding/removing"
                } else {
                    class
                },
            );
            if class == so::CLOCK {
                continue;
            }
            // Persistence's generic donor is itself refused; record that public route too.
            let result = d.donor(at, class).and_then(|donor| {
                d.plan(at, &[Edit::Replace(donor)], vfs, Some((refs, path)))
                    .map(|_| ())
            });
            refusal(
                &mut check,
                format!("{class}/generic_replace"),
                result,
                &sample,
                class,
            );
        }
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_clock_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    assert_eq!(check.count("Clock/noop"), 5);
    for class in so::CLASSES {
        assert_eq!(check.owners[&format!("layer/{class}")], 5);
    }
    let source = docs
        .iter()
        .find_map(|(_, d)| {
            d.owners()
                .find(|&at| d.classes(at).iter().any(|c| c == so::CLOCK))
                .map(|at| (d, at))
        })
        .ok_or("no Clock owner")?;
    for class in so::CLASSES {
        let donor = source.0.donor(source.1, class);
        for kind in ["layer", "template"] {
            let mut additions = 0;
            for (path, d) in &docs {
                if d.kind() != kind {
                    continue;
                }
                for at in d
                    .owners()
                    .filter(|&at| !d.classes(at).iter().any(|c| c == class))
                {
                    let result = donor.clone().and_then(|donor| {
                        d.plan(at, &[Edit::Add(donor)], &mut vfs, Some((&refs, path)))
                            .map(|_| ())
                    });
                    refusal(
                        &mut check,
                        format!("{class}/{kind}/add"),
                        result,
                        &format!("{path}#{at}"),
                        class,
                    );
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
        }
    }
    if let Some(stage) = stage {
        let mut saved_owners = 0;
        for (path, d) in &docs {
            for at in d
                .owners()
                .filter(|&at| d.classes(at).iter().any(|c| c == so::CLOCK))
            {
                let plan = d.plan(
                    at,
                    &[Edit::Replace(donor(d, at, &time_values(d, at))?)],
                    &mut vfs,
                    Some((&refs, path)),
                )?;
                let out = stage.join(format!("clock-{saved_owners}.lrent"));
                assert!(!out.exists(), "use a fresh stage");
                let entry = vfs.find("data/common", path)?;
                let target = Target::mounted(&vfs, entry, &d.bytes())?;
                let saved = plan.save_plan(&target, Some(&out))?.apply()?;
                let after = std::fs::read(&out)?;
                assert_eq!(after, plan.after_bytes());
                reparse(&after)?;
                risen_formats::project::restore_documents(
                    &saved.backup.ok_or("no staged backup")?,
                    false,
                )?;
                assert!(!out.exists());
                check.record(
                    "Clock/staged_save_restore".into(),
                    Ok(()),
                    &format!("{path}#{at}"),
                );
                saved_owners += 1;
            }
        }
        assert_eq!(saved_owners, 5);
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
