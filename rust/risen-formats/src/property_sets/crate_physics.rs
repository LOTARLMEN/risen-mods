//! Paired conversion for the reviewed Testlevel_Plane crate fixture.
use super::{collider, rigid_body};
use crate::{
    archive::Archive,
    bin_io::{Reader, Writer},
    document::{self, FileChange, Plan, Result, SaveReport, Target},
    lrent::{Creator, EntityPropertySet, Lrent},
    props::{ClassData, PropertyObject},
    references::{Index, Key, Namespace, Resolution},
    registry::{self, SelectedLayer},
    strs::StrWalk,
    tple::{TemplateSet, Tple},
    vfs::{GameVfs, Source, VfsEntry},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const MESHES: &str = "data/common/meshes";
const LAYER: &str = "data/common/projects/testlevel_plane/_intern/testlevel_plane_intern_01.lrent";
const STOCK_LAYER: &str = "2cfadf1cbb2116124f1fd44e9aa026cc73e6c7a48affeeeb79787b3ed75cebd2";
const WORLD: &str = "data/common/projects/testlevel_plane/testlevel_plane.wrl";
const SECTOR: &str = "data/common/projects/testlevel_plane/_intern/testlevel_plane_intern_01.sec";
const OWNER: usize = 3;
const STOCK: &str = "data/common/templates/objects/_architecture/Obj_Dec_Crate_01.tple";
const DONOR: &str = "data/common/templates/items/weapons_swords/It_1H_Club.tple";
const MESH: &str = "data/common/meshes/objects_misc_01/Obj_Dec_Crate_01._xmsh";
const DEDICATED: &str =
    "data/common/templates/objects/_architecture/RisenMods_Diag_PhysicsCrate.tple";
const NAME: &str = "RisenMods_Diag_PhysicsCrate";
const DEPENDENCIES: [(&str, &str, &str); 3] = [
    (
        TEMPLATES,
        STOCK,
        "8ee6de05b07fc5bc575695915c16e0b71057a1d35924815b414c84fae78ff773",
    ),
    (
        TEMPLATES,
        DONOR,
        "cd6956bf96405e6d3225302514e981de39a7971be20b8185ea0d1dc9cbde2437",
    ),
    (
        MESHES,
        MESH,
        "a7f85729136e6c7179fba0be067ea0fbad32364d5c056b1d2ea748059de1da6f",
    ),
];

/// One transaction for the placement and its dedicated creator template.
pub struct CratePhysicsPlan {
    documents: Plan,
    root: PathBuf,
    mountlist: Vec<u8>,
    references: Index,
    registry: registry::Index,
}

impl CratePhysicsPlan {
    pub fn files(&self) -> &[FileChange] {
        self.documents.files()
    }

    /// Reopen the mounted scope before creating a backup or writing either file.
    pub fn apply(self) -> Result<SaveReport> {
        let fresh = GameVfs::open(&self.root)?;
        if check_mount(&fresh)? != self.mountlist || fresh.root != self.root {
            return Err("crate conversion mount changed".into());
        }
        let [layer, creator] = self.files() else {
            return Err("crate conversion requires exactly two document changes".into());
        };
        if installed_entry(&fresh, PROJECTS, LAYER)?.loose != layer.path
            || creator_destination(&fresh)? != creator.path
        {
            return Err("crate conversion destinations changed".into());
        }
        let current_creator = creator_input(&fresh, &creator.path, creator.before.is_some())?;
        if current_creator != creator.before {
            return Err("mounted crate creator changed before apply".into());
        }
        read_dependencies(&fresh)?;
        self.registry.verify_vfs(&fresh)?;
        self.references.verify_vfs(&fresh)?;
        self.documents.apply()
    }
}

/// Convert the first crate of the reviewed mounted Testlevel_Plane fixture.
pub fn plan_conversion(vfs: &GameVfs) -> Result<CratePhysicsPlan> {
    plan(vfs, None)
}

/// Reverse the conversion using the exact original layer from the forward backup.
pub fn plan_reversal(vfs: &GameVfs, original_layer: &[u8]) -> Result<CratePhysicsPlan> {
    plan(vfs, Some(original_layer))
}

fn plan(vfs: &GameVfs, original: Option<&[u8]>) -> Result<CratePhysicsPlan> {
    let mountlist = check_mount(vfs)?;
    let layer_entry = installed_entry(vfs, PROJECTS, LAYER)?;
    let current = vfs.read(layer_entry)?;
    let original_layer = original.unwrap_or(&current);
    check_digest(original_layer, STOCK_LAYER, LAYER)?;
    let [stock, donor, _mesh] = read_dependencies(vfs)?;
    let stock = Tple::read(&stock)?;
    let donor = Tple::read(&donor)?;
    let body = donor
        .template()
        .ok_or("missing crate body donor")?
        .sets
        .iter()
        .find(|set| set.object.class(donor.strings()) == rigid_body::CLASS)
        .ok_or("missing crate body donor set")?;

    let destination = creator_destination(vfs)?;
    let filename = format!("{NAME}.tple");
    let existing = creator_input(vfs, &destination, original.is_some())?;
    let mut creator = stock.copy_named(NAME)?;
    if let Some(bytes) = &existing {
        let installed = Tple::read(bytes)?;
        installed
            .template()
            .ok_or("crate creator is no longer a direct template")?;
        for (generated, installed) in creator.entities.iter_mut().zip(installed.entities) {
            generated.id.guid = installed.id.guid;
        }
    }
    let stock_creator = stock.template().ok_or("missing stock crate creator")?;
    let set = add_body(body, donor.strings(), &mut creator.archive)?;
    let class = set.object.body.as_ref().ok_or("empty crate body")?.class;
    let node = &mut creator.entities[1];
    convert_collider(
        node.sets.iter_mut().map(|set| &mut set.object),
        &creator.archive.strings,
    )?;
    node.sets.push(TemplateSet {
        id: set.unknown,
        class,
        magic: set.magic,
        object: set.object,
    });
    node.data_changed = stock_creator
        .data_changed
        .checked_add(10_000_000)
        .ok_or("crate creator date overflow")?;
    let creator_id = node.id;
    let creator_date = node.data_changed;
    let creator_bytes = creator.write();

    let mut layer = Lrent::read(original_layer)?;
    let owner = layer
        .entities()
        .get(OWNER)
        .ok_or("missing reviewed crate placement")?;
    let owner_id = Key {
        namespace: Namespace::Entity,
        guid: owner.id.guid,
    };
    if !matches!(&owner.creator, Creator::Proxy(proxy) if proxy.id == Some(stock_creator.id))
        || owner.data_changed != stock_creator.data_changed
    {
        return Err("stock crate creator binding changed".into());
    }
    let set = add_body(body, donor.strings(), &mut layer.archive)?;
    let strings = layer.strings().to_vec();
    let owner = &mut layer
        .context_mut()
        .ok_or("missing crate layer context")?
        .entities[OWNER];
    convert_collider(
        owner.property_sets.iter_mut().map(|set| &mut set.object),
        &strings,
    )?;
    owner.property_sets.push(set);
    let Creator::Proxy(proxy) = &mut owner.creator else {
        return Err("missing crate creator proxy".into());
    };
    proxy.id = Some(creator_id);
    owner.data_changed = creator_date;
    let converted = layer.write();

    let (after_layer, after_creator) = if let Some(existing) = &existing {
        if *existing != creator_bytes || current != converted {
            return Err("mounted crate pair differs from the reviewed conversion".into());
        }
        (original_layer.to_vec(), None)
    } else {
        (converted, Some(creator_bytes))
    };
    let registry = registry::Index::from_vfs(vfs)?;
    if SelectedLayer::find(&registry, LAYER)?.world != WORLD
        || !registry.world_view(WORLD)?.sectors.iter().any(|sector| {
            matches!(&sector.sector, registry::Resolution::Unique(path) if path == SECTOR)
                && sector.selected_by_world
                && sector.listed_value
                && sector.sector_enabled == Some(1)
                && sector.sector_startup_enabled == Some(true)
        })
    {
        return Err("crate layer requires its enabled Testlevel_Plane sector at startup".into());
    }
    let references = Index::from_vfs(vfs, PROJECTS)?;
    let stock_key = Key {
        namespace: Namespace::Template,
        guid: stock_creator.id.guid,
    };
    if references.require(owner_id)?.document != LAYER
        || references.require(stock_key)?.document != STOCK.to_ascii_lowercase()
    {
        return Err("crate placement or stock creator is ambiguous".into());
    }
    let dedicated_keys: BTreeSet<_> = creator
        .entities
        .iter()
        .map(|node| Key {
            namespace: Namespace::Template,
            guid: node.id.guid,
        })
        .collect();
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator_id.guid,
    };
    let mut changes = BTreeMap::from([(LAYER.to_owned(), after_layer.clone())]);
    let mut deleted = BTreeSet::new();
    let creator_document = DEDICATED.to_ascii_lowercase();
    let names = [NAME, &filename];
    if let Some(bytes) = &after_creator {
        if dedicated_keys.len() != 2
            || dedicated_keys.iter().any(|key| {
                !matches!(
                    references.resolve(Key {
                        namespace: Namespace::Entity,
                        ..*key
                    }),
                    Resolution::Missing
                ) || references.incoming(*key).next().is_some()
                    || references
                        .gaps()
                        .iter()
                        .any(|gap| gap.possible_guid == Some(key.guid))
            })
            || references.nodes().any(|node| {
                names
                    .iter()
                    .any(|name| node.name.eq_ignore_ascii_case(name))
            })
            || references.name_references().iter().any(|edge| {
                names
                    .iter()
                    .any(|name| edge.name.eq_ignore_ascii_case(name))
            })
        {
            return Err("dedicated crate creator identity is already in use".into());
        }
        changes.insert(creator_document.clone(), bytes.clone());
    } else {
        deleted.insert(creator_document.clone());
    }
    let final_graph = references.with_document_edits(&changes, &deleted)?;
    if original.is_some() {
        references
            .assess_deleted(&dedicated_keys, &final_graph)
            .require_clear_guid_graph()?;
    } else {
        let mut incoming = final_graph.incoming(creator_key);
        if final_graph.require(creator_key)?.document != creator_document
            || !incoming.next().is_some_and(|edge| {
                edge.source.document == LAYER
                    && edge.source.entity == Some(OWNER)
                    && edge.source.field == format!("entities[{OWNER}]/creator")
            })
            || incoming.next().is_some()
        {
            return Err("dedicated crate creator must bind only to the converted placement".into());
        }
    }

    let mut documents = Target::mounted(vfs, layer_entry, &current)?.plan(after_layer, None)?;
    let creator_plan = match after_creator {
        Some(bytes) => Plan::write(&vfs.root, &destination, None, bytes, true)?,
        None => Plan::remove_override(&vfs.root, &destination)?,
    };
    if creator_plan.files()[0].before != existing {
        return Err("crate creator changed during planning".into());
    }
    documents.merge(creator_plan)?;
    Ok(CratePhysicsPlan {
        documents,
        root: vfs.root.clone(),
        mountlist,
        references,
        registry,
    })
}

fn check_mount(vfs: &GameVfs) -> Result<Vec<u8>> {
    if vfs.no_physical
        || vfs.mountlist != document::resolve_path(&vfs.root.join("bin/mountlist_packed.ini"))?
    {
        return Err("crate conversion requires the standard mountlist and loose overrides".into());
    }
    Ok(fs::read(&vfs.mountlist)?)
}

fn installed_entry<'a>(vfs: &'a GameVfs, scope: &str, path: &str) -> Result<&'a VfsEntry> {
    let entry = vfs.find(scope, path)?;
    if !matches!(&entry.source, Source::Loose(source) if *source == entry.loose)
        || vfs.loose_destinations(&entry.path)? != [entry.loose.clone()]
        || document::resolve_path(&vfs.root.join(&entry.path))? != entry.loose
    {
        return Err(format!("{path}: a unique mounted loose document is required").into());
    }
    Ok(entry)
}

fn creator_destination(vfs: &GameVfs) -> Result<PathBuf> {
    let alternatives = vfs.loose_destinations(DEDICATED)?;
    let [path] = alternatives.as_slice() else {
        return Err("expected one mounted crate creator destination".into());
    };
    let destination = document::resolve_path(path)?;
    if destination != document::resolve_path(&vfs.root.join(DEDICATED))?
        || !destination.starts_with(vfs.root.join(TEMPLATES))
    {
        return Err("crate creator requires its standard game template destination".into());
    }
    Ok(destination)
}

fn creator_input(vfs: &GameVfs, destination: &Path, reverse: bool) -> Result<Option<Vec<u8>>> {
    // Basename lookup also rejects a template of the same name in another folder.
    let matches = vfs.find_candidates(TEMPLATES, &format!("{NAME}.tple"))?;
    match (reverse, matches.as_slice()) {
        (false, []) => Ok(None),
        (true, [entry])
            if entry.path.eq_ignore_ascii_case(DEDICATED)
                && matches!(&entry.source, Source::Loose(path) if path == destination)
                && vfs.revealed(entry).is_none() =>
        {
            Ok(Some(vfs.read(entry)?))
        }
        _ => Err("crate creator basename conflict, changed override or packed fallback".into()),
    }
}

fn check_digest(bytes: &[u8], expected: &str, path: &str) -> Result<()> {
    if format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(format!("{path}: reviewed crate conversion input changed").into());
    }
    Ok(())
}

fn read_dependencies(vfs: &GameVfs) -> Result<[Vec<u8>; 3]> {
    let mut inputs = std::array::from_fn(|_| Vec::new());
    for (input, (scope, path, digest)) in inputs.iter_mut().zip(DEPENDENCIES) {
        *input = vfs.read(vfs.find(scope, path)?)?;
        check_digest(input, digest, path)?;
    }
    Ok(inputs)
}

fn add_body(
    source: &TemplateSet,
    strings: &[String],
    target: &mut Archive,
) -> Result<EntityPropertySet> {
    rigid_body::check_rigid_body_schema(&source.object, strings)?;
    let mut object = source.object.clone();
    // The pinned donor and target fixture have small, valid string tables.
    let mut remap =
        |index: &mut crate::archive::StrRef| *index = target.intern(&strings[index.0 as usize]);
    let mut walk = StrWalk::new(strings, &mut remap);
    walk.object(&mut object);
    if !walk.unknown.is_empty() {
        return Err("unmapped string references in crate body donor".into());
    }
    let properties = &mut object
        .body
        .as_mut()
        .ok_or("missing crate body data")?
        .props
        .list;
    for (name, value) in [
        ("TotalMass", 25f32.to_le_bytes()),
        ("BodyFlag", 126u32.to_le_bytes()),
    ] {
        let value_bytes = &mut properties
            .iter_mut()
            .find(|property| target.str(property.name) == name)
            .ok_or("missing crate body property")?
            .value;
        let offset = value_bytes
            .len()
            .checked_sub(value.len())
            .ok_or("invalid crate body property")?;
        value_bytes[offset..].copy_from_slice(&value);
    }
    rigid_body::check_rigid_body_schema(&object, &target.strings)?;
    Ok(EntityPropertySet {
        unknown: source.id,
        object,
        magic: source.magic,
    })
}

fn convert_collider<'a>(
    mut sets: impl Iterator<Item = &'a mut PropertyObject>,
    strings: &[String],
) -> Result<()> {
    let object = sets
        .find(|set| set.class(strings) == collider::CLASS)
        .ok_or("missing crate collider")?;
    collider::check_collider_schema(object, strings)?;
    set_dynamic_group(object, strings)?;
    let ClassData::Raw(raw) = &mut object
        .body
        .as_mut()
        .ok_or("missing crate collider data")?
        .data
    else {
        return Err("missing raw crate collider frame".into());
    };
    let mut reader = Reader::new(raw);
    let version = reader.u16()?;
    if reader.u32()? != 1 {
        return Err("expected one stock crate shape".into());
    }
    let start = reader.pos();
    let mut shape = PropertyObject::read(&mut reader, strings)?;
    if reader.remaining() != 0 {
        return Err("unexpected trailing data in stock crate collider".into());
    }
    set_dynamic_group(&mut shape, strings)?;
    let mut writer = Writer::default();
    writer.u16(version);
    writer.u32(2);
    writer.bytes(&raw[start..]);
    shape.write(&mut writer);
    *raw = writer.buf;
    collider::check_collider_schema(object, strings)?;
    Ok(())
}

fn set_dynamic_group(object: &mut PropertyObject, strings: &[String]) -> Result<()> {
    let group = &mut object
        .body
        .as_mut()
        .ok_or("missing crate group owner")?
        .props
        .list
        .iter_mut()
        .find(|field| strings[field.name.0 as usize] == "Group")
        .ok_or("missing crate collision group")?
        .value;
    let [_, _, value @ ..] = group.as_mut_slice() else {
        return Err("missing crate collision group wrapper".into());
    };
    if value != 1u32.to_le_bytes() {
        return Err("expected the stock Static crate group".into());
    }
    value.copy_from_slice(&2u32.to_le_bytes());
    Ok(())
}
