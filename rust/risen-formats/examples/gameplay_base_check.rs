//! Read-only Item/Interaction operation census over the mounted corpus. No installation writes.
//! Every real owner gets a no-op replacement, a removal and a changed replacement, each compared
//! byte for byte with the expected document; up to LIMIT (second argument, default 40) non-owners
//! per kind/class get an addition that must undo exactly.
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
/// Distinct donors per class tried for a changed replacement.
const DONORS: usize = 4;

#[derive(Default, Serialize)]
struct Check {
    files: usize,
    owners: BTreeMap<String, usize>,
    operations: BTreeMap<String, usize>,
    refusals: BTreeMap<String, usize>,
    samples: BTreeMap<String, String>,
    /// Layer Item additions that turned the geometry flag from 0 to 1.
    item_add_geometry_flag_set: usize,
}
impl Check {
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
    fn count(&self, key: &str) -> usize {
        self.operations.get(key).copied().unwrap_or(0)
    }
}

#[derive(Clone)]
enum Document {
    Layer(Lrent),
    Template(Tple),
}
impl Document {
    fn strings(&self) -> &[String] {
        match self {
            Self::Layer(l) => l.strings(),
            Self::Template(t) => t.strings(),
        }
    }
    fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Layer(l) => l.write(),
            Self::Template(t) => t.write(),
        }
    }
    fn owners(&self) -> std::ops::Range<usize> {
        match self {
            Self::Layer(l) => 1..l.entities().len(),
            Self::Template(t) if t.is_multi() => 0..0,
            Self::Template(_) => 1..2,
        }
    }
    fn kind(&self) -> &'static str {
        match self {
            Self::Layer(_) => "layer",
            Self::Template(_) => "template",
        }
    }
    fn classes(&self, at: usize) -> Vec<String> {
        let strings = self.strings();
        match self {
            Self::Layer(l) => l.entities()[at]
                .property_sets
                .iter()
                .map(|s| s.object.class(strings).to_owned())
                .collect(),
            Self::Template(t) => t.entities[at]
                .sets
                .iter()
                .map(|s| s.object.class(strings).to_owned())
                .collect(),
        }
    }
    fn donor(&self, at: usize, class: &str) -> ps::Result<Donor> {
        match self {
            Self::Layer(l) => Donor::from_layer(l, at, class),
            Self::Template(t) => Donor::from_template(t, at, class),
        }
    }
    fn plan(
        &self,
        at: usize,
        edits: &[Edit],
        vfs: &mut GameVfs,
        refs: Option<(&references::Index, &str)>,
    ) -> ps::Result<ps::Plan> {
        match (self, refs) {
            (Self::Layer(l), Some((refs, path))) => {
                ps::plan_layer_with_name_dependencies(l, at, edits, vfs, refs, path)
            }
            (Self::Template(t), Some((refs, path))) => {
                ps::plan_template_with_name_dependencies(t, edits, vfs, refs, path)
            }
            (Self::Layer(l), None) => ps::plan_layer(l, at, edits, vfs),
            (Self::Template(t), None) => ps::plan_template(t, edits, vfs),
        }
    }
    fn applied(&self, p: ps::Plan) -> ps::Result<Self> {
        let mut out = self.clone();
        match &mut out {
            Self::Layer(l) => {
                p.apply_layer(l)?;
            }
            Self::Template(t) => {
                p.apply_template(t)?;
            }
        }
        Ok(out)
    }
    fn without(&self, at: usize, class: &str) -> Self {
        let mut out = self.clone();
        let strings = self.strings().to_vec();
        match &mut out {
            Self::Layer(l) => l.context_mut().unwrap().entities[at]
                .property_sets
                .retain(|s| s.object.class(&strings) != class),
            Self::Template(t) => t.entities[at]
                .sets
                .retain(|s| s.object.class(&strings) != class),
        }
        out
    }
    /// Donor strings are appended; the original peers keep their indices.
    fn truncate_strings(&mut self, len: usize) {
        match self {
            Self::Layer(l) => l.archive.strings.truncate(len),
            Self::Template(t) => t.archive.strings.truncate(len),
        }
    }
    fn geometry_flag(&mut self, at: usize) -> Option<&mut u8> {
        match self {
            Self::Layer(l) => Some(&mut l.context_mut().unwrap().entities[at].unknown_b3),
            Self::Template(_) => None,
        }
    }
}

/// `changed` minus `class` must equal `original` minus `class`: the edit touched nothing else.
fn same_outside(original: &Document, changed: &Document, at: usize, class: &str) -> bool {
    let mut changed = changed.without(at, class);
    changed.truncate_strings(original.strings().len());
    changed.bytes() == original.without(at, class).bytes()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("gameplay_base_check GAME [LIMIT]")?;
    let limit: usize = std::env::args().nth(2).map_or(Ok(40), |a| a.parse())?;
    let mut vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut check = Check::default();
    let mut documents = Vec::new();
    let mut donors: BTreeMap<&str, Vec<(Donor, String)>> = BTreeMap::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let document = if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            Document::Layer(Lrent::read(&bytes)?)
        } else {
            Document::Template(Tple::read(&bytes)?)
        };
        assert_eq!(document.bytes(), bytes, "{}", entry.path);
        for at in document.owners() {
            let classes = document.classes(at);
            for &class in CLASSES {
                let list = donors.entry(class).or_default();
                // One donor per document, half from layers and half from templates.
                let kind_count = list
                    .iter()
                    .filter(|(_, p)| p.to_ascii_lowercase().ends_with(".lrent"))
                    .count();
                let kind_count = match document {
                    Document::Layer(_) => kind_count,
                    Document::Template(_) => list.len() - kind_count,
                };
                if classes.iter().any(|c| c == class)
                    && kind_count < DONORS / 2
                    && list.iter().all(|(_, p)| p != &entry.path)
                {
                    list.push((document.donor(at, class)?, entry.path.clone()));
                }
            }
        }
        documents.push((entry.path.clone(), document));
        check.files += 1;
    }
    for &class in CLASSES {
        assert_eq!(donors[class].len(), DONORS, "{class}: too few donors");
    }
    for (path, original) in &documents {
        let before = original.bytes();
        let kind = original.kind();
        let project = Some((&refs, path.as_str()));
        for at in original.owners() {
            let classes = original.classes(at);
            let sample = format!("{path}#{at}");
            for &class in CLASSES {
                if classes.iter().any(|c| c == class) {
                    *check.owners.entry(format!("{kind}/{class}")).or_default() += 1;
                    let d = original.donor(at, class)?;
                    let result = original
                        .plan(at, &[Edit::Replace(d)], &mut vfs, project)
                        .and_then(|p| {
                            (p.after_bytes() == before.as_slice())
                                .then_some(())
                                .ok_or("no-op replacement changed bytes".into())
                        });
                    check.record(format!("{kind}/{class}/noop"), result, &sample);

                    let result = original
                        .plan(at, &[Edit::Remove(class.into())], &mut vfs, project)
                        .and_then(|p| {
                            assert!(p.report().bounds.is_none());
                            assert_eq!(p.report().removed_item, class == "gCItem_PS");
                            (p.after_bytes() == original.without(at, class).bytes())
                                .then_some(())
                                .ok_or("removal changed more than the set".into())
                        });
                    check.record(format!("{kind}/{class}/remove"), result, &sample);

                    let mut result = Err("no donor changes the bytes".to_owned());
                    for (donor, _) in &donors[class] {
                        match original.plan(at, &[Edit::Replace(donor.clone())], &mut vfs, project)
                        {
                            Ok(p) if p.after_bytes() != before.as_slice() => {
                                assert!(p.report().bounds.is_none());
                                let changed = original.applied(p)?;
                                result = same_outside(original, &changed, at, class)
                                    .then_some(())
                                    .ok_or("replacement changed more than the set".into());
                                break;
                            }
                            Ok(_) => {}
                            Err(e) => result = Err(e),
                        }
                    }
                    check.record(format!("{kind}/{class}/replace"), result, &sample);
                } else {
                    let key = format!("{kind}/{class}/add");
                    if check.count(&key) >= limit {
                        continue;
                    }
                    let donor = donors[class][check.count(&key) % DONORS].0.clone();
                    let result = original
                        .plan(at, &[Edit::Add(donor)], &mut vfs, project)
                        .and_then(|p| {
                            assert!(p.report().bounds.is_none());
                            let mut changed = original.applied(p)?;
                            // Item removal needs a project snapshot of the changed document;
                            // undo Item by hand and prove the only other change is the
                            // reviewed geometry flag. Interaction is removed by a real plan.
                            if class == "gCItem_PS" {
                                if let (Some(after), Some(&mut was)) = (
                                    changed.geometry_flag(at).map(|f| *f),
                                    original.clone().geometry_flag(at),
                                ) {
                                    if after != 1 {
                                        return Err("layer Item addition kept geometry flag".into());
                                    }
                                    if was == 0 {
                                        check.item_add_geometry_flag_set += 1;
                                    }
                                    *changed.geometry_flag(at).unwrap() = was;
                                }
                                changed = changed.without(at, class);
                            } else {
                                let p = changed.plan(
                                    at,
                                    &[Edit::Remove(class.into())],
                                    &mut vfs,
                                    None,
                                )?;
                                changed = changed.applied(p)?;
                            }
                            changed.truncate_strings(original.strings().len());
                            (changed.bytes() == before)
                                .then_some(())
                                .ok_or("add/remove cycle differs".into())
                        });
                    check.record(key, result, &sample);
                }
            }
        }
        assert_eq!(original.bytes(), before);
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
