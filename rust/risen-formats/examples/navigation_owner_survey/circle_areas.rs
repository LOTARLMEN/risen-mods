//! Compare collision-circle type codes and exact area IDs across project and XNAV data.
use super::{
    Counts, Document, bump,
    circle_obstacles::{CLASS, probe},
};
use risen_formats::{
    lrent::PropertyId,
    references::Index,
    value::{ArrayElement, Value},
    vfs::GameVfs,
    xnav::{CircleClusters, Geometry, ZoneTopology},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const WORLD: &str = "data/common/projects/world/world.wrl/selectedtrue";
const ZONE: &str = "gCNavZone_PS";
const PATH: &str = "gCNavPath_PS";
type FullId = ([u8; 16], u32);
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn full(id: PropertyId) -> FullId {
    (id.guid, id.extra)
}

fn proxy_donor(docs: &[(String, Document)]) -> Result<ArrayElement> {
    const STATE_GRAPH: &str = "gCStateGraph_PS";
    for (_, doc) in docs {
        for at in doc.owners() {
            if !doc.classes(at).iter().any(|class| class == STATE_GRAPH) {
                continue;
            }
            let object = doc.object(at, STATE_GRAPH);
            if let Ok(Value::Array(targets)) = object.typed(doc.strings(), "TriggerTargets")
                && let Some(target) = targets
                    .into_iter()
                    .find(|item| matches!(item.value, Value::EntityProxy(Some(_))))
            {
                return Ok(target);
            }
        }
    }
    Err("missing native eCEntityProxy array donor".into())
}

#[derive(Default, Serialize)]
pub(super) struct Report {
    authored_types: BTreeMap<String, Counts>,
    authored_array_lengths: BTreeMap<String, Counts>,
    authored_proxies: Counts,
    refusals: BTreeMap<String, String>,
    #[serde(skip)]
    mounted_areas: BTreeMap<FullId, (&'static str, BTreeSet<String>)>,
    #[serde(skip)]
    samples: BTreeMap<String, (String, usize, String)>,
}

#[derive(Default, Serialize)]
pub(super) struct Cached {
    types: Counts,
    mounted_types: Counts,
    area_counts: Counts,
    geometry_area_roles: Counts,
    mounted_area_roles: Counts,
    zone_links: usize,
    geometry_only_zone_links: usize,
    topology_only_zone_links: usize,
    cluster_groups: usize,
    cluster_neighbor_links: usize,
    cluster_ends_without_exact_area: usize,
}

impl Report {
    pub(super) fn record_area(
        &mut self,
        id: PropertyId,
        classes: &[String],
        selected: &BTreeSet<String>,
    ) -> Result<()> {
        for role in [ZONE, PATH] {
            if classes.iter().any(|class| class == role)
                && self
                    .mounted_areas
                    .insert(full(id), (role, selected.clone()))
                    .is_some()
            {
                return Err(format!("duplicate mounted navigation area {}", id.text()).into());
            }
        }
        Ok(())
    }

    pub(super) fn record_circle(
        &mut self,
        source: &str,
        kind: &str,
        at: usize,
        selected: &BTreeSet<String>,
        values: &[Value],
    ) -> Result<u32> {
        let [.., Value::Enum { name, value }, Value::Array(proxies)] = values else {
            return Err(format!("{source}#{at}: missing collision-circle type or areas").into());
        };
        bump(
            self.authored_types.entry(kind.into()).or_default(),
            value.to_string(),
        );
        bump(
            self.authored_array_lengths.entry(kind.into()).or_default(),
            proxies.len().to_string(),
        );
        for proxy in proxies {
            let role = match proxy.value {
                Value::EntityProxy(None) => "empty proxy",
                Value::EntityProxy(Some(id)) if id.guid == [0; 16] => "present zero ID",
                Value::EntityProxy(Some(_)) => "present nonzero ID",
                _ => return Err(format!("{source}#{at}: invalid area proxy").into()),
            };
            bump(&mut self.authored_proxies, role);
        }
        if *value == 0 && proxies.is_empty() && (kind == "template" || selected.contains(WORLD)) {
            self.samples
                .entry(kind.into())
                .or_insert_with(|| (source.into(), at, name.clone()));
        }
        Ok(*value)
    }

    pub(super) fn check_replacements(
        &mut self,
        docs: &[(String, Document)],
        refs: &Index,
        vfs: &mut GameVfs,
    ) -> Result<()> {
        let target = |class| {
            self.mounted_areas
                .iter()
                .find(|(_, (role, worlds))| *role == class && worlds.contains(WORLD))
                .map(|(&(guid, extra), _)| PropertyId { guid, extra })
                .ok_or("missing replacement probe area")
        };
        let zone = target(ZONE)?;
        let path = target(PATH)?;
        let donor = proxy_donor(docs)?;
        let proxy_list = |id| {
            let mut proxy = donor.clone();
            proxy.value = Value::EntityProxy(id);
            Value::Array(vec![proxy])
        };
        for (kind, (source, at, enum_name)) in &self.samples {
            let doc = docs
                .iter()
                .find(|(path, _)| path == source)
                .map(|(_, doc)| doc)
                .ok_or("missing replacement probe document")?;
            let climbable = (
                "Type",
                Value::Enum {
                    name: enum_name.clone(),
                    value: 1,
                },
            );
            let zone_proxy = ("ZoneEntityProxies", proxy_list(Some(zone)));
            for (label, edits) in [
                ("climbable", vec![climbable.clone()]),
                ("empty proxy", vec![("ZoneEntityProxies", proxy_list(None))]),
                ("zone proxy", vec![zone_proxy.clone()]),
                (
                    "path proxy",
                    vec![("ZoneEntityProxies", proxy_list(Some(path)))],
                ),
                ("climbable and zone", vec![climbable, zone_proxy]),
            ] {
                self.refusals.insert(
                    format!("{kind}/{label}"),
                    probe(source, doc, *at, CLASS, &edits, refs, vfs)?,
                );
            }
        }
        Ok(())
    }

    pub(super) fn check_cache(
        &self,
        world: &str,
        geometry: &Geometry<'_>,
        zones: &ZoneTopology<'_>,
        clusters: &CircleClusters<'_>,
        owner_type: impl Fn(PropertyId) -> Option<u32>,
    ) -> Result<Cached> {
        let mut report = Cached::default();
        let paths = clusters.path_topology()?;
        assert_eq!(paths.reconstructed_graph(), clusters.remaining_graph());
        let zone_ids: BTreeSet<_> = zones
            .zones()
            .iter()
            .filter_map(|zone| zone.entity.id)
            .map(full)
            .collect();
        let path_ids: BTreeSet<_> = paths
            .paths()
            .iter()
            .filter_map(|path| path.entity.id)
            .map(full)
            .collect();
        if !zone_ids.is_disjoint(&path_ids) {
            return Err(format!("{world}: an area ID occurs in both topology arrays").into());
        }
        let mut topology_links = BTreeSet::new();
        for zone in zones.zones() {
            if let Some(id) = zone.entity.id {
                topology_links.extend(
                    zone.collision_circles
                        .iter()
                        .map(|&circle| (full(id), circle)),
                );
            }
            report.zone_links += zone.collision_circles.len();
        }
        let circles = geometry.collision_circles();
        let mut geometry_links = BTreeSet::new();
        for (index, circle) in circles.iter().enumerate() {
            bump(&mut report.types, circle.obstacle_type.to_string());
            match owner_type(circle.entity_id) {
                Some(code) => bump(
                    &mut report.mounted_types,
                    format!("{code}/{}", circle.obstacle_type),
                ),
                None => bump(&mut report.mounted_types, "no matched owner"),
            }
            bump(&mut report.area_counts, circle.zone_ids.len().to_string());
            for id in circle.zone_ids.iter().copied().map(full) {
                let cached_role = if zone_ids.contains(&id) {
                    geometry_links.insert((id, index as u32));
                    ZONE
                } else if path_ids.contains(&id) {
                    PATH
                } else {
                    "missing cached area"
                };
                bump(&mut report.geometry_area_roles, cached_role);
                let mounted_role = match self.mounted_areas.get(&id) {
                    Some((role, worlds)) if worlds.contains(world) => *role,
                    Some(_) => "area outside selected world",
                    None => "missing mounted area",
                };
                bump(&mut report.mounted_area_roles, mounted_role);
            }
        }
        report.geometry_only_zone_links = geometry_links.difference(&topology_links).count();
        report.topology_only_zone_links = topology_links.difference(&geometry_links).count();

        let in_zone = |area, circle| {
            geometry_links.contains(&(area, circle)) && topology_links.contains(&(area, circle))
        };
        for source in clusters.records() {
            for group in &source.groups {
                let id = full(group.area_id);
                report.cluster_groups += 1;
                report.cluster_ends_without_exact_area +=
                    usize::from(!in_zone(id, source.circle_index));
                for &neighbor in &group.neighbor_indices {
                    report.cluster_neighbor_links += 1;
                    report.cluster_ends_without_exact_area += usize::from(!in_zone(id, neighbor));
                }
            }
        }
        Ok(report)
    }
}
