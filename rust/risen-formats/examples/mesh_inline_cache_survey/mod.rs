//! Compare the mounted inline and cached boxes used by ordinary meshes.
use crate::census::Document;
use risen_formats::{
    bounds::{self, mesh_lod},
    resource,
    vfs::{GameVfs, VfsEntry},
};
use serde::Serialize;
use std::collections::{BTreeMap, btree_map::Entry};

const MESHES: &str = "data/common/meshes";
const EXTENSION: &str = "._xmsh";
const CLASS: &str = "eCMesh_PS";
type BoxBits = [u32; 6];
type Counts = BTreeMap<&'static str, usize>;

#[derive(Serialize)]
struct Asset {
    inline_paths: Vec<String>,
    inline: Option<BoxBits>,
    cached: Option<BoxBits>,
    comparison: &'static str,
    owners: Counts,
    simple_layer_boxes: Counts,
    first_owner: String,
}

#[derive(Serialize)]
pub struct Report {
    exact_documents: usize,
    cache_entries: usize,
    owners: Counts,
    assets_by_comparison: Counts,
    owners_by_comparison: Counts,
    simple_layer_boxes: Counts,
    assets: BTreeMap<String, Asset>,
}

fn bump(counts: &mut Counts, key: &'static str) {
    *counts.entry(key).or_default() += 1;
}

fn inspect(
    vfs: &GameVfs,
    entries: &[&VfsEntry],
    cached: Option<BoxBits>,
    location: String,
) -> Result<Asset, Box<dyn std::error::Error>> {
    let inline = if let [entry] = entries {
        resource::static_mesh_boundary(&vfs.read(entry)?)
            .ok()
            .map(|box_| box_.map(f32::to_bits))
    } else {
        None
    };
    let comparison = match (entries.len(), inline, cached) {
        (0, _, Some(_)) => "cache_only",
        (0, _, None) => "both_missing",
        (1, None, _) => "invalid_inline",
        (1, Some(_), None) => "inline_only",
        (1, Some(a), Some(b)) if a == b => "same_bits",
        (1, Some(a), Some(b)) if a.map(f32::from_bits) == b.map(f32::from_bits) => "equal_values",
        (1, Some(_), Some(_)) => "different_values",
        _ => "ambiguous_inline",
    };
    Ok(Asset {
        inline_paths: entries.iter().map(|entry| entry.path.clone()).collect(),
        inline,
        cached,
        comparison,
        owners: Counts::new(),
        simple_layer_boxes: Counts::new(),
        first_owner: location,
    })
}

pub fn compare(
    vfs: &GameVfs,
    documents: &[(String, Document)],
) -> Result<Report, Box<dyn std::error::Error>> {
    let cache_entry = vfs.find(MESHES, "compiled_meshes.bin")?;
    let cache = mesh_lod::cache_boundaries(&vfs.read(cache_entry)?)?;
    let mut inline = BTreeMap::<String, Vec<&VfsEntry>>::new();
    for entry in vfs.files(MESHES, EXTENSION) {
        let name = entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        inline.entry(name).or_default().push(entry);
    }
    let mut report = Report {
        exact_documents: documents.len(),
        cache_entries: cache.len(),
        owners: Counts::new(),
        assets_by_comparison: Counts::new(),
        owners_by_comparison: Counts::new(),
        simple_layer_boxes: Counts::new(),
        assets: BTreeMap::new(),
    };
    for (path, document) in documents {
        for at in document.owners() {
            let classes = document.classes(at);
            match classes.iter().filter(|class| class.as_str() == CLASS).count() {
                0 => continue,
                1 => {}
                _ => {
                    bump(&mut report.owners, "duplicate_mesh_set");
                    continue;
                }
            }
            let object = document.object(at, CLASS);
            let Some(file) = bounds::string_value(&object, document.strings(), "MeshFileName")
                .filter(|file| !file.is_empty())
            else {
                bump(&mut report.owners, "missing_mesh_name");
                continue;
            };
            if mesh_lod::is_lod_name(file) {
                bump(&mut report.owners, "lod");
                continue;
            }
            bump(&mut report.owners, "ordinary");
            let name = mesh_lod::compiled_mesh_name(file).to_ascii_lowercase();
            let key = name.strip_suffix(EXTENSION).unwrap();
            let asset = match report.assets.entry(name.clone()) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    let sources = inline.get(&name).map(Vec::as_slice).unwrap_or_default();
                    let cached = cache.get(key).map(|box_| box_.map(f32::to_bits));
                    let asset = inspect(vfs, sources, cached, format!("{path}#{at}"))?;
                    bump(&mut report.assets_by_comparison, asset.comparison);
                    entry.insert(asset)
                }
            };
            bump(&mut asset.owners, document.kind());
            bump(&mut report.owners_by_comparison, asset.comparison);
            if let Document::Layer(layer) = document
                && (classes.len() == 1
                    || classes.len() == 2 && classes.iter().any(|class| class == "eCIlluminated_PS"))
            {
                let stored = layer.entities()[at].local_box.map(f32::to_bits);
                let status = match (asset.inline == Some(stored), asset.cached == Some(stored)) {
                    (true, true) => "matches_both",
                    (true, false) => "matches_inline",
                    (false, true) => "matches_cache",
                    (false, false) => "matches_neither",
                };
                bump(&mut asset.simple_layer_boxes, status);
                bump(&mut report.simple_layer_boxes, status);
            }
        }
    }
    Ok(report)
}
