//! Read-only mounted gameplay-set census and operation checks. No installation writes.
use risen_formats::{
    lrent::Lrent,
    property_sets::{self as ps, Donor, Edit},
    props::PropertyObject,
    references,
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

const CLASSES: &[&str] = &["gCBook_PS", "gCLetter_PS", "gCRecipe_PS", "gCCastInfo_PS"];

#[derive(Default, Serialize)]
struct Check {
    files: usize,
    owner_profiles: BTreeMap<String, usize>,
    values: BTreeMap<String, BTreeMap<String, usize>>,
    operations: BTreeMap<String, usize>,
    refusals: BTreeMap<String, usize>,
    cycle_samples: BTreeMap<String, String>,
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
    fn len(&self) -> usize {
        match self {
            Self::Layer(l) => l.entities().len(),
            Self::Template(t) => t.entities.len(),
        }
    }
    fn kind(&self) -> &str {
        match self {
            Self::Layer(_) => "layer",
            Self::Template(_) => "template",
        }
    }
    fn objects(&self, at: usize) -> Vec<&PropertyObject> {
        match self {
            Self::Layer(l) => l.entities()[at]
                .property_sets
                .iter()
                .map(|s| &s.object)
                .collect(),
            Self::Template(t) => t.entities[at].sets.iter().map(|s| &s.object).collect(),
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
    fn apply(&mut self, p: ps::Plan) -> ps::Result<()> {
        match self {
            Self::Layer(l) => {
                p.apply_layer(l)?;
            }
            Self::Template(t) => {
                p.apply_template(t)?;
            }
        }
        Ok(())
    }
    fn remove(&mut self, at: usize, class: &str) {
        let strings = self.strings().to_vec();
        match self {
            Self::Layer(l) => l.context_mut().unwrap().entities[at]
                .property_sets
                .retain(|s| s.object.class(&strings) != class),
            Self::Template(t) => t.entities[at]
                .sets
                .retain(|s| s.object.class(&strings) != class),
        }
    }
    fn truncate_strings(&mut self, len: usize) {
        match self {
            Self::Layer(l) => l.archive.strings.truncate(len),
            Self::Template(t) => t.archive.strings.truncate(len),
        }
    }
}
impl Check {
    fn success(&mut self, operation: &str, class: &str, kind: &str) {
        *self
            .operations
            .entry(format!("{kind}/{class}/{operation}"))
            .or_default() += 1;
    }
    fn refused(&mut self, operation: &str, class: &str, error: &str) {
        *self
            .refusals
            .entry(format!("{class}/{operation}: {error}"))
            .or_default() += 1;
    }
    fn owner(&mut self, objects: &[&PropertyObject], strings: &[String]) {
        for class in CLASSES {
            let Some(leaf) = objects.iter().find(|o| o.class(strings) == *class) else {
                continue;
            };
            let mut fields = Vec::new();
            for (peer, field) in [
                ("gCInteraction_PS", "UseType"),
                ("gCItem_PS", "UseType"),
                ("gCItem_PS", "Category"),
            ] {
                let value = objects
                    .iter()
                    .find(|o| o.class(strings) == peer)
                    .and_then(|o| o.body.as_ref())
                    .and_then(|b| b.props.typed(strings, field).ok());
                fields.push(format!("{peer}.{field}={value:?}"));
            }
            *self
                .owner_profiles
                .entry(format!("{class} | {}", fields.join("; ")))
                .or_default() += 1;
            for p in &leaf.body.as_ref().unwrap().props.list {
                let key = format!("{class}.{}", strings[p.name.0 as usize]);
                if matches!(
                    strings[p.name.0 as usize].as_str(),
                    "CastInfo" | "StartTask" | "FocusMode"
                ) {
                    *self
                        .values
                        .entry(key)
                        .or_default()
                        .entry(format!("{:?}", p.typed(strings).unwrap()))
                        .or_default() += 1;
                }
            }
        }
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("gameplay_sets_check GAME")?;
    let mut vfs = GameVfs::open(&game)?;
    let mut check = Check::default();
    let mut documents = Vec::new();
    let mut donors: BTreeMap<String, Vec<Donor>> = BTreeMap::new();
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
        for at in 0..document.len() {
            let objects = document.objects(at);
            check.owner(&objects, document.strings());
            for &class in CLASSES {
                if objects.iter().any(|o| o.class(document.strings()) == class)
                    && donors.get(class).map_or(0, Vec::len) < 2
                {
                    donors
                        .entry(class.into())
                        .or_default()
                        .push(document.donor(at, class)?);
                }
            }
        }
        assert_eq!(document.bytes(), bytes, "{}", entry.path);
        documents.push((entry.path.clone(), document));
        check.files += 1;
    }
    assert!(check.files > 0);
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    for (path, original) in &documents {
        let before = original.bytes();
        for at in 1..original.len() {
            let objects = original.objects(at);
            let classes: Vec<_> = objects
                .iter()
                .map(|o| o.class(original.strings()))
                .collect();
            if !classes.iter().any(|c| CLASSES.contains(c)) {
                continue;
            }
            for &class in CLASSES {
                let present = classes.contains(&class);
                if present {
                    let donor = original.donor(at, class)?;
                    let p =
                        original.plan(at, &[Edit::Replace(donor)], &mut vfs, Some((&refs, path)));
                    match p {
                        Ok(p) => {
                            assert_eq!(p.after_bytes(), before);
                            assert!(p.report().bounds.is_none());
                            check.success("noop", class, original.kind());
                        }
                        Err(e) => check.refused("noop", class, &e),
                    }
                    let p = original.plan(
                        at,
                        &[Edit::Remove(class.into())],
                        &mut vfs,
                        Some((&refs, path)),
                    );
                    match p {
                        Ok(p) => {
                            assert!(p.report().bounds.is_none());
                            let mut expected = original.clone();
                            expected.remove(at, class);
                            assert_eq!(p.after_bytes(), expected.bytes());
                            check.success("remove", class, original.kind());
                        }
                        Err(e) => check.refused("remove", class, &e),
                    }
                    for donor in &donors[class] {
                        match original.plan(
                            at,
                            &[Edit::Replace(donor.clone())],
                            &mut vfs,
                            Some((&refs, path)),
                        ) {
                            Ok(p) if p.after_bytes() != before => {
                                assert!(p.report().bounds.is_none());
                                let mut expected = original.clone();
                                expected.remove(at, class);
                                let mut changed = original.clone();
                                changed.apply(p)?;
                                changed.remove(at, class);
                                // Cross-table donor indices are append-only; peers must keep their original indices.
                                changed.truncate_strings(original.strings().len());
                                assert_eq!(changed.bytes(), expected.bytes());
                                check.success("replace", class, original.kind());
                                break;
                            }
                            Ok(_) => {}
                            Err(e) => check.refused("replace", class, &e),
                        }
                    }
                } else {
                    let key = format!("{}/{class}/add", original.kind());
                    if check.operations.get(&key).copied().unwrap_or(0) >= 4 {
                        continue;
                    }
                    match original.plan(
                        at,
                        &[Edit::Add(donors[class][0].clone())],
                        &mut vfs,
                        Some((&refs, path)),
                    ) {
                        Ok(p) => {
                            assert!(p.report().bounds.is_none());
                            let mut changed = original.clone();
                            changed.apply(p)?;
                            let p =
                                changed.plan(at, &[Edit::Remove(class.into())], &mut vfs, None)?;
                            changed.apply(p)?;
                            changed.truncate_strings(original.strings().len());
                            assert_eq!(changed.bytes(), before);
                            check.success("add", class, original.kind());
                            check.success("add_remove_cycle", class, original.kind());
                            check
                                .cycle_samples
                                .entry(key)
                                .or_insert(format!("{path}#{at}"));
                        }
                        Err(e) => check.refused("add", class, &e),
                    }
                }
            }
        }
        assert_eq!(original.bytes(), before);
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, before);
    }
    for &class in CLASSES {
        let expected: usize = check
            .owner_profiles
            .iter()
            .filter(|(key, _)| key.starts_with(&format!("{class} |")))
            .map(|(_, n)| n)
            .sum();
        for operation in ["noop", "remove", "replace"] {
            let actual: usize = check
                .operations
                .iter()
                .filter(|(key, _)| key.ends_with(&format!("/{class}/{operation}")))
                .map(|(_, n)| n)
                .sum();
            assert_eq!(
                actual, expected,
                "incomplete real-owner {class}/{operation} coverage"
            );
        }
        for kind in ["layer", "template"] {
            assert!(
                check
                    .operations
                    .get(&format!("{kind}/{class}/replace"))
                    .copied()
                    .unwrap_or(0)
                    > 0,
                "no real replacement: {kind}/{class}"
            );
            assert!(
                check
                    .operations
                    .get(&format!("{kind}/{class}/add_remove_cycle"))
                    .copied()
                    .unwrap_or(0)
                    > 0,
                "no real add/remove cycle: {kind}/{class}"
            );
        }
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
