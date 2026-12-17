//! Label edits verified in the retail game.
use crate::{
    archive::Archive,
    document::{self, FileChange, Plan, Result, SaveReport, Target},
    lrent::{Creator, Lrent, PropertyId},
    references::{Index, Key, Namespace},
    registry::{self, SelectedLayer},
    tple::Tple,
    vfs::{GameVfs, VfsEntry},
    xnav::Grid,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[path = "nav_label_start.rs"]
mod start;
pub use start::{plan_sp_start_label_addition, plan_sp_start_label_removal};

#[path = "nav_label_guard.rs"]
mod guard;
pub use guard::{plan_hlp_guard_label_addition, plan_hlp_guard_label_removal};

#[path = "nav_label_story.rs"]
mod story;
pub use story::{plan_hlp_story_label_addition, plan_hlp_story_label_removal};

const PROJECTS: &str = "data/common/projects";
const TEMPLATES: &str = "data/common/templates";
const NAVIGATION: &str = "data/compiled/navigation";
const WORLD: &str = "data/common/projects/world/world.wrl";
const LAYER: &str = "data/common/projects/world/_system/_startpoints.lrent";
const CACHE: &str = "data/compiled/navigation/compiled_navigation_world.xnav";
const CREATOR: usize = 1;
const LABEL: &str = "gCAIHelper_Label_PS";
const FREE_POINT: &str = "gCAIHelper_FreePoint_PS";

const STOCK_LAYER: &str = "5e08804fefa7f2393c4ca8a95b65de1e41cad7261d1fac88979e7cfb091d9ef3";
const STOCK_CACHE: &str = "dabf793d2ac30e3501e249e7d3176d00b5b430aa6754d701afbcd250e4d5f76a";
const WORLD_CACHE: &[(&str, &str, &str)] = &[(CACHE, STOCK_CACHE, "stock World XNAV")];
const WORLD_AND_TESTLEVEL_CACHES: &[(&str, &str, &str)] = &[
    (CACHE, STOCK_CACHE, "stock World XNAV"),
    (
        "data/compiled/navigation/compiled_navigation_testlevel.xnav",
        "098666daa1caf8f84dd4e9f852e005758cc74971dfeb414d0e9e49bde415ef61",
        "stock Testlevel XNAV",
    ),
];
const TESTLEVEL: &str = "data/common/projects/testlevel/testlevel.wrl";
const GROUP_EDITED_LAYER: &str = "4fdb01acff15b862a149d5ee215eb8a909aca7fa0b4b5dbcd09cfc801279f125";

struct LabelOwner {
    index: usize,
    name: &'static str,
    guid: &'static str,
    cached_result: u32,
}

struct LabelFixture {
    template: &'static str,
    filename: &'static str,
    creator_guid: &'static str,
    owners: &'static [LabelOwner],
    stock_template: &'static str,
    edited_layer: &'static str,
    edited_template: &'static str,
}

const MONASTERY: LabelFixture = LabelFixture {
    template: "data/common/templates/navigation/startpoints/sp_monastery.tple",
    filename: "SP_Monastery.tple",
    creator_guid: "{4AE82588-A05F-4DD0-8CFE-930206756167}",
    owners: &[LabelOwner {
        index: 4,
        name: "SP_Monastery",
        guid: "{6AFE2DE7-A247-4DEE-9860-C090F69A3690}",
        cached_result: 0,
    }],
    stock_template: "eb43ba55ef98afa3e87892ab3faf09176dfc085e5a68511cf135952b4cb3cee0",
    edited_layer: "9788a7d7cff363fafaf0d9b1656c1031fca9b5b5c9923860a3e1f5b2119aafaf",
    edited_template: "4c813cae73bf2955a2841360440bdbdeda462d59755236089e06df9eb7d5293a",
};

const HARBOUR: LabelFixture = LabelFixture {
    template: "data/common/templates/navigation/startpoints/sp_harbour.tple",
    filename: "SP_Harbour.tple",
    creator_guid: "{9ED37044-6D91-4047-B5B5-FDA1E2099497}",
    owners: &[
        LabelOwner {
            index: 1,
            name: "SP_Harbour",
            guid: "{868D0580-636F-4508-89A4-DA6BD3080BB6}",
            cached_result: 0,
        },
        LabelOwner {
            index: 19,
            name: "SP_Sound",
            guid: "{43D05C6A-8286-4685-BCB7-A0ACA206AA6C}",
            cached_result: 12,
        },
    ],
    stock_template: "069517eed0211a02fd93010e801c03eaf2cc745c6f886b65781a3bf59163670c",
    edited_layer: "4c3a789b83106c540e7ffc9dedf81538df9689a3facfec9b8d0c68e04c52084f",
    edited_template: "35ddf4ebf539e78e6115af1c282326b630f21d0d9e05ebe667cf2eaee70396b7",
};

const DON: LabelFixture = LabelFixture {
    template: "data/common/templates/navigation/startpoints/sp_don.tple",
    filename: "SP_Don.tple",
    creator_guid: "{EA620CBB-9252-4041-B2D9-34DB6C2EEA45}",
    owners: &[
        LabelOwner {
            index: 2,
            name: "SP_Don",
            guid: "{B4F5E3BD-C221-453C-A10E-40D66220B369}",
            cached_result: 0,
        },
        LabelOwner {
            index: 5,
            name: "SP_BD_VulcanRight",
            guid: "{C2800C6A-14B6-4CBC-80E2-49257E9A6C91}",
            cached_result: 0,
        },
        LabelOwner {
            index: 11,
            name: "SP_TitanDoor",
            guid: "{B460F088-4C55-4333-8786-546FFAEB0725}",
            cached_result: 0,
        },
        LabelOwner {
            index: 12,
            name: "SP_BD_VulcanLeft",
            guid: "{07FCECF1-7A87-474A-8EBF-1DB58557B1D7}",
            cached_result: 0,
        },
        LabelOwner {
            index: 13,
            name: "SP_BD_DonCamp",
            guid: "{BD141F31-235C-4B9E-9BF5-A1E102156EEF}",
            cached_result: 0,
        },
        LabelOwner {
            index: 14,
            name: "SP_BD_Waterfall",
            guid: "{C8D47362-2256-413D-96BD-FFEC614D7F7D}",
            cached_result: 0,
        },
        LabelOwner {
            index: 15,
            name: "SP_BD_Farm",
            guid: "{2E625ECB-210F-47DC-8181-2D265FB68746}",
            cached_result: 0,
        },
        LabelOwner {
            index: 16,
            name: "SP_BD_Druidjail",
            guid: "{C0C696F7-B3A5-4C32-9320-E77458A34F66}",
            cached_result: 0,
        },
        LabelOwner {
            index: 17,
            name: "SP_BD_Oldmine",
            guid: "{0441306B-F0C9-4678-A79D-9BD4E580B77E}",
            cached_result: 0,
        },
        LabelOwner {
            index: 18,
            name: "SP_BD_Gyrger",
            guid: "{BCB79083-3970-4CE8-B0FE-C2EE6E243C05}",
            cached_result: 0,
        },
    ],
    stock_template: "b732855604c896978d75decd9ad24b52217d54aaf6d69bad41e24ffaab14ab8f",
    edited_layer: "c57299f812bec8601e1299a7e0a1f84d7b33eb1ef1d1f7d376573005c4d15530",
    edited_template: "c0d12cee2132b6a07353c8df61daeba8e363fee6287b85d38b7ea167ddf13f40",
};

#[derive(Clone, Copy)]
enum LabelEdit {
    Remove,
    Add,
}

struct LabelDocument {
    scope: &'static str,
    path: &'static str,
    filename: &'static str,
    stock: &'static str,
    edited: &'static str,
    kind: &'static str,
}

struct MountedLabelDocument<'a> {
    spec: &'static LabelDocument,
    subject: &'static str,
    entry: &'a VfsEntry,
    before: Vec<u8>,
    donor: Option<Vec<u8>>,
    donor_hash: &'static str,
}

impl<'a> MountedLabelDocument<'a> {
    fn open(
        vfs: &'a GameVfs,
        spec: &'static LabelDocument,
        edit: LabelEdit,
        subject: &'static str,
    ) -> Result<Self> {
        Self::open_with_donor(vfs, spec, edit, subject, spec.stock, |_, donor| Ok(donor))
    }

    fn open_with_donor(
        vfs: &'a GameVfs,
        spec: &'static LabelDocument,
        edit: LabelEdit,
        subject: &'static str,
        donor_hash: &'static str,
        restore: impl FnOnce(&[u8], Vec<u8>) -> Result<Vec<u8>>,
    ) -> Result<Self> {
        let entry = vfs.find(spec.scope, spec.path)?;
        let before = vfs.read(entry)?;
        let (hash, state) = match edit {
            LabelEdit::Remove => (spec.stock, "stock"),
            LabelEdit::Add => (spec.edited, "edited"),
        };
        check_digest(&before, hash, &format!("{state} {subject} {}", spec.kind))?;
        let donor = matches!(edit, LabelEdit::Add)
            .then(|| {
                restore(
                    &before,
                    stock_donor(vfs, entry, donor_hash, subject, spec.kind)?,
                )
            })
            .transpose()?;
        Ok(Self {
            spec,
            subject,
            entry,
            before,
            donor,
            donor_hash,
        })
    }

    fn stock(&self) -> &[u8] {
        self.donor.as_deref().unwrap_or(&self.before)
    }

    fn guard(&self) -> LabelFileGuard {
        LabelFileGuard {
            scope: self.spec.scope,
            path: self.spec.path,
            donor: self
                .donor
                .as_ref()
                .map(|_| (self.donor_hash, self.subject, self.spec.kind)),
        }
    }

    fn plan(self, vfs: &GameVfs, stage: Option<&Path>, edited: Vec<u8>) -> Result<Plan> {
        check_digest(
            &edited,
            self.spec.edited,
            &format!("retail-verified {} {}", self.subject, self.spec.kind),
        )?;
        let after = match self.donor {
            Some(stock) if edited == self.before => stock,
            Some(_) => {
                return Err(
                    format!("{} donor does not reproduce the mounted edit", self.subject).into(),
                );
            }
            None => edited,
        };
        let output = stage.map(|dir| dir.join(self.spec.filename));
        let plan =
            Target::mounted(vfs, self.entry, &self.before)?.plan(after, output.as_deref())?;
        if plan.is_installed() != stage.is_none() {
            return Err("Label staging must place all files outside the game data tree".into());
        }
        Ok(plan)
    }
}

struct LabelFileGuard {
    scope: &'static str,
    path: &'static str,
    donor: Option<(&'static str, &'static str, &'static str)>,
}

struct LabelDependency {
    scope: &'static str,
    path: &'static str,
    hash: &'static str,
    description: &'static str,
}

impl LabelDependency {
    fn verify(&self, vfs: &GameVfs) -> Result<()> {
        let entry = vfs.find(self.scope, self.path)?;
        check_digest(&vfs.read(entry)?, self.hash, self.description)
    }
}

/// One guarded save of reviewed Label layers and their affected templates.
pub struct LabelPresencePlan {
    plan: Plan,
    root: PathBuf,
    references: Index,
    registry: registry::Index,
    files: Vec<LabelFileGuard>,
    caches: &'static [(&'static str, &'static str, &'static str)],
    dependencies: &'static [LabelDependency],
}

/// A Label plan for reviewed start-point edits.
pub type StartPointLabelPlan = LabelPresencePlan;

/// The paired Label plan returned by the SP_Monastery functions.
pub type MonasteryLabelPlan = StartPointLabelPlan;

impl LabelPresencePlan {
    /// The documents and their exact proposed contents.
    pub fn files(&self) -> &[FileChange] {
        self.plan.files()
    }

    pub fn is_installed(&self) -> bool {
        self.plan.is_installed()
    }

    /// Recheck mounted dependencies and save all outputs under one backup.
    pub fn apply(self) -> Result<SaveReport> {
        let vfs = GameVfs::open(&self.root)?;
        let installed = self.plan.is_installed();
        if installed && vfs.no_physical {
            return Err("mounted Label override destinations changed".into());
        }
        for &(path, hash, description) in self.caches {
            read_stock_cache(&vfs, path, hash, description)?;
        }
        for dependency in self.dependencies {
            dependency.verify(&vfs)?;
        }
        self.registry.verify_vfs(&vfs)?;
        self.references.verify_vfs(&vfs)?;
        for (guard, file) in self.files.iter().zip(self.plan.files()) {
            let entry = vfs.find(guard.scope, guard.path)?;
            if installed && document::resolve_path(&entry.loose)? != file.path {
                return Err("mounted Label override destinations changed".into());
            }
            if let Some((hash, subject, kind)) = guard.donor {
                stock_donor(&vfs, entry, hash, subject, kind)?;
            }
        }
        self.plan.apply()
    }
}

/// Remove the existing Label from the reviewed SP_Monastery template and its single World owner.
/// Pass a staging directory or omit it to prepare installed overrides. Apply and restore the pair together.
pub fn plan_sp_monastery_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<MonasteryLabelPlan> {
    plan_label_edit(
        vfs,
        stage,
        LabelEdit::Remove,
        &[&MONASTERY],
        MONASTERY.edited_layer,
    )
}

/// Add Label back to the reviewed edited pair using the two underlying stock PAK copies.
/// Pass a staging directory or omit it to prepare installed overrides.
pub fn plan_sp_monastery_label_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<MonasteryLabelPlan> {
    plan_label_edit(
        vfs,
        stage,
        LabelEdit::Add,
        &[&MONASTERY],
        MONASTERY.edited_layer,
    )
}

/// Remove Label from the reviewed SP_Harbour template and both of its World owners.
pub fn plan_sp_harbour_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(
        vfs,
        stage,
        LabelEdit::Remove,
        &[&HARBOUR],
        HARBOUR.edited_layer,
    )
}

/// Add Label back to the reviewed SP_Harbour template and both of its World owners.
/// Read the original Label frames from the packed copies beneath the edited pair.
pub fn plan_sp_harbour_label_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(
        vfs,
        stage,
        LabelEdit::Add,
        &[&HARBOUR],
        HARBOUR.edited_layer,
    )
}

/// Remove Label from the reviewed SP_Don template and all ten of its World owners.
pub fn plan_sp_don_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(vfs, stage, LabelEdit::Remove, &[&DON], DON.edited_layer)
}

/// Add the original Label frames back to the SP_Don template and all ten World owners.
pub fn plan_sp_don_label_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(vfs, stage, LabelEdit::Add, &[&DON], DON.edited_layer)
}

const LABEL_GROUP: &[&LabelFixture] = &[&MONASTERY, &HARBOUR, &DON];

/// Remove Label from all thirteen reviewed start points and their three templates together.
pub fn plan_start_point_label_group_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(
        vfs,
        stage,
        LabelEdit::Remove,
        LABEL_GROUP,
        GROUP_EDITED_LAYER,
    )
}

/// Add Label back to the reviewed group using the four original packed documents.
pub fn plan_start_point_label_group_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_label_edit(vfs, stage, LabelEdit::Add, LABEL_GROUP, GROUP_EDITED_LAYER)
}

fn plan_label_edit(
    vfs: &GameVfs,
    stage: Option<&Path>,
    edit: LabelEdit,
    fixtures: &'static [&'static LabelFixture],
    edited_layer: &str,
) -> Result<StartPointLabelPlan> {
    let subject = match fixtures {
        [fixture] => fixture.owners[0].name,
        _ => "World start-point group",
    };
    if stage.is_none() && vfs.no_physical {
        return Err("NoPhysical=true prevents an installed Label override; use staging".into());
    }
    let layer_entry = vfs.find(PROJECTS, LAYER)?;
    let layer_before = vfs.read(layer_entry)?;
    let cache = read_stock_cache(vfs, CACHE, STOCK_CACHE, "stock World XNAV")?;
    let (layer_input, layer_output, classes, state) = match edit {
        LabelEdit::Remove => (STOCK_LAYER, edited_layer, &[LABEL, FREE_POINT][..], "stock"),
        LabelEdit::Add => (edited_layer, STOCK_LAYER, &[FREE_POINT][..], "edited"),
    };
    check_digest(
        &layer_before,
        layer_input,
        &format!("{state} {subject} layer"),
    )?;
    let mut layer = Lrent::read(&layer_before)?;
    let registry = registry::Index::from_vfs(vfs)?;
    if SelectedLayer::find(&registry, LAYER)?.world != WORLD {
        return Err("reviewed Label owner must belong to World".into());
    }
    let references = Index::from_vfs(vfs, PROJECTS)?;
    references.verify_layer(LAYER, &layer)?;
    let stock_layer = match edit {
        LabelEdit::Remove => None,
        LabelEdit::Add => Some(Lrent::read(&stock_donor(
            vfs,
            layer_entry,
            STOCK_LAYER,
            subject,
            "layer",
        )?)?),
    };
    let adding = matches!(edit, LabelEdit::Add);
    let mut files = vec![LabelFileGuard {
        scope: PROJECTS,
        path: LAYER,
        donor: adding.then_some((STOCK_LAYER, subject, "layer")),
    }];
    let mut template_plans = Vec::with_capacity(fixtures.len());
    for fixture in fixtures {
        let name = fixture.owners[0].name;
        let template_entry = vfs.find(TEMPLATES, fixture.template)?;
        let template_before = vfs.read(template_entry)?;
        let (template_input, template_output) = match edit {
            LabelEdit::Remove => (fixture.stock_template, fixture.edited_template),
            LabelEdit::Add => (fixture.edited_template, fixture.stock_template),
        };
        check_digest(
            &template_before,
            template_input,
            &format!("{state} {name} template"),
        )?;
        let mut template = Tple::read(&template_before)?;
        let creator = template
            .entities
            .get(CREATOR)
            .ok_or("reviewed Label creator is absent")?;
        if creator.id.text() != fixture.creator_guid
            || creator.id.extra != 0
            || creator.ref_template.is_some()
        {
            return Err("reviewed Label creator identity changed".into());
        }
        if creator.set_classes(template.strings()) != classes {
            return Err("reviewed Label creator property-set order changed".into());
        }
        let mut owner_ids = Vec::with_capacity(fixture.owners.len());
        for owner in fixture.owners {
            let entity = layer
                .entities()
                .get(owner.index)
                .ok_or("reviewed Label owner is absent")?;
            if entity.id.text() != owner.guid
                || entity.id.extra != 0
                || layer
                    .strings()
                    .get(entity.name.0 as usize)
                    .map(String::as_str)
                    != Some(owner.name)
                || !matches!(&entity.creator, Creator::Proxy(proxy) if proxy.id == Some(creator.id))
                || entity.set_classes(layer.strings()) != classes
            {
                return Err(format!("reviewed Label owner {} changed", owner.name).into());
            }
            owner_ids.push((LAYER, owner, entity.id));
        }
        check_cache(&cache, &owner_ids)?;
        references.verify_template(fixture.template, &template)?;
        check_references(&references, fixture.template, &owner_ids, creator.id)?;

        let entities = &mut layer
            .context_mut()
            .ok_or("reviewed Label layer context is absent")?
            .entities;
        let template_sets = &mut template.entities[CREATOR].sets;
        match &stock_layer {
            None => {
                for owner in fixture.owners {
                    entities[owner.index].property_sets.remove(0);
                }
                template_sets.remove(0);
            }
            Some(layer_donor) => {
                let donor = stock_donor(
                    vfs,
                    template_entry,
                    fixture.stock_template,
                    name,
                    "template",
                )?;
                let template_donor = Tple::read(&donor)?;
                for owner in fixture.owners {
                    entities[owner.index].property_sets.insert(
                        0,
                        layer_donor.entities()[owner.index].property_sets[0].clone(),
                    );
                }
                template_sets.insert(0, template_donor.entities[CREATOR].sets[0].clone());
            }
        }
        let after = template.write();
        check_digest(
            &after,
            template_output,
            &format!("retail-verified {name} template"),
        )?;
        let output = stage.map(|dir| dir.join(fixture.filename));
        let plan = Target::mounted(vfs, template_entry, &template_before)?
            .plan(after, output.as_deref())?;
        if plan.is_installed() != stage.is_none() {
            return Err("Label staging must place all files outside the game data tree".into());
        }
        template_plans.push(plan);
        files.push(LabelFileGuard {
            scope: TEMPLATES,
            path: fixture.template,
            donor: adding.then_some((fixture.stock_template, name, "template")),
        });
    }
    let after = layer.write();
    check_digest(
        &after,
        layer_output,
        &format!("retail-verified {subject} layer"),
    )?;
    let output = stage.map(|dir| dir.join("_StartPoints.lrent"));
    let mut plan =
        Target::mounted(vfs, layer_entry, &layer_before)?.plan(after, output.as_deref())?;
    if plan.is_installed() != stage.is_none() {
        return Err("Label staging must place all files outside the game data tree".into());
    }
    for peer in template_plans {
        plan.merge(peer)?;
    }
    Ok(StartPointLabelPlan {
        plan,
        root: vfs.root.clone(),
        references,
        registry,
        files,
        caches: WORLD_CACHE,
        dependencies: &[],
    })
}

fn stock_donor(
    vfs: &GameVfs,
    entry: &VfsEntry,
    digest: &str,
    subject: &str,
    kind: &str,
) -> Result<Vec<u8>> {
    let donor = vfs
        .revealed(entry)
        .ok_or_else(|| format!("missing packed {subject} {kind} donor"))?;
    let bytes = vfs.read(donor)?;
    check_digest(&bytes, digest, &format!("stock {subject} {kind} donor"))?;
    Ok(bytes)
}

fn check_references(
    index: &Index,
    template: &str,
    owners: &[(&str, &LabelOwner, PropertyId)],
    creator: PropertyId,
) -> Result<()> {
    let creator = Key {
        namespace: Namespace::Template,
        guid: creator.guid,
    };
    let creator_node = index.require(creator)?;
    let incoming: Vec<_> = index.incoming(creator).collect();
    if incoming.len() != owners.len() {
        return Err(format!(
            "reviewed Label template expected {} creator links, found {}",
            owners.len(),
            incoming.len()
        )
        .into());
    }
    if creator_node.document != template
        || creator_node.entity != CREATOR
        || index.incoming_names(creator).next().is_some()
        || index.gaps().iter().any(|gap| {
            gap.possible_guid.is_some_and(|id| {
                id == creator.guid || owners.iter().any(|(_, _, owner)| owner.guid == id)
            })
        })
    {
        return Err("reviewed Label creator references changed".into());
    }
    for &(layer, spec, id) in owners {
        let owner = Key {
            namespace: Namespace::Entity,
            guid: id.guid,
        };
        let owner_node = index.require(owner)?;
        let name_ids: BTreeSet<_> = index
            .nodes()
            .filter(|node| {
                node.key.namespace == Namespace::Entity && node.name.eq_ignore_ascii_case(spec.name)
            })
            .map(|node| node.key.guid)
            .collect();
        let expected_names: BTreeSet<_> = owners
            .iter()
            .filter(|(_, peer, _)| peer.name.eq_ignore_ascii_case(spec.name))
            .map(|(_, _, peer)| peer.guid)
            .collect();
        let field = format!("entities[{}]/creator", spec.index);
        let matching_links = incoming
            .iter()
            .filter(|reference| {
                reference.source.document == layer
                    && reference.source.entity == Some(spec.index)
                    && reference.source.field == field
                    && reference.target == creator
                    && reference.extra == 0
            })
            .count();
        if owner_node.document != layer
            || owner_node.entity != spec.index
            || owner_node.name != spec.name
            || name_ids != expected_names
            || matching_links != 1
            || index.incoming(owner).next().is_some()
            || index.incoming_names(owner).next().is_some()
        {
            return Err(format!(
                "reviewed Label name or reference bindings changed for {}",
                spec.name
            )
            .into());
        }
    }
    Ok(())
}

fn read_stock_cache(vfs: &GameVfs, path: &str, hash: &str, description: &str) -> Result<Vec<u8>> {
    let bytes = vfs.read(vfs.find(NAVIGATION, path)?)?;
    check_digest(&bytes, hash, description)?;
    Ok(bytes)
}

fn check_cache(bytes: &[u8], owners: &[(&str, &LabelOwner, PropertyId)]) -> Result<()> {
    let archive = Archive::read(bytes)?;
    let grid = Grid::read(&archive)?;
    let paths = grid
        .geometry()?
        .zone_topology()?
        .circle_clusters()?
        .path_topology()?;
    let bindings = paths.interaction_bindings()?;
    let helpers = bindings.helper_test_results()?;
    for &(_, spec, owner) in owners {
        let mut points = helpers
            .free_points()
            .iter()
            .filter(|point| point.entity.id.is_some_and(|id| id.guid == owner.guid));
        let point = points
            .next()
            .ok_or_else(|| format!("{} FreePoint is absent from XNAV", spec.name))?;
        if point.class.is_none()
            || point.entity.id != Some(owner)
            || point.nav_test_result != spec.cached_result
            || points.next().is_some()
            || bindings
                .bindings()
                .iter()
                .any(|row| row.interaction.id.is_some_and(|id| id.guid == owner.guid))
        {
            return Err(format!(
                "{} FreePoint or Interaction cache binding changed",
                spec.name
            )
            .into());
        }
    }
    Ok(())
}

fn check_digest(bytes: &[u8], expected: &str, description: &str) -> Result<()> {
    if format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(format!("bytes do not match the {description}").into());
    }
    Ok(())
}
