use super::*;
use risen_formats::references::{Builder, Index, Key, Namespace, TemplateChainEnd};

fn key(n: u8, namespace: Namespace) -> Key { Key { namespace, guid: [n; 16] } }
fn tple(n: u8, target: Option<(u8, u32)>) -> Tple {
    let mut t = template(&layer(&[]));
    t.entities[0].id.guid = [n.wrapping_add(100); 16];
    t.entities[1].id.guid = [n; 16];
    t.entities[1].ref_template = target.map(|(n, extra)| PropertyId { guid: [n; 16], extra });
    t
}
fn index(templates: &[Tple]) -> Index {
    let mut b = Builder::new();
    for (i, t) in templates.iter().enumerate() { b.add_template(&format!("data/common/templates/{i}.tple"), t).unwrap(); }
    b.finish()
}

#[test]
fn template_chains_keep_order_metadata_and_template_namespace() {
    let templates = [tple(1, Some((2, 0xfeedface))), tple(2, Some((3, 7))), tple(3, None)];
    let before: Vec<_> = templates.iter().map(Tple::write).collect();
    let mut l = layer(&[]);
    let e = &mut l.context_mut().unwrap().entities[1];
    e.id.guid = [2; 16]; // Generic Entity lookup is now ambiguous; Template lookup stays unique.
    e.creator = Creator::Proxy(EntityProxy { version: 1, id: Some(PropertyId { guid: [1; 16], extra: 55 }) });
    let layer_before = l.write();
    let mut b = Builder::new();
    b.add_layer("data/common/projects/owner.lrent", &l).unwrap();
    for (i, t) in templates.iter().enumerate() { b.add_template(&format!("data/common/templates/{i}.tple"), t).unwrap(); }
    let refs = b.finish();
    // Template-only lookup must ignore the intentional generic namespace collision at2.
    let chain = refs.authored_template_chain(key(1, Namespace::Template)).unwrap();
    assert_eq!(chain.links.iter().map(|e| (e.target.guid[0], e.extra)).collect::<Vec<_>>(), [(2, 0xfeedface), (3, 7)]);
    assert!(matches!(chain.end, TemplateChainEnd::Direct(n) if n.key == key(3, Namespace::Template)));
    assert!(refs.authored_template_chain(key(2, Namespace::Entity)).unwrap_err().contains("ambiguous"));
    assert!(matches!(refs.authored_template_chain(key(2, Namespace::Template)).unwrap().end, TemplateChainEnd::Direct(n) if n.key.guid == [3; 16]));
    assert_eq!(templates.iter().map(Tple::write).collect::<Vec<_>>(), before);
    for bytes in before { assert_eq!(Tple::read(&bytes).unwrap().write(), bytes); }
    assert_eq!(l.write(), layer_before);
}

#[test]
fn creator_chain_supports_both_wire_forms_and_absent_creators_without_repair() {
    for old in [false, true] {
        let mut l = layer(&[]);
        let e = &mut l.context_mut().unwrap().entities[1]; e.id.guid = [9; 16];
        let id = Some(PropertyId { guid: [1; 16], extra: u32::MAX });
        e.creator = if old { Creator::Old { flag: 1, id } } else { Creator::Proxy(EntityProxy { version: 1, id }) };
        // Historical Creator wire is selected by the layer entity version, not this enum alone.
        if old { e.version = 211; e.version2 = None; }
        let before = l.write();
        assert_eq!(Lrent::read(&before).unwrap().write(), before);
        let mut b = Builder::new(); b.add_layer("data/common/projects/owner.lrent", &l).unwrap();
        b.add_template("data/common/templates/target.tple", &tple(1, None)).unwrap();
        let chain = b.finish().authored_template_chain(key(9, Namespace::Entity)).unwrap();
        assert_eq!(chain.links.len(), 1); assert_eq!(chain.links[0].extra, u32::MAX);
        assert!(matches!(chain.end, TemplateChainEnd::Direct(n) if n.key.guid == [1; 16]));
        assert_eq!(l.write(), before);
    }
    let l = layer(&[]); let before = l.write();
    let mut b = Builder::new(); b.add_layer("data/common/projects/owner.lrent", &l).unwrap();
    let chain = b.finish().authored_template_chain(Key { namespace: Namespace::Entity, guid: l.entities()[1].id.guid }).unwrap();
    assert!(chain.links.is_empty()); assert!(matches!(chain.end, TemplateChainEnd::NoCreator));
    assert_eq!(l.write(), before);
}

#[test]
fn template_chains_are_iterative_and_keep_snapshot_results_after_source_changes() {
    let mut templates = Vec::new();
    for i in 1u32..=1024 {
        let mut t = tple(1, None);
        t.entities[0].id.guid = [0xff; 16];
        t.entities[0].id.guid[..4].copy_from_slice(&i.to_le_bytes());
        t.entities[1].id.guid = [0; 16];
        t.entities[1].id.guid[..4].copy_from_slice(&i.to_le_bytes());
        if i < 1024 {
            let mut guid = [0; 16]; guid[..4].copy_from_slice(&(i + 1).to_le_bytes());
            t.entities[1].ref_template = Some(PropertyId { guid, extra: i });
        }
        templates.push(t);
    }
    let refs = index(&templates);
    let start = Key { namespace: Namespace::Template, guid: templates[0].entities[1].id.guid };
    let chain = refs.authored_template_chain(start).unwrap();
    assert_eq!(chain.links.len(), 1023);
    assert!(matches!(chain.end, TemplateChainEnd::Direct(_)));
    templates.last_mut().unwrap().entities[1].ref_template = Some(PropertyId { guid: start.guid, extra: 1024 });
    let cycle = index(&templates).authored_template_chain(start).unwrap();
    assert_eq!(cycle.links.len(), 1024);
    assert!(matches!(cycle.end, TemplateChainEnd::Cycle(k) if k == start));
    let original = refs.authored_template_chain(start).unwrap();
    assert_eq!(original.links.len(), 1023);
    assert!(matches!(original.end, TemplateChainEnd::Direct(_)));
}

#[test]
fn template_chains_report_missing_ambiguous_and_cycles_with_closing_edges() {
    let refs = index(&[tple(1, Some((2, 9)))]);
    let chain = refs.authored_template_chain(key(1, Namespace::Template)).unwrap();
    assert_eq!(chain.links.len(), 1);
    assert!(matches!(chain.end, TemplateChainEnd::Missing(k) if k.guid == [2; 16]));
    let refs = index(&[tple(1, Some((2, 9))), tple(2, None), tple(2, None)]);
    let chain = refs.authored_template_chain(key(1, Namespace::Template)).unwrap();
    assert!(matches!(chain.end, TemplateChainEnd::Ambiguous { target, candidates } if target.guid == [2; 16] && candidates.len() == 2));
    for templates in [vec![tple(1, Some((1, 8)))], vec![tple(1, Some((2, 8))), tple(2, Some((1, 9)))]] {
        let refs = index(&templates);
        let chain = refs.authored_template_chain(key(1, Namespace::Template)).unwrap();
        assert_eq!(chain.links.len(), templates.len());
        assert!(matches!(chain.end, TemplateChainEnd::Cycle(k) if k.guid == [1; 16]));
    }
    assert!(index(&[]).authored_template_chain(key(42, Namespace::Template)).unwrap_err().contains("missing"));
}
