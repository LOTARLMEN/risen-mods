//! Donor-based, atomic structural edits of reviewed visual and gameplay property sets.
//! Other gameplay/physics/navigation dependencies remain explicitly refused.
use crate::{
    archive::StrRef,
    bin_io::{Reader, Writer},
    bounds::{self, Bounds},
    document,
    lrent::{EntityPropertySet, Lrent, PropertyId},
    props::{ClassData, PropertyObject},
    strs::{Remap, StrWalk},
    tple::{TemplateSet, Tple},
    value::{EnumDomain, ObjectValue, PropertyEdit, Value},
    vfs::{GameVfs, VfsError},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::{Arc, LazyLock},
};
pub mod character_movement;
pub mod combat_system;
pub mod damage_door;
pub mod dialog;
pub mod effect;
mod gameplay;
mod gui;
mod last_source;
pub mod inventory;
pub mod map;
pub mod npc;
pub mod party;
pub mod projectile;
pub mod script_routine;
pub mod skills;
pub mod state_graph;
pub mod water_zone;
pub mod system_owner;
pub mod clock;
pub mod legacy_focus;
pub mod collider;
pub mod crate_physics;
pub mod rigid_body;
pub mod physics_scene;
pub mod navigation;
pub(crate) mod aizone;
mod nav_target;
pub(crate) mod navigation_save;
pub use gameplay::{
    check_base_schema, check_lock_schema, interaction_script_names, inventory_scripts,
    lock_combination_count, state_graph_script_entities, state_graph_scripts,
};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Deserialize)]
pub struct ClassType {
    pub class_name: String,
    pub type_id: u16,
    pub module: String,
    pub rva: u32,
    pub expected_bytes: String,
    pub vtable_rva: Option<u32>,
    pub vtable_slot: Option<u16>,
}
#[derive(Debug, Deserialize)]
pub struct TypeCatalogue {
    pub version: u16,
    pub game: String,
    pub module_sha256: BTreeMap<String, String>,
    pub classes: Vec<ClassType>,
}
static TYPES: LazyLock<TypeCatalogue> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/property-set-types-rev2045.json"))
        .expect("checked-in property-set type catalogue")
});
pub fn catalogue() -> &'static TypeCatalogue {
    &TYPES
}
pub fn class_type(name: &str) -> Option<&'static ClassType> {
    TYPES
        .classes
        .binary_search_by(|item| item.class_name.as_str().cmp(name))
        .ok()
        .map(|i| &TYPES.classes[i])
}

#[derive(Debug, Clone)]
struct Entry {
    version: u16,
    class: Option<StrRef>,
    object: PropertyObject,
    magic: u32,
}
impl Entry {
    fn class_name<'a>(&self, strings: &'a [String]) -> Result<&'a str> {
        let body = self.object.body.as_ref().ok_or("empty property set")?;
        let name = strings
            .get(body.class.0 as usize)
            .ok_or("invalid property-set class index")?;
        if name.is_empty() {
            return Err("empty property-set class name".into());
        }
        if self.version != body.class_version {
            return Err(format!(
                "{name}: wrapper class version differs from object class version"
            ));
        }
        if let Some(class) = self.class {
            if strings.get(class.0 as usize) != Some(name) {
                return Err(format!(
                    "{name}: template outer class differs from object class"
                ));
            }
        }
        Ok(name)
    }
    fn bytes(&self, template: bool) -> Vec<u8> {
        let mut w = Writer::default();
        w.u16(self.version);
        if template {
            self.class
                .unwrap_or(self.object.body.as_ref().unwrap().class)
                .write(&mut w);
            w.sized(|w| self.object.write(w));
        } else {
            self.object.write(&mut w);
        }
        w.u32(self.magic);
        w.buf
    }
}

#[derive(Debug, Clone)]
pub struct Donor {
    entry: Entry,
    strings: Arc<[String]>,
    owner: [u8; 16],
}
impl Donor {
    pub fn from_layer(layer: &Lrent, entity: usize, class: &str) -> Result<Self> {
        let entity = layer
            .entities()
            .get(entity)
            .ok_or("donor entity index out of range")?;
        let entries = layer_entries(&entity.property_sets);
        Self::select(entries, layer.strings(), entity.id.guid, class)
    }
    pub fn from_template(template: &Tple, entity: usize, class: &str) -> Result<Self> {
        if template.is_multi() || entity != 1 {
            return Err("property-set donors require an ordinary template entity 1".into());
        }
        let entity = template
            .entities
            .get(entity)
            .ok_or("donor template entity out of range")?;
        Self::select(
            template_entries(&entity.sets),
            template.strings(),
            entity.id.guid,
            class,
        )
    }
    fn select(
        entries: Vec<Entry>,
        strings: &[String],
        owner: [u8; 16],
        class: &str,
    ) -> Result<Self> {
        let names = validate_entries(&entries, strings)?;
        let index = names
            .get(class)
            .copied()
            .ok_or_else(|| format!("missing donor set {class}"))?;
        let entry = entries[index].clone();
        validate_object(&entry.object, strings)?;
        Ok(Self {
            entry,
            strings: strings.into(),
            owner,
        })
    }
    pub fn class_name(&self) -> &str {
        self.entry.object.class(&self.strings)
    }

    /// Edit an existing field on the donor. The recipient's policy still checks `Edit::Replace`.
    pub fn set_property(
        &mut self,
        name: &str,
        value: &Value,
        domain: Option<&EnumDomain<'_>>,
    ) -> Result<PropertyEdit> {
        let mut strings = self.strings.to_vec();
        let edit = self.entry.object.set_typed(&mut strings, name, value, domain)
            .map_err(|error| error.to_string())?;
        self.strings = strings.into();
        Ok(edit)
    }
}

#[derive(Debug, Clone)]
pub enum Edit {
    Add(Donor),
    Remove(String),
    Replace(Donor),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Mesh,
    Material,
    ImageOrMaterial,
    /// A named rectangle in the compiled GUI image collections, rather than an image filename.
    GuiBitmap,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRef {
    pub class_name: String,
    pub field: String,
    pub kind: ResourceKind,
    pub name: String,
}

/// Mandatory dependency resolver. A failed lookup aborts the complete operation plan.
pub trait Resources {
    fn resource(&mut self, reference: &ResourceRef) -> Result<String>;
    fn bounds(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>>;
    fn mesh_lods(&mut self, _file: &str) -> Result<Option<bounds::mesh_lod::MeshLods>> { Ok(None) }
    fn inline_mesh_bounds(&mut self, _file: &str) -> Result<Option<bounds::mesh_lod::InlineMeshBounds>> {
        Ok(None)
    }
}
struct BoundsResources<'a> {
    resources: &'a mut dyn Resources,
    mesh_guards: Vec<bounds::mesh_lod::Guard>,
}
impl bounds::Loader for BoundsResources<'_> {
    fn load(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>> {
        if scope == "data/common/meshes"
            && let Some(mesh) = self.resources.inline_mesh_bounds(name)?
        {
            self.mesh_guards.push(mesh.guard);
            return Ok(Some((mesh.local_box, mesh.path)));
        }
        self.resources.bounds(scope, name)
    }
    fn mesh_lods(&mut self, file: &str) -> Result<Option<bounds::mesh_lod::MeshLods>> {
        self.resources.mesh_lods(file)
    }
}
impl bounds::Loader for GameVfs {
    fn load(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>> { Resources::bounds(self, scope, name) }
    fn mesh_lods(&mut self, file: &str) -> Result<Option<bounds::mesh_lod::MeshLods>> { GameVfs::mesh_lods(self, file) }
}
impl Resources for GameVfs {
    fn mesh_lods(&mut self, file: &str) -> Result<Option<bounds::mesh_lod::MeshLods>> { GameVfs::mesh_lods(self, file) }
    fn inline_mesh_bounds(&mut self, file: &str) -> Result<Option<bounds::mesh_lod::InlineMeshBounds>> {
        bounds::mesh_lod::InlineMeshBounds::read(self, file)
    }
    fn resource(&mut self, reference: &ResourceRef) -> Result<String> {
        if reference.kind == ResourceKind::GuiBitmap {
            return gui::resolve(self, &reference.name);
        }
        let base = reference
            .name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(&reference.name);
        let names = match reference.kind {
            ResourceKind::Mesh => vec![bounds::mesh_lod::compiled_mesh_name(base)],
            ResourceKind::Material => vec![asset_name(base, "_xmat")?],
            ResourceKind::ImageOrMaterial => {
                match base
                    .rsplit_once('.')
                    .map(|(_, ext)| ext.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("_xmat" | "xmat" | "xshmat") => vec![asset_name(base, "_xmat")?],
                    Some("_ximg" | "ximg" | "dds" | "tga" | "bmp" | "jpg" | "png") => {
                        vec![asset_name(base, "_ximg")?]
                    }
                    None => vec![asset_name(base, "_ximg")?, asset_name(base, "_xmat")?],
                    _ => {
                        return Err(format!(
                            "unsupported material/image resource extension: {base}"
                        ));
                    }
                }
            }
            ResourceKind::GuiBitmap => unreachable!(),
        };
        let mut hits = Vec::new();
        for name in names {
            match self.find("", &name) {
                Ok(entry) => {
                    if !hits.contains(&entry.path) {
                        hits.push(entry.path.clone());
                    }
                }
                Err(VfsError::NotFound(_)) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        if hits.len() != 1 {
            return Err(format!(
                "{}: resource must resolve uniquely, found {}",
                reference.name,
                hits.len()
            ));
        }
        Ok(hits.remove(0))
    }
    fn bounds(&mut self, scope: &str, name: &str) -> Result<Option<([f32; 6], String)>> {
        match self.find(scope, name) {
            Ok(entry) => {
                let data = self.read(entry).map_err(|e| e.to_string())?;
                if scope == "data/common/meshes" {
                    let boundary = crate::resource::static_mesh_boundary(&data)
                        .map_err(|err| format!("{}: {err}", entry.path))?;
                    return Ok(Some((boundary, entry.path.clone())));
                }
                let b = crate::resource::boundary(&data)
                    .ok_or_else(|| format!("{}: missing/invalid resource boundary", entry.path))?;
                if !bounds::valid_box(b) {
                    return Err(format!("{}: invalid resource boundary", entry.path));
                }
                Ok(Some((b, entry.path.clone())))
            }
            Err(VfsError::NotFound(_)) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
}
fn asset_name(base: &str, extension: &str) -> Result<String> {
    let stem = if let Some((stem, ext)) = base.rsplit_once('.') {
        if ![
            "_xmat", "xmat", "xshmat", "_ximg", "ximg", "dds", "tga", "bmp", "jpg", "png",
        ]
        .iter()
        .any(|s| ext.eq_ignore_ascii_case(s))
        {
            return Err(format!(
                "unsupported material/image resource extension: {base}"
            ));
        }
        stem
    } else {
        base
    };
    Ok(format!("{stem}.{extension}"))
}

#[derive(Debug, Clone)]
pub struct SetChange {
    pub class_name: String,
    pub type_id: u16,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub changes: Vec<SetChange>,
    pub appended_strings: Vec<String>,
    pub resources: Vec<(ResourceRef, String)>,
    /// Existing resource fields retained verbatim; their availability was not revalidated.
    pub retained_resources: Vec<ResourceRef>,
    pub rebound_references: usize,
    pub validated_entity_references: BTreeSet<[u8; 16]>,
    /// eCTemplateEntityProxy targets checked against the project's unique templates.
    pub validated_template_references: BTreeSet<[u8; 16]>,
    /// Template targets that must keep gCItem_PS, also in the final merged save.
    pub required_item_templates: BTreeSet<[u8; 16]>,
    /// gCItem_PS was removed; saving requires an owner without incoming dependencies.
    pub removed_item: bool,
    /// Entities a TriggerState action of the new StateGraph switches; they must keep
    /// gCStateGraph_PS, also in the final merged save.
    pub required_state_graph_targets: BTreeSet<[u8; 16]>,
    /// gCStateGraph_PS was removed; saving requires an owner without incoming dependencies.
    pub removed_state_graph: bool,
    /// Removed NPC: final owner must remain unnamed, isolated and without character systems.
    pub removed_npc: bool,
    /// Removed Dialog: final owner remains unnamed, scriptless and without actor systems.
    pub removed_dialog: bool,
    dialog_policy: Option<dialog::SavePolicy>,
    damage_door_policies: Vec<damage_door::SavePolicy>,
    movement_policy: Option<character_movement::SavePolicy>,
    combat_policy: Option<combat_system::SavePolicy>,
    skills_policy: Option<skills::SavePolicy>,
    party_policy: Option<party::SavePolicy>,
    routine_policy: Option<script_routine::SavePolicy>,
    effect_policy: Option<effect::SavePolicy>,
    map_policy: Option<map::SavePolicy>,
    projectile_policy: Option<projectile::SavePolicy>,
    water_zone_policy: Option<water_zone::SavePolicy>,
    clock_policy: Option<clock::SavePolicy>,
    physics_scene_policy: Option<physics_scene::SavePolicy>,
    collider_policy: Option<collider::SavePolicy>,
    rigid_body_policy: Option<rigid_body::SavePolicy>,
    navigation_policy: Option<navigation_save::SavePolicy>,
    /// Exact name -> target identity dependencies, preserved by the explicit name API.
    pub validated_name_references: BTreeMap<String, crate::references::Key>,
    pub bounds: Option<Bounds>,
    /// A stored owner, ancestor, layer or context extent changes the final computed bounds.
    pub conservative_aggregate_bounds: bool,
    /// The new union covers a previously distinguishable stored extent.
    /// A later edit cannot recover that extent from the saved layer alone.
    pub covered_aggregate_bounds: bool,
}
impl Report {
    pub fn added_item(&self) -> bool {
        self.added("gCItem_PS")
    }
    fn added(&self, class: &str) -> bool {
        self.changes
            .iter()
            .any(|c| c.class_name == class && c.before.is_none() && c.after.is_some())
    }
    /// Item/Lock/Inventory/StateGraph additions need the save envelope every mounted owner of
    /// them has.
    fn added_saved(&self) -> Option<&'static str> {
        ["gCItem_PS", "gCLock_PS", "gCInventory_PS", "gCStateGraph_PS", "gCNPC_PS", "gCDialog_PS", "gCDoor_PS"]
            .into_iter()
            .find(|class| self.added(class))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Layer,
    Template,
}
#[derive(Debug)]
pub struct Plan {
    kind: Kind,
    before: Vec<u8>,
    after: Vec<u8>,
    report: Report,
    reference_guard: Option<crate::references::SaveGuard>,
    reference_document: Option<String>,
}
impl Plan {
    pub fn before_bytes(&self) -> &[u8] {
        &self.before
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.after
    }
    pub fn report(&self) -> &Report {
        &self.report
    }
    pub fn apply_layer(self, layer: &mut Lrent) -> Result<Report> {
        if self.kind != Kind::Layer || layer.write() != self.before {
            return Err("stale or wrong-kind layer property-set plan".into());
        }
        let after = Lrent::read(&self.after).map_err(|e| e.to_string())?;
        *layer = after;
        Ok(self.report)
    }
    pub fn apply_template(self, template: &mut Tple) -> Result<Report> {
        if self.kind != Kind::Template || template.write() != self.before {
            return Err("stale or wrong-kind template property-set plan".into());
        }
        let after = Tple::read(&self.after).map_err(|e| e.to_string())?;
        *template = after;
        Ok(self.report)
    }
    pub fn save_plan(
        &self,
        target: &document::Target,
        out: Option<&Path>,
    ) -> document::Result<document::Plan> {
        let mut plan = target.plan_from(&self.before, self.after.clone(), out)?;
        if let Some(bounds) = &self.report.bounds {
            for guard in &bounds.mesh_guards { plan.guard_mesh(guard.clone())?; }
        }
        if let Some(guard) = &self.reference_guard {
            if !plan.is_installed() {
                plan.stage_reference_document(self.reference_document.as_deref().ok_or("missing reference source document")?)?;
            }
            plan.guard_references(guard.clone())?;
        }
        Ok(plan)
    }
}

fn layer_entries(sets: &[EntityPropertySet]) -> Vec<Entry> {
    sets.iter()
        .map(|s| Entry {
            version: s.unknown,
            class: None,
            object: s.object.clone(),
            magic: s.magic,
        })
        .collect()
}
fn template_entries(sets: &[TemplateSet]) -> Vec<Entry> {
    sets.iter()
        .map(|s| Entry {
            version: s.id,
            class: Some(s.class),
            object: s.object.clone(),
            magic: s.magic,
        })
        .collect()
}
pub(crate) fn layer_set_frames(sets: &[EntityPropertySet], strings: &[String]) -> Result<Vec<Vec<u8>>> {
    let entries = layer_entries(sets);
    entries.iter().map(|e| { e.class_name(strings)?; Ok(e.bytes(false)) }).collect()
}
pub(crate) fn template_set_frames(sets: &[TemplateSet], strings: &[String]) -> Result<Vec<Vec<u8>>> {
    let entries = template_entries(sets);
    entries.iter().map(|e| { e.class_name(strings)?; Ok(e.bytes(true)) }).collect()
}
fn validate_entries(entries: &[Entry], strings: &[String]) -> Result<BTreeMap<String, usize>> {
    if strings.len() > 65536 || entries.len() > 254 {
        return Err("property-set/string table count exceeds supported native limits".into());
    }
    let mut names = BTreeMap::new();
    let mut types = BTreeSet::new();
    for (i, entry) in entries.iter().enumerate() {
        let name = entry.class_name(strings)?;
        if names.insert(name.to_owned(), i).is_some() {
            return Err(format!("duplicate property-set class {name}"));
        }
        if let Some(class) = class_type(name) {
            if !types.insert(class.type_id) {
                return Err(format!(
                    "duplicate native property-set type {} ({name})",
                    class.type_id
                ));
            }
        }
    }
    Ok(names)
}

fn profile(class: &str) -> Option<bool> {
    // true = needs exact new bounds. These are the contributions implemented in bounds.rs.
    match class {
        "eCMesh_PS" | "eCBillboard_PS" | "eCDecal_PS" | "eCStrip_PS" => Some(true),
        "eCIlluminated_PS" => Some(false),
        class if gameplay::editable(class) => Some(false),
        _ => None,
    }
}
fn gameplay_class(class: &str) -> bool {
    gameplay::editable(class)
}
fn peer(class: &str) -> bool {
    (profile(class).is_some() && !gameplay_class(class))
        || matches!(
            class,
            "eCCollisionShape_PS" | "gCCollisionCircle_PS" | "eCAudioEmitter_PS" | "gCEffect_PS"
        )
}

fn validate_object(object: &PropertyObject, strings: &[String]) -> Result<()> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    if !matches!(body.data, ClassData::Raw(_)) {
        return Err("entity property-set class data must be raw".into());
    }
    let mut copy = object.clone();
    let mut bad = None;
    let mut validate = |s: &mut StrRef| match strings.get(s.0 as usize) {
        Some(text)
            if text.chars().count() <= 65535
                && !text.chars().any(|c| c == '\0' || c as u32 > 255) => {}
        _ => bad = Some("invalid string index/text in property-set donor".to_owned()),
    };
    let mut walker = StrWalk::new(strings, &mut validate);
    walker.object(&mut copy);
    if !walker.unknown.is_empty() {
        return Err(format!(
            "unsupported property-set class data/values: {:?}",
            walker.unknown
        ));
    }
    if let Some(bad) = bad {
        return Err(bad);
    }
    let mut names = BTreeSet::new();
    for property in &body.props.list {
        let name = strings
            .get(property.name.0 as usize)
            .ok_or("invalid property name")?;
        if !names.insert(name) {
            return Err(format!("duplicate property {name}"));
        }
        if matches!(
            property.typed(strings).map_err(|e| e.to_string())?,
            Value::Opaque { .. }
        ) {
            return Err(format!("unsupported property value {name}"));
        }
    }
    Ok(())
}

/// Donor GUID rebinding state: `source` (the donor owner) becomes `target`.
struct Rebind<'a> {
    source: [u8; 16],
    target: [u8; 16],
    /// Entity GUIDs an eCEntityProxy may point to.
    known: &'a BTreeSet<[u8; 16]>,
    /// Unique template GUIDs of the project; None without a project resolver.
    templates: Option<&'a BTreeSet<[u8; 16]>>,
    /// Recipe result/ingredient proxies resolve absolute template IDs, even the donor's own ID.
    allow_template_self: bool,
    count: usize,
    validated: BTreeSet<[u8; 16]>,
    validated_templates: BTreeSet<[u8; 16]>,
}

fn rebind_value(value: &mut Value, type_name: &str, r: &mut Rebind<'_>) -> Result<()> {
    let (source, target, known) = (r.source, r.target, r.known);
    let (count, validated) = (&mut r.count, &mut r.validated);
    let mut check = |guid: &mut [u8; 16]| -> Result<()> {
        if *guid == source && source != target {
            *guid = target;
            *count += 1;
        }
        if !known.contains(guid) {
            return Err(format!(
                "unresolved entity reference {}",
                crate::props::format_guid(guid, true)
            ));
        }
        validated.insert(*guid);
        Ok(())
    };
    match value {
        Value::EntityProxy(Some(id)) if type_name == "eCEntityProxy" => check(&mut id.guid)?,
        // Engine eCTemplateEntityProxy::GetEntity (0x6b46b0) resolves template records only
        // (notes/project-references.md). Not owner-relative: no self-remap; the target must be
        // a unique template of the project, and the save guard rechecks it. Recipe result and
        // ingredient proxies also keep an absolute donor-self target (native Script.dll
        // GetResultItem/GetIngredientItem); other profiles retain the self-target refusal.
        Value::EntityProxy(Some(id)) if type_name == "eCTemplateEntityProxy" => {
            let Some(templates) = r.templates else {
                return Err(format!(
                    "{type_name}: template references need a project resolver"
                ));
            };
            if id.guid == source && !r.allow_template_self {
                return Err(format!(
                    "{type_name}: donor-self template reference not reviewed"
                ));
            }
            if !templates.contains(&id.guid) {
                return Err(format!(
                    "unresolved template reference {}",
                    crate::props::format_guid(&id.guid, true)
                ));
            }
            r.validated_templates.insert(id.guid);
        }
        Value::EntityProxy(Some(_)) | Value::Guid { valid: true, .. } => {
            return Err(format!(
                "{type_name}: reference schema not reviewed; cannot assume an entity GUID"
            ));
        }
        // Names (including nested/raw sites) are assessed together after GUID rebinding.
        Value::Routine(r) => {
            for id in [
                &mut r.working_point,
                &mut r.relaxing_point,
                &mut r.sleeping_point,
            ]
            .into_iter()
            .flatten()
            {
                check(&mut id.guid)?;
            }
        }
        Value::Array(items) => {
            let inner = crate::value::Kind::of(type_name);
            let crate::value::Kind::Array { ref element, .. } = inner else {
                return Err("missing array reference schema".into());
            };
            for item in items {
                rebind_value(&mut item.value, element, r)?;
            }
        }
        Value::Object(object) => rebind_object(object, r)?,
        Value::ReferenceArray(items) => {
            for item in items {
                if let Some(object) = item.body_mut() {
                    rebind_object(object, r)?;
                }
            }
        }
        Value::Opaque { .. } => {
            return Err("cannot validate entity references in an opaque donor value".into());
        }
        _ => {}
    }
    Ok(())
}
fn rebind_object(object: &mut ObjectValue, r: &mut Rebind<'_>) -> Result<()> {
    // The typed object writer retains raw class data. It cannot rebind raw GUIDs;
    // refuse rather than silently copying an unvalidated or donor-self dependency.
    if object.reference_layout()?.iter().any(|s| {
        !matches!(
            s.kind,
            crate::strs::SiteKind::String | crate::strs::SiteKind::EntityName
        )
    }) {
        return Err("raw donor GUID dependencies require a reviewed rebind policy".into());
    }
    let fields: Vec<_> = object
        .fields()
        .iter()
        .map(|f| (f.name().to_owned(), f.type_name().to_owned()))
        .collect();
    for (name, type_name) in fields {
        rebind_value(
            object.get_mut(&name).map_err(|e| e.to_string())?,
            &type_name,
            r,
        )?;
    }
    Ok(())
}

/// Rewrite only GUID sites supplied by a complete reviewed wire layout. Header/presence,
/// PropertyId.extra, unrelated bytes and lengths remain exact; no GUID-looking byte scans.
fn rebind_sites(
    bytes: &mut [u8],
    sites: &[crate::strs::LayoutSite],
    r: &mut Rebind<'_>,
) -> Result<()> {
    use crate::strs::SiteKind;
    for site in sites {
        let ty = match site.kind {
            SiteKind::Entity => "eCEntityProxy",
            SiteKind::Template => "eCTemplateEntityProxy",
            SiteKind::UnclassifiedGuid => {
                return Err("raw GUID reference schema not reviewed".into());
            }
            SiteKind::String | SiteKind::EntityName => continue,
        };
        let end = site
            .offset
            .checked_add(20)
            .ok_or("reference site overflow")?;
        let raw = bytes
            .get_mut(site.offset..end)
            .ok_or("reference site exceeds payload")?;
        let mut value = Value::EntityProxy(Some(PropertyId {
            guid: raw[..16].try_into().unwrap(),
            extra: u32::from_le_bytes(raw[16..20].try_into().unwrap()),
        }));
        rebind_value(&mut value, ty, r)?;
        let Value::EntityProxy(Some(id)) = value else {
            unreachable!()
        };
        raw[..16].copy_from_slice(&id.guid);
    }
    Ok(())
}
fn prepare(
    donor: &Donor,
    strings: &mut Vec<String>,
    target: [u8; 16],
    scope: &DependencyScope<'_>,
    report: &mut Report,
) -> Result<Entry> {
    let name = donor.class_name();
    if profile(name).is_none() {
        return Err(format!("{name}: structural dependency policy not reviewed"));
    }
    let mut entry = donor.entry.clone();
    validate_object(&entry.object, &donor.strings)?;
    gameplay::validate_leaf(&entry, &donor.strings)?;
    if gameplay::base(name) {
        gameplay::validate_base_edit(&entry, &donor.strings)?;
    }
    if gameplay::lock(name) {
        // A raw Difficulty edit would desynchronize the combination (generator 0x8d1450), so
        // donors must carry a combination consistent with their Difficulty.
        gameplay::validate_lock(&entry, &donor.strings)?;
        gameplay::validate_lock_combination(&entry, &donor.strings)?;
    }
    if gameplay::inventory(name) {
        inventory::validate_inventory_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::state_graph(name) {
        state_graph::validate_state_graph_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::npc(name) {
        npc::validate_npc_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::dialog(name) {
        dialog::validate_dialog_donor(&entry.object, &donor.strings)?;
    }
    if name == "gCDamage_PS" {
        damage_door::validate_damage_donor(&entry.object, &donor.strings)?;
    }
    if name == "gCDoor_PS" {
        damage_door::validate_door_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::movement(name) {
        character_movement::validate_character_movement_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::combat(name) {
        combat_system::validate_combat_donor(&entry.object, &donor.strings)?;
    }
    if gameplay::skills(name) {
        skills::check_skills_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::party(name) {
        party::check_party_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::routine(name) {
        script_routine::check_script_routine_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::effect(name) {
        effect::check_effect_schema(&entry.object, &donor.strings)?;
    }
    if name == map::INFO_CLASS {
        map::check_map_info_schema(&entry.object, &donor.strings)?;
    }
    if name == map::CLASS {
        map::check_map_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::projectile(name) {
        projectile::check_projectile_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::clock(name) {
        system_owner::check_system_owner_schema(&entry.object, &donor.strings)?;
    }
    if gameplay::physics_scene(name) { physics_scene::check_physics_scene_schema(&entry.object, &donor.strings)?; }
    if gameplay::collider(name) { collider::check_collider_schema(&entry.object, &donor.strings)?; }
    if gameplay::rigid_body(name) { rigid_body::check_rigid_body_schema(&entry.object,&donor.strings)?; }
    if gameplay::water_zone(name) {
        water_zone::check_water_zone_schema(&entry.object, &donor.strings)?;
    }
    if !strings.starts_with(&donor.strings) {
        let mut remap = Remap::with_shared_prefix(strings, &donor.strings);
        let mut f = |s: &mut StrRef| remap.remap(s);
        let mut walk = StrWalk::new(&donor.strings, &mut f);
        if let Some(class) = &mut entry.class {
            walk.str(class);
        }
        walk.object(&mut entry.object);
        if !walk.unknown.is_empty() {
            return Err(format!("unreadable donor: {:?}", walk.unknown));
        }
        *strings = remap.finish()?;
    }
    // Typed edits change only real GUID fields, never GUID-looking sequences in floats/raw data.
    let mut rebind = Rebind {
        source: donor.owner,
        target,
        known: scope.known,
        templates: scope.templates,
        allow_template_self: gameplay::absolute_template_references(name),
        count: 0,
        validated: BTreeSet::new(),
        validated_templates: BTreeSet::new(),
    };
    for property in &mut entry.object.body.as_mut().unwrap().props.list {
        // WaterZone's runtime Emitter can be missing in stock. SavePolicy freezes it;
        // changed EmitterTemplate is resolved separately by the mounted policy.
        if gameplay::water_zone(name) {
            continue;
        }
        if gameplay::raw_references(name) {
            let sites = crate::strs::whole_value_layout(
                strings,
                &strings[property.ty.0 as usize],
                &property.value,
            )?;
            rebind_sites(&mut property.value, &sites, &mut rebind)?;
            continue;
        }
        let before = property.typed(strings).map_err(|e| e.to_string())?;
        let mut next = before.clone();
        rebind_value(&mut next, &strings[property.ty.0 as usize], &mut rebind)?;
        if next != before {
            property
                .set_typed(strings, &next, None)
                .map_err(|e| e.to_string())?;
        }
    }
    let body = entry.object.body.as_mut().unwrap();
    for property in &body.props.list {
        // gCMap_PS.Marker names (stock {PC_Hero}, one per world/template) are bound at runtime and
        // ambiguous in the corpus; map::SavePolicy keeps the recipient's Marker byte-exact (R4),
        // so the retained names are not resolved here.
        if name == map::CLASS && strings[property.name.0 as usize] == "Marker" {
            continue;
        }
        let mut sites = Vec::new();
        crate::strs::whole_value_sites(
            strings,
            &strings[property.ty.0 as usize],
            &property.value,
            &mut sites,
        )?;
        scope.names(
            &property.value,
            sites,
            strings,
            &mut report.validated_name_references,
        )?;
    }
    let ClassData::Raw(raw) = &mut body.data else {
        unreachable!()
    };
    let sites = crate::strs::class_layout(strings, name, &body.props, raw)?;
    // Inventory stack/slot Template proxies live in class data (inventory::parse_inventory).
    // The Party v3 owner proxy is donor-self and rebinds to the recipient; party::SavePolicy
    // then requires the recipient's original class data byte for byte.
    if gameplay::raw_references(name) || gameplay::inventory(name) || gameplay::party(name) {
        rebind_sites(raw, &sites, &mut rebind)?;
    } else if sites.iter().any(|s| {
        !matches!(
            s.kind,
            crate::strs::SiteKind::String | crate::strs::SiteKind::EntityName
        )
    }) {
        return Err("raw donor GUID dependencies require a reviewed rebind policy".into());
    }
    report.rebound_references += rebind.count;
    report.validated_entity_references.extend(rebind.validated);
    report
        .validated_template_references
        .extend(rebind.validated_templates);
    scope.names(raw, sites, strings, &mut report.validated_name_references)?;
    // Native InventoryUse_Player_Teleport consumes this plain string as an entity name.
    if name == "gCCastInfo_PS" {
        let Value::String(target) = body
            .props
            .typed(strings, "CastInfo")
            .map_err(|e| e.to_string())?
        else {
            return Err("gCCastInfo_PS.CastInfo: expected string".into());
        };
        scope.name(&target, &mut report.validated_name_references)?;
    }
    for guid in gameplay::item_template_targets(&entry, strings)? {
        let key = crate::references::Key {
            namespace: crate::references::Namespace::Template,
            guid,
        };
        let index = scope
            .index
            .ok_or("Item template references need a project resolver")?;
        if !index.require(key)?.classes.iter().any(|c| c == "gCItem_PS") {
            return Err(format!(
                "{name}: template target {} has no gCItem_PS",
                crate::props::format_guid(&guid, true)
            ));
        }
        report.required_item_templates.insert(guid);
    }
    if gameplay::state_graph(name) {
        // TriggerState 0x97d950 switches the target's own graph by name (null-checked, so a
        // target without one silently does nothing); targets are rebound entity GUIDs here.
        let data = state_graph::check_state_graph_schema(&entry.object, strings)?;
        for guid in data.trigger_state_targets() {
            let key = crate::references::Key {
                namespace: crate::references::Namespace::Entity,
                guid,
            };
            let index = scope
                .index
                .ok_or("TriggerState targets need a project reference snapshot")?;
            if !index.require(key)?.classes.iter().any(|c| c == "gCStateGraph_PS") {
                return Err(format!(
                    "gCStateGraph_PS: TriggerState target {} has no gCStateGraph_PS",
                    crate::props::format_guid(&guid, true)
                ));
            }
            report.required_state_graph_targets.insert(guid);
        }
    }
    Ok(entry)
}

struct DependencyScope<'a> {
    known: &'a BTreeSet<[u8; 16]>,
    templates: Option<&'a BTreeSet<[u8; 16]>>,
    names: Option<&'a crate::references::Index>,
    /// Project snapshot for semantic target classes; present whenever `templates` is.
    index: Option<&'a crate::references::Index>,
}
impl DependencyScope<'_> {
    fn name(
        &self,
        name: &str,
        validated: &mut BTreeMap<String, crate::references::Key>,
    ) -> Result<()> {
        if name.is_empty() {
            return Ok(());
        }
        let index = self
            .names
            .ok_or("entity-name donor dependencies require a reviewed edit/save policy")?;
        let crate::references::Resolution::Unique(target) = index.resolve_name(name) else {
            return Err(format!("{name}: missing/ambiguous donor name dependency"));
        };
        index.require(target.key)?;
        validated.insert(name.to_owned(), target.key);
        Ok(())
    }
    fn names(
        &self,
        bytes: &[u8],
        sites: Vec<crate::strs::LayoutSite>,
        strings: &[String],
        validated: &mut BTreeMap<String, crate::references::Key>,
    ) -> Result<()> {
        for site in sites
            .into_iter()
            .filter(|s| s.kind == crate::strs::SiteKind::EntityName)
        {
            let slot = u16::from_le_bytes(bytes[site.offset..site.offset + 2].try_into().unwrap());
            let name = strings
                .get(slot as usize)
                .ok_or("invalid donor name index")?;
            self.name(name, validated)?;
        }
        Ok(())
    }
}

fn requirements(entry: &Entry, strings: &[String]) -> Result<Vec<ResourceRef>> {
    let class = entry.class_name(strings)?;
    let fields: &[(&str, ResourceKind)] = match class {
        "eCMesh_PS" => &[("MeshFileName", ResourceKind::Mesh)],
        "eCBillboard_PS" | "eCDecal_PS" => &[("ImageOrMaterial", ResourceKind::ImageOrMaterial)],
        "eCStrip_PS" => &[("Material", ResourceKind::Material)],
        "gCItem_PS" => &[("IconImage", ResourceKind::GuiBitmap)],
        _ => &[],
    };
    let body = entry.object.body.as_ref().unwrap();
    let mut out = Vec::new();
    for &(field, kind) in fields {
        let value = body
            .props
            .typed(strings, field)
            .map_err(|e| e.to_string())?;
        let Value::String(name) = value else {
            return Err(format!("{class}.{field}: expected resource string"));
        };
        if !name.is_empty() {
            out.push(ResourceRef {
                class_name: class.into(),
                field: field.into(),
                kind,
                name,
            });
        }
    }
    Ok(out)
}

// object_bounds is deliberately permissive for inspection. Structural edits need every
// contributing field, even when another property set would mask a missing contribution.
fn checked_bounds_fields(entry: &Entry, strings: &[String]) -> Result<()> {
    let class = entry.class_name(strings)?;
    let props = &entry.object.body.as_ref().unwrap().props;
    let get = |name| props.typed(strings, name).map_err(|e| e.to_string());
    let vector = |name| -> Result<()> {
        if matches!(get(name)?, Value::Vector3(_)) {
            Ok(())
        } else {
            Err(format!("{class}.{name}: expected finite vector"))
        }
    };
    match class {
        "eCMesh_PS" => {
            if !matches!(get("MeshFileName")?, Value::String(s) if !s.is_empty()) {
                return Err("exact mesh bounds require a nonempty MeshFileName".into());
            }
        }
        "eCBillboard_PS" => {
            if !matches!(get("Size")?, Value::Vector2(v) if v.iter().all(|v| *v >= 0.)) {
                return Err("billboard needs a nonnegative finite Size".into());
            }
            vector("Offset")?;
        }
        "eCDecal_PS" => {
            if !matches!(get("Size")?, Value::Vector3(v) if v.iter().all(|v| *v >= 0.)) {
                return Err("decal needs a nonnegative finite Size".into());
            }
            vector("Offset")?;
        }
        "eCStrip_PS" => {
            vector("OffsetLeft")?;
            vector("OffsetRight")?;
        }
        "eCAudioEmitter_PS" => match bounds::enum_value(&entry.object, strings, "Shape") {
            Some(1) if matches!(get("BoxShape")?, Value::Box(b) if bounds::valid_box(b)) => {}
            Some(0) if matches!(get("MinDistance")?, Value::Float(v) if v >= 0.) => {}
            _ => return Err("unsupported or incomplete audio bounds contribution".into()),
        },
        _ => {}
    }
    Ok(())
}

fn rigid_body_request(edits: &[Edit], mounted: bool) -> Result<bool> {
    let requested=edits.iter().any(|e| match e {
        Edit::Add(d)|Edit::Replace(d)=>gameplay::rigid_body(d.class_name()),
        Edit::Remove(c)=>gameplay::rigid_body(c),
    });
    if requested {
        if edits.len()!=1 {return Err("rigid-body changes cannot be mixed with other set edits".into());}
        if !matches!(edits[0],Edit::Replace(_)) {return Err("rigid-body adding/removing the set is refused".into());}
        if !mounted {return Err("rigid-body edits require a full mounted project reference snapshot".into());}
    }
    Ok(requested)
}

fn collider_request(edits: &[Edit], template: bool, mounted: bool) -> Result<bool> {
    let requested = edits.iter().any(|e| match e {
        Edit::Add(d) | Edit::Replace(d) => gameplay::collider(d.class_name()),
        Edit::Remove(c) => gameplay::collider(c),
    });
    if requested {
        if template { return Err("collider template owners are read-only".into()); }
        if edits.len() != 1 { return Err("collider changes cannot be mixed with other set edits".into()); }
        if edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
            return Err("collider adding/removing the set is refused".into());
        }
        if !mounted { return Err("collider edits require a full mounted project reference snapshot".into()); }
    }
    Ok(requested)
}

fn edit_entries(
    entries: &mut Vec<Entry>,
    strings: &mut Vec<String>,
    owner: PropertyId,
    scope: &DependencyScope<'_>,
    edits: &[Edit],
    template: bool,
    resources: &mut dyn Resources,
) -> Result<Report> {
    let before_table = strings.len();
    let before_entries = entries.clone();
    let before_names = validate_entries(entries, strings)?;
    if edits.len() != 1 && edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::movement(d.class_name()),
        Edit::Remove(c) => gameplay::movement(c),
    }) {
        return Err("CharacterMovement changes cannot be mixed with other set edits".into());
    }
    let combat_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::combat(d.class_name()),
        Edit::Remove(c) => gameplay::combat(c),
    });
    if combat_edit && edits.len() != 1 {
        return Err("CombatSystem changes cannot be mixed with other set edits".into());
    }
    if combat_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCCombatSystem_PS: adding/removing CombatSystem is refused".into());
    }
    let skills_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::skills(d.class_name()),
        Edit::Remove(c) => gameplay::skills(c),
    });
    if skills_edit && edits.len() != 1 {
        return Err("Skills changes cannot be mixed with other set edits".into());
    }
    if skills_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCSkills_PS: adding/removing Skills is refused".into());
    }
    let party_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::party(d.class_name()),
        Edit::Remove(c) => gameplay::party(c),
    });
    if party_edit && edits.len() != 1 {
        return Err("Party changes cannot be mixed with other set edits".into());
    }
    if party_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCParty_PS: adding/removing Party is refused".into());
    }
    let routine_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::routine(d.class_name()),
        Edit::Remove(c) => gameplay::routine(c),
    });
    if routine_edit && edits.len() != 1 {
        return Err("ScriptRoutine changes cannot be mixed with other set edits".into());
    }
    if routine_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCScriptRoutine_PS: adding/removing ScriptRoutine is refused".into());
    }
    let effect_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::effect(d.class_name()),
        Edit::Remove(c) => gameplay::effect(c),
    });
    if effect_edit && edits.len() != 1 {
        return Err("Effect changes cannot be mixed with other set edits".into());
    }
    if effect_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCEffect_PS: adding/removing Effect is refused".into());
    }
    let map_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::map(d.class_name()),
        Edit::Remove(c) => gameplay::map(c),
    });
    if map_edit && edits.len() != 1 {
        return Err("MapInfo/Map changes cannot be mixed with other set edits".into());
    }
    if map_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("MapInfo/Map: adding/removing the set is refused (R1)".into());
    }
    let projectile_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::projectile(d.class_name()),
        Edit::Remove(c) => gameplay::projectile(c),
    });
    if projectile_edit && edits.len() != 1 {
        return Err("gCProjectile2_PS changes cannot be mixed with other set edits".into());
    }
    if projectile_edit && edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
        return Err("gCProjectile2_PS: adding/removing the set is refused (R1)".into());
    }
    let water_zone_edit = edits.iter().any(|edit| match edit {
        Edit::Add(d) | Edit::Replace(d) => gameplay::water_zone(d.class_name()),
        Edit::Remove(c) => gameplay::water_zone(c),
    });
    if water_zone_edit {
        if template {
            return Err("gCWaterZone_PS: template owners are refused (R1)".into());
        }
        if scope.index.is_none() {
            return Err("gCWaterZone_PS edits require a mounted project reference snapshot".into());
        }
        if edits.len() != 1 {
            return Err("gCWaterZone_PS changes cannot be mixed with other set edits".into());
        }
        if edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
            return Err("gCWaterZone_PS: adding/removing the set is refused (R1)".into());
        }
    }
    let clock_edit = edits.iter().any(|e| match e {
        Edit::Add(d) | Edit::Replace(d) => gameplay::clock(d.class_name()),
        Edit::Remove(c) => gameplay::clock(c),
    });
    if clock_edit {
        if template { return Err("gCClock_PS: template owners are refused".into()); }
        if edits.len() != 1 { return Err("gCClock_PS changes cannot be mixed with other set edits".into()); }
        if edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
            return Err("gCClock_PS: adding/removing the set is refused".into());
        }
        if scope.index.is_none() { return Err("gCClock_PS edits require a full mounted project reference snapshot".into()); }
    }
    let collider_edit = collider_request(edits, template, scope.index.is_some())?;
    let physics_scene_edit = edits.iter().any(|e| match e {
        Edit::Add(d) | Edit::Replace(d) => gameplay::physics_scene(d.class_name()),
        Edit::Remove(c) => gameplay::physics_scene(c),
    });
    if physics_scene_edit {
        if template { return Err("eCPhysicsScene_PS: template owners are refused".into()); }
        if edits.len() != 1 { return Err("eCPhysicsScene_PS changes cannot be mixed with other set edits".into()); }
        if edits.iter().any(|e| !matches!(e, Edit::Replace(_))) {
            return Err("eCPhysicsScene_PS: adding/removing the set is refused".into());
        }
        if scope.index.is_none() { return Err("eCPhysicsScene_PS edits require a full mounted project reference snapshot".into()); }
    }
    let rigid_body_edit = rigid_body_request(edits,scope.index.is_some())?;
    let mut requested = BTreeSet::new();
    let mut report = Report::default();
    if edits.iter().any(|edit| match edit {
        Edit::Add(donor) | Edit::Replace(donor) => donor.class_name() == aizone::CLASS,
        Edit::Remove(class) => class == aizone::CLASS,
    }) {
        return aizone::replace(
            entries, strings, &before_names, edits, template, scope.index.is_some(), report,
        );
    }
    if edits.iter().any(|edit| match edit {
        Edit::Add(donor) | Edit::Replace(donor) => donor.class_name() == nav_target::CLASS,
        Edit::Remove(class) => class == nav_target::CLASS,
    }) {
        return nav_target::replace(
            entries, strings, &before_names, edits, owner, !template && scope.index.is_some(), report,
        );
    }
    let mut bounds_change = false;
    for edit in edits {
        let name = match edit {
            Edit::Add(d) | Edit::Replace(d) => d.class_name(),
            Edit::Remove(name) => name,
        };
        let bound = profile(name)
            .ok_or_else(|| format!("{name}: structural dependency policy not reviewed"))?;
        if !requested.insert(name.to_owned()) {
            return Err(format!(
                "multiple edits for {name}; use one explicit replacement"
            ));
        }
        let index = entries.iter().position(|e| e.object.class(strings) == name);
        match edit {
            Edit::Add(_) if index.is_some() => return Err(format!("set {name} already exists")),
            Edit::Replace(_) | Edit::Remove(_) if index.is_none() => {
                return Err(format!("set {name} is missing"));
            }
            _ => {}
        }
        if let Some(i) = index {
            validate_object(&entries[i].object, strings)?;
            if gameplay::base(name) {
                gameplay::validate_base(&entries[i], strings)?;
            }
            if gameplay::lock(name) {
                gameplay::validate_lock(&entries[i], strings)?;
            }
            if gameplay::inventory(name) {
                inventory::check_inventory_schema(&entries[i].object, strings)?;
            }
            if gameplay::state_graph(name) {
                state_graph::check_state_graph_schema(&entries[i].object, strings)?;
            }
            if gameplay::npc(name) {
                npc::check_npc_schema(&entries[i].object, strings)?;
            }
            if gameplay::dialog(name) {
                dialog::check_dialog_schema(&entries[i].object, strings)?;
            }
            if name == "gCDamage_PS" {
                damage_door::check_damage_schema(&entries[i].object, strings)?;
            }
            if name == "gCDoor_PS" {
                damage_door::check_door_schema(&entries[i].object, strings)?;
            }
            if gameplay::movement(name) {
                character_movement::check_character_movement_schema(&entries[i].object, strings)?;
            }
            if gameplay::combat(name) {
                combat_system::check_combat_system_schema(&entries[i].object, strings)?;
            }
            if gameplay::skills(name) {
                skills::check_skills_schema(&entries[i].object, strings)?;
            }
            if gameplay::party(name) {
                party::check_party_schema(&entries[i].object, strings)?;
            }
            if gameplay::routine(name) {
                script_routine::check_script_routine_schema(&entries[i].object, strings)?;
            }
            if gameplay::effect(name) {
                effect::check_effect_schema(&entries[i].object, strings)?;
            }
            if name == map::INFO_CLASS {
                map::check_map_info_schema(&entries[i].object, strings)?;
            }
            if name == map::CLASS {
                map::check_map_schema(&entries[i].object, strings)?;
            }
            if gameplay::clock(name) {
                system_owner::check_system_owner_schema(&entries[i].object, strings)?;
            }
            if gameplay::physics_scene(name) { physics_scene::check_physics_scene_schema(&entries[i].object, strings)?; }
            if gameplay::collider(name) {collider::check_collider_schema(&entries[i].object, strings)?;}
            if gameplay::rigid_body(name) {rigid_body::check_rigid_body_schema(&entries[i].object,strings)?;}
            if gameplay::water_zone(name) {
                water_zone::check_water_zone_schema(&entries[i].object, strings)?;
            }
            if gameplay::projectile(name) {
                projectile::check_projectile_schema(&entries[i].object, strings)?;
            }
        }
        let before = index.map(|i| entries[i].bytes(template));
        let after = match edit {
            Edit::Remove(_) => {
                entries.remove(index.unwrap());
                None
            }
            Edit::Add(donor) | Edit::Replace(donor) => {
                let entry = prepare(donor, strings, owner.guid, scope, &mut report)?;
                let existing = index
                    .map(|i| requirements(&entries[i], strings))
                    .transpose()?
                    .unwrap_or_default();
                for reference in requirements(&entry, strings)? {
                    if existing.contains(&reference) {
                        report.retained_resources.push(reference);
                    } else {
                        let resolved = resources.resource(&reference)?;
                        report.resources.push((reference, resolved));
                    }
                }
                let bytes = entry.bytes(template);
                if let Some(i) = index {
                    entries[i] = entry;
                } else {
                    entries.push(entry);
                }
                Some(bytes)
            }
        };
        if before != after {
            bounds_change |= bound;
            report.removed_item |= name == "gCItem_PS" && after.is_none();
            report.removed_state_graph |= gameplay::state_graph(name) && after.is_none();
            report.removed_npc |= gameplay::npc(name) && after.is_none();
            report.removed_dialog |= gameplay::dialog(name) && after.is_none();
            report.changes.push(SetChange {
                class_name: name.into(),
                type_id: class_type(name)
                    .ok_or("unregistered property-set class")?
                    .type_id,
                before,
                after,
            });
        }
    }
    if clock_edit {
        let before = before_entries.iter().find(|e| gameplay::clock(e.object.class(strings)));
        report.clock_policy = Some(clock::SavePolicy::new(before, entries, strings, template)?);
    }
    if physics_scene_edit {
        report.physics_scene_policy = Some(physics_scene::SavePolicy::new(&before_entries, entries, strings)?);
    }
    if collider_edit {report.collider_policy=Some(collider::SavePolicy::new(&before_entries,entries,strings,template)?);}
    if rigid_body_edit {report.rigid_body_policy=Some(rigid_body::SavePolicy::new(&before_entries,entries,strings,template)?);}
    let after_names = validate_entries(entries, strings)?;
    if !report.changes.is_empty() {
        let leaf_only = report
            .changes
            .iter()
            .all(|change| gameplay_class(&change.class_name));
        let only = |class: fn(&str) -> bool| report.changes.iter().all(|c| class(&c.class_name));
        let (lock_only, inventory_only) = (only(gameplay::lock), only(gameplay::inventory));
        let state_graph_only = only(gameplay::state_graph);
        let npc_only = only(gameplay::npc);
        let dialog_only = only(gameplay::dialog);
        let damage_only = only(|c| c == "gCDamage_PS");
        let door_only = only(|c| c == "gCDoor_PS");
        let movement_only = only(gameplay::movement);
        let combat_only = only(gameplay::combat);
        let skills_only = only(gameplay::skills);
        let party_only = only(gameplay::party);
        let routine_only = only(gameplay::routine);
        let effect_only = only(gameplay::effect);
        let info_only = only(|c| c == map::INFO_CLASS);
        let map_only = only(|c| c == map::CLASS);
        let projectile_only = only(gameplay::projectile);
        let water_zone_only = only(gameplay::water_zone);
        let clock_only = only(gameplay::clock);
        let physics_scene_only = only(gameplay::physics_scene);
        let collider_only = only(gameplay::collider);
        let rigid_body_only = only(gameplay::rigid_body);
        for name in before_names.keys().chain(after_names.keys()) {
            if !peer(name)
                && !(leaf_only && (gameplay_class(name) || gameplay::retained_peer(name)))
                && !(lock_only && gameplay::lock_peer(name))
                && !(inventory_only && gameplay::inventory_peer(name))
                && !(state_graph_only && gameplay::state_graph_peer(name))
                && !(npc_only && gameplay::npc_peer(name))
                && !(dialog_only && gameplay::dialog_peer(name))
                && !(damage_only && damage_door::DAMAGE_PEERS.contains(&name.as_str()))
                && !(door_only && damage_door::DOOR_PEERS.contains(&name.as_str()))
                && !(movement_only && character_movement::PEERS.contains(&name.as_str()))
                && !(combat_only && combat_system::PEERS.contains(&name.as_str()))
                && !(skills_only && skills::PEERS.contains(&name.as_str()))
                && !(party_only && party::PEERS.contains(&name.as_str()))
                && !(routine_only && script_routine::PEERS.contains(&name.as_str()))
                && !(effect_only && effect::PEERS.contains(&name.as_str()))
                && !(info_only && map::INFO_PEERS.contains(&name.as_str()))
                && !(map_only && map::MAP_PEERS.contains(&name.as_str()))
                && !(projectile_only && projectile::PEERS.contains(&name.as_str()))
                && !(water_zone_only && water_zone::PEERS.contains(&name.as_str()))
                && !(clock_only && clock::PEERS.contains(&name.as_str()))
                && !(physics_scene_only && clock::PEERS.contains(&name.as_str()))
                && !collider_only && !rigid_body_only
            {
                return Err(format!(
                    "{name}: owner gameplay/physics/navigation dependencies are not reviewed"
                ));
            }
        }
        if leaf_only {
            let changed: Vec<_> = report.changes.iter().map(|c| c.class_name.as_str()).collect();
            // Damage includes projectile/system owners without Interaction. Most Doors have
            // no Interaction either. Use their own policy, not unrelated Item/NPC rules.
            if !only(gameplay::damage_door) && !movement_only && !combat_only && !skills_only && !party_only && !routine_only && !effect_only && !info_only && !map_only && !projectile_only && !water_zone_only && !clock_only && !collider_only && !rigid_body_only && !physics_scene_only {
                gameplay::validate_owner(entries, strings, &changed)?;
            }
            if combat_only {
                let index = scope.index.ok_or("CombatSystem edits require a mounted project reference snapshot")?;
                let before = before_entries.iter().find(|e| gameplay::combat(e.object.class(strings)));
                report.combat_policy = Some(combat_system::SavePolicy::new(
                    before, entries, strings, template, index.combat_library()?)?);
            }
            if skills_only {
                let before = before_entries.iter().find(|e| gameplay::skills(e.object.class(strings)));
                report.skills_policy = Some(skills::SavePolicy::new(before, entries, strings, template)?);
            }
            if party_only {
                let before = before_entries.iter().find(|e| gameplay::party(e.object.class(strings)));
                report.party_policy = Some(party::SavePolicy::new(before, entries, strings, template)?);
            }
            if routine_only {
                let before = before_entries.iter().find(|e| gameplay::routine(e.object.class(strings)));
                report.routine_policy = Some(script_routine::SavePolicy::new(before, entries, strings, template)?);
            }
            if effect_only {
                let index = scope.index.ok_or("Effect edits require a mounted project reference snapshot")?;
                let before = before_entries.iter().find(|e| gameplay::effect(e.object.class(strings)));
                report.effect_policy = Some(effect::SavePolicy::new(before, entries, strings, template, index.effect_library()?)?);
            }
            if changed.iter().any(|c| gameplay::map(c)) {
                if !info_only && !map_only {
                    return Err("MapInfo/Map changes cannot be mixed with other set edits".into());
                }
                let class = if info_only { map::INFO_CLASS } else { map::CLASS };
                let index = scope.index.ok_or("MapInfo/Map edits require a mounted project reference snapshot")?;
                let before = before_entries.iter().find(|e| e.object.class(strings) == class);
                report.map_policy = Some(map::SavePolicy::new(class, before, entries, strings, template, index.loc_catalogue()?)?);
            }
            if water_zone_only {
                let index = scope.index.ok_or("gCWaterZone_PS edits require a mounted project reference snapshot")?;
                let before = before_entries.iter().find(|e| gameplay::water_zone(e.object.class(strings)));
                report.water_zone_policy = Some(water_zone::SavePolicy::new(before, entries, strings, template, index)?);
            }
            if changed.iter().any(|c| gameplay::projectile(c)) {
                if !projectile_only {
                    return Err("gCProjectile2_PS changes cannot be mixed with other set edits".into());
                }
                let index = scope.index.ok_or("gCProjectile2_PS edits require a mounted project reference snapshot")?;
                let before = before_entries.iter().find(|e| gameplay::projectile(e.object.class(strings)));
                report.projectile_policy = Some(projectile::SavePolicy::new(before, entries, strings, template, index.effect_library()?)?);
            }
            if changed.iter().any(|c| gameplay::movement(c)) {
                if !movement_only {
                    return Err("CharacterMovement changes cannot be mixed with other set edits".into());
                }
                let before = before_entries.iter().find(|e| gameplay::movement(e.object.class(strings)));
                report.movement_policy = Some(character_movement::SavePolicy::new(before, entries, strings, template)?);
            }
            for class in changed.iter().copied().filter(|c| gameplay::damage_door(c)) {
                let before = before_entries.iter().find(|e| e.object.class(strings) == class);
                report.damage_door_policies.push(damage_door::SavePolicy::new(class, before, entries, strings, template)?);
            }
            if changed.iter().any(|c| gameplay::npc(c)) {
                let before = before_entries.iter().find(|e| gameplay::npc(e.object.class(strings)));
                npc::validate_change(before, entries, strings)?;
            }
            if changed.iter().any(|c| gameplay::dialog(c)) {
                let before = before_entries.iter().find(|e| gameplay::dialog(e.object.class(strings)));
                dialog::validate_change(before, entries, strings)?;
                report.dialog_policy = Some(dialog::SavePolicy::new(before, entries, strings, report.removed_dialog)?);
            }
            if changed.iter().any(|c| gameplay::state_graph(c)) {
                let before = before_entries
                    .iter()
                    .find(|e| gameplay::state_graph(e.object.class(strings)));
                gameplay::validate_state_graph_change(before, entries, strings)?;
            }
            // New peers are allowed only unchanged around non-geometric metadata edits.
            for entry in &before_entries {
                let name = entry.object.class(strings);
                if !requested.contains(name) {
                    if collider_only || rigid_body_only {
                        // Only retained frames: no peer remap, geometry or presence operation.
                        // The reviewed signature and before/after equality are checked by its policy.
                    } else if clock_only || physics_scene_only {
                        clock::validate_retained_peer(entry, strings)?;
                    } else {
                        validate_object(&entry.object, strings)?;
                    }
                    let after = entries
                        .iter()
                        .find(|e| e.object.class(strings) == name)
                        .ok_or("gameplay metadata edit removed a retained peer")?;
                    if entry.bytes(template) != after.bytes(template) {
                        return Err(format!(
                            "{name}: gameplay metadata edit changed a retained peer"
                        ));
                    }
                }
            }
        }
        if bounds_change {
            if before_names.contains_key("gCCollisionCircle_PS")
                || after_names.contains_key("gCCollisionCircle_PS")
            {
                return Err(
                    "bounds change requires project navigation/collision-circle update".into(),
                );
            }
            for entry in before_entries
                .iter()
                .chain(entries.iter())
                .filter(|e| e.object.class(strings) == "eCCollisionShape_PS")
            {
                validate_object(&entry.object, strings)?;
                let ClassData::Raw(raw) = &entry.object.body.as_ref().unwrap().data else {
                    unreachable!()
                };
                let mut reader = Reader::new(raw);
                reader.u16().map_err(|e| e.to_string())?;
                let count = reader.u32().map_err(|e| e.to_string())?;
                if count as usize > reader.remaining() / 3 {
                    return Err("invalid collision shape count".into());
                }
                for _ in 0..count {
                    let shape =
                        PropertyObject::read(&mut reader, strings).map_err(|e| e.to_string())?;
                    // In particular, duplicate adaptation enum/override fields must not let
                    // a first matching value mask a conflicting second value.
                    validate_object(&shape, strings)?;
                }
                if reader.remaining() != 0 {
                    return Err(
                        "legacy collision arrays require a separate structural policy".into(),
                    );
                }
                for shape in
                    crate::collision::shapes(&entry.object, strings).map_err(|e| e.to_string())?
                {
                    if shape.adapt_to_aabb != Some(false) || shape.adapt_mode != Some(0) {
                        return Err(
                            "bounds change with native collider AABB adaptation is unsupported"
                                .into(),
                        );
                    }
                    if shape.outer_box.is_none() || shape.override_entity_aabb.is_none() {
                        return Err("incomplete collision bounds/override metadata".into());
                    }
                }
            }
            for entry in entries.iter() {
                checked_bounds_fields(entry, strings)?;
            }
            let objects: Vec<_> = entries.iter().map(|e| &e.object).collect();
            let mut loader = BoundsResources {
                resources,
                mesh_guards: Vec::new(),
            };
            let mut b = bounds::object_bounds_with_loader(&objects, strings, &mut loader)?;
            b.mesh_guards.extend(loader.mesh_guards);
            match b.coverage {
                bounds::BoundaryCoverage::Incomplete => {
                    return Err("property-set edit needs exact bounds; unresolved contributions".into());
                }
                bounds::BoundaryCoverage::Empty => {
                    if template || scope.index.is_none()
                        || !last_source::is_mesh_removal(edits, &before_names)
                    {
                        return Err(last_source::UNSUPPORTED.into());
                    }
                    report.bounds = Some(b);
                }
                bounds::BoundaryCoverage::OriginOnly => {
                    return Err("property-set edit needs an independently reviewed exact bounds rule for a zero-point-only result".into());
                }
                bounds::BoundaryCoverage::Complete => report.bounds = Some(b),
            }
        }
    }
    report.appended_strings = strings[before_table..].to_vec();
    Ok(report)
}

pub fn plan_layer(
    layer: &Lrent,
    entity: usize,
    edits: &[Edit],
    resources: &mut dyn Resources,
) -> Result<Plan> {
    plan_layer_checked(layer, entity, edits, resources, None)
}

/// Project-scoped external entity references, bound to a complete mounted snapshot.
/// Saving rechecks all mounted baselines and required GUIDs in the final merged transaction.
pub fn plan_layer_in_project(
    layer: &Lrent,
    entity: usize,
    edits: &[Edit],
    resources: &mut dyn Resources,
    references: &crate::references::Index,
    document: &str,
) -> Result<Plan> {
    plan_layer_checked(
        layer,
        entity,
        edits,
        resources,
        Some((references, document, false)),
    )
}

/// Explicitly preserve donor name dependencies as exact name/target GUID/namespace pairs.
/// Names are not rebound to the new owner, including donor-self names. Requires a mounted
/// snapshot for saving; final merged writes may not retarget, rename or duplicate a target.
pub fn plan_layer_with_name_dependencies(
    layer: &Lrent,
    entity: usize,
    edits: &[Edit],
    resources: &mut dyn Resources,
    references: &crate::references::Index,
    document: &str,
) -> Result<Plan> {
    plan_layer_checked(
        layer,
        entity,
        edits,
        resources,
        Some((references, document, true)),
    )
}

fn plan_layer_checked(
    layer: &Lrent,
    entity: usize,
    edits: &[Edit],
    resources: &mut dyn Resources,
    project: Option<(&crate::references::Index, &str, bool)>,
) -> Result<Plan> {
    let collider_edit = collider_request(edits, false, project.is_some())?;
    let rigid_body_edit=rigid_body_request(edits,project.is_some())?;
    let frozen_physics=collider_edit||rigid_body_edit;
    let context = layer.context().ok_or("layer has no dynamic context")?;
    context.checked_subtree(entity)?;
    let owner = context.entities[entity].id;
    // The strict collider schema contains only enums/bools and frozen nested shape wire,
    // with no entity/template GUID fields to rebind. Keep the mounted source/creator guards,
    // but avoid rebuilding world-wide GUID sets for every flag-only replacement. All
    // other requests involving collider refuse before donor reference resolution.
    let mut known: BTreeSet<_> = context.entities.iter().map(|e| e.id.guid).collect();
    if known.len() != context.entities.len() {
        return Err("duplicate entity GUIDs in layer".into());
    }
    if let Some((references, document, _)) = project {
        references.verify_layer(document, layer)?;
        for &guid in &known {
            references.require(crate::references::Key {
                namespace: crate::references::Namespace::Entity,
                guid,
            })?;
        }
        if !frozen_physics {
            known = references.unique_entity_guids().collect();
        }
    }
    let templates: Option<BTreeSet<_>> =
        project.filter(|_| !frozen_physics)
            .map(|(references, _, _)| references.unique_template_guids().collect());
    let mut after = layer.clone();
    let mut entries = layer_entries(&context.entities[entity].property_sets);
    let mut report = edit_entries(
        &mut entries,
        &mut after.archive.strings,
        owner,
        &DependencyScope {
            known: &known,
            templates: templates.as_ref(),
            names: project.and_then(|(i, _, allow)| allow.then_some(i)),
            index: project.map(|(i, _, _)| i),
        },
        edits,
        false,
        resources,
    )?;
    if report.changes.iter().any(|c| gameplay::npc(&c.class_name)) && project.is_none() {
        return Err("gCNPC_PS edits require a project reference snapshot".into());
    }
    if report.changes.iter().any(|c| gameplay::dialog(&c.class_name)) && project.is_none() {
        return Err("gCDialog_PS edits require a project reference snapshot".into());
    }
    if !report.damage_door_policies.is_empty() && project.is_none() {
        return Err("Damage/Door edits require a project reference snapshot".into());
    }
    if report.movement_policy.is_some() && project.is_none() {
        return Err("CharacterMovement edits require a project reference snapshot".into());
    }
    if report.skills_policy.is_some() && project.is_none() {
        return Err("Skills edits require a project reference snapshot".into());
    }
    if report.party_policy.is_some() && project.is_none() {
        return Err("Party edits require a project reference snapshot".into());
    }
    if report.routine_policy.is_some() && project.is_none() {
        return Err("ScriptRoutine edits require a project reference snapshot".into());
    }
    if report.removed_item && project.is_none() {
        return Err("gCItem_PS removal requires a project reference snapshot".into());
    }
    if report.removed_state_graph {
        if project.is_none() {
            return Err("gCStateGraph_PS removal requires a project reference snapshot".into());
        }
        let name = &after.archive.strings[context.entities[entity].name.0 as usize];
        gameplay::validate_state_graph_removal(name)?;
    }
    let mut changed = context.entities[entity].clone();
    changed.property_sets = entries
        .into_iter()
        .map(|e| EntityPropertySet {
            unknown: e.version,
            object: e.object,
            magic: e.magic,
        })
        .collect();
    // All 343 mounted layer Lock owners are explicitly save-relevant too (GetSaveGameRelevance 1);
    // Inventory (relevance 2) additions take the same envelope as Item.
    if let Some(class) = report.added_saved() {
        if changed.save_game_relevant != Some(1) {
            return Err(format!(
                "{class} needs an explicitly save-relevant owner entity"
            ));
        }
    }
    if report.added_item() || report.added("gCNPC_PS") {
        // All 2452 mounted layer Item owners are explicitly save-relevant with geometry flag 1.
        // Removal keeps both: flag 1 without an offline-policy class is common in stock data,
        // and authored save relevance is never cleared (notes/gameplay-base-review.md).
        if changed.unknown_b3 > 1 {
            return Err("noncanonical entity geometry flag".into());
        }
        changed.unknown_b3 = 1;
    }
    if let Some(b) = &mut report.bounds {
        if changed.unknown_b3 > 1 {
            return Err("noncanonical entity geometry flag".into());
        }
        changed.unknown_b3 = crate::spawn::geometry_flag(
            changed
                .property_sets
                .iter()
                .map(|e| e.object.class(after.strings())),
        );
        let world_node = if matches!(b.coverage, bounds::BoundaryCoverage::Empty) {
            Some(last_source::prepare(context, entity, layer.strings(), b)?)
        } else {
            None
        };
        let context = after.context_mut().unwrap();
        let aggregate =
            context.replace_entity_bounds(entity, changed, b.local_box, world_node)?;
        report.conservative_aggregate_bounds = aggregate.retains_extra_extent;
        report.covered_aggregate_bounds = aggregate.covers_extra_extent;
    } else {
        after.context_mut().unwrap().entities[entity] = changed;
    }
    let before = layer.write();
    let bytes = after.write();
    if Lrent::read(&bytes).map_err(|e| e.to_string())?.write() != bytes {
        return Err("property-set layer round trip differs".into());
    }
    let reference_guard = project
        .map(|(index, _, _)| semantic_guard(index, &report, owner.guid, false))
        .transpose()?;
    Ok(Plan {
        kind: Kind::Layer,
        before,
        after: bytes,
        report,
        reference_guard,
        reference_document: project.map(|(_, path, _)| path.to_owned()),
    })
}

fn semantic_guard(
    index: &crate::references::Index,
    report: &Report,
    owner: [u8; 16],
    template: bool,
) -> Result<crate::references::SaveGuard> {
    use crate::references::{Key, Namespace};
    let mut guard = index.save_guard_with_templates(
        &report.validated_entity_references,
        &report.validated_template_references,
        &report.validated_name_references,
    )?;
    guard.require_classes(
        index,
        report.required_item_templates.iter().map(|&guid| {
            (
                Key {
                    namespace: Namespace::Template,
                    guid,
                },
                "gCItem_PS".to_owned(),
            )
        }),
    )?;
    guard.require_classes(
        index,
        report.required_state_graph_targets.iter().map(|&guid| {
            (
                Key {
                    namespace: Namespace::Entity,
                    guid,
                },
                "gCStateGraph_PS".to_owned(),
            )
        }),
    )?;
    let owner_key = Key {
        namespace: if template { Namespace::Template } else { Namespace::Entity },
        guid: owner,
    };
    if report.bounds.as_ref().is_some_and(|b| matches!(b.coverage, bounds::BoundaryCoverage::Empty)) {
        guard.require_last_source_removal(index, owner_key)?;
    }
    if let Some(policy) = &report.movement_policy {
        guard.require_movement_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.combat_policy {
        guard.require_combat_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.skills_policy {
        guard.require_skills_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.party_policy {
        guard.require_party_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.routine_policy {
        guard.require_routine_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.effect_policy {
        guard.require_effect_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.map_policy {
        guard.require_map_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.clock_policy {
        guard.require_clock_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.navigation_policy {
        guard.require_navigation_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.physics_scene_policy {
        guard.require_physics_scene_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy)=&report.collider_policy {guard.require_collider_policy(index,owner_key,policy.clone())?;}
    if let Some(policy)=&report.rigid_body_policy {guard.require_rigid_body_policy(index,owner_key,policy.clone())?;}
    if let Some(policy) = &report.water_zone_policy {
        guard.require_water_zone_policy(index, owner_key, policy.clone())?;
    }
    if let Some(policy) = &report.projectile_policy {
        guard.require_projectile_policy(index, owner_key, policy.clone())?;
    }
    for policy in &report.damage_door_policies {
        if policy.neutral_owner {
            index.require_metadata_hierarchy(owner_key)?;
            guard.require_unnamed(index, owner_key)?;
            guard.require_isolated(index, owner_key)?;
        }
        guard.require_damage_door_policy(index, owner_key, policy.clone())?;
    }
    if report.changes.iter().any(|c| gameplay::dialog(&c.class_name)) {
        let added = report.added("gCDialog_PS");
        if added || report.removed_dialog {
            guard.require_absent_classes(index, owner_key, dialog::CHARACTER_PEERS)?;
            guard.require_unnamed(index, owner_key)?;
        }
        guard.require_dialog_policy(index, owner_key,
            report.dialog_policy.clone().ok_or("missing Dialog save policy")?)?;
    }
    if report.changes.iter().any(|c| gameplay::npc(&c.class_name)) {
        if !report.removed_npc {
            guard.require_classes(index, ["gCInventory_PS", "gCInteraction_PS"].into_iter()
                .map(|c| (owner_key, c.to_owned())))?;
        }
        if report.added("gCNPC_PS") || report.removed_npc {
            guard.require_absent_classes(index, owner_key, npc::CHARACTER_PEERS)?;
        }
        if report.removed_npc {
            guard.require_unnamed(index, owner_key)?;
        }
    }
    if report.removed_item || report.removed_state_graph || report.removed_npc || report.removed_dialog {
        let namespace = if template {
            Namespace::Template
        } else {
            Namespace::Entity
        };
        guard.require_isolated(
            index,
            Key {
                namespace,
                guid: owner,
            },
        )?;
    }
    Ok(guard)
}

pub fn plan_template(
    template: &Tple,
    edits: &[Edit],
    resources: &mut dyn Resources,
) -> Result<Plan> {
    plan_template_checked(template, edits, resources, None)
}

/// Preserve exact donor name targets, with the same policy as the layer counterpart.
pub fn plan_template_with_name_dependencies(
    template: &Tple,
    edits: &[Edit],
    resources: &mut dyn Resources,
    references: &crate::references::Index,
    document: &str,
) -> Result<Plan> {
    plan_template_checked(template, edits, resources, Some((references, document)))
}

/// Plan a mounted template edit as one document write. Use `Donor::set_property` with
/// `Edit::Replace` for a typed value edit. A rename changes the registered entity name in place.
/// The full project snapshot binds the source, dependencies and final transaction.
pub fn plan_template_edit(
    vfs: &mut GameVfs,
    references: &crate::references::Index,
    document: &str,
    new_name: Option<&str>,
    edits: &[Edit],
    out: Option<&Path>,
) -> document::Result<document::Plan> {
    references.verify_registry_scope(vfs)?;
    let entry = vfs.find("data/common/templates", document)?.clone();
    let before = vfs.read(&entry)?;
    let original = Tple::read(&before)?;
    let owner = original.template().ok_or("edit requires an ordinary template")?;
    let mut plan = if edits.is_empty() {
        Plan {
            kind: Kind::Template,
            before: before.clone(),
            after: before.clone(),
            report: Report::default(),
            reference_guard: Some(references.save_guard(&BTreeSet::new())?),
            reference_document: Some(entry.path.clone()),
        }
    } else {
        plan_template_with_name_dependencies(&original, edits, vfs, references, &entry.path)?
    };
    let mut renamed = None;
    if let Some(name) = new_name {
        let mut after = Tple::read(plan.after_bytes())?;
        if after.set_entity_name(name)? {
            renamed = Some(name);
            plan.after = after.write();
        }
    }
    if plan.after == before {
        return Err("template edit makes no changes".into());
    }
    plan.reference_guard.as_mut().ok_or("missing mounted template reference guard")?
        .require_template_edit(references, &entry.path, owner.id.guid, renamed)?;
    let target = document::Target::mounted(vfs, &entry, &before)?;
    let save = plan.save_plan(&target, out)?;
    if save.is_installed() && save.files()[0].path != document::resolve_path(&entry.loose)? {
        return Err("template edit must use its mounted destination or standalone staging".into());
    }
    Ok(save)
}

fn plan_template_checked(
    template: &Tple,
    edits: &[Edit],
    resources: &mut dyn Resources,
    project: Option<(&crate::references::Index, &str)>,
) -> Result<Plan> {
    collider_request(edits, true, project.is_some())?;
    let rigid_body_edit=rigid_body_request(edits,project.is_some())?;
    let entity = template
        .template()
        .ok_or("property-set edits require an ordinary two-entity template")?;
    let mut known: BTreeSet<_> = template.entities.iter().map(|e| e.id.guid).collect();
    if known.len() != template.entities.len() {
        return Err("duplicate template entity GUIDs".into());
    }
    if let Some((references, document)) = project {
        references.verify_template(document, template)?;
        for &guid in &known {
            references.require(crate::references::Key {
                namespace: crate::references::Namespace::Template,
                guid,
            })?;
        }
        if !rigid_body_edit {known.extend(references.unique_entity_guids());}
    }
    let templates: Option<BTreeSet<_>> =
        project.filter(|_| !rigid_body_edit).map(|(references, _)| references.unique_template_guids().collect());
    let mut after = template.clone();
    let mut entries = template_entries(&entity.sets);
    let report = edit_entries(
        &mut entries,
        &mut after.archive.strings,
        entity.id,
        &DependencyScope {
            known: &known,
            templates: templates.as_ref(),
            names: project.map(|(i, _)| i),
            index: project.map(|(i, _)| i),
        },
        edits,
        true,
        resources,
    )?;
    if report.changes.iter().any(|c| gameplay::npc(&c.class_name)) && project.is_none() {
        return Err("gCNPC_PS edits require a project reference snapshot".into());
    }
    if report.changes.iter().any(|c| gameplay::dialog(&c.class_name)) && project.is_none() {
        return Err("gCDialog_PS edits require a project reference snapshot".into());
    }
    if !report.damage_door_policies.is_empty() && project.is_none() {
        return Err("Damage/Door edits require a project reference snapshot".into());
    }
    if report.movement_policy.is_some() && project.is_none() {
        return Err("CharacterMovement edits require a project reference snapshot".into());
    }
    if report.skills_policy.is_some() && project.is_none() {
        return Err("Skills edits require a project reference snapshot".into());
    }
    if report.party_policy.is_some() && project.is_none() {
        return Err("Party edits require a project reference snapshot".into());
    }
    if report.routine_policy.is_some() && project.is_none() {
        return Err("ScriptRoutine edits require a project reference snapshot".into());
    }
    if report.removed_item && project.is_none() {
        return Err("gCItem_PS removal requires a project reference snapshot".into());
    }
    if report.removed_state_graph {
        if project.is_none() {
            return Err("gCStateGraph_PS removal requires a project reference snapshot".into());
        }
        gameplay::validate_state_graph_removal(&after.archive.strings[entity.name.0 as usize])?;
    }
    // Template flags stay as authored; adding Item/Lock/Inventory needs the envelope every Item,
    // all 11 Lock and all 454 Inventory templates have.
    let flags = &entity.flags;
    if let Some(class) = report.added_saved() {
        if !(flags.len() >= 8 && flags[1] == 1 && flags[3] == 1 && flags[4] == 1) {
            return Err(format!(
                "{class}: template flags outside the reviewed Item envelope"
            ));
        }
    }
    after.entities[1].sets = entries
        .into_iter()
        .map(|e| TemplateSet {
            id: e.version,
            class: e.class.unwrap_or(e.object.body.as_ref().unwrap().class),
            object: e.object,
            magic: e.magic,
        })
        .collect();
    let before = template.write();
    let bytes = after.write();
    if Tple::read(&bytes).map_err(|e| e.to_string())?.write() != bytes {
        return Err("property-set template round trip differs".into());
    }
    let reference_guard = project
        .map(|(index, _)| semantic_guard(index, &report, entity.id.guid, true))
        .transpose()?;
    Ok(Plan {
        kind: Kind::Template,
        before,
        after: bytes,
        report,
        reference_guard,
        reference_document: project.map(|(_, path)| path.to_owned()),
    })
}
