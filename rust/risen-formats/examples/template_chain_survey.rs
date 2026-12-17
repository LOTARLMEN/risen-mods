//! Serialized reference chains against one immutable snapshot; no native template patching.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{references::{Builder, Namespace, TemplateChainEnd}, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: Counts,
    endings: Counts,
    lengths: Counts,
    edge_metadata: Counts,
    direct_roles: Counts,
    referenced_templates: BTreeMap<String, serde_json::Value>,
    scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("template_chain_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut builder = Builder::new();
    for (path, doc) in &docs {
        match doc {
            Document::Layer(l) => builder.add_layer(path, l)?,
            Document::Template(t) => builder.add_template(path, t)?,
        }
    }
    let index = builder.finish();
    let mut r = Report { files: docs.len(), scope: "Read-only serialized layer creator / template ref_template chains, including roots and prefab entities, through one reference snapshot. Raw edge metadata and unresolved/ambiguous/cyclic terminal outcomes are retained. Direct ends do not simulate the native empty-alias/late-overlay patch branches, class transfer, native namespace selection/loading, creator assignment, geometry adaptation, resource state or structural/save policy.".into(), ..Report::default() };
    for node in index.nodes() {
        let chain = index.authored_template_chain(node.key)?;
        let kind = if node.key.namespace == Namespace::Template { "template" } else { "layer" };
        add(&mut r.owners, kind);
        let ending = match &chain.end {
            TemplateChainEnd::NoCreator => "no_creator",
            TemplateChainEnd::Direct(n) => {
                add(&mut r.direct_roles, format!("{kind}/{}", if n.entity == 0 { "root" } else { "nonroot" }));
                "direct"
            }
            TemplateChainEnd::Missing(_) => "missing",
            TemplateChainEnd::Ambiguous { .. } => "ambiguous",
            TemplateChainEnd::Cycle(_) => "cycle",
        };
        add(&mut r.endings, format!("{kind}/{ending}"));
        add(&mut r.lengths, format!("{kind}/{}", chain.links.len()));
        for edge in &chain.links { add(&mut r.edge_metadata, format!("{kind}/{:08x}", edge.extra)); }
        if kind == "template" && !chain.links.is_empty() {
            r.referenced_templates.insert(format!("{}#{}", node.document, node.entity), serde_json::to_value(&chain)?);
        }
    }
    for (path, doc) in &docs {
        let entry = vfs.find("data/common", path)?;
        assert_eq!(vfs.read(entry)?, doc.bytes(), "source changed: {path}");
    }
    eprintln!("Template chains: {} exact mounted documents", r.files);
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
