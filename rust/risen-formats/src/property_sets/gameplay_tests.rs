use super::*;
use crate::props::{ObjectBody, Properties, Property};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}
fn default_value(strings: &mut Vec<String>, ty: &str, enum_value: u32) -> Vec<u8> {
    match ty {
        "long" | "int" | "float" => vec![0; 4],
        "bool" => vec![0],
        "bCVector" => vec![0; 12],
        "bCString" | "eCGuiBitmapProxy2" => intern(strings, "").0.to_le_bytes().to_vec(),
        _ if ty.ends_with("Proxy")
            || ty.starts_with("eCScriptProxy")
            || ty.starts_with("gCScriptProxy") =>
        {
            vec![1, 0, 0]
        }
        _ if ty.starts_with("bTObjArray<") => vec![1, 0, 0, 0, 0],
        _ if ty.starts_with("bTPropertyContainer<enum ") => {
            [vec![1, 0], enum_value.to_le_bytes().to_vec()].concat()
        }
        _ => unreachable!("{ty}"),
    }
}
fn properties(strings: &mut Vec<String>, fields: &[(&str, &str)]) -> Vec<Property> {
    fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(strings, name),
            ty: intern(strings, ty),
            version: 30,
            value: default_value(strings, ty, 0),
        })
        .collect()
}
fn object(
    strings: &mut Vec<String>,
    class: &str,
    version: u16,
    list: Vec<Property>,
    data: Vec<u8>,
) -> PropertyObject {
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: version,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(data),
        }),
    }
}
fn check(strings: &[String], object: &PropertyObject) -> Result<()> {
    check_base_schema(object, strings)
}
fn set_field(strings: &mut Vec<String>, object: &mut PropertyObject, name: &str, value: Vec<u8>) {
    let name = intern(strings, name);
    let body = object.body.as_mut().unwrap();
    body.props
        .list
        .iter_mut()
        .find(|p| p.name == name)
        .unwrap()
        .value = value;
}
fn remove_field(strings: &mut Vec<String>, object: &mut PropertyObject, name: &str) {
    let name = intern(strings, name);
    object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .retain(|p| p.name != name);
}
fn raw(object: &mut PropertyObject) -> &mut Vec<u8> {
    let ClassData::Raw(raw) = &mut object.body.as_mut().unwrap().data else {
        unreachable!()
    };
    raw
}

fn item(strings: &mut Vec<String>) -> PropertyObject {
    let list = properties(strings, &[ITEM_FIELDS, ITEM_OPTIONAL].concat());
    object(strings, "gCItem_PS", 57, list, vec![57, 0, 0, 0, 0, 0, 1])
}
fn nested(strings: &mut Vec<String>) -> PropertyObject {
    let list = properties(strings, NESTED_INTERACTION_FIELDS);
    object(strings, "gCInteraction", 1, list, vec![1, 0])
}
fn interaction(
    strings: &mut Vec<String>,
    version: u16,
    accessors: &[PropertyObject],
) -> PropertyObject {
    let mut w = Writer::default();
    w.u16(version);
    w.u32(accessors.len() as u32);
    for accessor in accessors {
        accessor.write(&mut w);
    }
    let list = properties(
        strings,
        &[INTERACTION_FIELDS, INTERACTION_OPTIONAL].concat(),
    );
    object(strings, "gCInteraction_PS", version, list, w.buf)
}

#[test]
fn item_schema_accepts_stock_shapes_and_refuses_changed_fields_or_layout() {
    let mut strings = Vec::new();
    let base = item(&mut strings);
    check(&strings, &base).unwrap();
    // Optional fields may be absent; historical cached-bool payloads stay accepted verbatim.
    for optional in ["CombatHitRangeOffset", "IsDangerousWeapon"] {
        let mut o = base.clone();
        remove_field(&mut strings, &mut o, optional);
        check(&strings, &o).unwrap();
    }
    let mut o = base.clone();
    raw(&mut o)[6] = 99;
    check(&strings, &o).unwrap();

    let mut o = base.clone();
    remove_field(&mut strings, &mut o, "IconImage");
    assert!(
        check(&strings, &o)
            .unwrap_err()
            .contains("missing IconImage")
    );
    let mut o = base.clone();
    let extra = properties(&mut strings, &[("Unreviewed", "long")]);
    o.body.as_mut().unwrap().props.list.extend(extra);
    assert!(check(&strings, &o).unwrap_err().contains("property list"));
    let mut o = base.clone();
    let ty = intern(&mut strings, "bCString");
    let name = intern(&mut strings, "Amount");
    let body = o.body.as_mut().unwrap();
    let p = body.props.list.iter_mut().find(|p| p.name == name).unwrap();
    p.ty = ty;
    p.value = intern(&mut strings, "").0.to_le_bytes().to_vec();
    assert!(
        check(&strings, &o)
            .unwrap_err()
            .contains("Amount: expected long")
    );
    for (i, byte) in [(0, 56), (2, 1), (5, 1)] {
        let mut o = base.clone();
        raw(&mut o)[i] = byte;
        assert!(check(&strings, &o).unwrap_err().contains("layout"));
    }
    let mut o = base.clone();
    raw(&mut o).push(0);
    assert!(check(&strings, &o).unwrap_err().contains("layout"));
}

#[test]
fn interaction_schema_checks_versions_legacy_focus_and_exact_nested_accessors() {
    let mut strings = Vec::new();
    let accessor = nested(&mut strings);
    for version in [86, 87, 88] {
        let o = interaction(&mut strings, version, &[]);
        check(&strings, &o).unwrap();
        let o = interaction(&mut strings, version, &[accessor.clone(), accessor.clone()]);
        check(&strings, &o).unwrap();
    }
    let mut o = interaction(&mut strings, 88, std::slice::from_ref(&accessor));
    remove_field(&mut strings, &mut o, "RoomChangedScript");
    check(&strings, &o).unwrap();
    for version in [85, 89] {
        let o = interaction(&mut strings, version, &[]);
        assert!(check(&strings, &o).unwrap_err().contains("class version"));
    }
    // Pre-88 FocusPriority indexes {0,3,4} without a bound check; 88 stores the value itself.
    let focus = default_value(&mut strings, "bTPropertyContainer<enum gEFocusPriority>", 3);
    for (version, ok) in [(86, false), (87, false), (88, true)] {
        let mut o = interaction(&mut strings, version, &[]);
        set_field(&mut strings, &mut o, "FocusPriority", focus.clone());
        assert_eq!(check(&strings, &o).is_ok(), ok, "{version}");
    }
    let mut o = interaction(&mut strings, 87, &[]);
    let focus = default_value(&mut strings, "bTPropertyContainer<enum gEFocusPriority>", 2);
    set_field(&mut strings, &mut o, "FocusPriority", focus);
    check(&strings, &o).unwrap();

    let mut o = interaction(&mut strings, 88, &[]);
    raw(&mut o)[0] = 87;
    assert!(check(&strings, &o).unwrap_err().contains("version differs"));
    let mut o = interaction(&mut strings, 88, &[]);
    raw(&mut o)[2] = 1;
    assert!(check(&strings, &o).unwrap_err().contains("count"));
    let mut o = interaction(&mut strings, 88, std::slice::from_ref(&accessor));
    raw(&mut o).push(0);
    assert!(check(&strings, &o).unwrap_err().contains("trailing"));

    let mut wrong_class = accessor.clone();
    wrong_class.body.as_mut().unwrap().class = intern(&mut strings, "gCInteractionSlot");
    let mut wrong_version = accessor.clone();
    wrong_version.body.as_mut().unwrap().class_version = 2;
    let mut wrong_data = accessor.clone();
    *raw(&mut wrong_data) = vec![1, 1];
    for bad in [wrong_class, wrong_version, wrong_data] {
        let o = interaction(&mut strings, 88, &[accessor.clone(), bad]);
        assert!(check(&strings, &o).unwrap_err().contains("nested accessor"));
    }
    let mut missing = accessor.clone();
    remove_field(&mut strings, &mut missing, "Type");
    let o = interaction(&mut strings, 88, &[missing]);
    assert!(
        check(&strings, &o)
            .unwrap_err()
            .contains("gCInteraction: missing Type")
    );
    let mut empty = accessor.clone();
    empty.body = None;
    let o = interaction(&mut strings, 88, &[empty]);
    assert!(check(&strings, &o).is_err());
}

#[test]
fn base_schema_rejects_other_classes() {
    let mut strings = Vec::new();
    let o = object(&mut strings, "gCBook_PS", 1, vec![], vec![1, 0]);
    assert!(
        check(&strings, &o)
            .unwrap_err()
            .contains("not a gameplay base set")
    );
}

fn lock(strings: &mut Vec<String>, difficulty: i32, steps: [u32; 8]) -> PropertyObject {
    let mut list = properties(strings, LOCK_FIELDS);
    list[0].value = difficulty.to_le_bytes().to_vec();
    let data = [2u16.to_le_bytes().to_vec()]
        .into_iter()
        .chain(steps.map(|s| s.to_le_bytes().to_vec()))
        .flatten()
        .collect();
    object(strings, "gCLock_PS", 2, list, data)
}

#[test]
fn lock_combination_count_matches_native_clamp() {
    let counts: Vec<_> = (-2..=5).map(lock_combination_count).collect();
    assert_eq!(counts, [0, 0, 2, 4, 6, 8, 8, 8]);
    assert_eq!(lock_combination_count(i32::MIN), 0);
    assert_eq!(lock_combination_count(i32::MAX), 8);
}

#[test]
fn lock_schema_keeps_stale_steps_and_reports_generator_consistency() {
    let mut strings = Vec::new();
    // Difficulty 1: four balanced steps, the stale tail is kept as authored.
    let base = lock(&mut strings, 1, [1, 0, 0, 1, 1, 1, 0, 0]);
    assert!(check_lock_schema(&base, &strings).unwrap());
    // Valid layout, but the prefix is not what the native generator writes.
    let o = lock(&mut strings, 2, [0, 1, 1, 0, 0, 0, 0, 0]);
    assert!(!check_lock_schema(&o, &strings).unwrap());
    // Unpickable locks (Difficulty -1) need no balanced prefix.
    let o = lock(&mut strings, -1, [1, 1, 1, 0, 0, 0, 0, 0]);
    assert!(check_lock_schema(&o, &strings).unwrap());

    let o = lock(&mut strings, 1, [2, 0, 0, 1, 0, 0, 0, 0]);
    let error = check_lock_schema(&o, &strings).unwrap_err();
    assert!(error.contains("gELockCombi"), "{error}");
    let mut o = base.clone();
    raw(&mut o).push(0);
    let error = check_lock_schema(&o, &strings).unwrap_err();
    assert!(error.contains("layout"), "{error}");
    let mut o = base.clone();
    o.body.as_mut().unwrap().class_version = 1;
    assert!(check_lock_schema(&o, &strings).is_err());
    let mut o = base.clone();
    remove_field(&mut strings, &mut o, "Key");
    let error = check_lock_schema(&o, &strings).unwrap_err();
    assert!(error.contains("missing Key"), "{error}");
    let mut o = base.clone();
    set_field(&mut strings, &mut o, "Status", vec![1, 0, 2, 0, 0, 0]);
    let error = check_lock_schema(&o, &strings).unwrap_err();
    assert!(error.contains("gELockStatus"), "{error}");
}

fn entry(object: PropertyObject) -> Entry {
    Entry {
        version: object.body.as_ref().unwrap().class_version,
        class: None,
        object,
        magic: 0,
    }
}

#[test]
fn lock_owner_rules_follow_lock_reading_scripts_and_interaction() {
    let mut strings = Vec::new();
    let mut door = nested(&mut strings);
    let script = intern(&mut strings, "Interact_Player_SwingDoor").0;
    let value = [vec![1, 0, 1], script.to_le_bytes().to_vec()].concat();
    set_field(&mut strings, &mut door, "InteractScript", value);
    let door = entry(interaction(&mut strings, 88, &[door]));
    let accessor = nested(&mut strings);
    let plain = entry(interaction(&mut strings, 88, &[accessor]));
    let lock = entry(lock(&mut strings, 1, [1, 0, 0, 1, 0, 0, 0, 0]));

    validate_owner(&[door.clone(), lock.clone()], &strings, &["gCLock_PS"]).unwrap();
    validate_owner(&[plain.clone(), lock.clone()], &strings, &["gCLock_PS"]).unwrap();
    validate_owner(std::slice::from_ref(&plain), &strings, &["gCLock_PS"]).unwrap();
    // A missing Lock reads as Locked: the door script could never open it.
    let error = validate_owner(std::slice::from_ref(&door), &strings, &["gCLock_PS"]).unwrap_err();
    // Edits of other sets keep both Lock and Interaction byte-identical.
    validate_owner(std::slice::from_ref(&door), &strings, &[]).unwrap();
    assert!(
        error.contains("Interact_Player_SwingDoor requires gCLock_PS"),
        "{error}"
    );
    let error = validate_owner(std::slice::from_ref(&lock), &strings, &["gCLock_PS"]).unwrap_err();
    assert!(
        error.contains("gCLock_PS: requires gCInteraction_PS"),
        "{error}"
    );
}

#[test]
fn inventory_owner_rules_follow_npc_sites_and_inventory_reading_scripts() {
    let mut strings = Vec::new();
    let mut chest = nested(&mut strings);
    let script = intern(&mut strings, "PreInteract_Player_Chest").0;
    let value = [vec![1, 0, 1], script.to_le_bytes().to_vec()].concat();
    set_field(&mut strings, &mut chest, "PreInteractScript", value);
    let chest = entry(interaction(&mut strings, 88, &[chest]));
    let accessor = nested(&mut strings);
    let plain = entry(interaction(&mut strings, 88, &[accessor]));
    // The owner rules look at class presence only; payloads are checked by their own schemas.
    let inventory = entry(object(&mut strings, "gCInventory_PS", 212, Vec::new(), vec![]));
    let npc = entry(object(&mut strings, "gCNPC_PS", 1, Vec::new(), vec![]));
    let changed: &[&str] = &["gCInventory_PS"];

    validate_owner(&[chest.clone(), inventory.clone()], &strings, changed).unwrap();
    validate_owner(std::slice::from_ref(&plain), &strings, changed).unwrap();
    let error = validate_owner(std::slice::from_ref(&chest), &strings, changed).unwrap_err();
    assert!(
        error.contains("PreInteract_Player_Chest requires gCInventory_PS"),
        "{error}"
    );
    // Replacing the Interaction rechecks the rule; unrelated edits keep both sets unchanged.
    let interaction: &[&str] = &["gCInteraction_PS"];
    assert!(validate_owner(std::slice::from_ref(&chest), &strings, interaction).is_err());
    validate_owner(std::slice::from_ref(&chest), &strings, &["gCBook_PS"]).unwrap();
    // Unchecked native NPC sites make the Inventory mandatory for every NPC edit.
    validate_owner(&[plain.clone(), npc.clone(), inventory.clone()], &strings, changed).unwrap();
    let error = validate_owner(&[plain.clone(), npc], &strings, &[]).unwrap_err();
    assert!(error.contains("gCNPC_PS: requires gCInventory_PS"), "{error}");
    let item = entry(object(&mut strings, "gCItem_PS", 57, Vec::new(), vec![]));
    let error = validate_owner(&[plain.clone(), item, inventory.clone()], &strings, changed)
        .unwrap_err();
    assert!(error.contains("owner with gCItem_PS"), "{error}");
    let error = validate_owner(std::slice::from_ref(&inventory), &strings, changed).unwrap_err();
    assert!(
        error.contains("gCInventory_PS: requires gCInteraction_PS"),
        "{error}"
    );
}

#[test]
fn state_graph_owner_rules_keep_names_scripts_and_mover() {
    use super::super::state_graph::tests::resolved_graph;
    let mut strings = Vec::new();
    let mut lever = nested(&mut strings);
    let script = intern(&mut strings, "Interact_Player_Lever").0;
    let value = [vec![1, 0, 1], script.to_le_bytes().to_vec()].concat();
    set_field(&mut strings, &mut lever, "InteractScript", value);
    let lever = entry(interaction(&mut strings, 88, &[lever]));
    let accessor = nested(&mut strings);
    let plain = entry(interaction(&mut strings, 88, &[accessor]));
    let up_down = entry(resolved_graph(&mut strings, &["Up", "Down"], false));
    let on_off = entry(resolved_graph(&mut strings, &["On", "Off"], false));
    let wider = entry(resolved_graph(
        &mut strings,
        &["Up", "Down", "Broken"],
        false,
    ));
    let animated = entry(resolved_graph(&mut strings, &["Up", "Down"], true));
    let mover = entry(object(&mut strings, "eCMover_PS", 1, Vec::new(), vec![]));
    let changed: &[&str] = &["gCStateGraph_PS"];

    // The lever script switches its own graph: it needs the graph and, when added, both names.
    validate_owner(&[lever.clone(), up_down.clone()], &strings, changed).unwrap();
    let error = validate_owner(std::slice::from_ref(&lever), &strings, changed).unwrap_err();
    assert!(
        error.contains("Interact_Player_Lever requires gCStateGraph_PS"),
        "{error}"
    );
    validate_owner(std::slice::from_ref(&plain), &strings, changed).unwrap();
    validate_state_graph_change(None, &[lever.clone(), up_down.clone()], &strings).unwrap();
    let error =
        validate_state_graph_change(None, &[lever.clone(), on_off.clone()], &strings).unwrap_err();
    assert!(
        error.contains("Interact_Player_Lever needs state"),
        "{error}"
    );
    validate_state_graph_change(None, &[plain.clone(), on_off.clone()], &strings).unwrap();
    // Replacements keep every state name (saves restore the current state by name).
    validate_state_graph_change(Some(&up_down), &[plain.clone(), wider.clone()], &strings).unwrap();
    let error =
        validate_state_graph_change(Some(&wider), &[plain.clone(), up_down.clone()], &strings)
            .unwrap_err();
    assert!(error.contains("drops state \"Broken\""), "{error}");
    // PlayAni drives eCMover_PS; a graph that already animated without one may stay so.
    let error = validate_state_graph_change(None, &[plain.clone(), animated.clone()], &strings)
        .unwrap_err();
    assert!(error.contains("PlayAni requires eCMover_PS"), "{error}");
    validate_state_graph_change(None, &[plain.clone(), animated.clone(), mover], &strings).unwrap();
    validate_state_graph_change(
        Some(&animated),
        &[plain.clone(), animated.clone()],
        &strings,
    )
    .unwrap();
    // Quest scripts switch some owners by entity name.
    validate_state_graph_removal("Obj_EVT_Lever_Test").unwrap();
    let error = validate_state_graph_removal("MainDoor_Monastery").unwrap_err();
    assert!(error.contains("by name"), "{error}");
}
