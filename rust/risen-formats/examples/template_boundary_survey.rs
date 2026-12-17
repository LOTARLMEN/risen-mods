//! Direct template callback and serialized creator census; no native object construction.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    bounds::{self, collider, simple},
    collision,
    lrent::{Creator, DynamicEntity},
    property_sets::{Edit, rigid_body},
    tple::TemplateEntity,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    template_entities: Counts,
    template_guid_cardinalities: Counts,
    collider_callbacks: Counts,
    collider_visual_predicates: Counts,
    collider_generic_difference: Counts,
    body_callbacks: Counts,
    body_layer_rule_difference: usize,
    creators: Counts,
    physical_creator_roles: Counts,
    creator_dates: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_presence: Option<Vec<serde_json::Value>>,
    scope: String,
}
const COLLIDER: &str = "eCCollisionShape_PS";

fn collider_profile(doc: &Document, at: usize) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let collider = doc.object(at, COLLIDER);
    let strings = doc.strings();
    let shapes = collision::shapes(&collider, strings)?;
    Ok(serde_json::json!({
        "range": bounds::enum_value(&collider, strings, "Range"),
        "group": bounds::enum_value(&collider, strings, "Group"),
        "is_unique": collision::checked_boolean(&collider, strings, "IsUnique")?,
        "shapes": shapes.iter().map(|shape| serde_json::json!({
            "kind": collision::shape_name(shape.kind), "group": shape.group,
            "resource": shape.mesh, "index": shape.resource_index,
        })).collect::<Vec<_>>(),
    }))
}

fn body_presence_case(
    source: (&str, &Document, usize, &DynamicEntity),
    creator: (&str, &Document, usize, &TemplateEntity),
    vfs: &mut GameVfs,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let (path, doc, at, owner) = source;
    let (creator_path, creator_doc, creator_at, template) = creator;
    let body = creator_doc.object(creator_at, rigid_body::CLASS);
    let creator_strings = creator_doc.strings();
    rigid_body::check_rigid_body_schema(&body, creator_strings)?;
    let addition = Edit::Add(creator_doc.donor(creator_at, rigid_body::CLASS)?);
    let add_refusal = doc.plan(at, &[addition], vfs, None)
        .err().ok_or("body addition unexpectedly accepted")?;
    let removal = Edit::Remove(rigid_body::CLASS.into());
    let remove_refusal = creator_doc.plan(creator_at, &[removal], vfs, None)
        .err().ok_or("body removal unexpectedly accepted")?;
    let mut creator_peers = creator_doc.classes(creator_at);
    creator_peers.retain(|class| class != rigid_body::CLASS);
    creator_peers.sort();
    let mut layer_peers = doc.classes(at);
    layer_peers.sort();
    Ok(serde_json::json!({
        "owner": format!("{path}#{at}"), "owner_guid": owner.id.text(),
        "owner_name": doc.strings().get(owner.name.0 as usize),
        "creator": format!("{creator_path}#{creator_at}"), "creator_guid": template.id.text(),
        "timestamp_matches": owner.data_changed == template.data_changed,
        "other_classes_match": layer_peers == creator_peers,
        "owner_classes": layer_peers, "creator_classes_without_body": creator_peers,
        "owner_collider": collider_profile(doc, at)?,
        "creator_collider": collider_profile(creator_doc, creator_at)?,
        "creator_body": {
            "mass": bounds::floats::<1>(&body, creator_strings, "TotalMass").map(|[mass]| mass),
            "flags": bounds::enum_value(&body, creator_strings, "BodyFlag"),
        },
        "planner_refusals": [add_refusal, remove_refusal],
    }))
}

fn add(c: &mut Counts, key: impl Into<String>) { *c.entry(key.into()).or_default() += 1; }
fn has(e: &TemplateEntity, strings: &[String], class: &str) -> bool {
    e.sets.iter().any(|s| s.object.class(strings) == class)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("template_boundary_survey GAME [--body-presence]")?;
    let body_presence = match args.next().as_deref() {
        None => None,
        Some("--body-presence") if args.next().is_none() => Some(Vec::new()),
        _ => return Err("template_boundary_survey GAME [--body-presence]".into()),
    };
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut r = Report { files: docs.len(), body_presence, scope: "Read-only direct-template raw collider/body callback model and serialized GUID/date observations. Direct attachment differs from a constructed instance. All mounted template entities are indexed, including ref-template aliases; no recursive resolution, native load/patch execution, physics cooking, structural permission or old-save claim. Generic bounds/planners keep their previous unknown attachment context.".into(), ..Report::default() };
    let mut templates: BTreeMap<[u8; 16], Vec<(usize, usize)>> = BTreeMap::new();
    for (d, (path, doc)) in docs.iter().enumerate() {
        let Document::Template(t) = doc else { continue; };
        for (at, e) in t.entities.iter().enumerate() {
            // Include roots and reference entities as candidates; never silently select a role.
            templates.entry(e.id.guid).or_default().push((d, at));
            add(&mut r.template_entities, format!("{}/{}", if at == 0 { "root" } else { "nonroot" },
                if e.ref_template.is_some() { "referenced" } else { "direct" }));
            if e.ref_template.is_some() || at == 0 { continue; }
            let objects: Vec<_> = e.sets.iter().map(|s| &s.object).collect();
            let visual = bounds::visual_presence(&objects, t.strings());
            for o in &objects {
                let location = format!("{path}#{at}");
                match o.class(t.strings()) {
                    "eCCollisionShape_PS" => {
                        add(&mut r.collider_visual_predicates, format!("{visual:?}"));
                        match collider::template_boundary(o, t.strings()) {
                            Ok(b) => {
                                add(&mut r.collider_callbacks, if b.is_some() { "overriding_box" } else { "no_contribution" });
                                // Compare the old generic path without upgrading its certainty.
                                let generic = bounds::object_bounds(&[o], t.strings(), |_, _| Ok(None))?;
                                add(&mut r.collider_generic_difference, match b {
                                    Some(b) if b.map(f32::to_bits) == generic.local_box.map(f32::to_bits) => "same_box_still_different_context",
                                    _ => "different_or_absent",
                                });
                            }
                            Err(error) => { add(&mut r.errors, &error); r.samples.entry(error).or_insert(location); }
                        }
                    }
                    "eCRigidBody_PS" => {
                        let collider = has(e, t.strings(), "eCCollisionShape_PS");
                        let b = simple::template_rigid_body_boundary(o, t.strings(), collider)?;
                        add(&mut r.body_callbacks, if b.is_some() { "origin" } else { "collider_suppressed" });
                        if simple::attached_rigid_body_boundary(o, t.strings(), visual, collider)? != b {
                            r.body_layer_rule_difference += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for values in templates.values() { add(&mut r.template_guid_cardinalities, values.len().to_string()); }
    for (path, doc) in &docs {
        if let Document::Layer(l) = doc {
            for (at, e) in l.entities().iter().enumerate().skip(1) {
                let creator = match &e.creator { Creator::Proxy(p) => p.id, Creator::Old { id, .. } => *id };
                let candidates = creator.and_then(|id| templates.get(&id.guid));
                let (key, target) = match (creator, candidates.map(Vec::as_slice)) {
                    (None, _) => ("absent", None),
                    (Some(_), None) => ("missing", None),
                    (_, Some([(d, at)])) => {
                        let Document::Template(t) = &docs[*d].1 else { unreachable!() };
                        let owner = &t.entities[*at];
                        (if *at == 0 { "unique_root" } else if owner.ref_template.is_some() { "unique_referenced" } else { "unique_direct" }, Some((owner, t.strings())))
                    }
                    _ => ("ambiguous", None),
                };
                add(&mut r.creators, key);
                if let Some((owner, _)) = target {
                    add(&mut r.creator_dates, if e.data_changed == owner.data_changed { "same" } else { "different" });
                }
                let collider = e.property_sets.iter().any(|s| s.object.class(l.strings()) == "eCCollisionShape_PS");
                let body = e.property_sets.iter().any(|s| s.object.class(l.strings()) == "eCRigidBody_PS");
                if collider || body {
                    let roles = target.map(|(owner, strings)| format!("collider{}/body{}", has(owner, strings, "eCCollisionShape_PS"), has(owner, strings, "eCRigidBody_PS"))).unwrap_or_else(|| "unresolved".into());
                    add(&mut r.physical_creator_roles, format!("instance/collider{collider}/body{body}/{key}/{roles}"));
                }
                if let Some(report) = &mut r.body_presence
                    && collider
                    && !body
                    && let Some((template, strings)) = target
                    && has(template, strings, COLLIDER)
                    && has(template, strings, rigid_body::CLASS)
                    && let Some([(d, creator_at)]) = candidates.map(Vec::as_slice)
                {
                    let (creator_path, creator_doc) = &docs[*d];
                    report.push(body_presence_case(
                        (path, doc, at, e),
                        (creator_path, creator_doc, *creator_at, template),
                        &mut vfs,
                    )?);
                }
            }
        }
        let entry = vfs.find("data/common", path)?;
        assert_eq!(vfs.read(entry)?, doc.bytes(), "source changed: {path}");
    }
    eprintln!("Template context: {} exact mounted documents", r.files);
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
