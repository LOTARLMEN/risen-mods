//! Snapshot index of schema-backed GUID references. Unknown payloads remain explicit gaps.
//! This is an offline document graph, not a proof about references in scripts or running saves.
use crate::{
    lrent::{Creator, Lrent, PropertyId},
    props::{ClassData, PropertyObject},
    strs::{self, SiteKind},
    tple::Tple,
    value::{Kind, ObjectValue, Value},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

mod movement;
mod template_chain;
pub use template_chain::{TemplateChain, TemplateChainEnd, TemplateChainLink};

pub type Result<T> = std::result::Result<T, String>;
type AuthoredOwner = (Vec<PropertyObject>, Vec<String>, bool, Vec<Vec<u8>>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Namespace {
    /// Generic eCEntityProxy lookup: world OR template entity.
    Entity,
    Template,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Key {
    pub namespace: Namespace,
    pub guid: [u8; 16],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub document: String,
    pub entity: Option<usize>,
    pub field: String,
}
impl Location {
    fn at(&self, field: impl AsRef<str>) -> Self {
        Self {
            field: format!("{}/{}", self.field, field.as_ref()),
            ..self.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Node {
    pub key: Key,
    pub document: String,
    pub entity: usize,
    pub name: String,
    /// Property set classes of the entity (gCAnchor_PS, ...), for class-dependent name rules.
    pub classes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reference {
    pub source: Location,
    pub target: Key,
    /// PropertyId metadata is retained for diagnostics; it is not part of GUID identity.
    pub extra: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct NameReference {
    pub source: Location,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum NameOwner {
    Entity(Key),
    Root(String),
}
type NameSite = (NameOwner, String);

#[derive(Debug, Clone, Serialize)]
pub struct CoverageGap {
    pub source: Location,
    pub reason: String,
    /// A valid bCGuid whose namespace is unknown; never silently treated as an entity.
    pub possible_guid: Option<[u8; 16]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum DocumentKind {
    Layer,
    Template,
}

#[derive(Clone)]
struct Document {
    kind: DocumentKind,
    baseline: Arc<[u8]>,
    nodes: Vec<Node>,
    references: Vec<Reference>,
    name_references: Vec<NameReference>,
    gaps: Vec<CoverageGap>,
    // Decoded immutable snapshot bytes only. Composed/fresh snapshots get their own caches.
    layer: std::sync::OnceLock<Result<Arc<Lrent>>>,
    template: std::sync::OnceLock<Result<Arc<Tple>>>,
}

impl Document {
    fn layer(&self) -> Result<&Lrent> {
        if self.kind != DocumentKind::Layer {
            return Err("reference document is not a layer".into());
        }
        self.layer
            .get_or_init(|| Lrent::read(&self.baseline).map(Arc::new).map_err(|e| e.to_string()))
            .as_ref()
            .map(Arc::as_ref)
            .map_err(Clone::clone)
    }

    fn template(&self) -> Result<&Tple> {
        if self.kind != DocumentKind::Template {
            return Err("reference document is not a template".into());
        }
        self.template
            .get_or_init(|| Tple::read(&self.baseline).map(Arc::new).map_err(|e| e.to_string()))
            .as_ref()
            .map(Arc::as_ref)
            .map_err(Clone::clone)
    }
}

#[derive(Default)]
pub struct Builder {
    documents: BTreeMap<String, Document>,
}

pub struct Index {
    documents: BTreeMap<String, Document>,
    nodes: BTreeMap<Key, Vec<Node>>,
    named_nodes: BTreeMap<String, Vec<Node>>,
    name_references: Vec<NameReference>,
    references: Vec<Reference>,
    incoming: BTreeMap<Key, Vec<usize>>,
    gaps: Vec<CoverageGap>,
    mounted_scope: Option<String>,
    mounted_root: Option<PathBuf>,
    clock_registry: std::sync::OnceLock<Result<Arc<crate::registry::ClockRegistry>>>,
    collider_assets: std::sync::OnceLock<Result<Arc<crate::property_sets::collider::Assets>>>,
    combat_library: std::sync::OnceLock<Result<crate::property_sets::combat_system::CombatLibrary>>,
    effect_library: std::sync::OnceLock<Result<crate::property_sets::effect::EffectLibrary>>,
    loc_catalogue: std::sync::OnceLock<Result<crate::loc::LocCatalogue>>,
}

#[derive(Debug, Serialize)]
pub enum Resolution<'a> {
    Missing,
    Unique(&'a Node),
    Ambiguous(&'a [Node]),
}

/// A removal assessment is deliberately fail-closed for incomplete GUID coverage.
/// It does not authorize project registration changes or account for arbitrary script references.
pub struct RemovalAssessment<'a> {
    pub incoming: Vec<&'a Reference>,
    pub incoming_names: Vec<&'a NameReference>,
    pub coverage_gaps: Vec<&'a CoverageGap>,
    pub unresolved_targets: Vec<Key>,
}
impl RemovalAssessment<'_> {
    pub fn require_clear_guid_graph(&self) -> Result<()> {
        if !self.incoming.is_empty()
            || !self.incoming_names.is_empty()
            || !self.coverage_gaps.is_empty()
            || !self.unresolved_targets.is_empty()
        {
            return Err(format!(
                "reference removal blocked: {} incoming GUIDs, {} incoming names, {} coverage gaps, {} missing/ambiguous targets",
                self.incoming.len(),
                self.incoming_names.len(),
                self.coverage_gaps.len(),
                self.unresolved_targets.len()
            ));
        }
        Ok(())
    }
}

fn document_key(path: &str) -> Result<String> {
    let path = path.replace('\\', "/");
    if path
        .split('/')
        .any(|c| c.is_empty() || c == "." || c == ".." || c.contains(':'))
    {
        return Err("reference document needs an unambiguous relative virtual path".into());
    }
    Ok(path.to_ascii_lowercase())
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_layer(&mut self, path: &str, layer: &Lrent) -> Result<()> {
        let path = document_key(path)?;
        if !path.ends_with(".lrent") {
            return Err("layer reference document must end in .lrent".into());
        }
        let mut scan = Scan::new(&path);
        scan.object(&layer.root, layer.strings(), &scan.root());
        self.insert(path, scan.finish(DocumentKind::Layer, layer.write()))
    }

    pub fn add_template(&mut self, path: &str, template: &Tple) -> Result<()> {
        let path = document_key(path)?;
        if !path.ends_with(".tple") {
            return Err("template reference document must end in .tple".into());
        }
        let mut scan = Scan::new(&path);
        for (i, entity) in template.entities.iter().enumerate() {
            let name = template
                .strings()
                .get(entity.name.0 as usize)
                .map(String::as_str);
            if name.is_none() {
                scan.gap(
                    &Location {
                        document: path.clone(),
                        entity: Some(i),
                        field: format!("entities[{i}]/name"),
                    },
                    "invalid entity-name index",
                    None,
                );
            }
            // Serialized identities, including roots/prefab instances. Native helper-parent
            // redirection is separate from the identity stored in a proxy.
            let classes = entity.set_classes(template.strings());
            scan.node(
                Namespace::Template,
                entity.id,
                i,
                name.unwrap_or(""),
                &classes,
            );
            let location = Location {
                document: path.clone(),
                entity: Some(i),
                field: format!("entities[{i}]"),
            };
            if let Some(id) = entity.ref_template {
                scan.reference(&location.at("ref_template"), Namespace::Template, id);
            }
            for (set, entry) in entity.sets.iter().enumerate() {
                scan.object(
                    &entry.object,
                    template.strings(),
                    &location.at(format!("sets[{set}]")),
                );
            }
        }
        self.insert(path, scan.finish(DocumentKind::Template, template.write()))
    }

    fn insert(&mut self, path: String, document: Document) -> Result<()> {
        if self.documents.contains_key(&path) {
            return Err(format!("duplicate reference document {path}"));
        }
        self.documents.insert(path, document);
        Ok(())
    }

    pub fn finish(self) -> Index {
        let mut index = Index {
            documents: self.documents,
            nodes: BTreeMap::new(),
            named_nodes: BTreeMap::new(),
            name_references: Vec::new(),
            references: Vec::new(),
            incoming: BTreeMap::new(),
            gaps: Vec::new(),
            mounted_scope: None,
            mounted_root: None,
            clock_registry: std::sync::OnceLock::new(),
            collider_assets: std::sync::OnceLock::new(),
            combat_library: std::sync::OnceLock::new(),
            effect_library: std::sync::OnceLock::new(),
            loc_catalogue: std::sync::OnceLock::new(),
        };
        for document in index.documents.values() {
            for node in &document.nodes {
                index.nodes.entry(node.key).or_default().push(node.clone());
                if !node.name.is_empty() {
                    index
                        .named_nodes
                        .entry(node.name.clone())
                        .or_default()
                        .push(node.clone());
                }
                if node.key.namespace == Namespace::Template {
                    index
                        .nodes
                        .entry(Key {
                            namespace: Namespace::Entity,
                            guid: node.key.guid,
                        })
                        .or_default()
                        .push(node.clone());
                }
            }
            for reference in &document.references {
                index
                    .incoming
                    .entry(reference.target)
                    .or_default()
                    .push(index.references.len());
                index.references.push(reference.clone());
            }
            index.gaps.extend(document.gaps.clone());
            index
                .name_references
                .extend(document.name_references.clone());
        }
        index
    }
}

impl Index {
    pub(crate) fn collider_assets(&self)->Result<&Arc<crate::property_sets::collider::Assets>> {
        self.collider_assets.get_or_init(|| {
            let root=self.mounted_root.as_ref().ok_or("collider edits require a mounted project snapshot")?;
            let vfs=GameVfs::open(root).map_err(|e|e.to_string())?;
            self.verify_registry_scope(&vfs)?;
            Ok(Arc::new(crate::property_sets::collider::Assets::load(vfs)?))
        }).as_ref().map_err(Clone::clone)
    }
    pub(crate) fn owner_layer_world_matrix(&self,key:Key)->Result<[f32;16]> {
        let node=self.require(key)?;
        let document=self.documents.get(&document_key(&node.document)?).ok_or("missing collider owner document")?;
        if !matches!(document.kind,DocumentKind::Layer) {return Err("collider owner is not a layer".into());}
        let layer=document.layer()?;
        Ok(layer.entities().get(node.entity).ok_or("missing collider owner")?.world_matrix)
    }
    pub(crate) fn layer_owner_id(&self, key: Key) -> Result<PropertyId> {
        let node = self.require(key)?;
        let document = self.documents.get(&node.document).ok_or("missing owner document")?;
        Ok(document.layer()?.entities().get(node.entity).ok_or("missing layer owner")?.id)
    }
    pub(crate) fn owner_authoring_matrix(&self,key:Key)->Result<[f32;16]> {
        let node=self.require(key)?;
        let document=self.documents.get(&document_key(&node.document)?).ok_or("missing owner document")?;
        if document.kind==DocumentKind::Layer {return self.owner_layer_world_matrix(key)}
        let t=document.template()?;
        let e=t.template().filter(|e|e.id.guid==key.guid).ok_or("ordinary owner template is required")?;
        let norm=e.rotation.iter().map(|&v|f64::from(v).powi(2)).sum::<f64>();
        if !e.position.iter().chain(&e.rotation).all(|v|v.is_finite()) || (norm-1.).abs()>1e-4 {
            return Err("rigid-body template requires finite position and unit quaternion".into());
        }
        Ok(crate::lrent::quat_matrix(e.rotation,e.position))
    }
    pub(crate) fn clock_registry(&self) -> Result<&Arc<crate::registry::ClockRegistry>> {
        self.clock_registry.get_or_init(|| {
            let root = self.mounted_root.as_ref().ok_or("Clock edits require a mounted project snapshot")?;
            let vfs = GameVfs::open(root).map_err(|e| e.to_string())?;
            self.verify_registry_scope(&vfs)?;
            Ok(Arc::new(crate::registry::ClockRegistry::load(&vfs)?))
        }).as_ref().map_err(Clone::clone)
    }
    pub(crate) fn effect_library(&self) -> Result<&crate::property_sets::effect::EffectLibrary> {
        self.effect_library.get_or_init(|| {
            let root = self.mounted_root.as_ref()
                .ok_or("Effect edits require a mounted project reference snapshot")?;
            let vfs = GameVfs::open(root).map_err(|e| e.to_string())?;
            crate::property_sets::effect::EffectLibrary::load(&vfs)
        }).as_ref().map_err(Clone::clone)
    }
    pub(crate) fn loc_catalogue(&self) -> Result<&crate::loc::LocCatalogue> {
        self.loc_catalogue.get_or_init(|| {
            let root = self.mounted_root.as_ref()
                .ok_or("MapInfo/Map edits require a mounted project reference snapshot")?;
            let vfs = GameVfs::open(root).map_err(|e| e.to_string())?;
            crate::loc::LocCatalogue::load(&vfs)
        }).as_ref().map_err(Clone::clone)
    }
    pub(crate) fn combat_library(&self) -> Result<&crate::property_sets::combat_system::CombatLibrary> {
        self.combat_library.get_or_init(|| {
            let root = self.mounted_root.as_ref()
                .ok_or("CombatSystem edits require a mounted project reference snapshot")?;
            let vfs = GameVfs::open(root).map_err(|e| e.to_string())?;
            crate::property_sets::combat_system::CombatLibrary::load(&vfs)
        }).as_ref().map_err(Clone::clone)
    }
    /// All effective layers under the explicit project scope and all mounted templates.
    /// Other worlds are included only when the supplied scope includes them.
    pub fn from_vfs(vfs: &GameVfs, layer_scope: &str) -> Result<Self> {
        let scope = document_key(layer_scope)?;
        if scope != "data/common/projects" && !scope.starts_with("data/common/projects/") {
            return Err("layer scope must be data/common/projects or its child".into());
        }
        let mut builder = Builder::new();
        for entry in vfs.files(&scope, ".lrent") {
            let bytes = vfs.read(entry).map_err(|e| e.to_string())?;
            let layer = Lrent::read(&bytes).map_err(|e| format!("{}: {e}", entry.path))?;
            if layer.write() != bytes {
                return Err(format!(
                    "{}: reference input round trip differs",
                    entry.path
                ));
            }
            builder.add_layer(&entry.path, &layer)?;
        }
        for entry in vfs.files("data/common/templates", ".tple") {
            let bytes = vfs.read(entry).map_err(|e| e.to_string())?;
            let template = Tple::read(&bytes).map_err(|e| format!("{}: {e}", entry.path))?;
            if template.write() != bytes {
                return Err(format!(
                    "{}: reference input round trip differs",
                    entry.path
                ));
            }
            builder.add_template(&entry.path, &template)?;
        }
        let mut index = builder.finish();
        index.mounted_scope = Some(scope);
        index.mounted_root = Some(vfs.root.clone());
        Ok(index)
    }

    pub fn document_count(&self) -> usize {
        self.documents.len()
    }
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.documents.values().flat_map(|d| &d.nodes)
    }
    pub fn references(&self) -> &[Reference] {
        &self.references
    }
    pub fn name_references(&self) -> &[NameReference] {
        &self.name_references
    }
    /// Exact Latin-1 names, case-sensitive like the native bCString name map.
    /// Retain all candidates rather than reproducing the runtime's first loaded match.
    pub fn resolve_name(&self, name: &str) -> Resolution<'_> {
        match self.named_nodes.get(name).map(Vec::as_slice) {
            None | Some([]) => Resolution::Missing,
            Some([node]) => Resolution::Unique(node),
            Some(nodes) => Resolution::Ambiguous(nodes),
        }
    }
    pub fn unresolved_names(&self) -> impl Iterator<Item = &NameReference> {
        self.name_references
            .iter()
            .filter(|r| !matches!(self.resolve_name(&r.name), Resolution::Unique(_)))
    }
    pub fn incoming_names(&self, key: Key) -> impl Iterator<Item = &NameReference> {
        self.name_references.iter().filter(move |reference| {
            self.named_nodes.get(&reference.name).is_some_and(|nodes| {
                nodes.iter().any(|n| {
                    n.key.guid == key.guid
                        && (key.namespace == Namespace::Entity
                            || n.key.namespace == Namespace::Template)
                })
            })
        })
    }

    fn name_sites(&self) -> Result<BTreeMap<NameSite, &NameReference>> {
        let owners: BTreeMap<_, _> = self
            .nodes()
            .map(|n| ((n.document.as_str(), n.entity), n.key))
            .collect();
        let mut sites = BTreeMap::new();
        for reference in &self.name_references {
            let source = &reference.source;
            let site = if let Some(entity) = source.entity {
                let key = *owners
                    .get(&(source.document.as_str(), entity))
                    .ok_or("missing name-reference owner")?;
                let field = source
                    .field
                    .split_once('/')
                    .ok_or("invalid name-reference field")?
                    .1;
                (NameOwner::Entity(key), field.to_owned())
            } else {
                (
                    NameOwner::Root(source.document.clone()),
                    source.field.clone(),
                )
            };
            if sites.insert(site, reference).is_some() {
                return Err("ambiguous name-reference owner/site".into());
            }
        }
        Ok(sites)
    }

    /// Pair reference sites by owner identity, not by renumbered entity index or layer path.
    /// A rewritten name must still resolve to exactly the old target GUID/namespace.
    pub(crate) fn verify_name_edits(
        &self,
        after: &Self,
        _changed: &BTreeSet<String>,
    ) -> Result<bool> {
        let mut renamed = false;
        for old in self.nodes() {
            if let Resolution::Unique(new) = after.resolve(old.key)
                && old.name != new.name
            {
                self.require(old.key)?;
                if !matches!(after.resolve_name(&new.name), Resolution::Unique(n) if n.key == old.key)
                {
                    return Err("entity rename has an empty/ambiguous destination name".into());
                }
                renamed = true;
            }
        }
        if renamed && !after.gaps.is_empty() {
            return Err(format!(
                "entity rename blocked by {} retained reference coverage gaps",
                after.gaps.len()
            ));
        }
        let final_sites = after.name_sites()?;
        let old_sites = self.name_sites()?;
        for ((owner, field), reference) in &old_sites {
            if let NameOwner::Entity(key) = owner {
                match after.resolve(*key) {
                    Resolution::Missing => continue, // deleted owner
                    Resolution::Ambiguous(_) => {
                        return Err("ambiguous retained name-reference owner".into());
                    }
                    Resolution::Unique(_) => (),
                }
            }
            let next = final_sites
                .get(&(owner.clone(), field.clone()))
                .ok_or("structural edit lost a retained entity-name reference site")?;
            let stable = match self.resolve_name(&reference.name) {
                Resolution::Unique(old) => {
                    matches!(after.resolve_name(&next.name), Resolution::Unique(new) if new.key == old.key)
                }
                Resolution::Missing => {
                    reference.name == next.name
                        && matches!(after.resolve_name(&next.name), Resolution::Missing)
                }
                Resolution::Ambiguous(nodes) => {
                    reference.name == next.name
                        && matches!(after.resolve_name(&next.name), Resolution::Ambiguous(final_nodes)
                            if nodes.len()==final_nodes.len() && nodes.iter().zip(final_nodes).all(|(a,b)|
                                a.key==b.key && a.document==b.document && a.name==b.name))
                }
            };
            if !stable {
                return Err("structural edit changes an existing entity-name resolution".into());
            }
        }
        for (site, reference) in &final_sites {
            if !old_sites.contains_key(site)
                && !matches!(after.resolve_name(&reference.name), Resolution::Unique(_))
            {
                return Err(
                    "structural edit introduces an unresolved entity-name reference".into(),
                );
            }
        }
        Ok(renamed)
    }
    pub fn gaps(&self) -> &[CoverageGap] {
        &self.gaps
    }
    pub fn duplicates(&self) -> impl Iterator<Item = (&Key, &[Node])> {
        self.nodes
            .iter()
            .filter(|(_, nodes)| nodes.len() > 1)
            .map(|(key, nodes)| (key, nodes.as_slice()))
    }
    pub fn resolve(&self, key: Key) -> Resolution<'_> {
        match self.nodes.get(&key).map(Vec::as_slice) {
            None | Some([]) => Resolution::Missing,
            Some([node]) => Resolution::Unique(node),
            Some(nodes) => Resolution::Ambiguous(nodes),
        }
    }
    pub fn require(&self, key: Key) -> Result<&Node> {
        match self.resolve(key) {
            Resolution::Unique(node) => Ok(node),
            Resolution::Missing => Err(format!(
                "missing {:?} reference {}",
                key.namespace,
                crate::props::format_guid(&key.guid, true)
            )),
            Resolution::Ambiguous(nodes) => Err(format!(
                "ambiguous {:?} reference {}: {} candidates",
                key.namespace,
                crate::props::format_guid(&key.guid, true),
                nodes.len()
            )),
        }
    }
    /// Final semantic guards sometimes need authored values, not only class identities.
    /// The node index belongs to this exact snapshot (including a composed final snapshot).
    /// Hierarchy links are not GUID dependencies. A Door child can be selected by
    /// DetectDoorAsInteractObject on its navigation parent even with no incoming proxies.
    pub(crate) fn require_metadata_hierarchy(&self, key: Key) -> Result<()> {
        let node=self.require(key)?;
        let document=self.documents.get(&document_key(&node.document)?)
            .ok_or("missing authored owner document")?;
        let valid=match document.kind {
            DocumentKind::Layer=> {
                let l=document.layer()?;
                let c=l.context().ok_or("missing authored owner context")?;
                c.checked_subtree(node.entity)?;
                c.parent(node.entity)==Some(0) && c.children(node.entity).is_empty()
                    && c.entities[0].property_sets.is_empty()
            }
            DocumentKind::Template=> {
                let t=document.template()?;
                node.entity==1 && t.entities.len()==2 && t.entities[0].sets.is_empty()
                    && t.hierarchy==[(0,1),(-1,-1)]
                    && t.entities.iter().all(|e|e.ref_template.is_none())
            }
        };
        if !valid {return Err("neutral hierarchy requires a direct child of an empty root, without children or template indirection".into());}
        Ok(())
    }
    /// PropertyNameList strings of every eCArea_StringProperty_PS in the indexed documents.
    /// Engine eCAreaAdmin::IsInAreaWithProperty matches them case-sensitively (Party PartyArea).
    pub(crate) fn area_property_names(&self) -> Result<BTreeSet<String>> {
        let class = crate::property_sets::party::AREA_CLASS;
        let mut names = BTreeSet::new();
        for document in self.documents.values() {
            let owners: BTreeSet<usize> = document.nodes.iter()
                .filter(|n| n.classes.iter().any(|c| c == class))
                .map(|n| n.entity).collect();
            if owners.is_empty() {
                continue;
            }
            let (sets, strings): (Vec<PropertyObject>, Vec<String>) = match document.kind {
                DocumentKind::Layer => {
                    let l = document.layer()?;
                    let sets = owners.iter().filter_map(|&i| l.entities().get(i))
                        .flat_map(|e| e.property_sets.iter().map(|s| s.object.clone())).collect();
                    (sets, l.strings().to_vec())
                }
                DocumentKind::Template => {
                    let t = document.template()?;
                    let sets = owners.iter().filter_map(|&i| t.entities.get(i))
                        .flat_map(|e| e.sets.iter().map(|s| s.object.clone())).collect();
                    (sets, t.strings().to_vec())
                }
            };
            for object in sets.iter().filter(|o| o.class(&strings) == class) {
                let body = object.body.as_ref().ok_or("empty area property set")?;
                for p in &body.props.list {
                    if strings.get(p.name.0 as usize).map(String::as_str) != Some("PropertyNameList") {
                        continue;
                    }
                    let Value::Array(items) = p.typed(&strings).map_err(|e| e.to_string())? else {
                        return Err("area PropertyNameList is not an array".into());
                    };
                    for item in items {
                        let Value::String(name) = item.value else {
                            return Err("area PropertyNameList holds a non-string".into());
                        };
                        names.insert(name);
                    }
                }
            }
        }
        Ok(names)
    }

    pub(crate) fn authored_owner(&self, key: Key) -> Result<AuthoredOwner> {
        let node = self.require(key)?;
        let document = self.documents.get(&document_key(&node.document)?)
            .ok_or("missing authored owner document")?;
        match document.kind {
            DocumentKind::Layer => {
                let l = document.layer()?;
                let e = l.entities().get(node.entity).ok_or("missing authored owner entity")?;
                Ok((e.property_sets.iter().map(|s| s.object.clone()).collect(),
                    l.strings().to_vec(), e.save_game_relevant == Some(1),
                    crate::property_sets::layer_set_frames(&e.property_sets, l.strings())?))
            }
            DocumentKind::Template => {
                let t = document.template()?;
                let e = t.entities.get(node.entity).ok_or("missing authored owner template")?;
                let f = &e.flags;
                Ok((e.sets.iter().map(|s| s.object.clone()).collect(), t.strings().to_vec(),
                    f.len() >= 8 && f[1] == 1 && f[3] == 1 && f[4] == 1,
                    crate::property_sets::template_set_frames(&e.sets, t.strings())?))
            }
        }
    }
    pub fn incoming(&self, key: Key) -> impl Iterator<Item = &Reference> {
        let generic = Key {
            namespace: Namespace::Entity,
            guid: key.guid,
        };
        self.incoming
            .get(&key)
            .into_iter()
            .flatten()
            .chain(
                (key.namespace == Namespace::Template)
                    .then(|| self.incoming.get(&generic))
                    .flatten()
                    .into_iter()
                    .flatten(),
            )
            .map(|&i| &self.references[i])
    }
    pub fn unresolved(&self) -> impl Iterator<Item = &Reference> {
        self.references
            .iter()
            .filter(|r| !matches!(self.resolve(r.target), Resolution::Unique(_)))
    }
    pub fn unique_entity_guids(&self) -> impl Iterator<Item = [u8; 16]> + '_ {
        self.nodes
            .iter()
            .filter(|(key, nodes)| {
                key.namespace == Namespace::Entity
                    && nodes.len() == 1
                    && nodes[0].key.namespace == Namespace::Entity
            })
            .map(|(key, _)| key.guid)
    }

    /// Template GUIDs an eCTemplateEntityProxy resolves uniquely.
    pub fn unique_template_guids(&self) -> impl Iterator<Item = [u8; 16]> + '_ {
        self.nodes
            .keys()
            .filter(|key| key.namespace == Namespace::Template)
            .filter(|key| matches!(self.resolve(**key), Resolution::Unique(_)))
            .map(|key| key.guid)
    }

    pub(crate) fn layer_baseline(&self, path: &str) -> Result<&Lrent> {
        let document = self.documents.get(path).ok_or("missing layer baseline")?;
        document.layer()
    }

    /// Exact baseline binding; indices/owners from a different or modified layer are refused.
    pub fn verify_layer(&self, path: &str, layer: &Lrent) -> Result<()> {
        let path = document_key(path)?;
        let document = self
            .documents
            .get(&path)
            .ok_or("layer is absent from the reference snapshot")?;
        if document.kind != DocumentKind::Layer || document.baseline.as_ref() != layer.write() {
            return Err("layer differs from the reference snapshot baseline".into());
        }
        Ok(())
    }

    pub fn verify_template(&self, path: &str, template: &Tple) -> Result<()> {
        let path = document_key(path)?;
        let document = self
            .documents
            .get(&path)
            .ok_or("template is absent from the reference snapshot")?;
        if document.kind != DocumentKind::Template || document.baseline.as_ref() != template.write()
        {
            return Err("template differs from the reference snapshot baseline".into());
        }
        Ok(())
    }

    /// Re-read the effective mounted set, so added loose overrides and changed/removed files
    /// invalidate a snapshot too. Call on a freshly opened VFS before consuming an audit.
    pub fn verify_vfs(&self, vfs: &GameVfs) -> Result<()> {
        let scope = self
            .mounted_scope
            .as_ref()
            .ok_or("reference snapshot was not built from mounted VFS")?;
        let entries: BTreeMap<_, _> = vfs
            .files(scope, ".lrent")
            .chain(vfs.files("data/common/templates", ".tple"))
            .map(|entry| (entry.path.to_ascii_lowercase(), entry))
            .collect();
        if entries.len() != self.documents.len() || entries.keys().ne(self.documents.keys()) {
            return Err("mounted reference document set changed; rebuild the snapshot".into());
        }
        for (path, document) in &self.documents {
            if vfs.read(entries[path]).map_err(|e| e.to_string())? != document.baseline.as_ref() {
                return Err(format!("{path}: mounted reference baseline changed"));
            }
        }
        Ok(())
    }

    pub(crate) fn verify_registry_scope(&self, vfs: &GameVfs) -> Result<()> {
        if self.mounted_scope.as_deref() != Some("data/common/projects")
            || self
                .mounted_root
                .as_ref()
                .and_then(|p| std::fs::canonicalize(p).ok())
                != std::fs::canonicalize(&vfs.root).ok()
        {
            return Err("registration edits require the full mounted project reference snapshot of this game".into());
        }
        self.verify_vfs(vfs)
    }

    /// Rebuild the reference graph for a reviewed transaction's final LRENT/TPLE bytes.
    /// Source baselines remain owned by the original index/save guard, never this preview.
    pub(crate) fn template_baselines(&self) -> BTreeMap<String, Arc<[u8]>> {
        self.documents
            .iter()
            .filter(|(p, _)| p.ends_with(".tple"))
            .map(|(p, d)| (p.clone(), d.baseline.clone()))
            .collect()
    }

    /// Navigation proxies whose missing targets the runtime tolerates, so an already-missing
    /// target may travel with its owner into transfers and new registrations as well.
    /// Native Game.dll: every read of gCNavigation_PS.LastUseableNavigationZoneProxy is
    /// null-checked and UpdateZoneIDs/SetLastUseableNavPosition 0x934f80 rewrite it while
    /// navigating; gCWaterZone_PS::CreateEmitter 0x945550 spawns a new emitter from
    /// EmitterTemplate when Emitter does not resolve; gCNegZone_PS/gCPrefPath_PS CreatePSObject
    /// copy the zone ID into the runtime object for comparison only. Vanilla data carries one
    /// sentinel GUID per field on thousands of NPCs/templates (OpenSpec 3.1b survey).
    const RUNTIME_TOLERATED_MISSING: &[&str] = &[
        "gCNavigation_PS/properties:LastUseableNavigationZoneProxy",
        "gCNavigation_PS/properties:Routines//working_point",
        "gCNavigation_PS/properties:Routines//relaxing_point",
        "gCNavigation_PS/properties:Routines//sleeping_point",
        "gCNegZone_PS/properties:ZoneEntityProxy",
        "gCPrefPath_PS/properties:ZoneEntityProxy",
        "gCWaterZone_PS/properties:Emitter",
    ];

    pub fn runtime_tolerates_missing(reference: &Reference) -> bool {
        if reference.target.namespace != Namespace::Entity {
            return false;
        }
        let field: String = reference
            .source
            .field
            .split(['[', ']'])
            .step_by(2)
            .collect();
        Self::RUNTIME_TOLERATED_MISSING.iter().any(|f| {
            field
                .strip_suffix(f)
                .is_some_and(|p| p.is_empty() || p.ends_with('/'))
        })
    }

    /// A name edit/deletion may retain a known already-missing GUID dependency. Match the
    /// exact semantic site by owner identity, so deletion/reindexing cannot pick another owner.
    /// New targets, namespace/extra changes, ambiguity and lost previously-resolved targets
    /// are never covered by this exception. New registrations use their stricter policy.
    pub(crate) fn retains_missing_reference(&self, after: &Self, reference: &Reference) -> bool {
        if !matches!(self.resolve(reference.target), Resolution::Missing)
            || !matches!(after.resolve(reference.target), Resolution::Missing)
        {
            return false;
        }
        let source = &reference.source;
        let (document, entity, field) = if let Some(entity) = source.entity {
            let Some(owner) = after
                .nodes()
                .find(|n| n.document == source.document && n.entity == entity)
            else {
                return false;
            };
            if after.require(owner.key).is_err() {
                return false;
            }
            let Ok(old) = self.require(owner.key) else {
                return false;
            };
            let Some((_, field)) = source.field.split_once('/') else {
                return false;
            };
            (&old.document, Some(old.entity), field)
        } else {
            (&source.document, None, source.field.as_str())
        };
        self.references.iter().any(|old| {
            old.target == reference.target
                && old.extra == reference.extra
                && old.source.document == *document
                && old.source.entity == entity
                && (if entity.is_some() {
                    old.source.field.split_once('/').map(|(_, f)| f)
                } else {
                    Some(old.source.field.as_str())
                }) == Some(field)
        })
    }

    /// Final LRENT/TPLE bytes replace their documents; deleted files drop theirs.
    pub(crate) fn with_document_edits(
        &self,
        changes: &BTreeMap<String, Vec<u8>>,
        deleted: &BTreeSet<String>,
    ) -> Result<Self> {
        let mut builder = Builder {
            documents: self.documents.clone(),
        };
        for path in deleted {
            builder.documents.remove(path);
        }
        for (path, bytes) in changes
            .iter()
            .filter(|(p, _)| p.ends_with(".lrent") || p.ends_with(".tple"))
        {
            builder.documents.remove(path);
            if path.ends_with(".lrent") {
                builder.add_layer(path, &Lrent::read(bytes).map_err(|e| e.to_string())?)?;
            } else {
                builder.add_template(path, &Tple::read(bytes).map_err(|e| e.to_string())?)?;
            }
        }
        Ok(builder.finish())
    }

    pub fn assess_removal(&self, targets: &BTreeSet<Key>) -> RemovalAssessment<'_> {
        let owners: BTreeSet<_> = targets
            .iter()
            .filter_map(|key| match self.resolve(*key) {
                Resolution::Unique(node) => Some((node.document.as_str(), node.entity)),
                _ => None,
            })
            .collect();
        let retained = |source: &Location| {
            !source
                .entity
                .is_some_and(|entity| owners.contains(&(source.document.as_str(), entity)))
        };
        RemovalAssessment {
            incoming: targets
                .iter()
                .flat_map(|key| self.incoming(*key))
                .filter(|r| retained(&r.source))
                .collect(),
            incoming_names: targets
                .iter()
                .flat_map(|key| self.incoming_names(*key))
                .filter(|r| retained(&r.source))
                .collect(),
            coverage_gaps: self.gaps.iter().filter(|g| retained(&g.source)).collect(),
            unresolved_targets: targets
                .iter()
                .copied()
                .filter(|key| !matches!(self.resolve(*key), Resolution::Unique(_)))
                .collect(),
        }
    }

    /// Assess identities actually deleted by a combined edit. The baseline establishes
    /// unique target identities/names; the final graph supplies retained owners and gaps.
    /// Unlike assess_removal (detaching still-present files), targets must be absent after.
    pub fn assess_deleted<'a>(
        &self,
        targets: &BTreeSet<Key>,
        after: &'a Self,
    ) -> RemovalAssessment<'a> {
        let names: BTreeSet<_> = self
            .nodes()
            .filter(|n| targets.contains(&n.key))
            .map(|n| n.name.as_str())
            .collect();
        RemovalAssessment {
            incoming: targets
                .iter()
                .flat_map(|key| after.incoming(*key))
                .collect(),
            incoming_names: after
                .name_references
                .iter()
                .filter(|r| names.contains(r.name.as_str()))
                .collect(),
            coverage_gaps: after.gaps.iter().collect(),
            unresolved_targets: targets
                .iter()
                .copied()
                .filter(|key| {
                    !matches!(self.resolve(*key), Resolution::Unique(_))
                        || !matches!(after.resolve(*key), Resolution::Missing)
                })
                .collect(),
        }
    }

    pub(crate) fn save_guard(&self, required: &BTreeSet<[u8; 16]>) -> Result<SaveGuard> {
        self.save_guard_with_names(required, &BTreeMap::new())
    }

    pub(crate) fn save_guard_with_names(
        &self,
        required: &BTreeSet<[u8; 16]>,
        required_names: &BTreeMap<String, Key>,
    ) -> Result<SaveGuard> {
        self.save_guard_with_templates(required, &BTreeSet::new(), required_names)
    }

    /// Like `save_guard_with_names`, plus template GUIDs that must stay unique templates.
    pub(crate) fn save_guard_with_templates(
        &self,
        required: &BTreeSet<[u8; 16]>,
        required_templates: &BTreeSet<[u8; 16]>,
        required_names: &BTreeMap<String, Key>,
    ) -> Result<SaveGuard> {
        let root = self
            .mounted_root
            .clone()
            .ok_or("saving project-resolved references requires a mounted VFS snapshot")?;
        let scope = self
            .mounted_scope
            .clone()
            .ok_or("missing mounted reference scope")?;
        let required: BTreeSet<_> = required
            .iter()
            .map(|&guid| Key {
                namespace: Namespace::Entity,
                guid,
            })
            .chain(required_templates.iter().map(|&guid| Key {
                namespace: Namespace::Template,
                guid,
            }))
            .collect();
        for key in &required {
            self.require(*key)?;
        }
        for (name, key) in required_names {
            self.require(*key)?;
            if !matches!(self.resolve_name(name), Resolution::Unique(node) if node.key == *key) {
                return Err(format!("{name}: name dependency target changed"));
            }
        }
        Ok(SaveGuard {
            root,
            scope,
            required,
            required_names: required_names.clone(),
            required_classes: BTreeSet::new(),
            isolated: BTreeSet::new(),
            absent_classes: BTreeSet::new(),
            unnamed: BTreeSet::new(),
            dialog_policies: BTreeMap::new(),
            damage_door_policies: Vec::new(),
            movement_policies: Vec::new(),
            combat_policies: Vec::new(),
            skills_policies: Vec::new(),
            party_policies: Vec::new(),
            routine_policies: Vec::new(),
            effect_policies: Vec::new(),
            map_policies: Vec::new(),
            projectile_policies: Vec::new(),
            water_zone_policies: Vec::new(),
            clock_policies: Vec::new(),
            physics_scene_policies: Vec::new(),
            collider_policies: Vec::new(),
            navigation_policies: Vec::new(),
            rigid_body_policies: Vec::new(),
            last_source_owner: None,
            template_edit: None,
            documents: self
                .documents
                .iter()
                .map(|(path, document)| (path.clone(), document.baseline.clone()))
                .collect(),
            nodes: self
                .documents
                .iter()
                .map(|(path, document)| {
                    (path.clone(), document.nodes.iter().map(|n| n.key).collect())
                })
                .collect(),
        })
    }
}

/// Exact read preconditions shared cheaply with a document save plan.
#[derive(Debug, Clone)]
pub(crate) struct SaveGuard {
    pub root: PathBuf,
    scope: String,
    documents: BTreeMap<String, Arc<[u8]>>,
    nodes: BTreeMap<String, Vec<Key>>,
    required: BTreeSet<Key>,
    required_names: BTreeMap<String, Key>,
    /// Targets that must still carry the property-set class in the final merged graph.
    required_classes: BTreeSet<(Key, String)>,
    /// Owners that may have no incoming GUID or name references in the final merged graph.
    isolated: BTreeSet<Key>,
    /// Semantic absence requirements, e.g. an NPC metadata addition is not actor construction.
    absent_classes: BTreeSet<(Key, String)>,
    /// Removal policies with unindexed script/Info names require the owner to remain unnamed.
    unnamed: BTreeSet<Key>,
    /// Dialog conditions include authored values/scripts and cannot be checked by class names alone.
    dialog_policies: BTreeMap<Key, crate::property_sets::dialog::SavePolicy>,
    damage_door_policies: Vec<(Key, crate::property_sets::damage_door::SavePolicy)>,
    movement_policies: Vec<(Key, crate::property_sets::character_movement::SavePolicy)>,
    combat_policies: Vec<(Key, crate::property_sets::combat_system::SavePolicy)>,
    skills_policies: Vec<(Key, crate::property_sets::skills::SavePolicy)>,
    party_policies: Vec<(Key, crate::property_sets::party::SavePolicy)>,
    routine_policies: Vec<(Key, crate::property_sets::script_routine::SavePolicy)>,
    effect_policies: Vec<(Key, crate::property_sets::effect::SavePolicy)>,
    map_policies: Vec<(Key, crate::property_sets::map::SavePolicy)>,
    projectile_policies: Vec<(Key, crate::property_sets::projectile::SavePolicy)>,
    water_zone_policies: Vec<(Key, crate::property_sets::water_zone::SavePolicy)>,
    clock_policies: Vec<(Key, crate::property_sets::clock::SavePolicy)>,
    physics_scene_policies: Vec<(Key, crate::property_sets::physics_scene::SavePolicy)>,
    collider_policies: Vec<(Key, crate::property_sets::collider::SavePolicy)>,
    navigation_policies: Vec<(Key, crate::property_sets::navigation_save::SavePolicy)>,
    rigid_body_policies: Vec<(Key,crate::property_sets::rigid_body::SavePolicy)>,
    last_source_owner: Option<(Key, String)>,
    template_edit: Option<TemplateEditGuard>,
}

#[derive(Debug, Clone)]
struct TemplateEditGuard {
    path: String,
    owner: Key,
    rename: Option<(String, String)>,
}

impl TemplateEditGuard {
    fn check_names(&self, index: &Index, expected: &str, old: &str, new: &str) -> Result<()> {
        if !index.gaps().is_empty() {
            return Err("template rename requires complete authored reference coverage".into());
        }
        let owner = index.require(self.owner)?;
        if owner.document != self.path || owner.entity != 1 || owner.name != expected {
            return Err("template rename owner or name changed".into());
        }
        if index.nodes().any(|node| {
            node.key != self.owner && (node.name == new
                || node.key.namespace == Namespace::Template && node.name.eq_ignore_ascii_case(new))
        }) {
            return Err(format!("template name {new} is already in use"));
        }
        if index.name_references().iter().any(|site| site.name == old || site.name == new) {
            return Err("template rename would change an authored name reference".into());
        }
        Ok(())
    }
}

impl SaveGuard {
    pub(crate) fn require_template_edit(
        &mut self,
        index: &Index,
        path: &str,
        guid: [u8; 16],
        new_name: Option<&str>,
    ) -> Result<()> {
        let path = document_key(path)?;
        let key = Key { namespace: Namespace::Template, guid };
        let owner = index.require(key)?;
        let shared_key = Key { namespace: Namespace::Entity, guid };
        index.require(shared_key)?;
        if owner.document != path || owner.entity != 1 {
            return Err("template edit needs the mounted template owner".into());
        }
        let guard = TemplateEditGuard {
            path,
            owner: key,
            rename: new_name.map(|name| (owner.name.clone(), name.to_owned())),
        };
        if let Some((old, new)) = &guard.rename {
            guard.check_names(index, old, old, new)?;
        }
        self.required.extend([key, shared_key]);
        self.template_edit = Some(guard);
        Ok(())
    }

    pub(crate) fn require_last_source_removal(&mut self, index: &Index, key: Key) -> Result<()> {
        if self.scope != "data/common/projects" || !index.gaps().is_empty() {
            return Err("last-source removal requires complete mounted project reference coverage".into());
        }
        self.require_unnamed(index, key)?;
        self.require_isolated(index, key)?;
        self.last_source_owner = Some((key, index.require(key)?.document.clone()));
        Ok(())
    }

    pub(crate) fn require_physics_scene_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::physics_scene::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.physics_scene_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_rigid_body_policy(&mut self,index:&Index,key:Key,mut policy:crate::property_sets::rigid_body::SavePolicy)->Result<()> {
        if let Some(creator)=policy.bind_owner(index,key)? {self.required.insert(creator);}
        self.required.insert(key);
        self.rigid_body_policies.push((key,policy));
        Ok(())
    }

    pub(crate) fn require_collider_policy(&mut self,index:&Index,key:Key,mut policy:crate::property_sets::collider::SavePolicy)->Result<()> {
        let creator=policy.bind_owner(index,key)?;
        self.required.insert(key);
        self.required.insert(creator);
        self.collider_policies.push((key,policy));
        Ok(())
    }
    pub(crate) fn require_clock_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::clock::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.clock_policies.push((key, policy));
        Ok(())
    }

    pub(crate) fn require_navigation_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::navigation_save::SavePolicy) -> Result<()> {
        policy.bind(index, key, &self.root, &self.scope)?;
        self.required.insert(key);
        self.navigation_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_water_zone_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::water_zone::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.water_zone_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_projectile_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::projectile::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.projectile_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_map_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::map::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.map_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_effect_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::effect::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.effect_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_routine_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::script_routine::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.routine_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_party_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::party::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.party_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_skills_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::skills::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.skills_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_combat_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::combat_system::SavePolicy) -> Result<()> {
        policy.bind_owner(index, key)?;
        self.required.insert(key);
        self.combat_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_movement_policy(&mut self, index: &Index, key: Key,
        mut policy: crate::property_sets::character_movement::SavePolicy) -> Result<()> {
        policy.bind_owner(index,key)?;
        self.required.insert(key);
        self.movement_policies.push((key,policy));
        Ok(())
    }
    pub(crate) fn require_damage_door_policy(&mut self, index: &Index, key: Key,
        policy: crate::property_sets::damage_door::SavePolicy) -> Result<()> {
        index.require(key)?;
        self.required.insert(key);
        self.damage_door_policies.push((key, policy));
        Ok(())
    }
    pub(crate) fn require_dialog_policy(&mut self, index: &Index, key: Key,
        policy: crate::property_sets::dialog::SavePolicy) -> Result<()> {
        index.require(key)?;
        self.required.insert(key);
        self.dialog_policies.insert(key, policy);
        Ok(())
    }
    /// Semantic class requirement of a reference target, e.g. an Item template for a recipe
    /// ingredient. GUID existence alone survives another merged edit removing the class.
    pub(crate) fn require_classes(
        &mut self,
        index: &Index,
        classes: impl IntoIterator<Item = (Key, String)>,
    ) -> Result<()> {
        for (key, class) in classes {
            if !index.require(key)?.classes.contains(&class) {
                return Err(format!(
                    "{:?} reference {} lacks required {class}",
                    key.namespace,
                    crate::props::format_guid(&key.guid, true)
                ));
            }
            self.required.insert(key);
            self.required_classes.insert((key, class));
        }
        Ok(())
    }
    /// Fail-closed owner of a removed semantic class: no GUID (including creator and
    /// self references) or name dependency may target it before or after the transaction.
    pub(crate) fn require_isolated(&mut self, index: &Index, key: Key) -> Result<()> {
        index.require(key)?;
        isolated(index, key)?;
        self.required.insert(key);
        self.isolated.insert(key);
        Ok(())
    }
    pub(crate) fn require_absent_classes(
        &mut self, index: &Index, key: Key, classes: &[&str],
    ) -> Result<()> {
        let node = index.require(key)?;
        for &class in classes {
            if node.classes.iter().any(|c| c == class) {
                return Err(format!("{class}: character peer blocks structural add/remove"));
            }
            self.absent_classes.insert((key, class.to_owned()));
        }
        self.required.insert(key);
        Ok(())
    }
    pub(crate) fn require_unnamed(&mut self, index: &Index, key: Key) -> Result<()> {
        if !index.require(key)?.name.is_empty() {
            return Err("structural metadata edit: named owner may be addressed by native Info/quest scripts".into());
        }
        self.required.insert(key);
        self.unnamed.insert(key);
        Ok(())
    }
    pub(crate) fn validate(&self, changes: &[crate::document::FileChange]) -> Result<()> {
        let vfs = GameVfs::open(&self.root).map_err(|e| e.to_string())?;
        let entries: BTreeMap<_, _> = vfs
            .files(&self.scope, ".lrent")
            .chain(vfs.files("data/common/templates", ".tple"))
            .map(|entry| (entry.path.to_ascii_lowercase(), entry))
            .collect();
        if entries.len() != self.documents.len() || entries.keys().ne(self.documents.keys()) {
            return Err("mounted reference document set changed before save".into());
        }
        for (path, expected) in &self.documents {
            if vfs.read(entries[path]).map_err(|e| e.to_string())? != expected.as_ref() {
                return Err(format!("{path}: reference dependency changed before save"));
            }
        }
        if let Some(guard) = &self.template_edit {
            let change = changes.iter()
                .find(|change| reference_document(&self.root, change).as_ref() == Some(&guard.path))
                .filter(|change| change.after.is_some())
                .ok_or("template edit must save its planned document")?;
            if change.reference_document.is_none() {
                let entry = entries[&guard.path];
                let destinations = vfs.loose_destinations(&entry.path).map_err(|e| e.to_string())?;
                if crate::document::resolve_path(&entry.loose).ok().as_ref() != Some(&change.path)
                    || destinations.is_empty()
                    || destinations.iter().any(|dest| crate::document::resolve_path(dest).ok().as_ref() != Some(&change.path))
                {
                    return Err("template edit needs the current unambiguous loose destination".into());
                }
            }
        }
        if let Some((_, path)) = &self.last_source_owner {
            let change = changes.iter()
                .find(|change| reference_document(&self.root, change).as_ref() == Some(path))
                .ok_or("last-source removal must save its planned layer")?;
            if change.after.is_none() {
                return Err("last-source removal cannot replace its layer write with a removal".into());
            }
            if change.reference_document.is_none()
                && (vfs.no_physical
                    || crate::document::resolve_path(&entries[path].loose)
                        .map_err(|e| e.to_string())? != change.path)
            {
                return Err("last-source removal must use its mounted layer destination".into());
            }
        }
        let mut counts: BTreeMap<Key, usize> = BTreeMap::new();
        for key in self.nodes.values().flatten() {
            *counts.entry(*key).or_default() += 1;
            if key.namespace == Namespace::Template {
                *counts
                    .entry(Key {
                        namespace: Namespace::Entity,
                        guid: key.guid,
                    })
                    .or_default() += 1;
            }
        }
        // Evaluate the final transaction, including merged edits to dependency documents.
        let mut changed_documents = BTreeSet::new();
        for change in changes {
            let Some(path) = reference_document(&self.root, change) else {
                continue;
            };
            let in_scope = path.starts_with(&format!("{}/", self.scope))
                && path.ends_with(".lrent")
                || path.starts_with("data/common/templates/") && path.ends_with(".tple");
            if !in_scope {
                continue;
            }
            if !changed_documents.insert(path.clone()) {
                return Err(format!("transaction has multiple outputs for reference document {path}"));
            }
            let bytes = effective_after(&vfs, &entries, &path, change)?;
            let mut builder = Builder::new();
            if let Some(bytes) = &bytes {
                if path.ends_with(".lrent") {
                    builder.add_layer(&path, &Lrent::read(bytes).map_err(|e| e.to_string())?)?;
                } else {
                    builder.add_template(&path, &Tple::read(bytes).map_err(|e| e.to_string())?)?;
                }
            }
            for key in self.nodes.get(&path).into_iter().flatten() {
                *counts.get_mut(key).unwrap() -= 1;
                if key.namespace == Namespace::Template {
                    *counts
                        .get_mut(&Key {
                            namespace: Namespace::Entity,
                            guid: key.guid,
                        })
                        .unwrap() -= 1;
                }
            }
            for node in builder.documents.get(&path).iter().flat_map(|d| &d.nodes) {
                *counts.entry(node.key).or_default() += 1;
                if node.key.namespace == Namespace::Template {
                    *counts
                        .entry(Key {
                            namespace: Namespace::Entity,
                            guid: node.key.guid,
                        })
                        .or_default() += 1;
                }
            }
        }
        for key in &self.required {
            if counts.get(key) != Some(&1) {
                return Err(format!(
                    "transaction removes or duplicates required reference {}",
                    crate::props::format_guid(&key.guid, true)
                ));
            }
        }
        if !self.required_names.is_empty()
            || !self.required_classes.is_empty()
            || !self.isolated.is_empty()
            || !self.absent_classes.is_empty()
            || !self.unnamed.is_empty()
            || !self.dialog_policies.is_empty()
            || !self.damage_door_policies.is_empty()
            || !self.movement_policies.is_empty()
            || !self.combat_policies.is_empty()
            || !self.skills_policies.is_empty()
            || !self.party_policies.is_empty()
            || !self.routine_policies.is_empty()
            || !self.effect_policies.is_empty()
            || !self.map_policies.is_empty()
            || !self.projectile_policies.is_empty()
            || !self.water_zone_policies.is_empty()
            || !self.clock_policies.is_empty()
            || !self.physics_scene_policies.is_empty()
            || !self.collider_policies.is_empty()
            || !self.navigation_policies.is_empty()
            || !self.rigid_body_policies.is_empty()
            || self.template_edit.as_ref().is_some_and(|edit| edit.rename.is_some())
        {
            let mut builder = Builder::new();
            let mut final_documents = self.documents.clone();
            for change in changes {
                if let Some(path) = reference_document(&self.root, change)
                    && (path.starts_with(&format!("{}/", self.scope)) && path.ends_with(".lrent")
                        || path.starts_with("data/common/templates/") && path.ends_with(".tple"))
                {
                    match effective_after(&vfs, &entries, &path, change)? {
                        Some(bytes) => final_documents.insert(path, Arc::from(bytes)),
                        None => final_documents.remove(&path),
                    };
                }
            }
            for (path, bytes) in final_documents {
                if path.ends_with(".lrent") {
                    builder.add_layer(&path, &Lrent::read(&bytes).map_err(|e| e.to_string())?)?;
                } else {
                    builder.add_template(&path, &Tple::read(&bytes).map_err(|e| e.to_string())?)?;
                }
            }
            let final_index = builder.finish();
            if let Some(guard) = &self.template_edit
                && let Some((old, new)) = &guard.rename
            {
                guard.check_names(&final_index, new, old, new)?;
            }
            if let Some((key, path)) = &self.last_source_owner {
                let node = final_index.require(*key)?;
                if !final_index.gaps().is_empty()
                    || &node.document != path
                    || node.classes.as_slice() != ["eCIlluminated_PS"]
                {
                    return Err("last-source removal changed the reviewed owner or reference coverage".into());
                }
            }
            for (name, key) in &self.required_names {
                final_index.require(*key)?;
                if !matches!(final_index.resolve_name(name), Resolution::Unique(node) if node.key == *key)
                {
                    return Err(format!("transaction changes required name target {name}"));
                }
            }
            for (key, class) in &self.required_classes {
                if !final_index.require(*key)?.classes.contains(class) {
                    return Err(format!(
                        "transaction removes required {class} from {}",
                        crate::props::format_guid(&key.guid, true)
                    ));
                }
            }
            for key in &self.isolated {
                isolated(&final_index, *key)?;
            }
            for (key, class) in &self.absent_classes {
                if final_index.require(*key)?.classes.contains(class) {
                    return Err(format!("transaction adds forbidden character peer {class} around structural add/remove"));
                }
            }
            for key in &self.unnamed {
                if !final_index.require(*key)?.name.is_empty() {
                    return Err("transaction names an owner required to remain unnamed".into());
                }
            }
            for (key, policy) in &self.dialog_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.damage_door_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.movement_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.skills_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.party_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.clock_policies {
                policy.validate(&final_index, *key, changes)?;
            }
            for (key, policy) in &self.navigation_policies {
                policy.validate(&vfs, &final_index, *key, changes)?;
            }
            for (key, policy) in &self.physics_scene_policies {
                policy.validate(&final_index, *key, changes)?;
            }
            for (key,policy) in &self.collider_policies {policy.validate(&final_index,*key,changes)?;}
            for (key,policy) in &self.rigid_body_policies {policy.validate(&final_index,*key,changes)?;}
            for (key, policy) in &self.water_zone_policies {
                policy.validate(&final_index, *key)?;
            }
            for (key, policy) in &self.routine_policies {
                policy.validate(&final_index, *key)?;
            }
            if !self.effect_policies.is_empty() || !self.projectile_policies.is_empty() {
                // Library writes are outside document transactions. Re-read the effective
                // mounted catalogue, not the plan-time cache, before any backup/write.
                let library = crate::property_sets::effect::EffectLibrary::load(&vfs)?;
                for (key, policy) in &self.effect_policies {
                    policy.validate(&final_index, *key, &library)?;
                }
                for (key, policy) in &self.projectile_policies {
                    policy.validate(&final_index, *key, &library)?;
                }
            }
            if !self.map_policies.is_empty() {
                // The catalogue is read from the mounted VFS, which does not yet hold this
                // transaction's writes: a string table written alongside could drop a planned key.
                if changes.iter().filter_map(|c| reference_document(&self.root, c))
                    .any(|path| path.starts_with(&format!("{}/", crate::loc::STRINGS_SCOPE)))
                {
                    return Err("MapInfo/Map edits cannot share a transaction with string-table writes".into());
                }
                let loc = crate::loc::LocCatalogue::load(&vfs)
                    .map_err(|e| format!("MapInfo/Map final save: {e}"))?;
                for (key, policy) in &self.map_policies {
                    policy.validate(&final_index, *key, &loc)?;
                }
            }
            if !self.combat_policies.is_empty() {
                // The document writer refuses library writes. Re-open the mounted library
                // here so a cached plan-time resolution cannot approve stale resource names.
                let library = crate::property_sets::combat_system::CombatLibrary::load(&vfs)?;
                for (key, policy) in &self.combat_policies {
                    policy.validate(&final_index, *key, &library)?;
                }
            }
        }
        Ok(())
    }
}
fn isolated(index: &Index, key: Key) -> Result<()> {
    let (guids, names) = (
        index.incoming(key).count(),
        index.incoming_names(key).count(),
    );
    if guids + names != 0 {
        return Err(format!(
            "{}: {guids} incoming GUID and {names} name references block the class removal",
            crate::props::format_guid(&key.guid, true)
        ));
    }
    Ok(())
}
/// Mounted bytes after a change: written bytes, or the packed copy a removed override reveals.
pub(crate) fn effective_after(
    vfs: &GameVfs,
    entries: &BTreeMap<String, &crate::vfs::VfsEntry>,
    path: &str,
    change: &crate::document::FileChange,
) -> Result<Option<Vec<u8>>> {
    if let Some(bytes) = &change.after {
        return Ok(Some(bytes.clone()));
    }
    let entry = entries
        .get(path)
        .ok_or("removed reference document is not mounted")?;
    vfs.revealed(entry)
        .map(|e| vfs.read(e))
        .transpose()
        .map_err(|e| e.to_string())
}
pub(crate) fn reference_document(root: &Path, change: &crate::document::FileChange) -> Option<String> {
    reference_spelling(root, change).map(|p| p.to_ascii_lowercase())
}
/// Original virtual-source spelling, including staged documents not yet in the mounted VFS.
pub(crate) fn reference_spelling(root: &Path, change: &crate::document::FileChange) -> Option<String> {
    change
        .reference_document
        .clone()
        .or_else(|| relative_spelling(root, &change.path))
}
fn relative_spelling(root: &Path, path: &Path) -> Option<String> {
    let root = std::fs::canonicalize(root).ok()?;
    let path = crate::document::resolve_path(path).ok()?;
    Some(path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/"))
}

struct Scan {
    document: String,
    nodes: Vec<Node>,
    references: Vec<Reference>,
    name_references: Vec<NameReference>,
    gaps: Vec<CoverageGap>,
}
impl Scan {
    fn new(document: &str) -> Self {
        Self {
            document: document.into(),
            nodes: Vec::new(),
            references: Vec::new(),
            name_references: Vec::new(),
            gaps: Vec::new(),
        }
    }
    fn root(&self) -> Location {
        Location {
            document: self.document.clone(),
            entity: None,
            field: "root".into(),
        }
    }
    fn finish(self, kind: DocumentKind, baseline: Vec<u8>) -> Document {
        Document {
            kind,
            baseline: baseline.into(),
            nodes: self.nodes,
            references: self.references,
            name_references: self.name_references,
            gaps: self.gaps,
            layer: std::sync::OnceLock::new(),
            template: std::sync::OnceLock::new(),
        }
    }
    fn node(
        &mut self,
        namespace: Namespace,
        id: PropertyId,
        entity: usize,
        name: &str,
        classes: &[&str],
    ) {
        self.nodes.push(Node {
            key: Key {
                namespace,
                guid: id.guid,
            },
            document: self.document.clone(),
            entity,
            name: name.into(),
            classes: classes.iter().map(|c| c.to_string()).collect(),
        });
    }
    fn reference(&mut self, source: &Location, namespace: Namespace, id: PropertyId) {
        self.references.push(Reference {
            source: source.clone(),
            target: Key {
                namespace,
                guid: id.guid,
            },
            extra: id.extra,
        });
    }
    fn name_reference(&mut self, source: &Location, name: &str) {
        if !name.is_empty() {
            self.name_references.push(NameReference {
                source: source.clone(),
                name: name.into(),
            });
        }
    }
    fn gap(
        &mut self,
        source: &Location,
        reason: impl Into<String>,
        possible_guid: Option<[u8; 16]>,
    ) {
        self.gaps.push(CoverageGap {
            source: source.clone(),
            reason: reason.into(),
            possible_guid,
        });
    }
    fn object(&mut self, object: &PropertyObject, strings: &[String], source: &Location) {
        let Some(body) = &object.body else { return };
        let source = source.at(object.class(strings));
        if object.class(strings).is_empty() {
            self.gap(&source, "invalid class string index", None);
        }
        for (i, property) in body.props.list.iter().enumerate() {
            let Some(name) = strings.get(property.name.0 as usize) else {
                self.gap(
                    &source.at(format!("properties[{i}]")),
                    "invalid property name index",
                    None,
                );
                continue;
            };
            let Some(ty) = strings.get(property.ty.0 as usize) else {
                self.gap(&source.at(name), "invalid property type index", None);
                continue;
            };
            match property.typed(strings) {
                // eCContextBase::ID is the layer context's own identity (native GetID/SetID
                // access +0x10), not an eCEntity/bCPropertyID target. Keep unknown GUID fields strict.
                Ok(Value::Guid { .. })
                    if ty == "bCGuid"
                        && name == "ID"
                        && object.class(strings) == "eCEntityDynamicContext"
                        && matches!(body.data, ClassData::DynamicContext(_)) => {}
                Ok(value) => self.value(&value, ty, &source.at(format!("properties[{i}]:{name}"))),
                Err(e) => self.gap(&source.at(name), e.to_string(), None),
            }
        }
        match &body.data {
            ClassData::Raw(data) => self.raw(
                object.class(strings),
                &body.props,
                data,
                strings,
                &source.at("class_data"),
            ),
            ClassData::DynamicLayer(layer) => {
                self.object(&layer.context, strings, &source.at("context"))
            }
            ClassData::DynamicContext(context) => {
                for (i, entity) in context.entities.iter().enumerate() {
                    if strings.get(entity.name.0 as usize).is_none() {
                        self.gap(
                            &Location {
                                document: self.document.clone(),
                                entity: Some(i),
                                field: format!("entities[{i}]/name"),
                            },
                            "invalid entity-name index",
                            None,
                        );
                    }
                    self.node(
                        Namespace::Entity,
                        entity.id,
                        i,
                        strings
                            .get(entity.name.0 as usize)
                            .map_or("", String::as_str),
                        &entity.set_classes(strings),
                    );
                    let location = Location {
                        document: self.document.clone(),
                        entity: Some(i),
                        field: format!("entities[{i}]"),
                    };
                    let id = match &entity.creator {
                        Creator::Proxy(p) => p.id,
                        Creator::Old { id, .. } => *id,
                    };
                    if let Some(id) = id {
                        self.reference(&location.at("creator"), Namespace::Template, id);
                    }
                    for (set, entry) in entity.property_sets.iter().enumerate() {
                        self.object(&entry.object, strings, &location.at(format!("sets[{set}]")));
                    }
                }
            }
            ClassData::Sector(_) | ClassData::World(_) => self.gap(
                &source,
                "project registry is outside the GUID reference profile",
                None,
            ),
        }
    }
    fn raw(
        &mut self,
        class: &str,
        props: &crate::props::Properties,
        data: &[u8],
        strings: &[String],
        source: &Location,
    ) {
        match strs::class_reference_layout(strings, class, props, data) {
            Ok(sites) => self.sites(data, sites, strings, source),
            Err(e) => self.gap(source, format!("{class}: {e}"), None),
        }
    }
    fn sites(
        &mut self,
        data: &[u8],
        sites: Vec<strs::LayoutSite>,
        strings: &[String],
        source: &Location,
    ) {
        for site in sites {
            let namespace = match site.kind {
                SiteKind::String => continue,
                SiteKind::EntityName => {
                    let index =
                        u16::from_le_bytes(data[site.offset..site.offset + 2].try_into().unwrap());
                    let location = source.at(format!("+0x{:x}", site.offset));
                    match strings.get(index as usize) {
                        Some(name) => self.name_reference(&location, name),
                        None => self.gap(&location, "invalid entity-name string index", None),
                    }
                    continue;
                }
                SiteKind::Entity => Namespace::Entity,
                SiteKind::Template => Namespace::Template,
                SiteKind::UnclassifiedGuid => {
                    self.gap(
                        &source.at(format!("+0x{:x}", site.offset)),
                        "unclassified GUID/reference validity in class data",
                        Some(data[site.offset..site.offset + 16].try_into().unwrap()),
                    );
                    continue;
                }
            };
            let guid = data[site.offset..site.offset + 16].try_into().unwrap();
            let extra =
                u32::from_le_bytes(data[site.offset + 16..site.offset + 20].try_into().unwrap());
            self.reference(
                &source.at(format!("+0x{:x}", site.offset)),
                namespace,
                PropertyId { guid, extra },
            );
        }
    }
    fn fields(&mut self, object: &ObjectValue, source: &Location) {
        for field in object.fields() {
            self.value(field.value(), field.type_name(), &source.at(field.name()));
        }
        match object.reference_layout() {
            Ok(sites) => self.sites(
                object.class_data(),
                sites,
                object.reference_strings(),
                &source.at("class_data"),
            ),
            Err(e) => self.gap(&source.at("class_data"), e, None),
        }
    }
    fn value(&mut self, value: &Value, ty: &str, source: &Location) {
        match value {
            Value::EntityProxy(Some(id)) => match ty {
                "eCEntityProxy" => self.reference(source, Namespace::Entity, *id),
                "eCTemplateEntityProxy" => self.reference(source, Namespace::Template, *id),
                _ => self.gap(
                    source,
                    format!("unknown proxy namespace: {ty}"),
                    Some(id.guid),
                ),
            },
            Value::Guid { guid, valid: true } => self.gap(
                source,
                "bCGuid namespace requires a field schema",
                Some(*guid),
            ),
            Value::Routine(routine) => {
                for (name, id) in [
                    ("working_point", routine.working_point),
                    ("relaxing_point", routine.relaxing_point),
                    ("sleeping_point", routine.sleeping_point),
                ] {
                    if let Some(id) = id {
                        self.reference(&source.at(name), Namespace::Entity, id);
                    }
                }
            }
            Value::Array(items) => {
                let Kind::Array { element, .. } = Kind::of(ty) else {
                    self.gap(source, "unknown array element schema", None);
                    return;
                };
                for (i, item) in items.iter().enumerate() {
                    self.value(&item.value, &element, &source.at(format!("[{i}]")));
                }
            }
            Value::Object(object) => self.fields(object, source),
            Value::ReferenceArray(items) => {
                for (i, item) in items.iter().enumerate() {
                    if let Some(object) = item.body() {
                        self.fields(object, &source.at(format!("[{i}]")));
                    }
                }
            }
            Value::StringProxy(Some(name)) if ty == "eCEntityStringProxy" => {
                self.name_reference(source, name)
            }
            Value::Opaque { type_name, .. } => {
                self.gap(source, format!("opaque property value {type_name}"), None)
            }
            _ => {}
        }
    }
}
