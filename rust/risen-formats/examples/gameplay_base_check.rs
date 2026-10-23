//! Read-only Item/Interaction operation census over the mounted corpus. No installation writes.
//! Every real owner gets a no-op replacement and a removal; a few non-owners get additions.
use risen_formats::{
    lrent::Lrent,
    property_sets::{self as ps, Donor, Edit},
    references,
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASSES: &[&str] = &["gCItem_PS", "gCInteraction_PS"];

#[derive(Default, Serialize)]
struct Check {
    files: usize,
    operations: BTreeMap<String, usize>,
    refusals: BTreeMap<String, usize>,
    samples: BTreeMap<String, String>,
    /// Attempts per operation key, capped by the second argument (default 60).
    attempts: BTreeMap<String, usize>,
    #[serde(skip)]
    limit: usize,
}
impl Check {
    fn take(&mut self, key: &str) -> bool {
        let n = self.attempts.entry(key.into()).or_default();
        *n += 1;
        *n <= self.limit
    }
    fn record(&mut self, key: String, result: Result<(), String>, sample: &str) {
        let key = match result {
            Ok(()) => key,
            Err(e) => {
                // Keep GUID-specific messages groupable.
                let e = match e.strip_prefix('{').and_then(|r| r.split_once("}: ")) {
                    Some((_, rest)) => {
                        format!("{{GUID}}: {}", rest.trim_start_matches(char::is_numeric))
                    }
                    None => e,
                };
                *self.refusals.entry(format!("{key}: {e}")).or_default() += 1;
                return;
            }
        };
        self.samples.entry(key.clone()).or_insert(sample.into());
        *self.operations.entry(key).or_default() += 1;
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("gameplay_base_check GAME")?;
    let mut vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check {
        limit: std::env::args().nth(2).map_or(Ok(60), |a| a.parse())?,
        ..Check::default()
    };
    let mut donors: BTreeMap<&str, Donor> = BTreeMap::new();
    let mut documents = Vec::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let layer = entry.path.to_ascii_lowercase().ends_with(".lrent");
        documents.push((entry.path.clone(), layer, bytes));
        check.files += 1;
    }
    for (path, layer, bytes) in &documents {
        let (l, t) = if *layer {
            (Some(Lrent::read(bytes)?), None)
        } else {
            (None, Some(Tple::read(bytes)?))
        };
        let count = l.as_ref().map_or(2, |l| l.entities().len());
        let kind = if *layer { "layer" } else { "template" };
        for at in 1..count {
            if t.as_ref().is_some_and(|t| t.is_multi()) {
                break;
            }
            let classes: Vec<String> = match (&l, &t) {
                (Some(l), _) => l.entities()[at]
                    .property_sets
                    .iter()
                    .map(|s| s.object.class(l.strings()).to_owned())
                    .collect(),
                (_, Some(t)) => t.entities[at]
                    .sets
                    .iter()
                    .map(|s| s.object.class(t.strings()).to_owned())
                    .collect(),
                _ => unreachable!(),
            };
            let donor = |class: &str| match (&l, &t) {
                (Some(l), _) => Donor::from_layer(l, at, class),
                (_, Some(t)) => Donor::from_template(t, at, class),
                _ => unreachable!(),
            };
            let plan = |edits: &[Edit], vfs: &mut GameVfs| match (&l, &t) {
                (Some(l), _) => {
                    ps::plan_layer_with_name_dependencies(l, at, edits, vfs, &refs, path)
                }
                (_, Some(t)) => {
                    ps::plan_template_with_name_dependencies(t, edits, vfs, &refs, path)
                }
                _ => unreachable!(),
            };
            let sample = format!("{path}#{at}");
            for &class in CLASSES {
                if classes.iter().any(|c| c == class) {
                    let d = donor(class)?;
                    if *layer && !donors.contains_key(class) {
                        donors.insert(class, d.clone());
                    }
                    if !check.take(&format!("{kind}/{class}/owner")) {
                        continue;
                    }
                    let result = plan(&[Edit::Replace(d)], &mut vfs).and_then(|p| {
                        (p.after_bytes() == bytes.as_slice())
                            .then_some(())
                            .ok_or("no-op replacement changed bytes".into())
                    });
                    check.record(format!("{kind}/{class}/noop"), result, &sample);
                    let result = plan(&[Edit::Remove(class.into())], &mut vfs).map(|p| {
                        assert!(p.report().bounds.is_none());
                    });
                    check.record(format!("{kind}/{class}/remove"), result, &sample);
                } else if let Some(d) = donors.get(class) {
                    let key = format!("{kind}/{class}/add");
                    if !check.take(&key) {
                        continue;
                    }
                    let result = plan(&[Edit::Add(d.clone())], &mut vfs).map(|p| {
                        assert!(p.report().bounds.is_none());
                    });
                    check.record(key, result, &sample);
                }
            }
        }
        let written = match (&l, &t) {
            (Some(l), _) => l.write(),
            (_, Some(t)) => t.write(),
            _ => unreachable!(),
        };
        assert_eq!(&written, bytes, "{path}");
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
