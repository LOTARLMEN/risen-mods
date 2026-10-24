//! Shared runner of the gameplay operation censuses (gameplay_{base,lock,inventory}_check).
//! Real-owner operations run in parallel per document, each worker with its own GameVfs, and
//! merge in document order; the result-dependent addition pass stays sequential, so the JSON is
//! identical to a sequential run. Threads: RISEN_CENSUS_THREADS, default logical cores - 4; the
//! process runs at below-normal priority so the machine stays usable.
#![allow(dead_code)]
use risen_formats::{
    lrent::Lrent,
    property_sets::{self as ps, Donor, Edit},
    references,
    tple::Tple,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

pub trait Merge {
    fn absorb(&mut self, other: Self);
}
impl Merge for () {
    fn absorb(&mut self, _: Self) {}
}
impl Merge for usize {
    fn absorb(&mut self, other: Self) {
        *self += other;
    }
}
impl<V: Merge> Merge for BTreeMap<String, V> {
    fn absorb(&mut self, other: Self) {
        for (key, value) in other {
            match self.get_mut(&key) {
                Some(mine) => mine.absorb(value),
                None => {
                    self.insert(key, value);
                }
            }
        }
    }
}

/// `extra` holds the census-specific counters, serialized after the shared fields.
#[derive(Default, Serialize)]
pub struct Check<E> {
    pub files: usize,
    pub owners: BTreeMap<String, usize>,
    pub operations: BTreeMap<String, usize>,
    pub refusals: BTreeMap<String, usize>,
    pub samples: BTreeMap<String, String>,
    #[serde(flatten)]
    pub extra: E,
}
impl<E: Merge> Check<E> {
    pub fn record(&mut self, key: String, result: Result<(), String>, sample: &str) {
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
    pub fn count(&self, key: &str) -> usize {
        self.operations.get(key).copied().unwrap_or(0)
    }
    /// `other` comes from a later document: earlier samples win, as in a sequential run.
    pub fn merge(&mut self, other: Self) {
        self.files += other.files;
        self.owners.absorb(other.owners);
        self.operations.absorb(other.operations);
        self.refusals.absorb(other.refusals);
        for (key, sample) in other.samples {
            self.samples.entry(key).or_insert(sample);
        }
        self.extra.absorb(other.extra);
    }
}

#[derive(Clone)]
pub enum Document {
    Layer(Lrent),
    Template(Tple),
}
impl Document {
    pub fn strings(&self) -> &[String] {
        match self {
            Self::Layer(l) => l.strings(),
            Self::Template(t) => t.strings(),
        }
    }
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Layer(l) => l.write(),
            Self::Template(t) => t.write(),
        }
    }
    pub fn owners(&self) -> std::ops::Range<usize> {
        match self {
            Self::Layer(l) => 1..l.entities().len(),
            Self::Template(t) if t.is_multi() => 0..0,
            Self::Template(_) => 1..2,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Layer(_) => "layer",
            Self::Template(_) => "template",
        }
    }
    pub fn is_layer(&self) -> bool {
        matches!(self, Self::Layer(_))
    }
    pub fn classes(&self, at: usize) -> Vec<String> {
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
    pub fn object(&self, at: usize, class: &str) -> risen_formats::props::PropertyObject {
        let strings = self.strings();
        let mut sets = match self {
            Self::Layer(l) => l.entities()[at]
                .property_sets
                .iter()
                .map(|s| &s.object)
                .collect::<Vec<_>>(),
            Self::Template(t) => t.entities[at].sets.iter().map(|s| &s.object).collect(),
        };
        sets.retain(|o| o.class(strings) == class);
        sets[0].clone()
    }
    pub fn donor(&self, at: usize, class: &str) -> ps::Result<Donor> {
        match self {
            Self::Layer(l) => Donor::from_layer(l, at, class),
            Self::Template(t) => Donor::from_template(t, at, class),
        }
    }
    pub fn plan(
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
    pub fn applied(&self, p: ps::Plan) -> ps::Result<Self> {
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
    pub fn without(&self, at: usize, class: &str) -> Self {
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
    pub fn truncate_strings(&mut self, len: usize) {
        match self {
            Self::Layer(l) => l.archive.strings.truncate(len),
            Self::Template(t) => t.archive.strings.truncate(len),
        }
    }
    pub fn geometry_flag(&mut self, at: usize) -> Option<&mut u8> {
        match self {
            Self::Layer(l) => Some(&mut l.context_mut().unwrap().entities[at].unknown_b3),
            Self::Template(_) => None,
        }
    }
}

/// `changed` minus `class` must equal `original` minus `class`: the edit touched nothing else.
pub fn same_outside(original: &Document, changed: &Document, at: usize, class: &str) -> bool {
    let mut changed = changed.without(at, class);
    changed.truncate_strings(original.strings().len());
    changed.bytes() == original.without(at, class).bytes()
}

/// Mounted layers then templates, in VFS order, each checked for an exact round trip.
pub fn documents(vfs: &GameVfs) -> Result<Vec<(String, Document)>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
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
        out.push((entry.path.clone(), document));
    }
    Ok(out)
}

/// One donor per document and class, half from layers and half from templates, in document
/// order; `accept` may skip candidates (and record why).
pub fn pick_donors<'a>(
    documents: &[(String, Document)],
    classes: &[&'a str],
    count: usize,
    mut accept: impl FnMut(&Document, usize, &str) -> Result<bool, String>,
) -> Result<BTreeMap<&'a str, Vec<Donor>>, String> {
    let mut out: BTreeMap<&str, Vec<(Donor, &str, bool)>> = BTreeMap::new();
    for (path, document) in documents {
        for at in document.owners() {
            let present = document.classes(at);
            for &class in classes {
                let list = out.entry(class).or_default();
                let same_kind = list.iter().filter(|d| d.2 == document.is_layer()).count();
                if !present.iter().any(|c| c == class) || !accept(document, at, class)? {
                    continue;
                }
                if same_kind < count / 2 && list.iter().all(|d| d.1 != path) {
                    list.push((document.donor(at, class)?, path, document.is_layer()));
                }
            }
        }
    }
    let mut donors = BTreeMap::new();
    for &class in classes {
        let list = out.remove(class).unwrap_or_default();
        assert_eq!(list.len(), count, "{class}: too few donors");
        donors.insert(class, list.into_iter().map(|d| d.0).collect());
    }
    Ok(donors)
}

#[cfg(windows)]
fn below_normal_priority() {
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn SetPriorityClass(process: isize, class: u32) -> i32;
    }
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
    // SAFETY: the pseudo-handle of the current process needs no closing.
    unsafe {
        SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS);
    }
}
#[cfg(not(windows))]
fn below_normal_priority() {}

pub fn threads() -> usize {
    std::env::var("RISEN_CENSUS_THREADS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(4))
        })
        .max(1)
}

/// Runs `work` for every document on worker threads (each with its own GameVfs) and returns
/// the results in document order.
pub fn parallel<T: Send>(
    game: &str,
    documents: &[(String, Document)],
    work: impl Fn(&mut GameVfs, &str, &Document) -> Result<T, String> + Sync,
) -> Result<Vec<T>, String> {
    below_normal_priority();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results: Vec<_> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads().min(documents.len().max(1)))
            .map(|_| {
                scope.spawn(|| -> Result<Vec<(usize, T)>, String> {
                    let mut vfs = GameVfs::open(game).map_err(|e| e.to_string())?;
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some((path, document)) = documents.get(i) else {
                            return Ok(out);
                        };
                        out.push((i, work(&mut vfs, path, document)?));
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|w| w.join().expect("census worker panicked"))
            .collect()
    });
    let mut ordered: Vec<Option<T>> = std::iter::repeat_with(|| None)
        .take(documents.len())
        .collect();
    for result in results {
        for (i, value) in result? {
            ordered[i] = Some(value);
        }
    }
    Ok(ordered.into_iter().map(Option::unwrap).collect())
}
