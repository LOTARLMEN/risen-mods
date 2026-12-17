//! Compare Label presence, creator chains and cached FreePoint peers.
#[path = "story_quests.rs"]
mod story_quests;

use super::{Counts, bump};
use crate::census::Document;
use risen_formats::{
    archive::Archive,
    bin_io::Writer,
    bounds::object_bounds,
    lrent::{Lrent, PropertyId},
    property_sets::{Edit, map, navigation::check_navigation_schema},
    references::{Index, Key, Namespace, Node, Reference, Resolution, TemplateChainEnd},
    tple::Tple,
    value::Value,
    vfs::GameVfs,
    xnav::Grid,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

const LABEL: &str = "gCAIHelper_Label_PS";
const POINT: &str = "gCAIHelper_FreePoint_PS";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default, Serialize)]
pub(super) struct Report {
    free_points_by_creator: Counts,
    label_owners_with_incoming_guid: Counts,
    label_owners_with_incoming_name: Counts,
    refusal_samples: BTreeMap<String, String>,
    caches: BTreeMap<String, Counts>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    removal_families: BTreeMap<String, RemovalFamily>,
    #[serde(skip_serializing_if = "Option::is_none")]
    story_quests: Option<story_quests::Report>,
    #[serde(skip)]
    layer_labels: BTreeMap<[u8; 16], PropertyId>,
    #[serde(skip)]
    layer_families: BTreeMap<[u8; 16], String>,
}

#[derive(Default, Serialize)]
struct RemovalFamily {
    owners: BTreeMap<String, Vec<String>>,
    selected_worlds: Counts,
    other_guid_refs: Counts,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    guard_points: BTreeMap<String, GuardPoint>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    map_markers: BTreeMap<String, MapMarker>,
    incoming_name_refs: usize,
    unknown_namespace_refs: usize,
    template_aliases: usize,
    documents: Counts,
    unchanged_bounds: usize,
    cache_free_points: Counts,
    cache_interactions: Counts,
}

#[derive(Serialize)]
struct GuardPoint {
    npc: String,
    npc_guid: String,
    npc_metadata: u32,
    target: String,
    target_name: String,
    target_guid: String,
    target_metadata: u32,
    target_pose: [u32; 16],
    worlds: Vec<String>,
}

#[derive(Serialize)]
struct MapMarker {
    name: String,
    guid: String,
    metadata: u32,
    map_image: String,
    tool_tip: String,
    calc_rotation: bool,
    world_pose: Option<[u32; 16]>,
    selected_name_matches: BTreeMap<String, Vec<String>>,
}

pub(super) fn inspect(
    docs: &[(String, Document)],
    refs: &Index,
    vfs: &mut GameVfs,
) -> Result<Report> {
    let mut report = Report::default();
    let mut addition_sites = BTreeMap::new();
    let mut donor = None;
    for (source, doc) in docs {
        for at in doc.owners() {
            let mut peers = doc.classes(at);
            if !peers.iter().any(|class| class == POINT || class == LABEL) {
                continue;
            }
            let label = peers.iter().any(|class| class == LABEL);
            let has_point = peers.iter().any(|class| class == POINT);
            let (id, namespace) = match doc {
                Document::Layer(layer) => (layer.entities()[at].id, Namespace::Entity),
                Document::Template(template) => (template.entities[at].id, Namespace::Template),
            };
            let key = Key {
                namespace,
                guid: id.guid,
            };
            let chain = refs.authored_template_chain(key)?;
            let creator = match &chain.end {
                TemplateChainEnd::Direct(node) if !chain.links.is_empty() => {
                    if node.classes.iter().any(|class| class == LABEL) {
                        "terminal creator with Label"
                    } else {
                        "terminal creator without Label"
                    }
                }
                TemplateChainEnd::Direct(_) | TemplateChainEnd::NoCreator => "no creator",
                TemplateChainEnd::Missing(_) => "missing creator",
                TemplateChainEnd::Ambiguous { .. } => "ambiguous creator",
                TemplateChainEnd::Cycle(_) => "creator cycle",
            };
            bump(
                &mut report.free_points_by_creator,
                format!(
                    "{}/FreePoint={has_point}/Label={label}/{creator}",
                    doc.kind()
                ),
            );
            if !label {
                if doc.is_layer() {
                    addition_sites.entry(creator).or_insert((source, doc, at));
                }
                continue;
            }
            let schema = check_navigation_schema(&doc.object(at, LABEL), doc.strings())?;
            if schema.wire_version != 1 || !schema.values.is_empty() {
                return Err(format!("{source}#{at} has an unexpected Label frame").into());
            }
            if doc.is_layer() && report.layer_labels.insert(id.guid, id).is_some() {
                return Err(format!("{source}#{at} has a duplicate Label GUID").into());
            }
            if refs.incoming(key).next().is_some() {
                bump(&mut report.label_owners_with_incoming_guid, doc.kind());
            }
            if refs.incoming_names(key).next().is_some() {
                bump(&mut report.label_owners_with_incoming_name, doc.kind());
            }
            peers.sort();
            let profile = format!("remove/{}/{}", doc.kind(), peers.join(","));
            if !report.refusal_samples.contains_key(&profile) {
                require_refusal(doc, at, Edit::Remove(LABEL.to_owned()), vfs)?;
                report
                    .refusal_samples
                    .insert(profile, format!("{source}#{at}"));
            }
            if donor.is_none() {
                donor = Some(doc.donor(at, LABEL)?);
            }
        }
    }
    let donor = donor.ok_or("no mounted Label donor")?;
    for (creator, (source, doc, at)) in addition_sites {
        require_refusal(doc, at, Edit::Add(donor.clone()), vfs)?;
        report
            .refusal_samples
            .insert(format!("add/layer/{creator}"), format!("{source}#{at}"));
    }
    Ok(report)
}

fn require_refusal(doc: &Document, at: usize, edit: Edit, vfs: &mut GameVfs) -> Result<()> {
    match doc.plan(at, &[edit], vfs, None) {
        Err(reason) if reason == format!("{LABEL}: structural dependency policy not reviewed") => {
            Ok(())
        }
        Err(reason) => Err(format!("unexpected Label refusal: {reason}").into()),
        Ok(_) => Err("planner accepted an unreviewed Label presence change".into()),
    }
}

impl Report {
    pub(super) fn inspect_story_quests(&mut self, vfs: &GameVfs) -> Result<()> {
        let family = self
            .removal_families
            .get("data/common/templates/navigation/ai_helpers/hlp_story.tple#1")
            .ok_or("mounted Hlp_Story Label family is absent")?;
        let names = family
            .map_markers
            .values()
            .filter(|marker| marker.world_pose.is_some())
            .map(|marker| marker.name.as_str())
            .collect();
        self.story_quests = Some(story_quests::inspect(vfs, &names)?);
        Ok(())
    }

    pub(super) fn inspect_removal_families(
        &mut self,
        docs: &[(String, Document)],
        refs: &Index,
        worlds: &BTreeMap<String, BTreeSet<String>>,
        inspect_markers: bool,
    ) -> Result<()> {
        let documents: BTreeMap<_, _> = docs
            .iter()
            .map(|(path, doc)| (path.to_ascii_lowercase(), doc))
            .collect();
        let owners: BTreeMap<_, _> = refs
            .nodes()
            .map(|node| ((node.document.as_str(), node.entity), node.key))
            .collect();
        for source in refs.nodes().filter(|node| {
            node.key.namespace == Namespace::Template && node.classes.iter().any(|c| c == LABEL)
        }) {
            let name = format!("{}#{}", source.document, source.entity);
            let mut family = RemovalFamily::default();
            let mut pending = vec![source.key];
            let mut members = BTreeSet::new();
            let mut edits = BTreeMap::<_, Vec<_>>::new();
            while let Some(key) = pending.pop() {
                if !members.insert(key) {
                    continue;
                }
                let node = refs.require(key)?;
                for reference in refs.incoming(key) {
                    let location = &reference.source;
                    let field = location.field.rsplit('/').next().unwrap_or_default();
                    if key.namespace == Namespace::Template
                        && reference.target == key
                        && matches!(field, "creator" | "ref_template")
                    {
                        let entity = location.entity.ok_or("creator without a source owner")?;
                        let owner = owners
                            .get(&(location.document.as_str(), entity))
                            .ok_or("creator source is missing from the owner index")?;
                        pending.push(*owner);
                    } else {
                        bump(&mut family.other_guid_refs, &location.field);
                        if location.field.contains("/gCNPC_PS/") && field.ends_with(":GuardPoint") {
                            let index = location.entity.ok_or("GuardPoint lacks an NPC index")?;
                            let link = guard_point(reference, node, &documents, worlds)?;
                            let source = format!("{}#{index}", location.document);
                            if family.guard_points.insert(source, link).is_some() {
                                return Err("NPC has multiple indexed GuardPoint references".into());
                            }
                        }
                    }
                }
                family.incoming_name_refs += refs.incoming_names(key).count();
                family.unknown_namespace_refs += refs
                    .gaps()
                    .iter()
                    .filter(|g| g.possible_guid == Some(key.guid))
                    .count();
                let doc = documents[&node.document];
                let classes = doc.classes(node.entity);
                let Some(label_index) = classes.iter().position(|class| class == LABEL) else {
                    if let Document::Template(template) = doc {
                        if template.entities[node.entity].ref_template.is_some()
                            && classes.is_empty()
                        {
                            family.template_aliases += 1;
                            continue;
                        }
                    }
                    return Err(format!("{}#{} lacks Label", node.document, node.entity).into());
                };
                check_label_removal_bounds(doc, node.entity, label_index, &classes)?;
                let location = format!("{}#{}", node.document, node.entity);
                if inspect_markers && classes.iter().any(|class| class == map::INFO_CLASS) {
                    let marker = map_marker(node, doc, refs, worlds)?;
                    family.map_markers.insert(location.clone(), marker);
                }
                family.unchanged_bounds += 1;
                edits
                    .entry(node.document.as_str())
                    .or_default()
                    .push((node.entity, label_index));
                family
                    .owners
                    .entry(classes.join(","))
                    .or_default()
                    .push(location);
                if doc.is_layer() {
                    if self.layer_families.insert(key.guid, name.clone()).is_some() {
                        return Err(format!(
                            "{}#{} belongs to multiple Label families",
                            node.document, node.entity
                        )
                        .into());
                    }
                    let mut selected = worlds
                        .get(&node.document)
                        .into_iter()
                        .flatten()
                        .filter(|w| w.ends_with("/selectedtrue"))
                        .peekable();
                    if selected.peek().is_none() {
                        bump(&mut family.selected_worlds, "unselected");
                    }
                    for world in selected {
                        bump(&mut family.selected_worlds, world);
                    }
                }
            }
            for (path, positions) in edits {
                let doc = documents[path];
                family
                    .documents
                    .insert(path.to_owned(), probe_removal(doc, &positions)?);
            }
            self.removal_families.insert(name, family);
        }
        if self.layer_families.keys().ne(self.layer_labels.keys()) {
            return Err("Label families do not cover the observed layer owners".into());
        }
        Ok(())
    }

    pub(super) fn check_cache(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let archive = Archive::read(bytes)?;
        let grid = Grid::read(&archive)?;
        let paths = grid
            .geometry()?
            .zone_topology()?
            .circle_clusters()?
            .path_topology()?;
        let interactions = paths.interaction_bindings()?;
        let helpers = interactions.helper_test_results()?;
        let graph = helpers.area_graph()?;
        if archive.write() != bytes
            || !graph.remaining_graph().is_empty()
            || graph.reconstructed_graph() != helpers.remaining_graph()
        {
            return Err(format!("{path} did not read back exactly").into());
        }
        let mut counts = Counts::new();
        for point in helpers.free_points() {
            let Some(id) = point.entity.id else { continue };
            if let Some(label_id) = self.layer_labels.get(&id.guid) {
                if *label_id != id {
                    return Err(
                        format!("{path} has a different property ID for a Label owner").into(),
                    );
                }
                bump(&mut counts, "Label owner cached as FreePoint");
                if let Some(family) = self.layer_families.get(&id.guid) {
                    bump(
                        &mut self
                            .removal_families
                            .get_mut(family)
                            .unwrap()
                            .cache_free_points,
                        path,
                    );
                }
            }
        }
        for row in interactions.bindings() {
            if let Some(id) = row.interaction.id {
                if let Some(family) = self.layer_families.get(&id.guid) {
                    if self.layer_labels[&id.guid] != id {
                        return Err(format!(
                            "{path} has a different Interaction property ID for a Label owner"
                        )
                        .into());
                    }
                    bump(
                        &mut self
                            .removal_families
                            .get_mut(family)
                            .unwrap()
                            .cache_interactions,
                        path,
                    );
                }
            }
        }
        counts.insert("FreePoint cache rows".into(), helpers.free_points().len());
        counts.insert(
            "Label class string entries".into(),
            archive.strings.iter().filter(|name| *name == LABEL).count(),
        );
        self.caches.insert(path.to_owned(), counts);
        Ok(())
    }
}

fn map_marker(
    owner: &Node,
    doc: &Document,
    refs: &Index,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Result<MapMarker> {
    let info =
        map::check_map_info_schema(&doc.object(owner.entity, map::INFO_CLASS), doc.strings())?;
    let (id, world_pose) = match doc {
        Document::Layer(layer) => {
            let entity = &layer.entities()[owner.entity];
            (entity.id, Some(entity.world_matrix.map(f32::to_bits)))
        }
        Document::Template(template) => (template.entities[owner.entity].id, None),
    };
    let candidates = match refs.resolve_name(&owner.name) {
        Resolution::Missing => &[],
        Resolution::Unique(node) => std::slice::from_ref(node),
        Resolution::Ambiguous(nodes) => nodes,
    };
    let selected_name_matches = worlds
        .get(&owner.document)
        .into_iter()
        .flatten()
        .filter_map(|world| {
            let path = world.strip_suffix("/selectedtrue")?;
            let mut matches: Vec<_> = candidates
                .iter()
                .filter(|node| {
                    worlds
                        .get(&node.document)
                        .is_some_and(|w| w.contains(world))
                })
                .map(|node| format!("{}#{}", node.document, node.entity))
                .collect();
            matches.sort();
            Some((path.to_owned(), matches))
        })
        .collect();
    Ok(MapMarker {
        name: owner.name.clone(),
        guid: id.text(),
        metadata: id.extra,
        map_image: info.map_image,
        tool_tip: info.tool_tip,
        calc_rotation: info.calc_rotation,
        world_pose,
        selected_name_matches,
    })
}

fn guard_point(
    reference: &Reference,
    target: &Node,
    documents: &BTreeMap<String, &Document>,
    worlds: &BTreeMap<String, BTreeSet<String>>,
) -> Result<GuardPoint> {
    let location = &reference.source;
    let index = location.entity.ok_or("GuardPoint lacks an NPC index")?;
    let (Document::Layer(npc_layer), Document::Layer(target_layer)) =
        (documents[&location.document], documents[&target.document])
    else {
        return Err("GuardPoint inspection requires a layer NPC and a layer target".into());
    };
    let npc_entity = &npc_layer.entities()[index];
    let target_entity = &target_layer.entities()[target.entity];
    let strings = npc_layer.strings();
    let mut sets = npc_entity
        .property_sets
        .iter()
        .filter(|set| set.object.class(strings) == "gCNPC_PS");
    let set = sets
        .next()
        .ok_or("GuardPoint owner lacks an NPC property set")?;
    let id = target_entity.id;
    if sets.next().is_some()
        || reference.target != target.key
        || reference.extra != id.extra
        || set.object.typed(strings, "GuardPoint")? != Value::EntityProxy(Some(id))
    {
        return Err(format!(
            "{}#{index} GuardPoint disagrees with its full target ID",
            location.document
        )
        .into());
    }
    let npc_worlds = worlds
        .get(&location.document)
        .ok_or("GuardPoint NPC has no registered world")?;
    let target_worlds = worlds
        .get(&target.document)
        .ok_or("GuardPoint target has no registered world")?;
    let selected: Vec<_> = npc_worlds
        .intersection(target_worlds)
        .filter_map(|world| world.strip_suffix("/selectedtrue").map(str::to_owned))
        .collect();
    if selected.is_empty() {
        return Err(format!(
            "{}#{index} GuardPoint has no common selected world",
            location.document
        )
        .into());
    }
    Ok(GuardPoint {
        npc: strings[npc_entity.name.0 as usize].clone(),
        npc_guid: npc_entity.id.text(),
        npc_metadata: npc_entity.id.extra,
        target: format!("{}#{}", target.document, target.entity),
        target_name: target.name.clone(),
        target_guid: id.text(),
        target_metadata: id.extra,
        target_pose: target_entity.world_matrix.map(f32::to_bits),
        worlds: selected,
    })
}

fn check_label_removal_bounds(
    doc: &Document,
    owner: usize,
    label: usize,
    classes: &[String],
) -> Result<()> {
    let schema = check_navigation_schema(&doc.object(owner, LABEL), doc.strings())?;
    if schema.wire_version != 1
        || !schema.values.is_empty()
        || classes
            .iter()
            .filter(|class| class.as_str() == LABEL)
            .count()
            != 1
        || classes
            .iter()
            .filter(|class| class.as_str() == POINT)
            .count()
            != 1
    {
        return Err("Label removal preview requires a v1 Label and one FreePoint peer".into());
    }
    let objects: Vec<_> = classes
        .iter()
        .map(|class| doc.object(owner, class))
        .collect();
    let before: Vec<_> = objects.iter().collect();
    let mut after = before.clone();
    after.remove(label);
    let load = |_: &str, _: &str| {
        Err("Label removal preview encountered an external boundary resource".into())
    };
    let before = object_bounds(&before, doc.strings(), load)?;
    let after = object_bounds(&after, doc.strings(), load)?;
    if before.approximate
        || after.approximate
        || before.local_box.map(f32::to_bits) != after.local_box.map(f32::to_bits)
    {
        return Err("Label removal changed the local callback bounds".into());
    }
    Ok(())
}

fn probe_removal(original: &Document, positions: &[(usize, usize)]) -> Result<usize> {
    let mut draft = original.clone();
    for &(entity, index) in positions {
        match &mut draft {
            Document::Layer(layer) => {
                layer
                    .context_mut()
                    .ok_or("missing Label layer context")?
                    .entities[entity]
                    .property_sets
                    .remove(index);
            }
            Document::Template(template) => {
                template.entities[entity].sets.remove(index);
            }
        }
    }
    let bytes = draft.bytes();
    let mut restored = match original {
        Document::Layer(_) => Document::Layer(Lrent::read(&bytes)?),
        Document::Template(_) => Document::Template(Tple::read(&bytes)?),
    };
    if restored.bytes() != bytes {
        return Err("Label proposal did not round-trip exactly".into());
    }
    for &(entity, index) in positions {
        let mut classes = original.classes(entity);
        classes.remove(index);
        if restored.classes(entity) != classes {
            return Err("Label proposal changed a retained property-set list".into());
        }
        if classes.iter().any(|class| class == map::INFO_CLASS) {
            let mut before = Writer::default();
            original.object(entity, map::INFO_CLASS).write(&mut before);
            let mut after = Writer::default();
            restored.object(entity, map::INFO_CLASS).write(&mut after);
            if before.buf != after.buf {
                return Err("Label proposal changed the retained MapInfo bytes".into());
            }
        }
        match (&mut restored, original) {
            (Document::Layer(layer), Document::Layer(stock)) => {
                layer
                    .context_mut()
                    .ok_or("missing Label layer context")?
                    .entities[entity]
                    .property_sets
                    .insert(index, stock.entities()[entity].property_sets[index].clone());
            }
            (Document::Template(template), Document::Template(stock)) => {
                template.entities[entity]
                    .sets
                    .insert(index, stock.entities[entity].sets[index].clone());
            }
            _ => unreachable!("decoded the original document kind"),
        }
    }
    let stock = original.bytes();
    if restored.bytes() != stock || bytes.len() >= stock.len() {
        return Err("Label proposal did not reverse to the exact original".into());
    }
    Ok(stock.len() - bytes.len())
}
