//! Verify a paired crate conversion in a new scratch installation.
use super::{
    COLLIDER, CRATE, DEDICATED_NAME, DONOR, LAYER, apply_shape_filters, make_body, make_creator,
    set_group,
};
use risen_formats::{
    bin_io::Writer,
    bounds, collision, document,
    document::{Plan, Target},
    lrent::{Creator, EntityPropertySet, Lrent},
    project::restore_documents,
    property_sets::{collider as collider_schema, crate_physics, rigid_body},
    references::{Builder, Index, Key, Namespace, Resolution},
    tple::Tple,
    vfs::GameVfs,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Snapshot = BTreeMap<PathBuf, Option<Vec<u8>>>;
const CRATE_AT: usize = 3;
const MESH: &str = "data/common/meshes/Objects_Misc_01/Obj_Dec_Crate_01._xmsh";
const MOUNT: &str = "bin/mountlist_packed.ini";
const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const MOUNT_TEXT: &str = "[Root]\nRootPath=..\nNoPacked=true\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/common/meshes\n";
const BORROWER: &str = "data/common/projects/Testlevel_Plane/_Intern/ConversionBorrower.lrent";
const ALIAS: &str = "data/common/templates/Objects/_Architecture/ConversionBorrower.tple";

struct Fixture {
    root: PathBuf,
    dedicated_path: String,
    original: Vec<u8>,
    converted: Vec<u8>,
    dedicated: Vec<u8>,
    dependencies: [(&'static str, Vec<u8>); 4],
    owner: Key,
    template_keys: BTreeSet<Key>,
}

struct CheckedPlan {
    root: PathBuf,
    inputs: Snapshot,
    documents: Plan,
}

impl CheckedPlan {
    fn apply(self) -> Result<PathBuf> {
        if snapshot(&self.root)? != self.inputs {
            return Err("scratch inputs changed before apply".into());
        }
        let report = self.documents.apply()?;
        assert_eq!(report.files.len(), 2);
        Ok(report.backup.ok_or("missing paired backup")?)
    }
}

fn snapshot(root: &Path) -> Result<Snapshot> {
    fn collect(root: &Path, directory: &Path, files: &mut Snapshot) -> Result<()> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let relative = path.strip_prefix(root)?.to_path_buf();
            let kind = entry.file_type()?;
            if kind.is_dir() {
                files.insert(relative, None);
                collect(root, &path, files)?;
            } else if kind.is_file() {
                files.insert(relative, Some(fs::read(path)?));
            } else {
                return Err("unexpected scratch entry".into());
            }
        }
        Ok(())
    }
    let mut files = Snapshot::new();
    collect(root, root, &mut files)?;
    Ok(files)
}

fn copy_input(game: &GameVfs, scope: &str, path: &str, root: &Path) -> Result<Vec<u8>> {
    let bytes = game.read(game.find(scope, path)?)?;
    let destination = root.join(path);
    fs::create_dir_all(destination.parent().ok_or("missing scratch parent")?)?;
    fs::write(destination, &bytes)?;
    Ok(bytes)
}

fn new_fixture(game: &Path, stage: &Path, root: &Path) -> Result<Fixture> {
    let game = GameVfs::open(game)?;
    fs::create_dir(root)?;
    let root = root.canonicalize()?;
    fs::create_dir(root.join("bin"))?;
    fs::write(root.join(MOUNT), MOUNT_TEXT)?;
    let stock_bytes = copy_input(&game, TEMPLATES, CRATE, &root)?;
    let donor_bytes = copy_input(&game, TEMPLATES, DONOR, &root)?;
    let mesh = copy_input(&game, "data/common/meshes", MESH, &root)?;
    let stock = Tple::read(&stock_bytes)?;
    let donor = Tple::read(&donor_bytes)?;

    let original = fs::read(stage.join("stock-crates.lrent"))?;
    let mut layer = Lrent::read(&original)?;
    assert_eq!(layer.write(), original);
    let base = layer
        .entities()
        .get(CRATE_AT)
        .ok_or("missing scratch crate")?
        .clone();
    let stock_entity = stock.template().ok_or("missing stock creator")?;
    let Creator::Proxy(proxy) = &base.creator else {
        return Err("missing stock creator proxy".into());
    };
    let context = layer.context().ok_or("missing scratch layer context")?;
    if proxy.id != Some(stock_entity.id)
        || base.data_changed != stock_entity.data_changed
        || layer.archive.str(base.name) != "Obj_Dec_Crate_01"
        || context.parent(CRATE_AT) != Some(0)
        || context.subtree(CRATE_AT).len() != 1
        || base.property_sets.len() != 4
    {
        return Err("unexpected stock placement".into());
    }
    let source_strings = donor.strings();
    let source = donor
        .template()
        .ok_or("missing body donor")?
        .sets
        .iter()
        .find(|set| set.object.class(source_strings) == rigid_body::CLASS)
        .ok_or("missing donor body")?;
    let dedicated = make_creator(&stage.join("seed.tple"), &stock, source, source_strings)?;
    let dedicated_entity = dedicated.template().ok_or("missing dedicated creator")?;
    assert_eq!(
        dedicated.write(),
        fs::read(stage.join(format!("{DEDICATED_NAME}.tple")))?
    );
    let body = make_body(source, source_strings, &mut layer.archive, 25.)?;
    let strings = layer.strings().to_vec();
    let owner = &mut layer.context_mut().unwrap().entities[CRATE_AT];
    let collider_at = owner
        .property_sets
        .iter()
        .position(|set| set.object.class(&strings) == COLLIDER)
        .ok_or("missing stock placement collider")?;
    let collider = &mut owner.property_sets[collider_at].object;
    let shapes = collision::shapes(collider, &strings)?;
    if shapes.len() != 1
        || shapes[0].kind != 3
        || shapes[0].group != Some(1)
        || bounds::enum_value(collider, &strings, "Group") != Some(1)
    {
        return Err("expected one Static box on the placement".into());
    }
    collider_schema::check_collider_schema(collider, &strings)?;
    set_group(collider, &strings, 2)?;
    apply_shape_filters(collider, &strings, true)?;
    owner.property_sets.push(EntityPropertySet {
        unknown: source.id,
        object: body,
        magic: source.magic,
    });
    let Creator::Proxy(proxy) = &mut owner.creator else {
        unreachable!()
    };
    proxy.id = Some(dedicated_entity.id);
    owner.data_changed = dedicated_entity.data_changed;

    let converted = layer.write();
    let mut reverted = Lrent::read(&converted)?;
    assert_eq!(reverted.write(), converted);
    let owner = &mut reverted.context_mut().unwrap().entities[CRATE_AT];
    assert_eq!(
        owner
            .property_sets
            .pop()
            .ok_or("missing converted body")?
            .object
            .class(&strings),
        rigid_body::CLASS
    );
    owner.property_sets[collider_at] = base.property_sets[collider_at].clone();
    owner.creator = base.creator.clone();
    owner.data_changed = base.data_changed;
    reverted
        .archive
        .strings
        .truncate(Lrent::read(&original)?.strings().len());
    assert_eq!(
        reverted.write(),
        original,
        "unrelated owner or layer bytes changed"
    );
    let path = root.join(LAYER);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, &original)?;
    Ok(Fixture {
        root,
        original,
        converted,
        dedicated: dedicated.write(),
        dependencies: [
            (CRATE, stock_bytes),
            (DONOR, donor_bytes),
            (MESH, mesh),
            (MOUNT, MOUNT_TEXT.as_bytes().to_vec()),
        ],
        dedicated_path: format!(
            "{}/{DEDICATED_NAME}.tple",
            CRATE.rsplit_once('/').unwrap().0
        ),
        owner: Key {
            namespace: Namespace::Entity,
            guid: base.id.guid,
        },
        template_keys: dedicated
            .entities
            .iter()
            .map(|entity| Key {
                namespace: Namespace::Template,
                guid: entity.id.guid,
            })
            .collect(),
    })
}

impl Fixture {
    fn plan(&self, reverse: bool) -> Result<CheckedPlan> {
        let inputs = snapshot(&self.root)?;
        for (path, expected) in &self.dependencies {
            if inputs.get(Path::new(path)).and_then(Option::as_ref) != Some(expected) {
                return Err(format!("reviewed dependency changed: {path}").into());
            }
        }
        let vfs = GameVfs::open(&self.root)?;
        let mounted = Index::from_vfs(&vfs, PROJECTS)?;
        let owner = mounted.require(self.owner)?;
        assert_eq!(owner.entity, CRATE_AT);
        assert_eq!(owner.document, LAYER.to_ascii_lowercase());
        let layer = vfs.find(PROJECTS, LAYER)?;
        let target_path = self.root.join(&self.dedicated_path);
        let (before, after) = if reverse {
            (&self.converted, &self.original)
        } else {
            (&self.original, &self.converted)
        };
        if vfs.read(layer)? != *before {
            return Err("layer differs from the reviewed fixture".into());
        }
        let mut plan =
            Target::mounted(&vfs, layer, before)?.plan_from(before, after.clone(), None)?;
        let template_plan = if reverse {
            let template = vfs.find(TEMPLATES, &self.dedicated_path)?;
            if vfs.read(template)? != self.dedicated {
                return Err("creator differs from the reviewed fixture".into());
            }
            let mut final_graph = Builder::new();
            for entry in vfs.files(PROJECTS, ".lrent") {
                let bytes = if entry.path.eq_ignore_ascii_case(LAYER) {
                    self.original.clone()
                } else {
                    vfs.read(entry)?
                };
                final_graph.add_layer(&entry.path, &Lrent::read(&bytes)?)?;
            }
            for entry in vfs.files(TEMPLATES, ".tple") {
                if !entry.path.eq_ignore_ascii_case(&self.dedicated_path) {
                    final_graph.add_template(&entry.path, &Tple::read(&vfs.read(entry)?)?)?;
                }
            }
            mounted
                .assess_deleted(&self.template_keys, &final_graph.finish())
                .require_clear_guid_graph()?;
            Plan::remove_override(&self.root, &target_path)?
        } else {
            for key in &self.template_keys {
                if !matches!(mounted.resolve(*key), Resolution::Missing)
                    || mounted.incoming(*key).next().is_some()
                {
                    return Err("dedicated creator identity is already in use".into());
                }
            }
            Plan::write(&self.root, &target_path, None, self.dedicated.clone(), true)?
        };
        plan.merge(template_plan)?;
        if snapshot(&self.root)? != inputs {
            return Err("scratch inputs changed during planning".into());
        }
        Ok(CheckedPlan {
            root: self.root.clone(),
            inputs,
            documents: plan,
        })
    }

    fn check(&self, converted: bool) -> Result<()> {
        let layer = if converted {
            &self.converted
        } else {
            &self.original
        };
        assert_eq!(fs::read(self.root.join(LAYER))?, *layer);
        let path = self.root.join(&self.dedicated_path);
        if converted {
            assert_eq!(fs::read(path)?, self.dedicated);
        } else {
            assert!(!path.exists());
        }
        let vfs = GameVfs::open(&self.root)?;
        let index = Index::from_vfs(&vfs, PROJECTS)?;
        assert_eq!(
            self.template_keys
                .iter()
                .map(|key| index.incoming(*key).count())
                .sum::<usize>(),
            usize::from(converted)
        );
        Ok(())
    }

    fn refuse_late(&self, reverse: bool, path: &str, bytes: &[u8]) -> Result<()> {
        let plan = self.plan(reverse)?;
        self.check_refusal(path, bytes, "scratch inputs changed before apply", || {
            plan.apply().map(drop)
        })
    }

    fn check_refusal(
        &self,
        path: &str,
        bytes: &[u8],
        expected: &str,
        operation: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let path = self.root.join(path);
        let previous = risen_formats::document::snapshot(&path)?;
        fs::write(&path, bytes)?;
        let injected = snapshot(&self.root)?;
        let error = operation().unwrap_err().to_string();
        assert!(error.contains(expected), "{error}");
        assert_eq!(
            snapshot(&self.root)?,
            injected,
            "refusal modified the scratch installation"
        );
        if let Some(previous) = previous {
            fs::write(path, previous)?;
        } else {
            fs::remove_file(path)?;
        }
        Ok(())
    }

    fn refuse_borrower(&self, path: &str, bytes: &[u8]) -> Result<()> {
        self.check_refusal(
            path,
            bytes,
            "1 incoming GUIDs, 0 incoming names, 0 coverage gaps",
            || self.plan(true).map(drop),
        )
    }
}

pub(super) fn verify(game: &Path, stage: &Path, root: &Path) -> Result<()> {
    let fixture = new_fixture(game, stage, root)?;
    let initial_data = snapshot(&fixture.root.join("data"))?;
    let mut layer = Lrent::read(&fixture.original)?;
    layer.archive.intern("LateLayerChange");
    let mut stock = Tple::read(&fs::read(fixture.root.join(CRATE))?)?;
    stock.archive.intern("LateStockCreatorChange");
    let mut donor = Tple::read(&fs::read(fixture.root.join(DONOR))?)?;
    donor.archive.intern("LateBodyDonorChange");
    let mut mesh = fs::read(fixture.root.join(MESH))?;
    *mesh.last_mut().ok_or("missing mesh bytes")? ^= 1;

    let mutations = [
        (LAYER, layer.write()),
        (CRATE, stock.write()),
        (DONOR, donor.write()),
        (MESH, mesh),
        (
            MOUNT,
            MOUNT_TEXT
                .replace("NoPhysical=false", "NoPhysical=true")
                .into_bytes(),
        ),
        (&fixture.dedicated_path, fixture.dedicated.clone()),
    ];
    for (path, bytes) in &mutations {
        fixture.refuse_late(false, path, bytes)?;
    }
    for (path, bytes) in &mutations[1..5] {
        fixture.check_refusal(path, bytes, "reviewed dependency changed", || {
            fixture.plan(false).map(drop)
        })?;
    }
    fixture.check_refusal(
        LAYER,
        &mutations[0].1,
        "layer differs from the reviewed fixture",
        || fixture.plan(false).map(drop),
    )?;
    fixture.check_refusal(
        &fixture.dedicated_path,
        &fixture.dedicated,
        "dedicated creator identity is already in use",
        || fixture.plan(false).map(drop),
    )?;

    let forward = fixture.plan(false)?.apply()?;
    fixture.check(true)?;
    let converted_data = snapshot(&fixture.root.join("data"))?;
    let mut edited = Tple::read(&fixture.dedicated)?;
    edited.archive.intern("LateDedicatedCreatorChange");
    for (path, bytes) in &mutations[..5] {
        fixture.refuse_late(true, path, bytes)?;
    }
    fixture.refuse_late(true, &fixture.dedicated_path, &edited.write())?;
    fixture.check_refusal(
        &fixture.dedicated_path,
        &edited.write(),
        "creator differs from the reviewed fixture",
        || fixture.plan(true).map(drop),
    )?;

    let mut borrower = Lrent::read(&fixture.converted)?;
    for entity in &mut borrower.context_mut().unwrap().entities {
        entity.id.guid = risen_formats::lrent::new_guid();
    }
    let borrower = borrower.write();
    let mut alias = Tple::read(&fixture.dedicated)?.copy_named("ConversionBorrower")?;
    alias.entities[1].ref_template = Some(edited.entities[1].id);
    alias.entities[1].sets.clear();
    fixture.refuse_late(true, BORROWER, &borrower)?;
    fixture.refuse_borrower(BORROWER, &borrower)?;
    fixture.refuse_borrower(ALIAS, &alias.write())?;

    let reverse = fixture.plan(true)?.apply()?;
    fixture.check(false)?;
    assert_eq!(snapshot(&fixture.root.join("data"))?, initial_data);
    restore_documents(&reverse, false)?;
    fixture.check(true)?;
    assert_eq!(snapshot(&fixture.root.join("data"))?, converted_data);
    restore_documents(&forward, false)?;
    fixture.check(false)?;
    assert_eq!(snapshot(&fixture.root.join("data"))?, initial_data);
    assert_eq!(fs::read(fixture.root.join(MOUNT))?, MOUNT_TEXT.as_bytes());
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"forward_pair": 2, "reverse_pair": 2,
        "restores": 2, "late_forward_refusals": 6, "late_reverse_refusals": 7,
        "planning_refusals": 7, "shared_creator_refusals": 2, "original_bytes_restored": true}))?
    );
    Ok(())
}

/// Exercise the library entry point with the packed corpus in a disposable game root.
pub(super) fn verify_mounted(root: &Path) -> Result<()> {
    let root = root.canonicalize()?;
    if root.join("bin/Risen.exe").exists() {
        return Err("mounted conversion verification requires a disposable game root".into());
    }
    let vfs = GameVfs::open(&root)?;
    let path = root.join(LAYER);
    let original = fs::read(&path)?;
    let mount = root.join(MOUNT);
    let mount_bytes = fs::read(&mount)?;
    let backup_dir = root.join("risen-mods/backup/document-edits");
    let initial_graph = Index::from_vfs(&vfs, PROJECTS)?;
    let registry_documents = risen_formats::registry::Index::from_vfs(&vfs)?
        .files()
        .count();
    let status = |plan: Result<crate_physics::CratePhysicsPlan>| {
        plan.err().expect("expected planning refusal").to_string()
    };

    let forward = crate_physics::plan_conversion(&vfs)?;
    assert_eq!(forward.files().len(), 2);
    assert_eq!(
        forward.files()[0].before.as_deref(),
        Some(original.as_slice())
    );
    let dedicated = forward.files()[1].path.clone();
    assert!(dedicated.starts_with(&root) && !dedicated.exists());
    let mut changed_mount = mount_bytes.clone();
    changed_mount.extend(b"\n# test mount edit\n");
    fs::write(&mount, changed_mount)?;
    assert!(
        forward
            .apply()
            .unwrap_err()
            .to_string()
            .contains("mount changed")
    );
    assert_eq!(fs::read(&path)?, original);
    assert!(!dedicated.exists() && !backup_dir.exists());
    fs::write(&mount, &mount_bytes)?;

    let forward = crate_physics::plan_conversion(&GameVfs::open(&root)?)?;
    let template_bytes = forward.files()[1].after.clone().unwrap();
    fs::create_dir_all(dedicated.parent().ok_or("missing creator directory")?)?;
    fs::write(&dedicated, &template_bytes)?;
    assert!(
        forward
            .apply()
            .unwrap_err()
            .to_string()
            .contains("basename conflict")
    );
    assert_eq!(fs::read(&path)?, original);
    assert_eq!(fs::read(&dedicated)?, template_bytes);
    assert!(!backup_dir.exists());
    assert!(status(crate_physics::plan_conversion(&GameVfs::open(&root)?)).contains("basename"));
    fs::remove_file(&dedicated)?;

    let forward = crate_physics::plan_conversion(&GameVfs::open(&root)?)?;
    let converted = Lrent::read(forward.files()[0].after.as_ref().unwrap())?;
    let template = Tple::read(forward.files()[1].after.as_ref().unwrap())?;
    let converted_bytes = converted.write();
    let template_bytes = template.write();
    let forward_backup = forward.apply()?.backup.ok_or("missing forward backup")?;
    let backed_up_original = fs::read(forward_backup.join("0.before"))?;
    assert_eq!(backed_up_original, original);
    assert_eq!(fs::read(&path)?, converted_bytes);
    assert_eq!(fs::read(&dedicated)?, template_bytes);

    let owner = &converted.entities()[CRATE_AT];
    let old = Lrent::read(&original)?;
    assert_eq!(owner.id, old.entities()[CRATE_AT].id);
    assert_eq!(owner.world_matrix, old.entities()[CRATE_AT].world_matrix);
    assert_eq!(owner.world_box, old.entities()[CRATE_AT].world_box);
    let entity = template.template().ok_or("missing converted template")?;
    assert!(matches!(&owner.creator, Creator::Proxy(proxy) if proxy.id == Some(entity.id)));
    assert_eq!(owner.data_changed, entity.data_changed);
    check_converted_sets(
        owner.property_sets.iter().map(|set| &set.object),
        converted.strings(),
    )?;
    check_converted_sets(
        entity.sets.iter().map(|set| &set.object),
        template.strings(),
    )?;
    let mounted = GameVfs::open(&root)?;
    let final_graph = Index::from_vfs(&mounted, PROJECTS)?;
    assert_eq!(
        final_graph.document_count(),
        initial_graph.document_count() + 1
    );
    let key = Key {
        namespace: Namespace::Template,
        guid: entity.id.guid,
    };
    assert_eq!(final_graph.incoming(key).count(), 1);
    assert_eq!(final_graph.require(key)?.name, DEDICATED_NAME);

    let backup_before = snapshot(&backup_dir)?;
    let reverse = crate_physics::plan_reversal(&mounted, &original)?;
    let mut borrower = converted;
    for entity in &mut borrower.context_mut().unwrap().entities {
        entity.id.guid = risen_formats::lrent::new_guid();
    }
    let borrower_path = root.join(BORROWER);
    let borrower_bytes = borrower.write();
    fs::write(&borrower_path, &borrower_bytes)?;
    assert!(
        reverse
            .apply()
            .unwrap_err()
            .to_string()
            .contains("document set changed")
    );
    let blocked = status(crate_physics::plan_reversal(
        &GameVfs::open(&root)?,
        &original,
    ));
    assert!(blocked.contains("1 incoming GUIDs"), "{blocked}");
    assert_eq!(fs::read(&borrower_path)?, borrower_bytes);
    fs::remove_file(&borrower_path)?;
    let mut alias = template.copy_named("ConversionBorrower")?;
    alias.entities[1].ref_template = Some(entity.id);
    alias.entities[1].sets.clear();
    let alias = alias.write();
    let alias_path = root.join(ALIAS);
    fs::write(&alias_path, &alias)?;
    let blocked = status(crate_physics::plan_reversal(
        &GameVfs::open(&root)?,
        &original,
    ));
    assert!(blocked.contains("1 incoming GUIDs"), "{blocked}");
    assert_eq!(fs::read(&alias_path)?, alias);
    fs::remove_file(&alias_path)?;

    let reverse = crate_physics::plan_reversal(&GameVfs::open(&root)?, &original)?;
    let packed = root.join("data/common/templates.p00");
    let archive_name = format!("objects/_architecture/{DEDICATED_NAME}.tple");
    let fallback = stored_pak(&archive_name, &template_bytes);
    assert!(!packed.exists());
    fs::write(&packed, &fallback)?;
    let blocked = reverse.apply().unwrap_err().to_string();
    assert!(blocked.contains("packed fallback"), "{blocked}");
    let blocked = status(crate_physics::plan_reversal(
        &GameVfs::open(&root)?,
        &original,
    ));
    assert!(blocked.contains("packed fallback"), "{blocked}");
    assert_eq!(fs::read(&packed)?, fallback);
    fs::remove_file(&packed)?;
    assert_eq!(snapshot(&backup_dir)?, backup_before);
    assert_eq!(fs::read(&path)?, converted_bytes);
    assert_eq!(fs::read(&dedicated)?, template_bytes);

    let reverse_backup = crate_physics::plan_reversal(&GameVfs::open(&root)?, &backed_up_original)?
        .apply()?
        .backup
        .ok_or("missing reverse backup")?;
    assert_eq!(fs::read(&path)?, original);
    assert!(!dedicated.exists());
    initial_graph.verify_vfs(&GameVfs::open(&root)?)?;
    restore_documents(&reverse_backup, false)?;
    assert_eq!(fs::read(&path)?, converted_bytes);
    assert_eq!(fs::read(&dedicated)?, template_bytes);
    restore_documents(&forward_backup, false)?;
    initial_graph.verify_vfs(&GameVfs::open(&root)?)?;
    assert_eq!(fs::read(&path)?, original);
    assert_eq!(fs::read(&mount)?, mount_bytes);
    assert_eq!(document::snapshot(&dedicated)?, None);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "mounted_documents": initial_graph.document_count(),
            "registry_documents": registry_documents,
            "forward_files": 2, "reverse_files": 2, "backup_restores": 2,
            "late_refusals": 4, "planning_refusals": 4, "corpus_baselines_restored": true
        }))?
    );
    Ok(())
}

fn check_converted_sets<'a>(
    sets: impl Iterator<Item = &'a risen_formats::props::PropertyObject>,
    strings: &[String],
) -> Result<()> {
    let sets: Vec<_> = sets.collect();
    let [body] = sets
        .iter()
        .copied()
        .filter(|set| set.class(strings) == rigid_body::CLASS)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "expected one converted body")?;
    let [collider] = sets
        .into_iter()
        .filter(|set| set.class(strings) == COLLIDER)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "expected one converted collider")?;
    rigid_body::check_rigid_body_schema(body, strings)?;
    assert_eq!(bounds::floats::<1>(body, strings, "TotalMass"), Some([25.]));
    assert_eq!(bounds::enum_value(body, strings, "BodyFlag"), Some(126));
    assert_eq!(bounds::enum_value(collider, strings, "Group"), Some(2));
    let shapes = collision::shapes(collider, strings)?;
    assert_eq!(shapes.len(), 2);
    assert_eq!((shapes[0].kind, shapes[0].group), (3, Some(1)));
    assert_eq!((shapes[1].kind, shapes[1].group), (3, Some(2)));
    assert_eq!(shapes[0].outer_box, shapes[1].outer_box);
    Ok(())
}

fn stored_pak(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut directory = Writer::default();
    directory.u32(0); // Empty root name.
    directory.bytes(&[0; 24]); // Root timestamps.
    directory.u32(16); // Directory attributes.
    directory.u32(1);
    directory.u32(0); // File entry.
    directory.u32(name.len() as u32);
    directory.bytes(name.as_bytes());
    directory.u8(0);
    directory.u64(48); // Payload offset.
    directory.bytes(&[0; 24]); // File timestamps.
    directory.bytes(&[0; 12]); // Attributes, encryption and compression.
    directory.u32(bytes.len() as u32);
    directory.u32(bytes.len() as u32);

    let mut archive = Writer::default();
    archive.u32(1);
    archive.bytes(b"G3V0");
    archive.bytes(&[0; 16]);
    archive.u64(48);
    archive.u64(48 + bytes.len() as u64);
    archive.u64(48 + bytes.len() as u64 + directory.buf.len() as u64);
    archive.bytes(bytes);
    archive.bytes(&directory.buf);
    archive.buf
}
