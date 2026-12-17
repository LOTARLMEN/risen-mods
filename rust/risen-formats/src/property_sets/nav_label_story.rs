//! Label edits on the Hlp_Story family verified in World and Testlevel.
use super::{
    CREATOR, FREE_POINT, LABEL, LabelDependency, LabelDocument, LabelEdit, LabelPresencePlan,
    MountedLabelDocument, PROJECTS, TEMPLATES, TESTLEVEL, WORLD, WORLD_AND_TESTLEVEL_CACHES,
    check_digest, read_stock_cache,
};
use crate::{
    archive::Archive,
    document::Result,
    lrent::{Creator, DynamicEntity, Lrent, PropertyId},
    property_sets::map,
    references::{Index, Key, Namespace, Resolution},
    registry::{self, SelectedLayer},
    strs::{Remap, StrWalk},
    tple::Tple,
    vfs::GameVfs,
    xnav::Grid,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const SUBJECT: &str = "Hlp_Story";
const CLASSES: [&str; 3] = [LABEL, FREE_POINT, map::INFO_CLASS];
const GAME_START: &str = "data/common/projects/world/outdoor/game_start/game_start_dyn.lrent";
const PACKED_GAME_START: &str = "074723786d723517a0c4a12c15708a688565b85a14b46e29e2d5e72b6afcce16";
const DEPENDENCIES: &[LabelDependency] = &[LabelDependency {
    scope: "data/compiled/library",
    path: "data/compiled/library/compiled_quests.bin",
    hash: "a80638e5f3eb4de2f73714b860777db808abd56c958b0761e9c6cefbe2283782",
    description: "reviewed Hlp_Story quest archive",
}];
const TEMPLATE: LabelDocument = LabelDocument {
    scope: TEMPLATES,
    path: "data/common/templates/navigation/ai_helpers/hlp_story.tple",
    filename: "Hlp_Story.tple",
    stock: "7406bff5adf19d2c501953aeee2cf5723c85955c8028a213677e79c672b41757",
    edited: "79cf8182e49db1ef6f8cd6ed89d48fefe50d086c5fa2036f3c9de3624cdce32f",
    kind: "template",
};

/// Remove Label from the reviewed Hlp_Story template and all 169 instances together.
pub fn plan_hlp_story_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<LabelPresencePlan> {
    plan_edit(vfs, stage, LabelEdit::Remove)
}

/// Restore Label to the reviewed Hlp_Story template and instances from the packed donors.
/// Preserve the prior loose Game_Start_Dyn document by restoring only its three Label frames.
pub fn plan_hlp_story_label_addition(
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
        .ok_or("reviewed Hlp_Story creator is absent")?;
    if creator.ref_template.is_some() || creator.set_classes(template.strings()) != CLASSES {
        return Err("reviewed Hlp_Story creator changed".into());
    }
    let creator_id = creator.id;
    let creator_key = Key {
        namespace: Namespace::Template,
        guid: creator_id.guid,
    };
    for dependency in DEPENDENCIES {
        dependency.verify(vfs)?;
    }
    let registry = registry::Index::from_vfs(vfs)?;
    let references = Index::from_vfs(vfs, PROJECTS)?;
    references.verify_template(TEMPLATE.path, &Tple::read(&input.before)?)?;
    let node = references.require(creator_key)?;
    if (node.document.as_str(), node.entity) != (TEMPLATE.path, CREATOR)
        || references.incoming_names(creator_key).next().is_some()
    {
        return Err("reviewed Hlp_Story creator reference changed".into());
    }

    let mut files = vec![input.guard()];
    template.entities[CREATOR].sets.remove(0);
    let mut plan = input.plan(vfs, stage, template.write())?;
    let mut expected_links = BTreeSet::new();
    let mut guids = BTreeSet::from([creator_id.guid]);

    for ((world, layers, count), &(cache, hash, description)) in
        [(WORLD, WORLD_LAYERS, 163), (TESTLEVEL, TESTLEVEL_LAYERS, 6)]
            .into_iter()
            .zip(WORLD_AND_TESTLEVEL_CACHES)
    {
        let cache = read_stock_cache(vfs, cache, hash, description)?;
        let mut ids = BTreeMap::new();
        let mut names = BTreeMap::<String, BTreeSet<Key>>::new();
        for file in layers {
            if SelectedLayer::find(&registry, file.path)?.world != world {
                return Err(format!(
                    "reviewed Hlp_Story layer registration changed for {}",
                    file.path
                )
                .into());
            }
            let input = if file.path == GAME_START {
                MountedLabelDocument::open_with_donor(
                    vfs,
                    file,
                    edit,
                    SUBJECT,
                    PACKED_GAME_START,
                    |edited, packed| restore_game_start(edited, &packed, creator_id, file.stock),
                )?
            } else {
                MountedLabelDocument::open(vfs, file, edit, SUBJECT)?
            };
            references.verify_layer(file.path, &Lrent::read(&input.before)?)?;
            let mut layer = Lrent::read(input.stock())?;
            let mut indices = Vec::new();
            for (index, entity) in layer.entities().iter().enumerate() {
                if !has_creator(entity, creator_id) {
                    continue;
                }
                let id = entity.id;
                let key = Key {
                    namespace: Namespace::Entity,
                    guid: id.guid,
                };
                let node = references.require(key)?;
                if entity.set_classes(layer.strings()) != CLASSES
                    || (node.document.as_str(), node.entity) != (file.path, index)
                    || !guids.insert(id.guid)
                    || references.incoming(key).next().is_some()
                    || references.incoming_names(key).next().is_some()
                {
                    return Err(format!(
                        "reviewed Hlp_Story owner changed at {}#{index}",
                        file.path
                    )
                    .into());
                }
                ids.insert(id.guid, id);
                names.entry(node.name.clone()).or_default().insert(key);
                expected_links.insert((file.path, index));
                indices.push(index);
            }
            let context = layer
                .context_mut()
                .ok_or("reviewed Hlp_Story layer lacks a context")?;
            for index in indices {
                context.entities[index].property_sets.remove(0);
            }
            files.push(input.guard());
            plan.merge(input.plan(vfs, stage, layer.write())?)?;
        }
        if ids.len() != count {
            return Err(format!("reviewed Hlp_Story owner count changed in {world}").into());
        }
        check_names(&registry, &references, world, &names)?;
        check_free_points(&cache, ids)?;
    }

    for edge in references.incoming(creator_key) {
        let index = edge
            .source
            .entity
            .ok_or("Hlp_Story creator link has no owner")?;
        if edge.target != creator_key
            || edge.extra != creator_id.extra
            || edge.source.field != format!("entities[{index}]/creator")
            || !expected_links.remove(&(edge.source.document.as_str(), index))
        {
            return Err("reviewed Hlp_Story creator links changed".into());
        }
    }
    if !expected_links.is_empty()
        || references
            .gaps()
            .iter()
            .any(|gap| gap.possible_guid.is_some_and(|id| guids.contains(&id)))
    {
        return Err("reviewed Hlp_Story reference coverage changed".into());
    }

    Ok(LabelPresencePlan {
        plan,
        root: vfs.root.clone(),
        references,
        registry,
        files,
        caches: WORLD_AND_TESTLEVEL_CACHES,
        dependencies: DEPENDENCIES,
    })
}

fn has_creator(entity: &DynamicEntity, creator: PropertyId) -> bool {
    matches!(&entity.creator, Creator::Proxy(proxy) if proxy.id == Some(creator))
}

fn restore_game_start(
    edited: &[u8],
    packed: &[u8],
    creator: PropertyId,
    stock_hash: &str,
) -> Result<Vec<u8>> {
    let donor = Lrent::read(packed)?;
    let mut layer = Lrent::read(edited)?;
    let mut remap = Remap::with_shared_prefix(layer.strings(), donor.strings());
    let mut frames = Vec::new();
    for (index, entity) in layer.entities().iter().enumerate() {
        if !has_creator(entity, creator) {
            continue;
        }
        let original = donor
            .entities()
            .iter()
            .find(|candidate| candidate.id == entity.id && has_creator(candidate, creator))
            .ok_or("packed Game_Start_Dyn Label owner is absent")?;
        if original.set_classes(donor.strings()) != CLASSES
            || entity.set_classes(layer.strings()) != CLASSES[1..]
        {
            return Err("reviewed Game_Start_Dyn Label peers changed".into());
        }
        let mut label = original.property_sets[0].clone();
        let mut map_string = |reference: &mut crate::archive::StrRef| remap.remap(reference);
        let mut walk = StrWalk::new(donor.strings(), &mut map_string);
        walk.object(&mut label.object);
        if !walk.unknown.is_empty() {
            return Err("unreviewed Game_Start_Dyn Label strings".into());
        }
        frames.push((index, label));
    }
    if frames.len() != 3 || remap.finish()? != layer.strings() {
        return Err("reviewed Game_Start_Dyn Label frames or string table changed".into());
    }
    let context = layer
        .context_mut()
        .ok_or("reviewed Game_Start_Dyn context is absent")?;
    for (index, label) in frames {
        context.entities[index].property_sets.insert(0, label);
    }
    let recovered = layer.write();
    check_digest(
        &recovered,
        stock_hash,
        "reviewed pre-edit Game_Start_Dyn layer",
    )?;
    Ok(recovered)
}

fn check_names(
    registry: &registry::Index,
    references: &Index,
    world: &str,
    expected: &BTreeMap<String, BTreeSet<Key>>,
) -> Result<()> {
    let view = registry.world_view(world)?;
    let mut selected = BTreeSet::new();
    for sector in view
        .sectors
        .iter()
        .filter(|sector| sector.selected_by_world)
    {
        for layer in &sector.layers {
            match &layer.resolution {
                registry::Resolution::Unique(path) => {
                    selected.insert(path);
                }
                registry::Resolution::Ambiguous(paths) => selected.extend(paths),
                _ => {}
            }
        }
    }
    for (name, keys) in expected {
        let nodes = match references.resolve_name(name) {
            Resolution::Missing => &[],
            Resolution::Unique(node) => std::slice::from_ref(node),
            Resolution::Ambiguous(nodes) => nodes,
        };
        let matches: BTreeSet<_> = nodes
            .iter()
            .filter(|node| {
                node.key.namespace == Namespace::Entity && selected.contains(&node.document)
            })
            .map(|node| node.key)
            .collect();
        if matches != *keys {
            return Err(
                format!("reviewed Hlp_Story name bindings changed for {name} in {world}").into(),
            );
        }
    }
    Ok(())
}

fn check_free_points(bytes: &[u8], mut owners: BTreeMap<[u8; 16], PropertyId>) -> Result<()> {
    let archive = Archive::read(bytes)?;
    let grid = Grid::read(&archive)?;
    let paths = grid
        .geometry()?
        .zone_topology()?
        .circle_clusters()?
        .path_topology()?;
    let bindings = paths.interaction_bindings()?;
    if bindings.bindings().iter().any(|row| {
        row.interaction
            .id
            .is_some_and(|id| owners.contains_key(&id.guid))
    }) {
        return Err("reviewed Hlp_Story Interaction cache changed".into());
    }
    let helpers = bindings.helper_test_results()?;
    for point in helpers.free_points() {
        if let Some(id) = point.entity.id
            && let Some(expected) = owners.remove(&id.guid)
            && (id != expected || point.class.is_none())
        {
            return Err("reviewed Hlp_Story FreePoint cache ID changed".into());
        }
    }
    if !owners.is_empty() {
        return Err("reviewed Hlp_Story FreePoint cache entries are absent".into());
    }
    Ok(())
}

const fn layer(
    path: &'static str,
    filename: &'static str,
    stock: &'static str,
    edited: &'static str,
) -> LabelDocument {
    LabelDocument {
        scope: PROJECTS,
        path,
        filename,
        stock,
        edited,
        kind: filename,
    }
}

// Match the byte streams used by the four retail loads and the 29-file document receipt.
const TESTLEVEL_LAYERS: &[LabelDocument] = &[
    layer(
        "data/common/projects/testlevel/_dyn/testlevel_mainroom_interacts.lrent",
        "Testlevel_MainRoom_Interacts.lrent",
        "746e8e4978d126642b524e41a10a9ebc911a1e74f47c2e36c5e993034621574b",
        "79454805b452d986d23365aa039b8b828fd79cb3028006e5f4b617bb68e98c7b",
    ),
    layer(
        "data/common/projects/testlevel/_dyn/testlevel_mainroom_npc.lrent",
        "Testlevel_MainRoom_NPC.lrent",
        "046ff692bd6d5503ab8a7e2a0ad8c2da221305ca53025098f3ac6de54ef52313",
        "ae36e86182deb3412a74bbf8afb675bd1714cc8f06b80c9f45e279cce52e5684",
    ),
    layer(
        "data/common/projects/testlevel/_testkram/testlevel_kurt_01.lrent",
        "Testlevel_Kurt_01.lrent",
        "5d17cfc193e350df501dfe8c7e52254c210d20b2d234f21dfd0c25e77f1bcf68",
        "20c798b9a06957710199f371e8d44b99edf8106f241f6676ad8ca979c83cf4c9",
    ),
    layer(
        "data/common/projects/testlevel/_testkram/testlevel_roman_01.lrent",
        "Testlevel_Roman_01.lrent",
        "76f40d5dfeccbb3097dd92a0d4c409bf6aec0f1e975945278f48a7c19f4e9cb4",
        "bd004a2abaecd46353997518e8f5422d7a80aecffce2d60917fed095bfd2bacb",
    ),
];

const WORLD_LAYERS: &[LabelDocument] = &[
    layer(
        "data/common/projects/world/_system/_startpoints.lrent",
        "_StartPoints.lrent",
        "5e08804fefa7f2393c4ca8a95b65de1e41cad7261d1fac88979e7cfb091d9ef3",
        "32f9ff45bc1c00aed69a8b1a1aada4e3d74e796e132812a0f95edd21042d8d6a",
    ),
    layer(
        "data/common/projects/world/cities/don_camp/don_camp_dyn.lrent",
        "Don_Camp_Dyn.lrent",
        "71beeca4172805db765b026366b1a7667c61af9a0a1a77bfd75b75377113a84b",
        "4bfa1aadbb8696347e087439b5876bc4d482f9df3d3448e1cea98d6f828feefc",
    ),
    layer(
        "data/common/projects/world/cities/harbour_town/harbour_town_dyn.lrent",
        "Harbour_Town_Dyn.lrent",
        "4aa8ae7061212169db0390e46739d274b0b8170d338eb77e0ec75dd6d981b694",
        "1ce4ab88d6afe73fe23b5ac1666476f2118dd355747b1596dbc12d9227560c9c",
    ),
    layer(
        "data/common/projects/world/cities/monastery/monastery_dyn.lrent",
        "Monastery_Dyn.lrent",
        "f885993495342920f9f22f8c8a94bce2d37f4ec89cc225ed141078f8a3d70e3f",
        "7c84a69241699860481946dd84d9e210e74f00b25ff98b80fc75cdf67a605615",
    ),
    layer(
        "data/common/projects/world/outdoor/druid_outdoor/druid_outdoor_dyn.lrent",
        "Druid_Outdoor_Dyn.lrent",
        "860a845ea5003f4e124c309f01ad628d52fa2d600a6573fd9d4afe0db1a13690",
        "c6b1720038f979da6fb4d07f97d2436855ed9b7f77a7b8802f571e48ad4007bb",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/blue_dungeon_don/bd_don_dyn.lrent",
        "BD_Don_Dyn.lrent",
        "8b3924b693ad5c230944566b2786d447cb984fb487f48c8e577d645d44bb0f72",
        "80a34aeedbe52cc2f72b0006d10b6a2588a9e6669baacddcebc7dfd4758afe75",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/blue_dungeon_farm/bd_farm_dyn.lrent",
        "BD_Farm_Dyn.lrent",
        "31244265a90df090ca5f3b2fd3ac203acf4f14a53b700a0b6eb6cbd0ba423719",
        "b2b34e9765c3333258e1dff328b1da01b17eceb3a88951e4f86a387d55c1b112",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/blue_dungeon_vulcanleft/bd_vulcanleft_dyn.lrent",
        "BD_VulcanLeft_Dyn.lrent",
        "fe6cfe3edc40fc1a500b8ec52f7566cdcdece36d713bd260118ca97064f7ebd8",
        "eab7d01a9c954c277807b7db4972675457cb13042fb888fb78f13dfc409404a9",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/blue_dungeon_vulcanright/bd_vulcanright_dyn.lrent",
        "BD_VulcanRight_Dyn.lrent",
        "f6c826ad25a0460785268af459b184c7255820fb05c5eb4ec6dc87f83afe5ddf",
        "355fc7208211c0198159bdfa7326694640c4e2210d19ed2e893f6d35a30e84b3",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/blue_dungeon_waterfall/bd_waterfall_dyn.lrent",
        "BD_Waterfall_Dyn.lrent",
        "d012cdc8935a44f0d3a3a412a06a94adc9ff0f9fce1d1df59b9b252996da98a3",
        "eef2b921cbae8a51d9391b23fceac5103c44e2e00f20a08294e4e88a0f4a513c",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_caves/dungeon_caves_dyn.lrent",
        "Dungeon_Caves_Dyn.lrent",
        "6b8fbe495dfe411dfd6b8dba36e11f4ff7c3b9646d20ef6da4f55f5b497bcc4a",
        "cebdc0cae024b63f95a2cc36603488311935ed536124876e3d746b3cb043a220",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_druid/dungeon_druid_dyn.lrent",
        "Dungeon_Druid_Dyn.lrent",
        "959a9bdd0e5c69e2aeea526ae87a8a58f1e9a2260ec52bb48ab0e27c80706470",
        "1a3c38ee03b6f1473845bbc9955b65020714986aa89501805086447869b2d6db",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_gyrger_graveyard/dungeon_gyrger_graveyard_dyn.lrent",
        "Dungeon_Gyrger_Graveyard_Dyn.lrent",
        "5d43ef4a0de81bfb967042857cafc289b23fc2efb73d67a3267264d4e9c7e988",
        "f3f5f07a52b0d08c57bb54e713aaec6126d5cb9251972e94bc55c9b54ac6efd1",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_oldmine/oldmine_dyn.lrent",
        "OldMine_Dyn.lrent",
        "79a18f20849662c6371dd50af8a9f9eefb38036a45161806f03320b83c1437fe",
        "953ef16d8d8a185e98b050ee82e72d52d9330e6659f80c2cf4b8d55fae28a091",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_titan/dungeon_titan_dyn.lrent",
        "Dungeon_Titan_Dyn.lrent",
        "7790baeb03234bc302769eb6b3c6095182c1fc3704cd0f5669bfdd9ac3c063c2",
        "0acb73d6cd94a485ce10a27209d323e837e990e23a6fa873dc625f9313bc1de5",
    ),
    layer(
        "data/common/projects/world/outdoor/dungeons/dungeon_titan/dungeon_titan_story_titan.lrent",
        "Dungeon_Titan_Story_Titan.lrent",
        "84d8c6a43b538c59005766e49d46f76fd4fb8deb3ec036e8df31d64e55f96bd5",
        "42e9f12c8bb104640a312ffc6e8517bd7262582b0bc4969137c9a547591886d1",
    ),
    layer(
        "data/common/projects/world/outdoor/game_start/game_start_dyn.lrent",
        "Game_Start_Dyn.lrent",
        "c95ad93fa7838240cb8ecf4c42f9683e44da0e9999a480967600b1da01fd0635",
        "896bf05a683a16e3d3f6ac7d2b0f4090ed43e984d8e9e571f4beaf40ec0ceb72",
    ),
    layer(
        "data/common/projects/world/outdoor/harbour_outdoor/harbour_outdoor_dyn.lrent",
        "Harbour_Outdoor_Dyn.lrent",
        "e4219689732021871ba69a57008e5abb9d8261beead6acc1d4b0983ec692b376",
        "222983d5abf8f39c53d310613becb9c4ab4c2aa66475dceb1bdc595f378dc934",
    ),
    layer(
        "data/common/projects/world/outdoor/monastery_outdoor/monastery_outdoor_dyn.lrent",
        "Monastery_Outdoor_Dyn.lrent",
        "2870a8a6d2a4bc41f2324f09e3c9006bc7319834e56048c6f4e071537afa6f93",
        "9fc62e4ec5fce6e598675f3a3606951dd453ba9577d0056bae3e42b8db90e061",
    ),
    layer(
        "data/common/projects/world/outdoor/outmain/outmain_teleport.lrent",
        "OutMain_Teleport.lrent",
        "7cb9f6c60c8c06abeab8effa1f3d8af5ba214848b45db1e5968a4f5f9bc5c490",
        "5e58a4bc00f1c6966f8e446d392cd4f7e802fec62d21345fdf690b221a06d89b",
    ),
    layer(
        "data/common/projects/world/outdoor/pirate_coast/pirate_coast_dyn.lrent",
        "Pirate_Coast_Dyn.lrent",
        "0ebee31bebc042318ad52518b5167f7543c3e7089fccd29f393b42253ad3cf76",
        "d922ca4ecdb86a150e893c5f0231e78a8be6a070c63562aeba99804e13d6106d",
    ),
    layer(
        "data/common/projects/world/outdoor/swamp_outdoor/swamp_outdoor_dyn.lrent",
        "Swamp_Outdoor_Dyn.lrent",
        "b2cff096168e3337d615fa35825af8a585a0086b8ac1a3cebdbc7b1f8aad6788",
        "5fce49a71a5c37b40f923988c694b3442947d24fe5027818a7f24302bd050665",
    ),
    layer(
        "data/common/projects/world/outdoor/vulcan_dungeon/vulcan_dungeon_dyn.lrent",
        "Vulcan_Dungeon_Dyn.lrent",
        "7ba21e6068e5225899f60b91651e0f88601f0cca1805ca117eed6a35d2e88c2f",
        "1aa96b2ca3c8e9dd5f299021b6198ba1ade26ad242ba3c8b3074356c3d8c3f51",
    ),
    layer(
        "data/common/projects/world/outdoor/wild_outdoor/wild_outdoor_dyn.lrent",
        "Wild_Outdoor_Dyn.lrent",
        "26bbdb9bcc0202b837a22976474a3df0fb9df93a3c93dd7023b2aab3fe70859c",
        "e9f9d0ca27ab5a29c81e9571c1565ae3642fb3aac532fda79513b583fb5593cc",
    ),
];
