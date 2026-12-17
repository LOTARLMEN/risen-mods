//! The exact Hlp_Guard Label variant verified in World and Testlevel.
use super::{
    CREATOR, FREE_POINT, LABEL, LabelDocument, LabelEdit, LabelPresencePlan, MountedLabelDocument,
    PROJECTS, TEMPLATES, TESTLEVEL, WORLD, WORLD_AND_TESTLEVEL_CACHES, read_stock_cache,
};
use crate::{
    document::Result,
    lrent::{Creator, Lrent, PropertyId},
    references::{Index, Key, Namespace, Reference},
    registry::{self, SelectedLayer},
    tple::Tple,
    value::Value,
    vfs::GameVfs,
};
use std::{collections::BTreeSet, path::Path};

const SUBJECT: &str = "Hlp_Guard";

const TEMPLATE: LabelDocument = LabelDocument {
    scope: TEMPLATES,
    path: "data/common/templates/navigation/ai_helpers/hlp_guard.tple",
    filename: "Hlp_Guard.tple",
    stock: "263824b154c20943b3c0cb0d60c392032fb90b9cc810e4cf975b02b2c372e264",
    edited: "caf8da53f92dd3ea31fea9d33b4f85872354909959923859351ca4a6776f3553",
    kind: "template",
};

struct GuardLayer {
    document: LabelDocument,
    world: &'static str,
    owners: &'static [usize],
}

const LAYERS: &[GuardLayer] = &[
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/testlevel/_dyn/testlevel_mainroom_interacts.lrent",
            filename: "Testlevel_MainRoom_Interacts.lrent",
            stock: "746e8e4978d126642b524e41a10a9ebc911a1e74f47c2e36c5e993034621574b",
            edited: "3d90c38fb647b6f25ec904b7ea917f9228151e5ce44d0fdc71c64b1ef7603ea1",
            kind: "Testlevel_MainRoom_Interacts.lrent",
        },
        world: TESTLEVEL,
        owners: &[66],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/don_camp/don_camp_dyn.lrent",
            filename: "Don_Camp_Dyn.lrent",
            stock: "71beeca4172805db765b026366b1a7667c61af9a0a1a77bfd75b75377113a84b",
            edited: "7da2329b5d567aef4d58c1b3e177062c7f765e2fc3b2ed5e2937dd7a2c7adef7",
            kind: "Don_Camp_Dyn.lrent",
        },
        world: WORLD,
        owners: &[155, 471],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/harbour_town/harbour_town_dyn.lrent",
            filename: "Harbour_Town_Dyn.lrent",
            stock: "4aa8ae7061212169db0390e46739d274b0b8170d338eb77e0ec75dd6d981b694",
            edited: "5f3ca7dd662011343b7afcf9edddcf78e6d73ba2d37640777713bc35bf2b2159",
            kind: "Harbour_Town_Dyn.lrent",
        },
        world: WORLD,
        owners: &[247, 248, 799, 800],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/harbour_town/harbour_town_nav.lrent",
            filename: "Harbour_Town_Nav.lrent",
            stock: "829d8ab0b3c7c36c5a4abdeb9c565d983e239ae33d3453b043201b29d1227856",
            edited: "1ab9cba4c4ee6465b209048c53b1069c773ef6d7aeaaa159e197b5012ed84739",
            kind: "Harbour_Town_Nav.lrent",
        },
        world: WORLD,
        owners: &[148],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/monastery/monastery_dyn.lrent",
            filename: "Monastery_Dyn.lrent",
            stock: "f885993495342920f9f22f8c8a94bce2d37f4ec89cc225ed141078f8a3d70e3f",
            edited: "09a006e61417db290dc57a45df87372a6489982fab409d000cbf66ddb7b534f3",
            kind: "Monastery_Dyn.lrent",
        },
        world: WORLD,
        owners: &[262, 263, 264, 330, 331, 332, 337, 338, 563],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/monastery/monastery_nav.lrent",
            filename: "Monastery_Nav.lrent",
            stock: "941c6fbe2b754e5cb41ce490f732193fbd5cb34e7de634d663cb7ce3a18936db",
            edited: "24ad04f3f99773fa2c85baf2f06ad62cd70c815a30c8281132d91acbf0ba1c66",
            kind: "Monastery_Nav.lrent",
        },
        world: WORLD,
        owners: &[119],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/monastery/monastery_story_novicestart_off.lrent",
            filename: "Monastery_Story_NoviceStart_Off.lrent",
            stock: "60c6cafc679946a7c2338600351bcd62004dc9e5364aed3dc13fafde8df00365",
            edited: "4b1433d6331130e1c5d217ea490678393cb8d1bc319ebb62a29eba6a07fb5e43",
            kind: "Monastery_Story_NoviceStart_Off.lrent",
        },
        world: WORLD,
        owners: &[3],
    },
    GuardLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/world/cities/monastery/monastery_story_recruitstart_off.lrent",
            filename: "Monastery_Story_RecruitStart_Off.lrent",
            stock: "e45c50bceee155f1fe22b5d2b220f97756c255046ff96c06d4ef80bd45b9b9d1",
            edited: "0560f6e985348667d6937a65a9795be349aecf33e65d648ed3c7d14ade2c7561",
            kind: "Monastery_Story_RecruitStart_Off.lrent",
        },
        world: WORLD,
        owners: &[4],
    },
];

const DON_NPCS: &str = "data/common/projects/world/cities/don_camp/don_camp_npc_01.lrent";
const HARBOUR_NPCS: &str =
    "data/common/projects/world/cities/harbour_town/harbour_town_npc_story_inq.lrent";
const MONASTERY_NPCS: &str = "data/common/projects/world/cities/monastery/monastery_npc_01.lrent";

struct GuardPoint {
    source: &'static str,
    index: usize,
    npc_guid: &'static str,
    point_guid: &'static str,
}

const GUARD_POINTS: &[GuardPoint] = &[
    GuardPoint {
        source: DON_NPCS,
        index: 3,
        npc_guid: "{59B84098-B214-41AA-A5EC-5A725EE2BAB2}",
        point_guid: "{E5624906-52E6-4644-8530-CEDAFCB3B171}",
    },
    GuardPoint {
        source: DON_NPCS,
        index: 35,
        npc_guid: "{D70E0D5F-58BD-45ED-A4D0-B9366713EFC7}",
        point_guid: "{6EB5A0EB-B09B-47FF-9D67-F408F3761CF0}",
    },
    GuardPoint {
        source: HARBOUR_NPCS,
        index: 12,
        npc_guid: "{00E15E91-70B4-4C66-9A5A-7AAFC6BEB70C}",
        point_guid: "{E60F1F33-6AF0-4CC6-8BEB-A8BAC71958F7}",
    },
    GuardPoint {
        source: HARBOUR_NPCS,
        index: 2,
        npc_guid: "{ACD22E27-7DCB-45AB-AADE-8C47D45F13D2}",
        point_guid: "{843AA8E6-BFD5-4718-BA02-19A657635533}",
    },
    GuardPoint {
        source: HARBOUR_NPCS,
        index: 23,
        npc_guid: "{66643CC1-B7BE-4B7D-A7E6-B539BB21D757}",
        point_guid: "{8AD5EF4C-20C8-4A76-9F04-7267DC6ABFA3}",
    },
    GuardPoint {
        source: MONASTERY_NPCS,
        index: 15,
        npc_guid: "{2EAC227B-3195-44C3-A781-072CFACB8B27}",
        point_guid: "{ADBDC54D-2DCC-45F4-88E7-0D143FA62377}",
    },
    GuardPoint {
        source: MONASTERY_NPCS,
        index: 21,
        npc_guid: "{FB98E3F4-DAC3-4245-80C5-8986F74039F5}",
        point_guid: "{8261D0A8-15E3-4412-8CB0-E516A96C7E70}",
    },
    GuardPoint {
        source: MONASTERY_NPCS,
        index: 33,
        npc_guid: "{D63B4794-05F9-453D-9F86-6189208DF911}",
        point_guid: "{8BC85490-9607-49E1-98F0-45CB0B72AC36}",
    },
    GuardPoint {
        source: MONASTERY_NPCS,
        index: 39,
        npc_guid: "{52586ADC-021D-4883-8B9A-7197DF6A143D}",
        point_guid: "{233FBF6C-23F2-47EB-A59B-B93CABD6FC72}",
    },
];

/// Stage or install the reviewed removal on Hlp_Guard and all 20 instances.
pub fn plan_hlp_guard_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<LabelPresencePlan> {
    plan_edit(vfs, stage, LabelEdit::Remove)
}

/// Restore Label from the nine packed originals beneath the exact reviewed removal.
pub fn plan_hlp_guard_label_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<LabelPresencePlan> {
    plan_edit(vfs, stage, LabelEdit::Add)
}

fn plan_edit(vfs: &GameVfs, stage: Option<&Path>, edit: LabelEdit) -> Result<LabelPresencePlan> {
    let input = MountedLabelDocument::open(vfs, &TEMPLATE, edit, SUBJECT)?;
    let mut template = Tple::read(input.stock())?;
    let creator = template
        .entities
        .get(CREATOR)
        .ok_or("reviewed Hlp_Guard creator is absent")?;
    if creator.ref_template.is_some()
        || creator.set_classes(template.strings()) != [LABEL, FREE_POINT]
    {
        return Err("reviewed Hlp_Guard creator changed".into());
    }
    let creator_id = creator.id;
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator_id.guid,
    };

    for &(path, hash, description) in WORLD_AND_TESTLEVEL_CACHES {
        read_stock_cache(vfs, path, hash, description)?;
    }
    let registry = registry::Index::from_vfs(vfs)?;
    let references = Index::from_vfs(vfs, PROJECTS)?;
    references.verify_template(TEMPLATE.path, &Tple::read(&input.before)?)?;
    let node = references.require(creator_key)?;
    if (node.document.as_str(), node.entity) != (TEMPLATE.path, CREATOR)
        || references.incoming_names(creator_key).next().is_some()
    {
        return Err("reviewed Hlp_Guard creator reference changed".into());
    }

    let mut files = vec![input.guard()];
    template.entities[CREATOR].sets.remove(0);
    let mut plan = input.plan(vfs, stage, template.write())?;
    let mut expected_owners = BTreeSet::new();
    let mut owner_guids = BTreeSet::from([creator_id.guid]);
    let mut guard_points = BTreeSet::new();
    for profile in LAYERS {
        let file = &profile.document;
        let input = MountedLabelDocument::open(vfs, file, edit, SUBJECT)?;
        if SelectedLayer::find(&registry, file.path)?.world != profile.world {
            return Err(format!(
                "reviewed Hlp_Guard layer registration changed for {}",
                file.path
            )
            .into());
        }
        references.verify_layer(file.path, &Lrent::read(&input.before)?)?;
        let mut layer = Lrent::read(input.stock())?;
        for &index in profile.owners {
            let owner = layer
                .entities()
                .get(index)
                .ok_or("reviewed Hlp_Guard owner is absent")?;
            let id = owner.id;
            let key = Key {
                namespace: Namespace::Entity,
                guid: id.guid,
            };
            let node = references.require(key)?;
            if (node.document.as_str(), node.entity) != (file.path, index)
                || !matches!(&owner.creator, Creator::Proxy(proxy) if proxy.id == Some(creator_id))
                || owner.set_classes(layer.strings()) != [LABEL, FREE_POINT]
                || references.incoming_names(key).next().is_some()
                || !owner_guids.insert(id.guid)
            {
                return Err(
                    format!("reviewed Hlp_Guard owner changed at {}#{index}", file.path).into(),
                );
            }
            let guid = id.text();
            let binding = GUARD_POINTS
                .iter()
                .find(|binding| binding.point_guid == guid);
            let mut incoming = references.incoming(key);
            match (binding, incoming.next()) {
                (Some(binding), Some(edge)) if incoming.next().is_none() => {
                    check_guard_point(binding, edge, id, &references, &registry)?;
                    guard_points.insert(binding.point_guid);
                }
                (None, None) => {}
                _ => {
                    return Err(format!(
                        "reviewed Hlp_Guard GuardPoint references changed for {guid}"
                    )
                    .into());
                }
            }
            expected_owners.insert((file.path, index));
        }
        let entities = &mut layer
            .context_mut()
            .ok_or("reviewed Hlp_Guard context is absent")?
            .entities;
        for &index in profile.owners {
            entities[index].property_sets.remove(0);
        }
        files.push(input.guard());
        plan.merge(input.plan(vfs, stage, layer.write())?)?;
    }
    for edge in references.incoming(creator_key) {
        let index = edge
            .source
            .entity
            .ok_or("Hlp_Guard creator link has no owner")?;
        if edge.target != creator_key
            || edge.extra != creator_id.extra
            || edge.source.field != format!("entities[{index}]/creator")
            || !expected_owners.remove(&(edge.source.document.as_str(), index))
        {
            return Err("reviewed Hlp_Guard creator links changed".into());
        }
    }
    if !expected_owners.is_empty()
        || guard_points.len() != GUARD_POINTS.len()
        || references.gaps().iter().any(|gap| {
            gap.possible_guid
                .is_some_and(|guid| owner_guids.contains(&guid))
        })
    {
        return Err("reviewed Hlp_Guard reference coverage changed".into());
    }

    Ok(LabelPresencePlan {
        plan,
        root: vfs.root.clone(),
        references,
        registry,
        files,
        caches: WORLD_AND_TESTLEVEL_CACHES,
        dependencies: &[],
    })
}

fn check_guard_point(
    binding: &GuardPoint,
    edge: &Reference,
    target: PropertyId,
    references: &Index,
    registry: &registry::Index,
) -> Result<()> {
    let location = &edge.source;
    let index = binding.index;
    if location.document != binding.source
        || location.entity != Some(index)
        || location.field != format!("entities[{index}]/sets[5]/gCNPC_PS/properties[21]:GuardPoint")
        || edge.extra != target.extra
        || SelectedLayer::find(registry, binding.source)?.world != WORLD
    {
        return Err(format!(
            "reviewed Hlp_Guard GuardPoint source changed for {}",
            binding.npc_guid
        )
        .into());
    }
    let layer = references.layer_baseline(binding.source)?;
    let npc = layer
        .entities()
        .get(index)
        .ok_or("reviewed GuardPoint NPC is absent")?;
    let key = Key {
        namespace: Namespace::Entity,
        guid: npc.id.guid,
    };
    let node = references.require(key)?;
    let strings = layer.strings();
    let mut sets = npc
        .property_sets
        .iter()
        .filter(|set| set.object.class(strings) == "gCNPC_PS");
    let set = sets.next().ok_or("reviewed GuardPoint NPC set is absent")?;
    if npc.id.text() != binding.npc_guid
        || npc.id.extra != 0
        || (node.document.as_str(), node.entity) != (binding.source, index)
        || sets.next().is_some()
        || set.object.typed(strings, "GuardPoint")? != Value::EntityProxy(Some(target))
    {
        return Err(format!(
            "reviewed Hlp_Guard GuardPoint changed for {}",
            binding.npc_guid
        )
        .into());
    }
    Ok(())
}
