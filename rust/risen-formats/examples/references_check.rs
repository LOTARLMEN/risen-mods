//! Read-only GUID reference audit of effective mounted layers and templates.
use risen_formats::{
    references::{Index, Namespace, Resolution},
    vfs::GameVfs,
};
use serde_json::json;
use std::collections::BTreeMap;

fn main() {
    let mut args = std::env::args().skip(1);
    let game = args
        .next()
        .expect("references_check GAME [data/common/projects/World]");
    let scope = args
        .next()
        .unwrap_or_else(|| "data/common/projects/World".into());
    assert!(args.next().is_none());
    let vfs = GameVfs::open(&game).unwrap();
    let graph = Index::from_vfs(&vfs, &scope).unwrap();
    let mut reasons = BTreeMap::<String, usize>::new();
    for gap in graph.gaps() {
        *reasons.entry(gap.reason.clone()).or_default() += 1;
    }
    let mut sites = BTreeMap::<String, usize>::new();
    for reference in graph.references() {
        let kind = if reference.source.field.contains("class_data") {
            "class_data"
        } else if reference.source.field.ends_with("creator") {
            "creator"
        } else if reference.source.field.ends_with("ref_template") {
            "prefab_template"
        } else {
            "property"
        };
        *sites
            .entry(format!("{:?}:{kind}", reference.target.namespace))
            .or_default() += 1;
        assert!(
            graph
                .incoming(reference.target)
                .any(|r| std::ptr::eq(r, reference))
        );
    }
    let missing = graph
        .unresolved()
        .filter(|r| matches!(graph.resolve(r.target), Resolution::Missing))
        .count();
    let ambiguous = graph
        .unresolved()
        .filter(|r| matches!(graph.resolve(r.target), Resolution::Ambiguous(_)))
        .count();
    let mut roots = std::collections::BTreeSet::new();
    for entry in vfs.files("data/common/templates", ".tple") {
        let template = risen_formats::tple::Tple::read(&vfs.read(entry).unwrap()).unwrap();
        if let Some(root) = template.entities.first() {
            roots.insert(root.id.guid);
        }
    }
    let missing_template_roots = graph
        .unresolved()
        .filter(|r| r.target.namespace == Namespace::Template && roots.contains(&r.target.guid))
        .count();
    let mut unresolved_sites = BTreeMap::<String, usize>::new();
    let mut unresolved_fields = BTreeMap::<String, usize>::new();
    let mut missing_zero_guids = 0usize;
    let mut missing_from_templates = 0usize;
    for reference in graph.unresolved() {
        let field = &reference.source.field;
        let kind = if field.contains("class_data") {
            "class_data"
        } else if field.ends_with("creator") {
            "creator"
        } else if field.ends_with("ref_template") {
            "prefab_template"
        } else {
            "property"
        };
        *unresolved_sites
            .entry(format!("{:?}:{kind}", reference.target.namespace))
            .or_default() += 1;
        let parts: Vec<_> = field.split('/').collect();
        let property = parts.iter().position(|p| p.starts_with("properties["));
        let field_key = property
            .map(|i| {
                format!(
                    "{}:{}",
                    parts[i.saturating_sub(1)],
                    parts[i].split_once(':').map_or(parts[i], |(_, name)| name)
                )
            })
            .unwrap_or_else(|| kind.into());
        *unresolved_fields.entry(field_key).or_default() += 1;
        missing_zero_guids += usize::from(reference.target.guid == [0; 16]);
        missing_from_templates += usize::from(reference.source.document.ends_with(".tple"));
    }
    graph.verify_vfs(&GameVfs::open(&game).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&json!({
        "scope": scope,
        "documents_byte_identical": graph.document_count(),
        "entity_nodes": graph.nodes().filter(|n| n.key.namespace == Namespace::Entity).count(),
        "template_records": graph.nodes().filter(|n| n.key.namespace == Namespace::Template).count(),
        "references": graph.references().len(),
        "entity_name_references": graph.name_references().len(),
        "missing_entity_names": graph.unresolved_names().filter(|r|matches!(graph.resolve_name(&r.name),Resolution::Missing)).count(),
        "ambiguous_entity_names": graph.unresolved_names().filter(|r|matches!(graph.resolve_name(&r.name),Resolution::Ambiguous(_))).count(),
        "entity_name_details": graph.name_references().iter().map(|reference| json!({"reference":reference,"resolution":graph.resolve_name(&reference.name)})).collect::<Vec<_>>(),
        "sites": sites,
        "missing_references": missing,
        "ambiguous_references": ambiguous,
        "unresolved_by_site": unresolved_sites,
        "unresolved_by_field": unresolved_fields,
        "missing_zero_guids": missing_zero_guids,
        "missing_from_templates": missing_from_templates,
        "missing_match_template_roots": missing_template_roots,
        "duplicate_guids": graph.duplicates().map(|(key, candidates)| json!({"key":key,"candidates":candidates})).collect::<Vec<_>>(),
        "unresolved_samples": graph.unresolved().take(40).collect::<Vec<_>>(),
        "coverage_gaps": graph.gaps().len(),
        "coverage_gap_reasons": reasons,
        "coverage_gap_details": graph.gaps(),
        "coverage_gap_samples": graph.gaps().iter().take(40).collect::<Vec<_>>(),
        "fresh_vfs_baselines_match": true,
        "game_files_written": false
    })).unwrap());
}
