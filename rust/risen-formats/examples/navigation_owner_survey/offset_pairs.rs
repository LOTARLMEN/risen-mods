//! Inspect NavOffset pairs and relate their owners to compiled navigation records.
use super::{Counts, Document, bump};
use risen_formats::{
    archive::Archive,
    lrent::PropertyId,
    property_sets::{Edit, navigation::check_navigation_schema, plan_layer_in_project},
    references::Index,
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const CLASS: &str = "gCNavOffset_PS";
const INTERACTION: &str = "gCInteraction_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Census>,
    caches: BTreeMap<String, Cached>,
    refusals: BTreeMap<String, String>,
    #[serde(skip)]
    mounted: BTreeMap<[u8; 16], Mounted>,
}

#[derive(Default, Serialize)]
struct Census {
    shapes: Counts,
    directions_by_pose_index: BTreeMap<usize, Counts>,
    interaction_roles: Counts,
    result_codes: Counts,
}

#[derive(Default, Serialize)]
struct Cached {
    rows: usize,
    result_changes: Counts,
    shapes: Counts,
    interaction_bindings: Counts,
}

struct Mounted {
    id: PropertyId,
    shape: String,
    result: u32,
    interaction: Option<PropertyId>,
}

fn probe(
    source: &str,
    doc: &Document,
    at: usize,
    field: &str,
    value: &Value,
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<String> {
    let mut copy = doc.clone();
    let mut strings = doc.strings().to_vec();
    let object = match &mut copy {
        Document::Layer(layer) => layer.context_mut().ok_or("missing layer context")?.entities[at]
            .property_sets
            .iter_mut()
            .map(|set| &mut set.object)
            .find(|object| object.class(&strings) == CLASS),
        Document::Template(template) => template.entities[at]
            .sets
            .iter_mut()
            .map(|set| &mut set.object)
            .find(|object| object.class(&strings) == CLASS),
    }
    .ok_or("missing NavOffset donor")?;
    if !object.set_typed(&mut strings, field, value, None)?.changed {
        return Err(format!("{source}#{at}: {field} probe kept the original value").into());
    }
    match &mut copy {
        Document::Layer(layer) => layer.archive.strings = strings,
        Document::Template(template) => template.archive.strings = strings,
    }
    let edit = Edit::Replace(copy.donor(at, CLASS)?);
    let plan = match doc {
        Document::Layer(layer) => plan_layer_in_project(layer, at, &[edit], vfs, refs, source),
        Document::Template(_) => doc.plan(at, &[edit], vfs, Some((refs, source))),
    };
    match plan {
        Err(reason)
            if reason.ends_with("gCNavOffset_PS: structural dependency policy not reviewed") =>
        {
            Ok(format!("{source}#{at}: {reason}"))
        }
        Err(reason) => Err(format!("unexpected NavOffset {field} refusal: {reason}").into()),
        Ok(_) => Err(format!("planner accepted an unreviewed NavOffset {field} change").into()),
    }
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    for (source, doc) in docs {
        for at in doc.owners() {
            let classes = doc.classes(at);
            if !classes.iter().any(|class| class == CLASS) {
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let [
                Value::Bool(circle),
                Value::Array(poses),
                Value::Array(directions),
                Value::Enum { value: result, .. },
            ] = schema.values.as_slice()
            else {
                return Err(format!("{source}#{at}: unexpected NavOffset values").into());
            };
            let census = report.authored.entry(doc.kind().into()).or_default();
            let shape = format!(
                "circle {circle}/{} poses/{} directions",
                poses.len(),
                directions.len()
            );
            bump(&mut census.shapes, shape.clone());
            bump(&mut census.result_codes, result.to_string());
            for (i, direction) in directions.iter().enumerate() {
                let Value::Enum { value, .. } = &direction.value else {
                    return Err(format!("{source}#{at}: invalid animation direction").into());
                };
                bump(
                    census.directions_by_pose_index.entry(i).or_default(),
                    value.to_string(),
                );
            }
            let same_owner = classes.iter().any(|class| class == INTERACTION);
            if let Document::Layer(layer) = doc {
                let id = layer.entities()[at].id;
                let parent = layer
                    .context()
                    .ok_or("missing NavOffset owner context")?
                    .parent(at)
                    .filter(|parent| {
                        doc.classes(*parent)
                            .iter()
                            .any(|class| class == INTERACTION)
                    });
                let role = match (same_owner, parent) {
                    (true, Some(_)) => "same owner and parent",
                    (true, None) => "same owner",
                    (false, Some(_)) => "parent",
                    (false, None) => "no same or parent Interaction",
                };
                bump(&mut census.interaction_roles, role);
                let interaction = if same_owner {
                    Some(id)
                } else {
                    parent.map(|parent| layer.entities()[parent].id)
                };
                if report
                    .mounted
                    .insert(
                        id.guid,
                        Mounted {
                            id,
                            shape,
                            result: *result,
                            interaction,
                        },
                    )
                    .is_some()
                {
                    return Err(format!("{source}#{at}: duplicate mounted NavOffset owner").into());
                }
            } else {
                bump(
                    &mut census.interaction_roles,
                    if same_owner {
                        "same owner"
                    } else {
                        "no same-owner Interaction"
                    },
                );
            }
            let key = format!("{}/pose", doc.kind());
            if !report.refusals.contains_key(&key)
                && let (Some(pose), Some(direction)) = (poses.first(), directions.first())
                && let (Value::Motion { position, rotation }, Value::Enum { name, value }) =
                    (&pose.value, &direction.value)
            {
                let mut moved = poses.clone();
                let mut position = *position;
                position[0] += 25.0;
                moved[0].value = Value::Motion {
                    position,
                    rotation: *rotation,
                };
                let mut redirected = directions.clone();
                redirected[0].value = Value::Enum {
                    name: name.clone(),
                    value: if *value == 1 { 2 } else { 1 },
                };
                let mut shortened = directions.clone();
                shortened.pop();
                for (label, field, value) in [
                    ("circle", "OffsetCircle", Value::Bool(!circle)),
                    ("pose", "OffsetPose", Value::Array(moved)),
                    ("direction", "AniDirection", Value::Array(redirected)),
                    ("mismatched counts", "AniDirection", Value::Array(shortened)),
                ] {
                    let reason = probe(source, doc, at, field, &value, refs, vfs)?;
                    report
                        .refusals
                        .insert(format!("{}/{label}", doc.kind()), reason);
                }
            }
        }
    }
    Ok(report)
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let geometry = grid.geometry()?;
        let zones = geometry.zone_topology()?;
        let circles = zones.circle_clusters()?;
        let paths = circles.path_topology()?;
        let interactions = paths.interaction_bindings()?;
        let helpers = interactions.helper_test_results()?;
        if helpers.reconstructed_graph() != interactions.remaining_graph() {
            return Err(format!("{path}: helper test records do not round-trip").into());
        }
        let interaction_ids: BTreeSet<_> = interactions
            .bindings()
            .iter()
            .filter_map(|row| row.interaction.id)
            .map(|id| (id.guid, id.extra))
            .collect();
        let mut cached = Cached::default();
        for row in helpers.nav_offsets() {
            let id = row.entity.id.ok_or("cached NavOffset ID missing")?;
            let owner = self
                .mounted
                .get(&id.guid)
                .ok_or("cached NavOffset owner missing")?;
            if owner.id != id {
                return Err(format!("{path}: cached NavOffset owner metadata changed").into());
            }
            cached.rows += 1;
            bump(&mut cached.shapes, owner.shape.clone());
            if owner.result != row.nav_test_result {
                bump(
                    &mut cached.result_changes,
                    format!("{} -> {}", owner.result, row.nav_test_result),
                );
            }
            let binding = match owner.interaction {
                Some(id) if interaction_ids.contains(&(id.guid, id.extra)) => {
                    "matched Interaction rows"
                }
                Some(_) => "Interaction has no cached rows",
                None => "no same or parent Interaction",
            };
            bump(&mut cached.interaction_bindings, binding);
        }
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}
