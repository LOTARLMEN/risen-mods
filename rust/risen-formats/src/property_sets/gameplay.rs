//! Reviewed non-geometric gameplay metadata. Native evidence: check-gameplay-sets.py.
//! Peer retention here does not authorize geometric edits or editing the peers themselves.
use super::*;
#[cfg(test)]
#[path = "gameplay_tests.rs"]
mod tests;

pub(super) fn raw_references(class: &str) -> bool {
    matches!(class, "gCItem_PS" | "gCInteraction_PS")
}

pub(super) fn absolute_template_references(class: &str) -> bool {
    class == "gCRecipe_PS" || raw_references(class)
}

pub(super) fn leaf(class: &str) -> bool {
    matches!(
        class,
        "gCBook_PS" | "gCLetter_PS" | "gCRecipe_PS" | "gCCastInfo_PS"
    )
}

/// Item/Interaction themselves; edited through the same unchanged-peer policy as leaves.
pub(super) fn base(class: &str) -> bool {
    raw_references(class)
}

pub(super) fn lock(class: &str) -> bool {
    class == "gCLock_PS"
}

pub(super) fn inventory(class: &str) -> bool {
    class == "gCInventory_PS"
}

pub(super) fn state_graph(class: &str) -> bool {
    class == "gCStateGraph_PS"
}

pub(super) fn npc(class: &str) -> bool {
    class == "gCNPC_PS"
}
pub(super) fn dialog(class: &str) -> bool {
    class == "gCDialog_PS"
}
pub(super) fn damage_door(class: &str) -> bool {
    matches!(class, "gCDamage_PS" | "gCDoor_PS")
}
pub(super) fn movement(class: &str) -> bool {
    class == "gCCharacterMovement_PS"
}
pub(super) fn combat(class: &str) -> bool {
    class == "gCCombatSystem_PS"
}
pub(super) fn skills(class: &str) -> bool {
    class == super::skills::CLASS
}
pub(super) fn party(class: &str) -> bool {
    class == super::party::CLASS
}
pub(super) fn routine(class: &str) -> bool {
    class == super::script_routine::CLASS
}
pub(super) fn effect(class: &str) -> bool {
    class == super::effect::CLASS
}
pub(super) fn map(class: &str) -> bool {
    class == super::map::INFO_CLASS || class == super::map::CLASS
}
pub(super) fn projectile(class: &str) -> bool {
    class == super::projectile::CLASS
}

pub(super) fn water_zone(class: &str) -> bool {
    class == super::water_zone::CLASS
}

pub(super) fn clock(class: &str) -> bool { class == super::system_owner::CLOCK }
pub(super) fn collider(class: &str) -> bool { class == super::collider::CLASS }
pub(super) fn rigid_body(class: &str) -> bool { class == super::rigid_body::CLASS }
pub(super) fn physics_scene(class: &str) -> bool { class == super::physics_scene::CLASS }

/// Every gameplay class with an enabled edit profile.
pub(super) fn editable(class: &str) -> bool {
    leaf(class) || base(class) || lock(class) || inventory(class) || state_graph(class) || npc(class) || dialog(class) || damage_door(class) || movement(class) || combat(class) || skills(class) || party(class) || routine(class) || effect(class) || map(class) || projectile(class) || water_zone(class) || clock(class) || collider(class) || rigid_body(class) || physics_scene(class)
}
pub(super) fn dialog_peer(class: &str) -> bool {
    super::dialog::CHARACTER_PEERS.contains(&class)
}

/// Character peers are retained only around an NPC-only edit; their own edit profiles and
/// resource/physics/navigation transitions are not enabled here.
pub(super) fn npc_peer(class: &str) -> bool {
    super::npc::CHARACTER_PEERS.contains(&class)
}

/// Peers of the 736 StateGraph owners outside the generic/gameplay peer lists, retained
/// unchanged only when every change is the StateGraph itself. The graph drives them by name
/// (PlayAni -> eCMover_PS::StartAnimation, null-checked) and Game.dll reads no StateGraph from
/// them (tools/check-gameplay-stategraph.py, notes/gameplay-stategraph-review.md).
pub(super) fn state_graph_peer(class: &str) -> bool {
    matches!(
        class,
        "eCAnimation_PS" | "eCMover_PS" | "gCDoor_PS" | "gCNavHelper_PS"
    )
}

/// Interaction scripts that query or switch the owner's own graph by literal state names
/// (Script_Game PSStateGraph consumers, `consumers.json` of tools/check-gameplay-stategraph.py).
/// Every mounted owner using one has a StateGraph; all but 5 stock levers have every name
/// (examples/state_graph_owner_survey). Without the graph or a name the script silently does
/// nothing (a lever that never moves, a door that never opens). Interact_Magic_Lock (also used
/// by 287 owners without a graph) and the quest callbacks that look entities up by name are
/// not owner rules.
const STATE_GRAPH_SCRIPTS: &[(&str, &[&str])] = &[
    ("CanInteract_BlueBarrier", &["Closed"]),
    ("CanInteract_Magic_WinchSpun", &["Spun"]),
    ("CanInteract_Player_ChestPirateTreasure", &["Up"]),
    ("CanInteract_Player_DestructableDoor", &["Destroyed"]),
    ("CanInteract_Player_Keyhole", &["Locked"]),
    ("CanInteract_Player_Lever", &["Down", "Up"]),
    ("CanInteract_Player_PirateTreasure", &["Down"]),
    ("CanInteract_Player_Sarcophagus_Trap", &["Wait"]),
    ("CanInteract_Player_SwingDoor", &["Closed", "Opened"]),
    ("CanInteract_Player_TouchBarrier", &["Closed"]),
    ("CanInteract_Player_WinchJammed", &["Released"]),
    ("CanInteract_Player_WinchReleased", &["Released"]),
    ("CanInteract_Player_WinchSpun", &["Spun"]),
    ("CanInteract_RedBarrier", &["Closed"]),
    ("GetFocusDestroyedPriority", &["Destroyed"]),
    ("Interact_BlueBarrier", &["Destroyed"]),
    ("Interact_Player_DestructableDoor", &["Destroyed"]),
    ("Interact_Player_Keyhole", &["Unlocked"]),
    ("Interact_Player_Lever", &["Down", "Up"]),
    ("Interact_Player_PirateTreasure", &["Up"]),
    ("Interact_Player_Sarcophagus_Trap", &["Destroyed"]),
    ("Interact_Player_SwingDoor", &["Closed", "Opened"]),
    ("Interact_Player_WinchReleased", &["Spun"]),
    ("Interact_Player_WinchSpun", &["Released"]),
    ("Interact_RedBarrier", &["Destroyed"]),
    ("OnAttachSlot", &["Opened"]),
    ("OnDetachSlot", &["Closed"]),
    ("OnIntersectFireDispenser", &["Fire"]),
    ("OnIntersectsNPCWalkTrigger", &["On"]),
    ("OnToucheBlades", &["Off", "On"]),
    ("Telekinesis_Lever", &["Up"]),
    ("Telekinesis_WinchSpun", &["Released"]),
];

/// Exposed for the corpus census (examples/gameplay_state_graph_check.rs).
pub fn state_graph_scripts() -> &'static [(&'static str, &'static [&'static str])] {
    STATE_GRAPH_SCRIPTS
}

/// Names of mounted StateGraph owners that Script_Game consumers look up with
/// Entity::GetEntity before switching or querying their graph (quest doors, gates, winches and
/// converters; 17 unique names plus 3 shared with other entities). These references are not in
/// the data, so such an owner keeps its graph.
const STATE_GRAPH_SCRIPT_ENTITIES: &[&str] = &[
    "EVT_Converter_Altar_TitanDungeon_MagicBarrier",
    "EVT_Converter_TitanEntranceDoor",
    "EVT_Converter_Trigger2Opened_TitanMainDoor",
    "MainDoor_Monastery",
    "Obj_EVT_Big_Gate_GregsBigTreasure",
    "Obj_EVT_Big_Gate_Oldmine",
    "Obj_EVT_Door_Magic_Red_Small_Cyrus",
    "Obj_EVT_Door_Monastery_Secret_StoryLibrary",
    "Obj_EVT_Door_Temple_01_AltarRoom",
    "Obj_EVT_Door_Temple_01_Drawbridge",
    "Obj_EVT_Door_Temple_03_HunterParty",
    "Obj_EVT_Drawbridge_01_Crypt",
    "Obj_EVT_DungeonTitan_MainGate_LeftSide",
    "Obj_EVT_Lever_StoryLibrary",
    "Obj_EVT_Squasher_01_TitanMainGate",
    "Obj_EVT_Wall_Lizard_01",
    "Obj_EVT_Winch_State_Crypt",
    "Obj_EVT_Winch_TitanDungeon_LeftWing",
    "Obj_EVT_Winch_TitanDungeon_RightWing",
    "StoryEvent_OldmineEntrance",
];

/// Exposed for the corpus census.
pub fn state_graph_script_entities() -> &'static [&'static str] {
    STATE_GRAPH_SCRIPT_ENTITIES
}

/// Removing a StateGraph: the owner must not be looked up by name from scripts. Incoming GUID
/// references (other graphs' TriggerTargets, creator links) are refused by the isolation guard.
pub(super) fn validate_state_graph_removal(owner_name: &str) -> Result<()> {
    if STATE_GRAPH_SCRIPT_ENTITIES.contains(&owner_name) {
        return Err(format!(
            "gCStateGraph_PS: {owner_name} is switched by name from Script_Game quest scripts"
        ));
    }
    Ok(())
}

/// Added or replaced StateGraph (`before` = the replaced set, None for an addition):
/// - a replacement keeps every state name: the save game restores the current state by name
///   (ReadSaveGame 0x981ba0), and scripts and other graphs' TriggerState actions address states
///   by name, so a renamed or dropped state silently stops them;
/// - an addition carries every name the owner's Interaction scripts use;
/// - PlayAni needs the owner's eCMover_PS (all but 3 Testlevel graphs), unless the replaced
///   graph already played animations without one.
pub(super) fn validate_state_graph_change(
    before: Option<&Entry>,
    entries: &[Entry],
    strings: &[String],
) -> Result<()> {
    let get = |class: &str| entries.iter().find(|e| e.object.class(strings) == class);
    let Some(after) = get("gCStateGraph_PS") else {
        return Ok(());
    };
    let data = super::state_graph::check_state_graph_schema(&after.object, strings)?;
    let names = data.state_names();
    let old = before
        .map(|b| super::state_graph::check_state_graph_schema(&b.object, strings))
        .transpose()?;
    match &old {
        Some(old) => {
            if let Some(name) = old.state_names().into_iter().find(|n| !names.contains(n)) {
                return Err(format!(
                    "gCStateGraph_PS: replacement drops state {name:?} (save games, scripts and TriggerState actions name it)"
                ));
            }
        }
        None => {
            if let Some(interaction) = get("gCInteraction_PS") {
                for script in interaction_scripts(interaction, strings)? {
                    let Some((_, needed)) = STATE_GRAPH_SCRIPTS.iter().find(|(s, _)| *s == script)
                    else {
                        continue;
                    };
                    if let Some(name) = needed.iter().find(|n| !names.contains(*n)) {
                        return Err(format!(
                            "gCInteraction_PS script {script} needs state {name:?}"
                        ));
                    }
                }
            }
        }
    }
    if data.plays_animations()
        && get("eCMover_PS").is_none()
        && !old.is_some_and(|o| o.plays_animations())
    {
        return Err("gCStateGraph_PS: PlayAni requires eCMover_PS".into());
    }
    Ok(())
}

/// Peers of the 2696 NPC and 401 container Inventory owners, retained unchanged only when every
/// change is the Inventory itself. Their native readers look the Inventory up per call and null-
/// check it (45 Game.dll sites, except the three NPC-only sites that make it mandatory there);
/// its contents change at runtime through trade, plunder and pickup anyway
/// (tools/check-gameplay-inventory.py, notes/gameplay-inventory-review.md).
pub(super) fn inventory_peer(class: &str) -> bool {
    matches!(
        class,
        "gCNavigation_PS"
            | "gCDynamicCollisionCircle_PS"
            | "gCCharacterMovement_PS"
            | "gCNPC_PS"
            | "gCScriptRoutine_PS"
            | "gCParty_PS"
            | "gCCombatSystem_PS"
            | "gCSkills_PS"
            | "gCFocus_PS"
            | "gCMapInfo_PS"
            | "eCAnimation_PS"
            | "gCStateGraph_PS"
            | "eCMover_PS"
    )
}

/// Interaction scripts that read the owner's Inventory: Script_Game PSInventory consumers and
/// the GUI2::OpenLoot callers (loot screen on the target) that only Inventory owners use in the
/// mounted corpus. Script.dll accessors read a missing Inventory as empty, so without one these
/// chests, cupboards, sarcophagi and plunderable animals would silently hold nothing.
const INVENTORY_SCRIPTS: &[&str] = &[
    "CanInteract_Player_AshBeast",
    "CanInteract_Player_Boar",
    "CanInteract_Player_Brontok",
    "CanInteract_Player_Chicken",
    "CanInteract_Player_Cow",
    "CanInteract_Player_Dragonfly",
    "CanInteract_Player_Ghul",
    "CanInteract_Player_GiantBug",
    "CanInteract_Player_GiantScorpion",
    "CanInteract_Player_Gnome",
    "CanInteract_Player_LizardPriest",
    "CanInteract_Player_LizardScout",
    "CanInteract_Player_LizardWarrior",
    "CanInteract_Player_Nautilus",
    "CanInteract_Player_Ogre",
    "CanInteract_Player_Pig",
    "CanInteract_Player_Rotworm",
    "CanInteract_Player_Skeleton",
    "CanInteract_Player_Stingrat",
    "CanInteract_Player_SwampMummy",
    "CanInteract_Player_Thundertail",
    "CanInteract_Player_UndeadAshBeast",
    "CanInteract_Player_Vulture",
    "CanInteract_Player_Wolf",
    "Interact_Player_Chest",
    "Interact_Player_Cupboard",
    "Interact_Player_PirateTreasure",
    "Interact_Player_Sarcophagus",
    "PreInteract_Player_Chest",
    "PreInteract_Player_Cupboard",
    "PreInteract_Player_Loot",
    "PreInteract_Player_Sarcophagus",
];

/// Exposed for the corpus census (examples/gameplay_inventory_check.rs).
pub fn inventory_scripts() -> &'static [&'static str] {
    INVENTORY_SCRIPTS
}

/// Peers retained unchanged only when every change is the Lock itself. No native code reads
/// them together with the Lock: the Lock is read only by entity-level script accessors and
/// the lockpick GUI (tools/check-gameplay-lock.py, notes/gameplay-lock-review.md).
pub(super) fn lock_peer(class: &str) -> bool {
    matches!(
        class,
        "gCStateGraph_PS"
            | "eCMover_PS"
            | "gCDoor_PS"
            | "gCNavHelper_PS"
            | "gCInventory_PS"
            | "eCAnimation_PS"
    )
}

/// Interaction scripts that read the owner's Lock. Native readers (Script_Game.dll) treat a
/// missing Lock as Status 0 = Locked, so e.g. Interact_Player_SwingDoor never opens such a door.
/// Every mounted owner using one of these has a Lock (notes/gameplay-lock-review.md).
const LOCK_SCRIPTS: &[&str] = &[
    "CanInteract_Magic_Chest",
    "CanInteract_Magic_Lock",
    "CanInteract_Player_Chest",
    "CanInteract_Player_ChestPirateTreasure",
    "CanInteract_Player_Keyhole",
    "CanInteract_Player_SwingDoor",
    "Interact_Magic_Chest",
    "Interact_Magic_Lock",
    "Interact_NPC_Chest",
    "Interact_Player_Chest",
    "Interact_Player_Keyhole",
    "Interact_Player_SwingDoor",
    "PreInteract_Player_Chest",
    "PreInteract_Player_Keyhole",
    "PreInteract_Player_SwingDoor",
];

pub(super) fn retained_peer(class: &str) -> bool {
    matches!(
        class,
        "gCItem_PS"
            | "gCInteraction_PS"
            | "eCRigidBody_PS"
            | "gCDialog_PS"
            | "gCNavOffset_PS"
            | "gCDamage_PS"
    )
}

pub(super) fn validate_leaf(entry: &Entry, strings: &[String]) -> Result<()> {
    let class = entry.class_name(strings)?;
    if !leaf(class) {
        return Ok(());
    }
    let body = entry.object.body.as_ref().unwrap();
    if body.class_version != 1 || !matches!(&body.data, ClassData::Raw(raw) if raw == &[1, 0]) {
        return Err(format!(
            "{class}: unreviewed gameplay class-data version/layout"
        ));
    }
    let expected: &[(&str, &str)] = match class {
        "gCBook_PS" => &[
            ("Header", "gCBookLocString"),
            ("LeftText", "gCBookLocString"),
            ("RightText", "gCBookLocString"),
        ],
        "gCLetter_PS" => &[
            ("Header", "gCLetterLocString"),
            ("Text", "gCLetterLocString"),
        ],
        "gCRecipe_PS" => &[
            ("Craft", "bTPropertyContainer<enum gERecipeCategory>"),
            ("CraftIngredients", "bTObjArray<class gCCraftIngredient>"),
            ("RequiredSkills", "bTObjArray<class gCSkillValue>"),
            ("ResultAmount", "long"),
            ("ResultItem", "eCTemplateEntityProxy"),
        ],
        "gCCastInfo_PS" => &[
            ("CastAmmo", "eCTemplateEntityProxy"),
            ("CastFail", "eCTemplateEntityProxy"),
            ("CastInfo", "bCString"),
            ("CastItem", "eCTemplateEntityProxy"),
            ("ConsumeItem", "bool"),
            ("FocusMode", "bCString"),
            ("ManaCost", "long"),
            ("StartTask", "bCString"),
        ],
        _ => unreachable!(),
    };
    exact_fields(class, &body.props, strings, expected, &[])
}

/// The property list must be exactly `required` plus any subset of `optional`, in any order.
fn exact_fields(
    class: &str,
    props: &crate::props::Properties,
    strings: &[String],
    required: &[(&str, &str)],
    optional: &[(&str, &str)],
) -> Result<()> {
    let mut count = 0;
    for (&(name, ty), needed) in required
        .iter()
        .map(|f| (f, true))
        .chain(optional.iter().map(|f| (f, false)))
    {
        let Some(property) = props.get(strings, name) else {
            if needed {
                return Err(format!("{class}: missing {name}"));
            }
            continue;
        };
        count += 1;
        if strings.get(property.ty.0 as usize).map(String::as_str) != Some(ty) {
            return Err(format!("{class}.{name}: expected {ty}"));
        }
        if matches!(
            property.typed(strings).map_err(|e| e.to_string())?,
            Value::Opaque { .. }
        ) {
            return Err(format!("{class}.{name}: unreadable value"));
        }
    }
    if props.list.len() != count {
        return Err(format!(
            "{class}: incomplete/unreviewed gameplay property list"
        ));
    }
    Ok(())
}

fn enum_value(props: &crate::props::Properties, strings: &[String], field: &str) -> Result<u32> {
    match props.typed(strings, field).map_err(|e| e.to_string())? {
        Value::Enum { value, .. } => Ok(value),
        _ => Err(format!("{field}: expected enum")),
    }
}

const ITEM_FIELDS: &[(&str, &str)] = &[
    ("Amount", "long"),
    ("CanEquipScript", "eCScriptProxyScript"),
    ("Category", "bTPropertyContainer<enum gEItemCategory>"),
    ("Dropped", "bool"),
    ("EffectMaterial", "bCString"),
    ("EquipScript", "eCScriptProxyScript"),
    ("GoldValue", "long"),
    ("HoldOffset", "bCVector"),
    ("HoldType", "bTPropertyContainer<enum gEItemHoldType>"),
    ("IconImage", "eCGuiBitmapProxy2"),
    ("ItemInventory", "eCTemplateEntityProxy"),
    ("ItemWorld", "eCTemplateEntityProxy"),
    ("MissionItem", "bool"),
    ("ModifySkills", "bTObjArray<class gCModifySkill>"),
    ("Permanent", "bool"),
    ("RequiredSkills", "bTObjArray<class gCSkillValue>"),
    ("SortValue", "long"),
    ("Spell", "eCTemplateEntityProxy"),
    ("UnEquipScript", "eCScriptProxyScript"),
    ("UseType", "bTPropertyContainer<enum gEItemUseType>"),
];
const ITEM_OPTIONAL: &[(&str, &str)] = &[
    ("CombatHitRangeOffset", "float"),
    ("IsDangerousWeapon", "bool"),
];
const INTERACTION_FIELDS: &[(&str, &str)] = &[
    ("AttachedSlotScript", "eCScriptProxyScript"),
    ("CanAttachSlotScript", "eCScriptProxyScript"),
    ("DamageScript", "eCScriptProxyScript"),
    ("DetachedSlotScript", "eCScriptProxyScript"),
    ("EnterROIScript", "eCScriptProxyScript"),
    ("ExitROIScript", "eCScriptProxyScript"),
    ("FocusNameBone", "bCString"),
    ("FocusNameType", "bTPropertyContainer<enum gEFocusNameType>"),
    ("FocusPriority", "bTPropertyContainer<enum gEFocusPriority>"),
    ("FocusPriorityScript", "eCScriptProxyScript"),
    ("FocusViewOffset", "bCVector"),
    ("FocusWorldOffset", "bCVector"),
    ("GroundBias", "bool"),
    ("InteractionCounter", "int"),
    ("IntersectScript", "eCScriptProxyScript"),
    ("Owner", "eCEntityProxy"),
    ("RoutineTask", "gCScriptProxyAIState"),
    ("Slots", "bTObjArray<class gCInteractionSlot>"),
    ("Spell", "eCTemplateEntityProxy"),
    ("TouchScript", "eCScriptProxyScript"),
    ("TriggerScript", "eCScriptProxyScript"),
    ("UntouchScript", "eCScriptProxyScript"),
    ("UntriggerScript", "eCScriptProxyScript"),
    ("UseType", "bTPropertyContainer<enum gEInteractionUseType>"),
];
const INTERACTION_OPTIONAL: &[(&str, &str)] = &[("RoomChangedScript", "eCScriptProxyScript")];
const NESTED_INTERACTION_FIELDS: &[(&str, &str)] = &[
    ("CanInteractScript", "eCScriptProxyScript"),
    ("InteractScript", "gCScriptProxyAIFunction"),
    ("PostInteractScript", "eCScriptProxyScript"),
    ("PreInteractScript", "gCScriptProxyAIFunction"),
    ("Type", "bTPropertyContainer<enum gEInteractionType>"),
];

/// Template targets that must be Item templates: recipe ingredients/result (Script.dll
/// GetIngredientItem/GetResultItem), Item.ItemInventory and Lock.Key. The mounted corpus has
/// no other target class for these 664 + 46 sites (notes/gameplay-base-review.md,
/// notes/gameplay-lock-review.md).
/// Edited Item/Interaction donors: exact schema, and no reference fields without a reviewed
/// target policy (all are null in the mounted corpus).
pub(super) fn validate_base_edit(entry: &Entry, strings: &[String]) -> Result<()> {
    validate_base(entry, strings)?;
    let class = entry.class_name(strings)?;
    let fields: &[&str] = match class {
        "gCItem_PS" => &["ItemWorld", "Spell"],
        _ => &["Owner", "Spell"],
    };
    let props = &entry.object.body.as_ref().unwrap().props;
    for field in fields {
        if !matches!(
            props.typed(strings, field).map_err(|e| e.to_string())?,
            Value::EntityProxy(None)
        ) {
            return Err(format!(
                "{class}.{field}: reference target policy not reviewed"
            ));
        }
    }
    Ok(())
}

pub(super) fn item_template_targets(
    entry: &Entry,
    strings: &[String],
) -> Result<BTreeSet<[u8; 16]>> {
    let class = entry.class_name(strings)?;
    let fields: &[&str] = match class {
        "gCRecipe_PS" => &["CraftIngredients", "ResultItem"],
        "gCItem_PS" => &["ItemInventory"],
        // CanOpenLock/Unlock look the key up in the actor's inventory (PSInventory::HasItems).
        "gCLock_PS" => &["Key"],
        "gCInventory_PS" => {
            return super::inventory::item_template_targets(&entry.object, strings);
        }
        _ => &[],
    };
    let props = &entry.object.body.as_ref().unwrap().props;
    let mut out = BTreeSet::new();
    for field in fields {
        let property = props
            .get(strings, field)
            .ok_or_else(|| format!("{class}: missing {field}"))?;
        let value = property.typed(strings).map_err(|e| e.to_string())?;
        template_targets(&value, &strings[property.ty.0 as usize], &mut out)?;
    }
    Ok(out)
}
fn template_targets(value: &Value, ty: &str, out: &mut BTreeSet<[u8; 16]>) -> Result<()> {
    match value {
        Value::EntityProxy(Some(id)) if ty == "eCTemplateEntityProxy" => {
            out.insert(id.guid);
        }
        Value::EntityProxy(Some(_)) => return Err(format!("{ty}: unexpected item reference")),
        Value::Array(items) => {
            let crate::value::Kind::Array { element, .. } = crate::value::Kind::of(ty) else {
                return Err("missing array reference schema".into());
            };
            for item in items {
                template_targets(&item.value, &element, out)?;
            }
        }
        Value::Object(object) => {
            for field in object.fields() {
                template_targets(field.value(), field.type_name(), out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Strict schema of the Item/Interaction base sets (notes/gameplay-base-review.md).
/// Schema only: owner, peer, template and save-relevance policies are separate guards.
pub(super) fn validate_base(entry: &Entry, strings: &[String]) -> Result<()> {
    let class = entry.class_name(strings)?;
    let body = entry.object.body.as_ref().unwrap();
    let ClassData::Raw(raw) = &body.data else {
        return Err(format!("{class}: class data must be raw"));
    };
    match class {
        "gCItem_PS" => {
            // Item OnRead 0x8c5850: u16 version, u32, cached bool. The bool byte is kept
            // verbatim: 61 stock payloads store 99 there.
            if body.class_version != 57 || raw.len() != 7 || raw[..6] != [57, 0, 0, 0, 0, 0] {
                return Err("gCItem_PS: unreviewed class-data version/layout".into());
            }
            exact_fields(class, &body.props, strings, ITEM_FIELDS, ITEM_OPTIONAL)
        }
        "gCInteraction_PS" => {
            let version = body.class_version;
            if !(86..=88).contains(&version) {
                return Err(format!(
                    "gCInteraction_PS: unreviewed class version {version}"
                ));
            }
            exact_fields(
                class,
                &body.props,
                strings,
                INTERACTION_FIELDS,
                INTERACTION_OPTIONAL,
            )?;
            // OnRead 0x8b9609-0x8b9625 maps pre-88 FocusPriority through an unchecked
            // three-entry table.
            if version < 88 && enum_value(&body.props, strings, "FocusPriority")? > 2 {
                return Err(
                    "gCInteraction_PS: legacy FocusPriority outside the native 0..2 table".into(),
                );
            }
            let mut reader = crate::bin_io::Reader::new(raw);
            if reader.u16().map_err(|e| e.to_string())? != version {
                return Err("gCInteraction_PS: class-data version differs".into());
            }
            let count = reader.u32().map_err(|e| e.to_string())?;
            if count as usize > reader.remaining() / 3 {
                return Err("gCInteraction_PS: invalid interaction count".into());
            }
            for _ in 0..count {
                let nested =
                    PropertyObject::read(&mut reader, strings).map_err(|e| e.to_string())?;
                // OnRead dereferences the accessor cast at 0x8b96b8 without a null check.
                let ok = nested.class(strings) == "gCInteraction"
                    && nested.body.as_ref().is_some_and(|b| {
                        b.class_version == 1 && matches!(&b.data, ClassData::Raw(r) if r == &[1, 0])
                    });
                if !ok {
                    return Err(
                        "gCInteraction_PS: nested accessor is not a reviewed gCInteraction".into(),
                    );
                }
                super::validate_object(&nested, strings)?;
                let props = &nested.body.as_ref().unwrap().props;
                exact_fields(
                    "gCInteraction",
                    props,
                    strings,
                    NESTED_INTERACTION_FIELDS,
                    &[],
                )?;
            }
            if reader.remaining() != 0 {
                return Err("gCInteraction_PS: trailing class data".into());
            }
            Ok(())
        }
        _ => Err(format!("{class}: not a gameplay base set")),
    }
}

const LOCK_FIELDS: &[(&str, &str)] = &[
    ("Difficulty", "int"),
    ("Key", "eCTemplateEntityProxy"),
    ("OnLockStatusChanged", "eCScriptProxyScript"),
    ("Status", "bTPropertyContainer<enum gELockStatus>"),
];

/// Native combination length, GetLockCombinationCount 0x8d1f40: clamp(2 * Difficulty + 2, 0, 8).
pub fn lock_combination_count(difficulty: i32) -> usize {
    difficulty.saturating_mul(2).saturating_add(2).clamp(0, 8) as usize
}

/// Strict gCLock_PS schema (notes/gameplay-lock-review.md). OnRead 0x8d13d0: u16 version, then
/// for version > 1 eight u32 combination steps (gELockCombi 0/1) at +0x50. Steps past the
/// native combination count are stale generator output and are kept verbatim.
pub(super) fn validate_lock(entry: &Entry, strings: &[String]) -> Result<()> {
    let body = entry.object.body.as_ref().unwrap();
    let ClassData::Raw(raw) = &body.data else {
        return Err("gCLock_PS: class data must be raw".into());
    };
    if body.class_version != 2 || raw.len() != 34 || raw[..2] != [2, 0] {
        return Err("gCLock_PS: unreviewed class-data version/layout".into());
    }
    if raw[2..]
        .chunks(4)
        .any(|w| u32::from_le_bytes(w.try_into().unwrap()) > 1)
    {
        return Err("gCLock_PS: combination step outside gELockCombi 0..1".into());
    }
    exact_fields("gCLock_PS", &body.props, strings, LOCK_FIELDS, &[])?;
    if enum_value(&body.props, strings, "Status")? > 1 {
        return Err("gCLock_PS: Status outside gELockStatus".into());
    }
    Ok(())
}

/// Combination as the native generator 0x8d1450 leaves it: the first `count` steps hold
/// exactly count/2 of each direction. The Poor/Medium/Rich animated chest templates break
/// this (their layer instances do not); stock edits keep them verbatim, but new donors must
/// be consistent.
pub(super) fn validate_lock_combination(entry: &Entry, strings: &[String]) -> Result<()> {
    let body = entry.object.body.as_ref().unwrap();
    let Value::Integer(difficulty) = body
        .props
        .typed(strings, "Difficulty")
        .map_err(|e| e.to_string())?
    else {
        return Err("gCLock_PS.Difficulty: expected integer".into());
    };
    let ClassData::Raw(raw) = &body.data else {
        unreachable!("validated layout")
    };
    let count = lock_combination_count(difficulty as i32);
    let ones = raw[2..2 + count * 4]
        .chunks(4)
        .filter(|w| w[0] == 1)
        .count();
    if ones * 2 != count {
        return Err("gCLock_PS: combination does not match Difficulty".into());
    }
    Ok(())
}

/// Read-only Lock checks for inspection and corpus surveys; does not authorize edits.
/// Returns whether the combination matches the native generator for its Difficulty.
pub fn check_lock_schema(object: &PropertyObject, strings: &[String]) -> Result<bool> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    let entry = Entry {
        version: body.class_version,
        class: None,
        object: object.clone(),
        magic: 0,
    };
    validate_lock(&entry, strings)?;
    super::validate_object(object, strings)?;
    Ok(validate_lock_combination(&entry, strings).is_ok())
}

/// Read-only schema check for inspection and corpus surveys; does not authorize edits.
pub fn check_base_schema(object: &PropertyObject, strings: &[String]) -> Result<()> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    validate_base(
        &Entry {
            version: body.class_version,
            class: None,
            object: object.clone(),
            magic: 0,
        },
        strings,
    )?;
    super::validate_object(object, strings)
}

/// Script names of an Interaction set: root script fields and nested gCInteraction accessors.
fn interaction_scripts(entry: &Entry, strings: &[String]) -> Result<Vec<String>> {
    validate_base(entry, strings)?;
    let body = entry.object.body.as_ref().unwrap();
    let mut out = Vec::new();
    let mut add = |props: &crate::props::Properties| -> Result<()> {
        for property in &props.list {
            match property.typed(strings).map_err(|e| e.to_string())? {
                Value::StringProxy(Some(name)) | Value::String(name) => out.push(name),
                _ => {}
            }
        }
        Ok(())
    };
    add(&body.props)?;
    let ClassData::Raw(raw) = &body.data else {
        unreachable!("validated layout")
    };
    let mut reader = crate::bin_io::Reader::new(raw);
    reader.u16().map_err(|e| e.to_string())?;
    for _ in 0..reader.u32().map_err(|e| e.to_string())? {
        let nested = PropertyObject::read(&mut reader, strings).map_err(|e| e.to_string())?;
        add(&nested.body.as_ref().unwrap().props)?;
    }
    Ok(out)
}

/// Read-only script names of a strictly valid Interaction set, for corpus surveys.
pub fn interaction_script_names(
    object: &PropertyObject,
    strings: &[String],
) -> Result<Vec<String>> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    interaction_scripts(
        &Entry {
            version: body.class_version,
            class: None,
            object: object.clone(),
            magic: 0,
        },
        strings,
    )
}

/// `changed`: classes the edit adds/removes/replaces. When it touches Interaction or the
/// Lock/Inventory, the script rules are rechecked on the strictly validated Interaction; other
/// edits keep these sets byte-identical.
pub(super) fn validate_owner(
    entries: &[Entry],
    strings: &[String],
    changed: &[&str],
) -> Result<()> {
    let get = |class: &str| entries.iter().find(|e| e.object.class(strings) == class);
    let touched = |class: &str| changed.contains(&class) || changed.contains(&"gCInteraction_PS");
    // Every mounted Item/Lock/Inventory owner has an Interaction; Dialog/NavOffset/Damage only
    // appear next to one in the corpus (property-set inventory). Removing it is refused.
    if get("gCInteraction_PS").is_none() {
        if let Some(entry) = entries.iter().find(|e| {
            let class = e.object.class(strings);
            leaf(class)
                || lock(class)
                || inventory(class)
                || (retained_peer(class) && class != "eCRigidBody_PS")
        }) {
            return Err(format!(
                "{}: requires gCInteraction_PS",
                entry.object.class(strings)
            ));
        }
    }
    // FilterStackIndex and Attach/DetachItemFromSkeleton dereference an NPC's Inventory
    // unchecked. 2696 mounted NPC owners have one; the 3 without (Inferno and Tideworm special
    // monsters, one test-level entity) are not editable owners and may only gain one.
    if get("gCNPC_PS").is_some() && get("gCInventory_PS").is_none() {
        return Err("gCNPC_PS: requires gCInventory_PS".into());
    }
    // Mounted Inventory owners are NPCs and containers, never Item entities (which inventories
    // hold by template).
    if get("gCInventory_PS").is_some() && get("gCItem_PS").is_some() {
        return Err("gCInventory_PS: owner with gCItem_PS not reviewed".into());
    }
    let state_graph_script = |s: &str| STATE_GRAPH_SCRIPTS.iter().any(|(n, _)| *n == s);
    for (class, needs) in [
        (
            "gCLock_PS",
            &(|s: &str| LOCK_SCRIPTS.contains(&s)) as &dyn Fn(&str) -> bool,
        ),
        ("gCInventory_PS", &|s: &str| INVENTORY_SCRIPTS.contains(&s)),
        ("gCStateGraph_PS", &state_graph_script),
    ] {
        if get(class).is_some() || !touched(class) {
            continue;
        }
        if let Some(interaction) = get("gCInteraction_PS") {
            if let Some(script) = interaction_scripts(interaction, strings)?
                .into_iter()
                .find(|s| needs(s))
            {
                return Err(format!("gCInteraction_PS script {script} requires {class}"));
            }
        }
    }
    for entry in entries.iter().filter(|e| leaf(e.object.class(strings))) {
        validate_leaf(entry, strings)?;
        let class = entry.object.class(strings);
        let interaction =
            get("gCInteraction_PS").ok_or_else(|| format!("{class}: requires gCInteraction_PS"))?;
        let props = &interaction.object.body.as_ref().unwrap().props;
        let Value::Enum { name, value } =
            props.typed(strings, "UseType").map_err(|e| e.to_string())?
        else {
            return Err("gCInteraction_PS.UseType: expected enum".into());
        };
        if name != "gEInteractionUseType" {
            return Err("gCInteraction_PS.UseType: unexpected enum domain".into());
        }
        if class == "gCBook_PS" && value == 12 {
            continue;
        }
        if get("gCItem_PS").is_none() {
            return Err(format!(
                "{class}: requires gCItem_PS (except Bookstand books)"
            ));
        }
        // Current packed/mounted owners use Item or None for inventory-only magic templates.
        if value > 1 {
            return Err(format!(
                "{class}: unsupported owner interaction UseType {value}"
            ));
        }
    }
    Ok(())
}
