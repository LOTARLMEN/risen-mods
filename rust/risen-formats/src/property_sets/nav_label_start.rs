//! The shared SP_Start Label profile verified in World and Testlevel.
use super::{
    CREATOR, FREE_POINT, LABEL, LAYER, LabelDocument, LabelEdit, LabelOwner, MountedLabelDocument,
    PROJECTS, STOCK_LAYER, StartPointLabelPlan, TEMPLATES, TESTLEVEL, WORLD,
    WORLD_AND_TESTLEVEL_CACHES, check_cache, check_references, read_stock_cache,
};
use crate::{
    document::Result,
    lrent::{Creator, Lrent},
    references::Index,
    registry::{self, SelectedLayer},
    tple::Tple,
    vfs::GameVfs,
};
use std::path::Path;

struct WorldLayer {
    document: LabelDocument,
    world: &'static str,
    owners: &'static [LabelOwner],
}

const TEMPLATE: LabelDocument = LabelDocument {
    scope: TEMPLATES,
    path: "data/common/templates/navigation/startpoints/sp_start.tple",
    filename: "SP_Start.tple",
    stock: "08a58d1ceb28302d7b5e79302a9a14d5863cc7f35d42caa47b4b43e2179bdcd3",
    edited: "190fce92c087a71eebfff4d8d1f8fa0b39b207a539c1dfba58568d16e5b6807a",
    kind: "template",
};

const LAYERS: [WorldLayer; 2] = [
    WorldLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: LAYER,
            filename: "_StartPoints.lrent",
            stock: STOCK_LAYER,
            edited: "6f6f8835d8008abd534ff23be3115c101ca691dfd230d882dd173673b8c606a0",
            kind: "World layer",
        },
        world: WORLD,
        owners: &[
            LabelOwner {
                index: 3,
                name: "SP_Start",
                guid: "{2106D0FD-40F1-43E7-B80F-45238DAFFAA2}",
                cached_result: 0,
            },
            LabelOwner {
                index: 20,
                name: "SP_EnterBeach",
                guid: "{7F039293-21E8-4F28-9E4D-D26C054A8F92}",
                cached_result: 0,
            },
            LabelOwner {
                index: 21,
                name: "SP_EnterBeach",
                guid: "{1324CB68-501B-4924-B06A-6853226C39AF}",
                cached_result: 0,
            },
            LabelOwner {
                index: 22,
                name: "SP_EnterBeach",
                guid: "{6F6A76F6-2210-4559-998B-99883255D6DC}",
                cached_result: 0,
            },
            LabelOwner {
                index: 23,
                name: "SP_EnterHarbour",
                guid: "{A411CD82-B29A-4F63-90E9-CF058F35B4F6}",
                cached_result: 0,
            },
            LabelOwner {
                index: 24,
                name: "SP_EnterBeach",
                guid: "{45B6A6E0-7AA5-48C1-BC0F-B6EC3B532249}",
                cached_result: 0,
            },
        ],
    },
    WorldLayer {
        document: LabelDocument {
            scope: PROJECTS,
            path: "data/common/projects/testlevel/_system/testlevel_sys_startpoints.lrent",
            filename: "Testlevel_Sys_StartPoints.lrent",
            stock: "2ea93b4035dbce4224da1c704ef3036acbc09306fa7692428c4b6ddaa0ea183a",
            edited: "6950a02359d37e22154db9c9ceea4bc6279d0204511a5a71cdcf3dc1e91ddda1",
            kind: "Testlevel layer",
        },
        world: TESTLEVEL,
        owners: &[
            LabelOwner {
                index: 1,
                name: "SP_Start",
                guid: "{DC1ECECE-D75D-44D3-B607-D42CDD8EC74C}",
                cached_result: 0,
            },
            LabelOwner {
                index: 2,
                name: "SP_Quake1",
                guid: "{60444C07-E4B5-4771-B731-BD23B6657F15}",
                cached_result: 0,
            },
            LabelOwner {
                index: 3,
                name: "SP_Quake2",
                guid: "{3C5BE8B9-3D3D-4551-AF05-459CD1E8DA51}",
                cached_result: 0,
            },
            LabelOwner {
                index: 4,
                name: "SP_Wallfire",
                guid: "{06D41CA5-AE77-4B36-B5F6-21B5F669B014}",
                cached_result: 0,
            },
        ],
    },
];

/// Remove Label from the shared SP_Start template and its ten World and Testlevel owners.
/// Pass a staging directory or omit it to prepare installed overrides.
pub fn plan_sp_start_label_removal(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_edit(vfs, stage, LabelEdit::Remove)
}

/// Restore the original Label frames using the three packed documents under the reviewed edit.
pub fn plan_sp_start_label_addition(
    vfs: &GameVfs,
    stage: Option<&Path>,
) -> Result<StartPointLabelPlan> {
    plan_edit(vfs, stage, LabelEdit::Add)
}

fn plan_edit(vfs: &GameVfs, stage: Option<&Path>, edit: LabelEdit) -> Result<StartPointLabelPlan> {
    let template = MountedLabelDocument::open(vfs, &TEMPLATE, edit, "SP_Start")?;
    let mut stock_template = Tple::read(template.stock())?;
    let creator = stock_template
        .entities
        .get(CREATOR)
        .ok_or("reviewed SP_Start creator is absent")?;
    let creator_id = creator.id;
    if creator_id.text() != "{3F28490F-D145-406D-A543-DBE7C3FD0198}"
        || creator_id.extra != 0
        || creator.ref_template.is_some()
        || creator.set_classes(stock_template.strings()) != [LABEL, FREE_POINT]
    {
        return Err("reviewed SP_Start creator changed".into());
    }

    let registry = registry::Index::from_vfs(vfs)?;
    let references = Index::from_vfs(vfs, PROJECTS)?;
    references.verify_template(TEMPLATE.path, &Tple::read(&template.before)?)?;
    let mut owner_ids = Vec::new();
    let mut guards = vec![template.guard()];
    stock_template.entities[CREATOR].sets.remove(0);
    let mut plan = template.plan(vfs, stage, stock_template.write())?;

    for (profile, &(cache_path, cache_hash, cache_description)) in
        LAYERS.iter().zip(WORLD_AND_TESTLEVEL_CACHES)
    {
        let file = &profile.document;
        let input = MountedLabelDocument::open(vfs, file, edit, "SP_Start")?;
        if SelectedLayer::find(&registry, file.path)?.world != profile.world {
            return Err(format!("reviewed SP_Start {} registration changed", file.kind).into());
        }
        references.verify_layer(file.path, &Lrent::read(&input.before)?)?;
        let mut layer = Lrent::read(input.stock())?;
        let first_owner = owner_ids.len();
        for spec in profile.owners {
            let owner = layer
                .entities()
                .get(spec.index)
                .ok_or("reviewed SP_Start owner is absent")?;
            if owner.id.text() != spec.guid
                || owner.id.extra != 0
                || !matches!(&owner.creator, Creator::Proxy(proxy) if proxy.id == Some(creator_id))
                || owner.set_classes(layer.strings()) != [LABEL, FREE_POINT]
            {
                return Err(format!("reviewed SP_Start owner {} changed", spec.name).into());
            }
            owner_ids.push((file.path, spec, owner.id));
        }
        let cache = read_stock_cache(vfs, cache_path, cache_hash, cache_description)?;
        check_cache(&cache, &owner_ids[first_owner..])?;
        let entities = &mut layer
            .context_mut()
            .ok_or("reviewed SP_Start layer context is absent")?
            .entities;
        for spec in profile.owners {
            entities[spec.index].property_sets.remove(0);
        }
        guards.push(input.guard());
        plan.merge(input.plan(vfs, stage, layer.write())?)?;
    }
    check_references(&references, TEMPLATE.path, &owner_ids, creator_id)?;

    Ok(StartPointLabelPlan {
        plan,
        root: vfs.root.clone(),
        references,
        registry,
        files: guards,
        caches: WORLD_AND_TESTLEVEL_CACHES,
        dependencies: &[],
    })
}
