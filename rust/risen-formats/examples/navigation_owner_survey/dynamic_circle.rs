//! Inspect dynamic actor circles and check whether indexed saves carry their own set.
use super::{
    Counts, Document, bump,
    circle_obstacles::probe,
    routines::{NAVIGATION, visit_saved_entities},
};
use risen_formats::{
    lrent::{Creator, PropertyId},
    property_sets::navigation::check_navigation_schema,
    references::{Index, Key, Namespace, Resolution},
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};

const CLASS: &str = "gCDynamicCollisionCircle_PS";
const MOVEMENT: &str = "gCCharacterMovement_PS";
const FIELD: &str = "Radius";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Authored>,
    creators: Counts,
    creator_radius_bits: Counts,
    refusals: BTreeMap<String, String>,
    saves: BTreeMap<String, Saved>,
}

#[derive(Default, Serialize)]
struct Authored {
    radius_bits: Counts,
    zone_radius_bits: Counts,
    peers: Counts,
}

#[derive(Default, Serialize)]
struct Saved {
    world: String,
    records: usize,
    empty_records: usize,
    property_set_records: usize,
    navigation_records: usize,
    type_6_records: usize,
    mounted_actors: usize,
    mounted_actors_with_payload: usize,
    mounted_actors_with_navigation: usize,
    mounted_actor_radius_bits: Counts,
}

fn bits(radius: f32) -> String {
    format!("{:08x}", radius.to_bits())
}

fn radius(doc: &Document, at: usize) -> Result<f32> {
    let object = doc.object(at, CLASS);
    let schema = check_navigation_schema(&object, doc.strings())?;
    let [Value::Float(radius)] = schema.values.as_slice() else {
        return Err("unexpected dynamic-circle Radius schema".into());
    };
    if !radius.is_finite() {
        return Err("nonfinite dynamic-circle Radius".into());
    }
    Ok(*radius)
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
    saves: &Path,
) -> Result<Report> {
    let mut report = Report::default();
    let mut templates = BTreeMap::new();
    let mut mounted = BTreeMap::new();
    let mut layer_creators = Vec::new();
    for (source, doc) in docs {
        for at in doc.owners() {
            let classes = doc.classes(at);
            let has = |name| classes.iter().any(|class| class == name);
            if !has(CLASS) {
                continue;
            }
            let authored = radius(doc, at)?;
            let census = report.authored.entry(doc.kind().into()).or_default();
            bump(&mut census.radius_bits, bits(authored));
            if authored > 30. {
                bump(
                    &mut census.zone_radius_bits,
                    bits((authored + 40.).min(80.) * 1.1),
                );
            } else {
                bump(
                    &mut census.zone_radius_bits,
                    "radius gate prevents creation",
                );
            }
            let peers = match (has(NAVIGATION), has(MOVEMENT)) {
                (true, true) => "Navigation and CharacterMovement",
                (true, false) => "only Navigation",
                (false, true) => "only CharacterMovement",
                (false, false) => "neither",
            };
            bump(&mut census.peers, peers);
            match doc {
                Document::Layer(layer) => {
                    let entity = &layer.entities()[at];
                    let creator = match &entity.creator {
                        Creator::Proxy(proxy) => proxy.id,
                        Creator::Old { id, .. } => *id,
                    };
                    layer_creators.push((creator, authored));
                    let id = (entity.id.guid, entity.id.extra);
                    if mounted.insert(id, authored).is_some() {
                        return Err(format!("{source}#{at}: duplicate dynamic-circle owner").into());
                    }
                }
                Document::Template(_) => {
                    templates.insert((source.to_ascii_lowercase(), at), authored);
                }
            }
            for (label, replacement) in [("zero", 0.), ("threshold", 30.), ("above threshold", 35.)]
            {
                let key = format!("{}/{label}", doc.kind());
                if authored != replacement
                    && let std::collections::btree_map::Entry::Vacant(entry) =
                        report.refusals.entry(key)
                {
                    entry.insert(probe(
                        source,
                        doc,
                        at,
                        CLASS,
                        &[(FIELD, Value::Float(replacement))],
                        refs,
                        vfs,
                    )?);
                }
            }
        }
    }
    for (id, authored) in layer_creators {
        let resolution = id.map(|PropertyId { guid, .. }| {
            refs.resolve(Key {
                namespace: Namespace::Template,
                guid,
            })
        });
        let role = match resolution {
            Some(Resolution::Unique(node)) => {
                if let Some(creator) = templates.get(&(node.document.clone(), node.entity)) {
                    bump(
                        &mut report.creator_radius_bits,
                        format!("{}/{}", bits(authored), bits(*creator)),
                    );
                    "resolved with circle"
                } else {
                    "resolved without circle"
                }
            }
            Some(Resolution::Ambiguous(_)) => "ambiguous creator",
            Some(Resolution::Missing) => "missing creator",
            None => "no creator",
        };
        bump(&mut report.creators, role);
    }
    report.saves = visit_saved_entities(saves, |world, record, payload, row: &mut Saved| {
        if row.world.is_empty() {
            row.world = world.into();
        }
        row.records += 1;
        row.empty_records += usize::from(payload.is_none());
        let sets = payload.map_or(&[][..], |data| data.sets.as_slice());
        row.property_set_records += sets.len();
        row.type_6_records += sets.iter().filter(|set| set.type_id == 6).count();
        let navigation = sets.iter().any(|set| set.type_id == 5);
        row.navigation_records += usize::from(navigation);
        let key = (record.id.guid, record.id.extra);
        if record.native_savegame_entity
            && let Some(&authored) = mounted.get(&key)
        {
            row.mounted_actors += 1;
            row.mounted_actors_with_payload += usize::from(payload.is_some());
            row.mounted_actors_with_navigation += usize::from(navigation);
            bump(&mut row.mounted_actor_radius_bits, bits(authored));
        }
        Ok(())
    })?;
    Ok(report)
}
