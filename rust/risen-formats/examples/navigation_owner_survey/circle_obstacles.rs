//! Compare authored obstacle registration with the circles used by compiled navigation.
use super::{Counts, Document, bump, cache_world, circle_areas, circle_shapes};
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

pub(super) const CLASS: &str = "gCCollisionCircle_PS";
const FLAG: &str = "EnabledAsObstacle";
const ENABLED: &str = "enabled";
const DISABLED: &str = "disabled";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Detail {
    Registration,
    Shapes,
    Areas,
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored: BTreeMap<String, Counts>,
    selected: BTreeMap<String, Counts>,
    caches: BTreeMap<String, Cached>,
    refusals: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shapes: Option<circle_shapes::Report>,
    #[serde(skip_serializing_if = "Option::is_none")]
    areas: Option<circle_areas::Report>,
    #[serde(skip)]
    mounted: BTreeMap<[u8; 16], Mounted>,
}

#[derive(Default, Serialize)]
struct Cached {
    rows_by_owner: Counts,
    selected_owners_outside_cache: Counts,
    unmatched_rows: BTreeMap<usize, String>,
    area_ids_by_owner: Counts,
    zone_links_by_owner: Counts,
    cluster_rows_by_owner: Counts,
    cluster_groups_by_owner: Counts,
    cluster_neighbor_links_by_owner: Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    shapes: Option<circle_shapes::Cached>,
    #[serde(skip_serializing_if = "Option::is_none")]
    areas: Option<circle_areas::Cached>,
}

struct Mounted {
    id: PropertyId,
    flag: &'static str,
    selected: BTreeSet<String>,
    geometry: Option<circle_shapes::Projection>,
    obstacle_type: Option<u32>,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
    vfs: &mut GameVfs,
    detail: Detail,
) -> Result<Report> {
    let mut report = Report {
        shapes: (detail == Detail::Shapes).then(circle_shapes::Report::default),
        areas: (detail == Detail::Areas).then(circle_areas::Report::default),
        ..Report::default()
    };
    for (source, doc) in docs {
        let selected: BTreeSet<_> = worlds
            .get(&source.to_ascii_lowercase())
            .into_iter()
            .flatten()
            .filter(|world| world.ends_with("/selectedtrue"))
            .map(|world| world.to_ascii_lowercase())
            .collect();
        for at in doc.owners() {
            let classes = doc.classes(at);
            if let (Some(areas), Document::Layer(layer)) = (&mut report.areas, doc) {
                areas.record_area(layer.entities()[at].id, &classes, &selected)?;
            }
            if !classes.iter().any(|class| class == CLASS) {
                continue;
            }
            let object = doc.object(at, CLASS);
            let schema = check_navigation_schema(&object, doc.strings())?;
            let Some(Value::Bool(enabled)) = schema.values.first() else {
                return Err(format!("{source}#{at}: missing typed {FLAG}").into());
            };
            let flag = if *enabled { ENABLED } else { DISABLED };
            let geometry = if let Some(shapes) = &mut report.shapes {
                shapes.inspect(source, doc, at, &schema.values, refs, vfs)?
            } else {
                None
            };
            let obstacle_type = if let Some(areas) = &mut report.areas {
                Some(areas.record_circle(source, doc.kind(), at, &selected, &schema.values)?)
            } else {
                None
            };
            bump(report.authored.entry(doc.kind().into()).or_default(), flag);
            if let Document::Layer(layer) = doc {
                let id = layer.entities()[at].id;
                for world in &selected {
                    bump(report.selected.entry(world.clone()).or_default(), flag);
                }
                if report
                    .mounted
                    .insert(
                        id.guid,
                        Mounted {
                            id,
                            flag,
                            selected: selected.clone(),
                            geometry,
                            obstacle_type,
                        },
                    )
                    .is_some()
                {
                    return Err(format!("{source}#{at}: duplicate mounted circle owner").into());
                }
            }
            let key = format!("{}/{flag}", doc.kind());
            if let std::collections::btree_map::Entry::Vacant(entry) = report.refusals.entry(key) {
                entry.insert(probe(
                    source,
                    doc,
                    at,
                    CLASS,
                    &[(FLAG, Value::Bool(!enabled))],
                    refs,
                    vfs,
                )?);
            }
        }
    }
    if let Some(areas) = &mut report.areas {
        areas.check_replacements(docs, refs, vfs)?;
    }
    Ok(report)
}

pub(super) fn probe(
    source: &str,
    doc: &Document,
    at: usize,
    class: &str,
    values: &[(&str, Value)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<String> {
    let reason = replacement_refusal(source, doc, at, class, values, refs, vfs)?;
    let expected = format!("{class}: structural dependency policy not reviewed");
    if !reason.ends_with(&expected) {
        return Err(format!("unexpected {class} refusal: {reason}").into());
    }
    Ok(format!("{source}#{at}: {reason}"))
}

pub(super) fn replacement_refusal(
    source: &str,
    doc: &Document,
    at: usize,
    class: &str,
    values: &[(&str, Value)],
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
            .find(|object| object.class(&strings) == class),
        Document::Template(template) => template.entities[at]
            .sets
            .iter_mut()
            .map(|set| &mut set.object)
            .find(|object| object.class(&strings) == class),
    }
    .ok_or_else(|| format!("missing {class} donor"))?;
    for (field, value) in values {
        if !object.set_typed(&mut strings, field, value, None)?.changed {
            return Err(format!("{source}#{at}: {field} probe kept the original value").into());
        }
    }
    match &mut copy {
        Document::Layer(layer) => layer.archive.strings = strings,
        Document::Template(template) => template.archive.strings = strings,
    }
    let edit = Edit::Replace(copy.donor(at, class)?);
    let plan = match doc {
        Document::Layer(layer) => plan_layer_in_project(layer, at, &[edit], vfs, refs, source),
        Document::Template(_) => doc.plan(at, &[edit], vfs, Some((refs, source))),
    };
    match plan {
        Err(reason) => Ok(reason),
        Ok(_) => Err(format!("planner accepted an unreviewed {class} change").into()),
    }
}

impl Report {
    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let world = cache_world(path)?;
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let geometry = grid.geometry()?;
        let zones = geometry.zone_topology()?;
        let clusters = zones.circle_clusters()?;
        assert_eq!(geometry.reconstructed_graph(), grid.remaining_graph());
        assert_eq!(zones.reconstructed_graph(), geometry.remaining_graph());
        assert_eq!(clusters.reconstructed_graph(), zones.remaining_graph());

        let mut cached = Cached {
            shapes: self
                .shapes
                .as_ref()
                .map(|_| circle_shapes::Cached::default()),
            ..Cached::default()
        };
        let mut matched = BTreeSet::new();
        let mut roles = Vec::with_capacity(geometry.collision_circles().len());
        for (index, circle) in geometry.collision_circles().iter().enumerate() {
            let id = circle.entity_id;
            let role = match self.mounted.get(&id.guid) {
                Some(owner) if owner.id != id => "owner metadata differs",
                Some(owner) if owner.selected.contains(&world) => {
                    if !matched.insert(id.guid) {
                        return Err(
                            format!("{path}: duplicate cached circle owner {}", id.text()).into(),
                        );
                    }
                    if let Some(shapes) = &mut cached.shapes {
                        shapes.compare(id, owner.geometry.as_ref(), circle);
                    }
                    owner.flag
                }
                Some(_) => "owner outside selected world",
                None => "missing mounted circle",
            };
            if role != ENABLED && role != DISABLED {
                cached
                    .unmatched_rows
                    .insert(index, format!("{} / {}", id.text(), id.extra));
            }
            bump(&mut cached.rows_by_owner, role);
            *cached.area_ids_by_owner.entry(role.into()).or_default() += circle.zone_ids.len();
            roles.push(role);
        }
        for owner in self.mounted.values() {
            if owner.selected.contains(&world) && !matched.contains(&owner.id.guid) {
                bump(&mut cached.selected_owners_outside_cache, owner.flag);
            }
        }
        for zone in zones.zones() {
            for &index in &zone.collision_circles {
                bump(&mut cached.zone_links_by_owner, roles[index as usize]);
            }
        }
        for cluster in clusters.records() {
            let role = roles[cluster.circle_index as usize];
            bump(&mut cached.cluster_rows_by_owner, role);
            for group in &cluster.groups {
                bump(&mut cached.cluster_groups_by_owner, role);
                for &index in &group.neighbor_indices {
                    bump(
                        &mut cached.cluster_neighbor_links_by_owner,
                        roles[index as usize],
                    );
                }
            }
        }
        if let Some(areas) = &self.areas {
            cached.areas = Some(
                areas.check_cache(&world, &geometry, &zones, &clusters, |id| {
                    self.mounted
                        .get(&id.guid)
                        .filter(|owner| owner.id == id && owner.selected.contains(&world))
                        .and_then(|owner| owner.obstacle_type)
                })?,
            );
        }
        self.caches.insert(path.into(), cached);
        Ok(())
    }
}
