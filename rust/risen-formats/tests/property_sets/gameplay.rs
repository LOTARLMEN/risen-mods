use super::*;

fn enum_property(strings: &mut Vec<String>, name: &str, domain: &str, value: u32) -> Property {
    prop(
        strings,
        name,
        &format!("bTPropertyContainer<enum {domain}>"),
        [1u16.to_le_bytes().to_vec(), value.to_le_bytes().to_vec()].concat(),
    )
}

fn metadata(layer: &mut Lrent, class: &str, text: &str) {
    let strings = &mut layer.archive.strings;
    let s = intern(strings, text).0.to_le_bytes().to_vec();
    let empty = intern(strings, "").0.to_le_bytes().to_vec();
    let absent = vec![1, 0, 0];
    let props = match class {
        "gCBook_PS" => ["Header", "LeftText", "RightText"]
            .iter()
            .map(|p| prop(strings, p, "gCBookLocString", s.clone()))
            .collect(),
        "gCLetter_PS" => ["Header", "Text"]
            .iter()
            .map(|p| prop(strings, p, "gCLetterLocString", s.clone()))
            .collect(),
        "gCRecipe_PS" => vec![
            enum_property(strings, "Craft", "gERecipeCategory", 0),
            prop(
                strings,
                "CraftIngredients",
                "bTObjArray<class gCCraftIngredient>",
                vec![1, 0, 0, 0, 0],
            ),
            prop(
                strings,
                "RequiredSkills",
                "bTObjArray<class gCSkillValue>",
                vec![1, 0, 0, 0, 0],
            ),
            prop(strings, "ResultAmount", "long", 1i32.to_le_bytes().to_vec()),
            prop(
                strings,
                "ResultItem",
                "eCTemplateEntityProxy",
                absent.clone(),
            ),
        ],
        "gCCastInfo_PS" => vec![
            prop(strings, "CastAmmo", "eCTemplateEntityProxy", absent.clone()),
            prop(strings, "CastFail", "eCTemplateEntityProxy", absent.clone()),
            prop(strings, "CastInfo", "bCString", s.clone()),
            prop(strings, "CastItem", "eCTemplateEntityProxy", absent),
            prop(strings, "ConsumeItem", "bool", vec![0]),
            prop(strings, "FocusMode", "bCString", empty.clone()),
            prop(strings, "ManaCost", "long", 0i32.to_le_bytes().to_vec()),
            prop(strings, "StartTask", "bCString", empty),
        ],
        _ => unreachable!(),
    };
    let object = object(strings, class, 1, ClassData::Raw(vec![1, 0]), props);
    layer.context_mut().unwrap().entities[1]
        .property_sets
        .push(EntityPropertySet {
            unknown: 1,
            magic: 0xDEADC0DE,
            object,
        });
}

fn owner(bookstand: bool) -> Lrent {
    let mut l = layer(&["eCMesh_PS"]);
    let strings = &mut l.archive.strings;
    let props = vec![enum_property(
        strings,
        "UseType",
        "gEInteractionUseType",
        if bookstand { 12 } else { 1 },
    )];
    let interaction = object(
        strings,
        "gCInteraction_PS",
        88,
        ClassData::Raw(vec![88, 0, 0, 0, 0, 0]),
        props,
    );
    let item = object(
        strings,
        "gCItem_PS",
        57,
        ClassData::Raw(vec![57, 0, 0, 0, 0, 0, 0]),
        vec![],
    );
    let mut raw = vec![0; 86];
    raw[..2].copy_from_slice(&65u16.to_le_bytes());
    let rigid = object(strings, "eCRigidBody_PS", 65, ClassData::Raw(raw), vec![]);
    let sets = &mut l.context_mut().unwrap().entities[1].property_sets;
    sets.push(EntityPropertySet {
        unknown: 88,
        magic: 0xDEADC0DE,
        object: interaction,
    });
    if !bookstand {
        sets.push(EntityPropertySet {
            unknown: 57,
            magic: 0xDEADC0DE,
            object: item,
        });
    }
    sets.push(EntityPropertySet {
        unknown: 65,
        magic: 0xDEADC0DE,
        object: rigid,
    });
    l
}

#[test]
fn metadata_cycles_preserve_peers_geometry_flags_pose_and_all_unrelated_bytes() {
    for class in ["gCBook_PS", "gCLetter_PS", "gCRecipe_PS", "gCCastInfo_PS"] {
        let mut source = owner(false);
        metadata(
            &mut source,
            class,
            if class == "gCCastInfo_PS" {
                ""
            } else {
                "TEXT_DONOR"
            },
        );
        let donor = donor(&source, class);
        for as_template in [false, true] {
            let mut l = owner(false);
            let baseline = l.clone();
            let mut resources = Assets {
                fail: true,
                missing: true,
                ..Default::default()
            };
            if as_template {
                let mut t = template(&l);
                let before = t.write();
                let p = ps::plan_template(&t, &[Edit::Add(donor.clone())], &mut resources).unwrap();
                assert!(p.report().bounds.is_none());
                p.apply_template(&mut t).unwrap();
                let mut expected = template(&l);
                expected.archive.strings = t.archive.strings.clone();
                expected.entities[1]
                    .sets
                    .push(t.entities[1].sets.last().unwrap().clone());
                assert_eq!(expected.write(), t.write());
                ps::plan_template(&t, &[Edit::Remove(class.into())], &mut resources)
                    .unwrap()
                    .apply_template(&mut t)
                    .unwrap();
                t.archive.strings = l.archive.strings.clone();
                assert_eq!(before, t.write());
            } else {
                let before = l.write();
                let p = ps::plan_layer(&l, 1, &[Edit::Add(donor.clone())], &mut resources).unwrap();
                assert!(p.report().bounds.is_none());
                assert_eq!(p.report().changes.len(), 1);
                p.apply_layer(&mut l).unwrap();
                let mut expected = baseline.clone();
                expected.archive.strings = l.archive.strings.clone();
                expected.context_mut().unwrap().entities[1]
                    .property_sets
                    .push(l.entities()[1].property_sets.last().unwrap().clone());
                assert_eq!(expected.write(), l.write());
                let installed = l.write();
                ps::plan_layer(&l, 1, &[Edit::Replace(donor.clone())], &mut resources)
                    .unwrap()
                    .apply_layer(&mut l)
                    .unwrap();
                assert_eq!(installed, l.write());
                ps::plan_layer(&l, 1, &[Edit::Remove(class.into())], &mut resources)
                    .unwrap()
                    .apply_layer(&mut l)
                    .unwrap();
                // Added strings intentionally remain append-only; remove only this tail for equality.
                l.archive.strings = baseline.archive.strings.clone();
                assert_eq!(before, l.write());
            }
            assert!(resources.calls.is_empty());
        }
    }
}

#[test]
fn metadata_rejects_missing_required_peers_unknown_peers_and_unreviewed_layouts() {
    let mut source = owner(false);
    metadata(&mut source, "gCLetter_PS", "TEXT");
    let edit = Edit::Add(donor(&source, "gCLetter_PS"));
    refusal(
        &layer(&["eCMesh_PS"]),
        std::slice::from_ref(&edit),
        "requires gCInteraction_PS",
        &mut Assets::default(),
    );
    refusal(
        &owner(true),
        std::slice::from_ref(&edit),
        "requires gCItem_PS",
        &mut Assets::default(),
    );
    let mut target = owner(false);
    let peer = set(&mut target.archive.strings, "gCNPC_PS", "");
    target.context_mut().unwrap().entities[1]
        .property_sets
        .push(peer);
    refusal(&target, &[edit], "gCNPC_PS", &mut Assets::default());
    let body = source.context_mut().unwrap().entities[1]
        .property_sets
        .last_mut()
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap();
    body.class_version = 2;
    source.context_mut().unwrap().entities[1]
        .property_sets
        .last_mut()
        .unwrap()
        .unknown = 2;
    refusal(
        &owner(false),
        &[Edit::Add(donor(&source, "gCLetter_PS"))],
        "unreviewed gameplay",
        &mut Assets::default(),
    );
}

#[test]
fn actual_metadata_replacement_and_late_owner_failure_are_atomic() {
    let mut target = owner(false);
    metadata(&mut target, "gCLetter_PS", "OLD_TEXT");
    let mut source = owner(false);
    metadata(&mut source, "gCLetter_PS", "NEW_TEXT");
    let before = target.write();
    let plan = ps::plan_layer(
        &target,
        1,
        &[Edit::Replace(donor(&source, "gCLetter_PS"))],
        &mut Assets::default(),
    )
    .unwrap();
    assert_ne!(plan.after_bytes(), before);
    assert!(plan.report().bounds.is_none());
    plan.apply_layer(&mut target).unwrap();
    let set = target.entities()[1].property_sets.last().unwrap();
    assert_eq!(
        set.object
            .body
            .as_ref()
            .unwrap()
            .props
            .typed(target.strings(), "Text")
            .unwrap(),
        Value::String("NEW_TEXT".into())
    );
    metadata(&mut source, "gCBook_PS", "BOOK");
    refusal(
        &owner(true),
        &[
            Edit::Add(donor(&source, "gCBook_PS")),
            Edit::Add(donor(&source, "gCLetter_PS")),
        ],
        "requires gCItem_PS",
        &mut Assets::default(),
    );
}

#[test]
fn bookstand_metadata_needs_no_item_and_peer_permission_does_not_enable_geometric_edits() {
    let mut source = owner(false);
    metadata(&mut source, "gCBook_PS", "BOOK");
    let d = donor(&source, "gCBook_PS");
    let mut target = owner(true);
    ps::plan_layer(&target, 1, &[Edit::Add(d)], &mut Assets::default())
        .unwrap()
        .apply_layer(&mut target)
        .unwrap();
    refusal(
        &target,
        &[Edit::Remove("eCMesh_PS".into())],
        "dependencies are not reviewed",
        &mut Assets::default(),
    );
    refusal(
        &target,
        &[
            Edit::Remove("gCBook_PS".into()),
            Edit::Remove("eCMesh_PS".into()),
        ],
        "dependencies are not reviewed",
        &mut Assets::default(),
    );
}

#[test]
fn plain_castinfo_name_is_a_real_dependency_and_merged_rename_blocks_saving() {
    let game = ReferenceGame::new();
    let a = owner(false);
    let mut b = layer(&[]);
    b.context_mut().unwrap().entities[1].name = intern(&mut b.archive.strings, "TeleportTarget");
    let path = game.write("a", &a);
    let bpath = game.write("b", &b);
    let mut source = owner(false);
    metadata(&mut source, "gCCastInfo_PS", "TeleportTarget");
    let edits = [Edit::Add(donor(&source, "gCCastInfo_PS"))];
    refusal(
        &a,
        &edits,
        "entity-name donor dependencies",
        &mut Assets::default(),
    );
    let graph = game.graph();
    let p = ps::plan_layer_with_name_dependencies(
        &a,
        1,
        &edits,
        &mut Assets::default(),
        &graph,
        "data/common/projects/World/a.lrent",
    )
    .unwrap();
    assert_eq!(
        p.report().validated_name_references["TeleportTarget"].guid,
        b.entities()[1].id.guid
    );
    let vfs = GameVfs::open(&game.0).unwrap();
    let mut save = p
        .save_plan(&Target::file(&vfs, &path, &a.write()), None)
        .unwrap();
    let mut changed = b.clone();
    changed.context_mut().unwrap().entities[1].name =
        intern(&mut changed.archive.strings, "Renamed");
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &bpath,
            Some(b.write()),
            changed.write(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(save.apply().is_err());
    assert_eq!(std::fs::read(path).unwrap(), a.write());
    assert_eq!(std::fs::read(bpath).unwrap(), b.write());
}

#[test]
fn recipe_self_template_target_remains_the_donor_template_and_is_guarded() {
    let game = ReferenceGame::new();
    let mut source = owner(false);
    metadata(&mut source, "gCRecipe_PS", "");
    let id = source.entities()[1].id;
    let prop = source.context_mut().unwrap().entities[1]
        .property_sets
        .last_mut()
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .last_mut()
        .unwrap();
    prop.value = proxy_bytes(id);
    let source = template(&source);
    let target = template(&owner(false));
    let directory = game.0.join("data/common/templates");
    std::fs::create_dir_all(&directory).unwrap();
    let source_path = directory.join("source.tple");
    let target_path = directory.join("target.tple");
    std::fs::write(&source_path, source.write()).unwrap();
    std::fs::write(&target_path, target.write()).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let refs = risen_formats::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = Donor::from_template(&source, 1, "gCRecipe_PS").unwrap();
    let p = ps::plan_template_with_name_dependencies(
        &target,
        &[Edit::Add(donor)],
        &mut Assets::default(),
        &refs,
        "data/common/templates/target.tple",
    )
    .unwrap();
    assert!(p.report().validated_template_references.contains(&id.guid));
    let changed = Tple::read(p.after_bytes()).unwrap();
    let set = changed.entities[1].sets.last().unwrap();
    assert_eq!(
        set.object
            .body
            .as_ref()
            .unwrap()
            .props
            .typed(changed.strings(), "ResultItem")
            .unwrap(),
        Value::EntityProxy(Some(id))
    );
    assert_ne!(id.guid, changed.entities[1].id.guid);
    let mut save = p
        .save_plan(&Target::file(&vfs, &target_path, &target.write()), None)
        .unwrap();
    let mut removed_target = source.clone();
    removed_target.entities[1].id.guid = new_guid();
    save.merge(
        risen_formats::document::Plan::write(
            &game.0,
            &source_path,
            Some(source.write()),
            removed_target.write(),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(save.apply().is_err());
    assert_eq!(std::fs::read(target_path).unwrap(), target.write());
    assert_eq!(std::fs::read(source_path).unwrap(), source.write());
}

fn recipe_targeting(target: PropertyId) -> Lrent {
    let mut source = owner(false);
    metadata(&mut source, "gCRecipe_PS", "");
    let sets = &mut source.context_mut().unwrap().entities[1].property_sets;
    let body = sets.last_mut().unwrap().object.body.as_mut().unwrap();
    body.props.list.last_mut().unwrap().value = proxy_bytes(target);
    source
}

#[test]
fn recipe_targets_must_be_item_templates_and_merged_item_removal_blocks_saving() {
    let game = ReferenceGame::new();
    let directory = game.0.join("data/common/templates");
    std::fs::create_dir_all(&directory).unwrap();
    let item = template(&owner(false));
    let mut plain = template(&owner(false));
    plain.entities[1].id.guid = new_guid();
    let strings = plain.strings().to_vec();
    plain.entities[1]
        .sets
        .retain(|s| s.object.class(&strings) != "gCItem_PS");
    let target = template(&owner(false));
    let item_path = directory.join("item.tple");
    let target_path = directory.join("target.tple");
    std::fs::write(&item_path, item.write()).unwrap();
    std::fs::write(directory.join("plain.tple"), plain.write()).unwrap();
    std::fs::write(&target_path, target.write()).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    let refs = risen_formats::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let plan = |id: PropertyId| {
        let donor = Donor::from_layer(&recipe_targeting(id), 1, "gCRecipe_PS").unwrap();
        ps::plan_template_with_name_dependencies(
            &target,
            &[Edit::Add(donor)],
            &mut Assets::default(),
            &refs,
            "data/common/templates/target.tple",
        )
    };
    let error = plan(plain.entities[1].id).unwrap_err();
    assert!(error.contains("has no gCItem_PS"), "{error}");

    let p = plan(item.entities[1].id).unwrap();
    assert!(
        p.report()
            .required_item_templates
            .contains(&item.entities[1].id.guid)
    );
    let save = |change: Option<Tple>| {
        let mut save = p
            .save_plan(&Target::file(&vfs, &target_path, &target.write()), None)
            .unwrap();
        if let Some(changed) = change {
            save.merge(
                risen_formats::document::Plan::write(
                    &game.0,
                    &item_path,
                    Some(item.write()),
                    changed.write(),
                    false,
                )
                .unwrap(),
            )
            .unwrap();
        }
        save
    };
    // The GUID survives, but the class the recipe depends on does not.
    let mut stripped = item.clone();
    stripped.entities[1]
        .sets
        .retain(|s| s.object.class(item.strings()) != "gCItem_PS");
    let error = save(Some(stripped)).apply().unwrap_err();
    assert!(
        error.to_string().contains("removes required gCItem_PS"),
        "{error}"
    );
    assert_eq!(std::fs::read(&target_path).unwrap(), target.write());
    assert_eq!(std::fs::read(&item_path).unwrap(), item.write());

    save(None).apply().unwrap();
    assert_eq!(std::fs::read(&target_path).unwrap(), p.after_bytes());
}

const ITEM: &str = "Amount:long CanEquipScript:eCScriptProxyScript Category:bTPropertyContainer<enum gEItemCategory> \
Dropped:bool EffectMaterial:bCString EquipScript:eCScriptProxyScript GoldValue:long HoldOffset:bCVector \
HoldType:bTPropertyContainer<enum gEItemHoldType> IconImage:eCGuiBitmapProxy2 ItemInventory:eCTemplateEntityProxy \
ItemWorld:eCTemplateEntityProxy MissionItem:bool ModifySkills:bTObjArray<class gCModifySkill> Permanent:bool \
RequiredSkills:bTObjArray<class gCSkillValue> SortValue:long Spell:eCTemplateEntityProxy \
UnEquipScript:eCScriptProxyScript UseType:bTPropertyContainer<enum gEItemUseType>";
const INTERACTION: &str = "AttachedSlotScript:eCScriptProxyScript CanAttachSlotScript:eCScriptProxyScript \
DamageScript:eCScriptProxyScript DetachedSlotScript:eCScriptProxyScript EnterROIScript:eCScriptProxyScript \
ExitROIScript:eCScriptProxyScript FocusNameBone:bCString FocusNameType:bTPropertyContainer<enum gEFocusNameType> \
FocusPriority:bTPropertyContainer<enum gEFocusPriority> FocusPriorityScript:eCScriptProxyScript \
FocusViewOffset:bCVector FocusWorldOffset:bCVector GroundBias:bool InteractionCounter:int \
IntersectScript:eCScriptProxyScript Owner:eCEntityProxy RoutineTask:gCScriptProxyAIState \
Slots:bTObjArray<class gCInteractionSlot> Spell:eCTemplateEntityProxy TouchScript:eCScriptProxyScript \
TriggerScript:eCScriptProxyScript UntouchScript:eCScriptProxyScript UntriggerScript:eCScriptProxyScript \
UseType:bTPropertyContainer<enum gEInteractionUseType>";

/// Schema-complete Item/Interaction sets (all references null, empty strings/arrays).
fn base_set(strings: &mut Vec<String>, class: &str, icon: &str) -> EntityPropertySet {
    let (fields, version, data) = match class {
        "gCItem_PS" => (ITEM, 57, vec![57, 0, 0, 0, 0, 0, 1]),
        _ => (INTERACTION, 88, vec![88, 0, 0, 0, 0, 0]),
    };
    // Type names contain "<class X>"/"<enum X>"; fields are separated by the other spaces.
    let fields = fields
        .replace("<class ", "<class\u{1}")
        .replace("<enum ", "<enum\u{1}");
    let props = fields
        .split(' ')
        .map(|f| {
            let f = f.replace('\u{1}', " ");
            let (name, ty) = f.split_once(':').unwrap();
            let value = match ty {
                "long" | "int" => vec![0; 4],
                "bool" => vec![0],
                "bCVector" => vec![0; 12],
                "bCString" => intern(strings, "").0.to_le_bytes().to_vec(),
                "eCGuiBitmapProxy2" => intern(strings, icon).0.to_le_bytes().to_vec(),
                _ if ty.starts_with("bTObjArray") => vec![1, 0, 0, 0, 0],
                _ if ty.starts_with("bTPropertyContainer") => vec![1, 0, 0, 0, 0, 0],
                _ => vec![1, 0, 0],
            };
            prop(strings, name, ty, value)
        })
        .collect();
    EntityPropertySet {
        unknown: version,
        magic: 0xDEADC0DE,
        object: object(strings, class, version, ClassData::Raw(data), props),
    }
}
/// Mesh owner with schema-complete base sets.
pub(super) fn base_owner(classes: &[&str], icon: &str) -> Lrent {
    let mut l = layer(&["eCMesh_PS"]);
    for class in classes {
        let set = base_set(&mut l.archive.strings, class, icon);
        l.context_mut().unwrap().entities[1].property_sets.push(set);
    }
    l
}

#[test]
fn item_add_requires_reviewed_owner_state_and_gui_icon() {
    let source = base_owner(&["gCInteraction_PS", "gCItem_PS"], "ic_test");
    let donor = donor(&source, "gCItem_PS");
    let mut target = base_owner(&["gCInteraction_PS"], "");
    target.context_mut().unwrap().entities[1].unknown_b3 = 0;
    let mut assets = Assets::default();
    let p = ps::plan_layer(&target, 1, &[Edit::Add(donor.clone())], &mut assets).unwrap();
    let after = Lrent::read(p.after_bytes()).unwrap();
    assert_eq!(after.entities()[1].unknown_b3, 1);
    assert!(p.report().bounds.is_none());
    assert_eq!(assets.calls.len(), 1);
    assert_eq!(assets.calls[0].kind, ps::ResourceKind::GuiBitmap);
    assert_eq!(assets.calls[0].name, "ic_test");
    let mut assets = Assets {
        fail: true,
        ..Assets::default()
    };
    refusal(
        &target,
        &[Edit::Add(donor.clone())],
        "missing/ambiguous",
        &mut assets,
    );

    let mut unsaved = target.clone();
    unsaved.context_mut().unwrap().entities[1].save_game_relevant = Some(0);
    refusal(
        &unsaved,
        &[Edit::Add(donor.clone())],
        "save-relevant",
        &mut Assets::default(),
    );
    // Item without Interaction, and Interaction removal under an Item, are refused.
    let bare = base_owner(&[], "");
    refusal(
        &bare,
        &[Edit::Add(donor)],
        "requires gCInteraction_PS",
        &mut Assets::default(),
    );
    refusal(
        &source,
        &[Edit::Remove("gCInteraction_PS".into())],
        "gCItem_PS: requires gCInteraction_PS",
        &mut Assets::default(),
    );
    // Item removal needs the project snapshot for its incoming-reference guard.
    refusal(
        &source,
        &[Edit::Remove("gCItem_PS".into())],
        "project reference snapshot",
        &mut Assets::default(),
    );
    // Interaction alone may come and go on a reviewed visual owner.
    let d = donor_of(&source, "gCInteraction_PS");
    let p = ps::plan_layer(&bare, 1, &[Edit::Add(d)], &mut Assets::default()).unwrap();
    let mut changed = Lrent::read(p.after_bytes()).unwrap();
    let p = ps::plan_layer(
        &changed,
        1,
        &[Edit::Remove("gCInteraction_PS".into())],
        &mut Assets::default(),
    )
    .unwrap();
    p.apply_layer(&mut changed).unwrap();
    changed.archive.strings.truncate(bare.strings().len());
    assert_eq!(changed.write(), bare.write());
}

#[test]
fn item_removal_requires_an_isolated_owner_before_and_after_the_merged_save() {
    let game = ReferenceGame::new();
    let directory = game.0.join("data/common/templates");
    std::fs::create_dir_all(&directory).unwrap();
    let item = template(&base_owner(&["gCInteraction_PS", "gCItem_PS"], ""));
    let item_path = directory.join("item.tple");
    std::fs::write(&item_path, item.write()).unwrap();
    let user = owner(false);
    let user_path = game.write("user", &user);
    let mut spawned = user.clone();
    spawned.context_mut().unwrap().entities[3].creator = Creator::Proxy(EntityProxy {
        version: 1,
        id: Some(item.entities[1].id),
    });
    let plan = |vfs: &mut GameVfs| {
        let refs =
            risen_formats::references::Index::from_vfs(vfs, "data/common/projects").unwrap();
        ps::plan_template_with_name_dependencies(
            &item,
            &[Edit::Remove("gCItem_PS".into())],
            &mut Assets::default(),
            &refs,
            "data/common/templates/item.tple",
        )
    };
    let mut vfs = GameVfs::open(&game.0).unwrap();
    let p = plan(&mut vfs).unwrap();
    assert!(p.report().removed_item);
    let save = |merge: bool| {
        let mut save = p
            .save_plan(&Target::file(&vfs, &item_path, &item.write()), None)
            .unwrap();
        if merge {
            save.merge(
                risen_formats::document::Plan::write(
                    &game.0,
                    &user_path,
                    Some(user.write()),
                    spawned.write(),
                    false,
                )
                .unwrap(),
            )
            .unwrap();
        }
        save
    };
    // A merged edit that starts referencing the stripped template is refused atomically.
    let error = save(true).apply().unwrap_err();
    assert!(error.to_string().contains("block the class removal"), "{error}");
    assert_eq!(std::fs::read(&item_path).unwrap(), item.write());
    assert_eq!(std::fs::read(&user_path).unwrap(), user.write());

    save(false).apply().unwrap();
    assert_eq!(std::fs::read(&item_path).unwrap(), p.after_bytes());
    let mut expected = item.clone();
    expected.entities[1]
        .sets
        .retain(|s| s.object.class(item.strings()) != "gCItem_PS");
    assert_eq!(p.after_bytes(), expected.write());

    // An existing incoming reference already refuses the plan.
    std::fs::write(&item_path, item.write()).unwrap();
    game.write("user", &spawned);
    let mut vfs = GameVfs::open(&game.0).unwrap();
    let error = plan(&mut vfs).unwrap_err();
    assert!(error.contains("1 incoming GUID"), "{error}");
}

fn donor_of(l: &Lrent, class: &str) -> Donor {
    Donor::from_layer(l, 1, class).unwrap()
}

#[test]
fn base_edits_refuse_unreviewed_references_schemas_and_template_flags() {
    let mut source = base_owner(&["gCInteraction_PS", "gCItem_PS"], "");
    let id = source.entities()[2].id;
    let strings = source.strings().to_vec();
    let sets = &mut source.context_mut().unwrap().entities[1].property_sets;
    let item = sets
        .iter_mut()
        .find(|s| s.object.class(&strings) == "gCItem_PS")
        .unwrap();
    let world = intern(&mut strings.clone(), "ItemWorld");
    let body = item.object.body.as_mut().unwrap();
    body.props
        .list
        .iter_mut()
        .find(|p| p.name == world)
        .unwrap()
        .value = proxy_bytes(id);
    let target = base_owner(&["gCInteraction_PS"], "");
    refusal(
        &target,
        &[Edit::Add(donor_of(&source, "gCItem_PS"))],
        "ItemWorld: reference target policy not reviewed",
        &mut Assets::default(),
    );
    // A stock-like owner whose Interaction lacks fields cannot be edited through the base profile.
    refusal(
        &owner(false),
        &[Edit::Remove("gCInteraction_PS".into())],
        "gCInteraction_PS: missing",
        &mut Assets::default(),
    );
    let good = base_owner(&["gCInteraction_PS", "gCItem_PS"], "");
    let mut t = template(&base_owner(&["gCInteraction_PS"], ""));
    t.entities[1].flags[1] = 0;
    let error = ps::plan_template(
        &t,
        &[Edit::Add(donor_of(&good, "gCItem_PS"))],
        &mut Assets::default(),
    )
    .unwrap_err();
    assert!(error.contains("Item envelope"), "{error}");
    t.entities[1].flags[1] = 1;
    ps::plan_template(
        &t,
        &[Edit::Add(donor_of(&good, "gCItem_PS"))],
        &mut Assets::default(),
    )
    .unwrap();
}
