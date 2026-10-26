use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}
fn fields(strings: &mut Vec<String>, fields: &[Field]) -> Vec<Property> {
    fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(strings, name),
            ty: intern(strings, ty),
            version: 30,
            value: match ty {
                "bool" => vec![0],
                "long" | "float" => vec![0; 4],
                "bTObjArray<class gCSkillRange>" => vec![1, 0, 0, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect()
}
fn fixture(layout: DialogLayout) -> (PropertyObject, Vec<String>) {
    let mut strings = vec!["".into()];
    let list = fields(
        &mut strings,
        if layout == DialogLayout::Current {
            CURRENT
        } else {
            LEGACY
        },
    );
    let o = PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(&mut strings, "gCDialog_PS"),
            unknown3: 1,
            unknown4: 0,
            class_version: 1,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(vec![1, 0]),
        }),
    };
    (o, strings)
}
fn field<'a>(o: &'a mut PropertyObject, strings: &[String], name: &str) -> &'a mut Property {
    o.body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == name)
        .unwrap()
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}
fn skills(strings: &mut Vec<String>, which: usize) -> Vec<u8> {
    let mut list = fields(strings, RANGE);
    list[0].value = 2i32.to_le_bytes().to_vec();
    list[1].value = 7i32.to_le_bytes().to_vec();
    list[2].value = [vec![1, 0], 16u32.to_le_bytes().to_vec()].concat();
    match which {
        1 => list.swap(0, 1),
        2 => {
            list.push(list[0].clone());
        }
        3 => list[2].ty = intern(strings, "bTPropertyContainer<enum gEGuild>"),
        4 => list[0].version = 29,
        _ => {}
    }
    let mut w = Writer::default();
    w.u8(1);
    w.u32(1);
    w.u16(if which == 5 { 200 } else { 201 });
    w.sized(|w| {
        Properties {
            version: if which == 6 { 200 } else { 201 },
            list,
        }
        .write(w);
        w.u16(if which == 7 { 200 } else { 201 });
        if which == 8 {
            w.u8(0);
        }
    });
    w.buf
}

#[test]
fn dialog_two_layouts_and_nested_ranges_roundtrip_without_changes() {
    for layout in [DialogLayout::Current, DialogLayout::LegacyTradeCategory] {
        let (mut o, mut strings) = fixture(layout);
        field(&mut o, &strings, "TradeEnabled").value = vec![1];
        let raw = skills(&mut strings, 0);
        field(&mut o, &strings, "TeachSkills").value = raw;
        let original = bytes(&o);
        let data = check_dialog_schema(&o, &strings).unwrap();
        assert_eq!(data.layout, layout);
        assert_eq!(
            data.teach_skills,
            [TeachSkill {
                skill: 16,
                min: 2,
                max: 7
            }]
        );
        let pool = strings.clone();
        for p in &mut o.body.as_mut().unwrap().props.list {
            let value = p.typed(&strings).unwrap();
            assert!(!p.set_typed(&mut strings, &value, None).unwrap().changed);
        }
        assert_eq!(strings, pool);
        assert_eq!(bytes(&o), original);
    }
}
#[test]
fn dialog_rejects_unknown_missing_duplicate_reordered_and_mistyped_fields() {
    for which in 0..6 {
        let (mut o, mut strings) = fixture(DialogLayout::Current);
        let b = o.body.as_mut().unwrap();
        match which {
            0 => {
                b.props.list.remove(0);
            }
            1 => b.props.list.push(b.props.list[0].clone()),
            2 => b.props.list.swap(0, 1),
            3 => b.props.list[0].name = intern(&mut strings, "Unknown"),
            4 => b.props.list[0].ty = b.props.list[3].ty,
            _ => b.props.list[0].version = 29,
        }
        let before = bytes(&o);
        assert!(
            check_dialog_schema(&o, &strings)
                .unwrap_err()
                .contains("property list")
        );
        assert_eq!(bytes(&o), before);
    }
}
#[test]
fn dialog_rejects_unreviewed_headers_versions_and_payloads() {
    for which in 0..13 {
        let (mut o, mut strings) = fixture(DialogLayout::Current);
        let b = o.body.as_mut().unwrap();
        match which {
            0 => o.version = 2,
            1 => b.unknown1 = 2,
            2 => b.unknown2 = 0,
            3 => b.unknown3 = 2,
            4 => b.unknown4 = 1,
            5 => b.unknown5 = 200,
            6 => b.props.version = 200,
            7 => b.class_version = 2,
            8 => b.data = ClassData::Raw(vec![2, 0]),
            9 => b.data = ClassData::Raw(vec![1, 0, 0]),
            10 => b.data = ClassData::Raw(vec![1]),
            11 => b.class = intern(&mut strings, "gCNPC_PS"),
            _ => o.body = None,
        }
        assert!(check_dialog_schema(&o, &strings).is_err(), "case {which}");
    }
}
#[test]
fn dialog_rejects_bad_nested_ranges_and_truncated_values() {
    for which in 1..=8 {
        let (mut o, mut strings) = fixture(DialogLayout::Current);
        let raw = skills(&mut strings, which);
        field(&mut o, &strings, "TeachSkills").value = raw;
        let before = bytes(&o);
        assert!(
            check_dialog_schema(&o, &strings).is_err(),
            "nested case {which}"
        );
        assert_eq!(bytes(&o), before);
    }
    for (name, raw) in [
        ("SaleModifier", f32::NAN.to_le_bytes().to_vec()),
        ("EndDialogTimestamp", f32::INFINITY.to_le_bytes().to_vec()),
        ("TradeEnabled", vec![]),
        ("TradeEnabled", vec![99]),
        ("TeachSkills", vec![1, 1, 0, 0, 0]),
    ] {
        let (mut o, strings) = fixture(DialogLayout::Current);
        field(&mut o, &strings, name).value = raw;
        assert!(check_dialog_schema(&o, &strings).is_err(), "{name}");
    }
}
#[test]
fn dialog_historical_trade_category_stays_raw_without_domain_or_alias() {
    let (mut o, mut strings) = fixture(DialogLayout::LegacyTradeCategory);
    let p = field(&mut o, &strings, "TradeCategory");
    p.value = [vec![1, 0], 0xf1234567u32.to_le_bytes().to_vec()].concat();
    let value = p.typed(&strings).unwrap();
    assert_eq!(
        value,
        Value::Enum {
            name: "gETradeCategory".into(),
            value: 0xf1234567
        }
    );
    assert!(!p.set_typed(&mut strings, &value, None).unwrap().changed);
    let before = p.value.clone();
    assert!(
        p.set_typed(
            &mut strings,
            &Value::Enum {
                name: "gETradeCategory".into(),
                value: 0
            },
            None
        )
        .is_err()
    );
    assert_eq!(p.value, before);
    assert_eq!(
        check_dialog_schema(&o, &strings).unwrap().layout,
        DialogLayout::LegacyTradeCategory
    );
}

fn donor_fixture() -> (PropertyObject, Vec<String>) {
    let (mut o, strings) = fixture(DialogLayout::Current);
    for name in ["SaleModifier", "PurchaseModifier"] {
        field(&mut o, &strings, name).value = 1f32.to_le_bytes().to_vec();
    }
    (o, strings)
}
fn teaching(strings: &mut Vec<String>, ranges: &[(u32, i32, i32)]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u8(1);
    w.u32(ranges.len() as u32);
    for &(skill, min, max) in ranges {
        let mut list = fields(strings, RANGE);
        list[0].value = min.to_le_bytes().to_vec();
        list[1].value = max.to_le_bytes().to_vec();
        list[2].value = [vec![1, 0], skill.to_le_bytes().to_vec()].concat();
        w.u16(201);
        w.sized(|w| {
            Properties { version: 201, list }.write(w);
            w.u16(201);
        });
    }
    w.buf
}
#[test]
fn dialog_donors_accept_reviewed_ranges_and_refuse_legacy_runtime_or_unreviewed_values() {
    let (o, strings) = donor_fixture();
    validate_dialog_donor(&o, &strings).unwrap();
    for &range in TEACH_RANGES {
        let (mut o, mut strings) = donor_fixture();
        let raw = teaching(&mut strings, &[range]);
        field(&mut o, &strings, "TeachSkills").value = raw;
        validate_dialog_donor(&o, &strings).unwrap();
    }
    let (old, strings) = fixture(DialogLayout::LegacyTradeCategory);
    assert!(
        validate_dialog_donor(&old, &strings)
            .unwrap_err()
            .contains("current property list")
    );
    for (name, raw) in [
        ("EndDialogTimestamp", 1f32.to_le_bytes().to_vec()),
        ("TalkedToPlayer", vec![1]),
        ("PickedPocket", vec![1]),
        ("TradeEnabled", vec![1]),
        ("MobEnabled", vec![1]),
        ("SlaveryEnabled", vec![1]),
        ("SaleModifier", 0f32.to_le_bytes().to_vec()),
        ("PurchaseModifier", 0.3f32.to_le_bytes().to_vec()),
    ] {
        let (mut o, strings) = donor_fixture();
        field(&mut o, &strings, name).value = raw;
        let before = bytes(&o);
        assert!(validate_dialog_donor(&o, &strings).is_err(), "{name}");
        assert_eq!(bytes(&o), before);
    }
    for ranges in [
        vec![(u32::MAX, 0, 1)],
        vec![(16, 2, 7)],
        vec![(16, 7, 0)],
        vec![(16, 0, 7), (16, 0, 10)],
    ] {
        let (mut o, mut strings) = donor_fixture();
        let raw = teaching(&mut strings, &ranges);
        field(&mut o, &strings, "TeachSkills").value = raw;
        assert!(
            validate_dialog_donor(&o, &strings)
                .unwrap_err()
                .contains("teaching range")
        );
    }
}

fn interaction_fixture(strings: &mut Vec<String>) -> PropertyObject {
    // An independently specified valid Interaction, with no scripts or entity dependencies.
    let spec = "AttachedSlotScript:eCScriptProxyScript CanAttachSlotScript:eCScriptProxyScript DamageScript:eCScriptProxyScript DetachedSlotScript:eCScriptProxyScript EnterROIScript:eCScriptProxyScript ExitROIScript:eCScriptProxyScript FocusNameBone:bCString FocusNameType:gEFocusNameType FocusPriority:gEFocusPriority FocusPriorityScript:eCScriptProxyScript FocusViewOffset:bCVector FocusWorldOffset:bCVector GroundBias:bool InteractionCounter:int IntersectScript:eCScriptProxyScript Owner:eCEntityProxy RoutineTask:gCScriptProxyAIState Slots:slots Spell:eCTemplateEntityProxy TouchScript:eCScriptProxyScript TriggerScript:eCScriptProxyScript UntouchScript:eCScriptProxyScript UntriggerScript:eCScriptProxyScript UseType:gEInteractionUseType";
    let list = spec
        .split_whitespace()
        .map(|f| {
            let (name, ty) = f.split_once(':').unwrap();
            let raw = match ty {
                "bCString" => vec![0, 0],
                "bCVector" => vec![0; 12],
                "bool" => vec![0],
                "int" => vec![0; 4],
                "slots" => vec![1, 0, 0, 0, 0],
                _ if ty.starts_with("gE") => vec![1, 0, 0, 0, 0, 0],
                _ => vec![1, 0, 0],
            };
            let ty = if ty.starts_with("gE") {
                format!("bTPropertyContainer<enum {ty}>")
            } else if ty == "slots" {
                "bTObjArray<class gCInteractionSlot>".into()
            } else {
                ty.into()
            };
            Property {
                name: intern(strings, name),
                ty: intern(strings, &ty),
                version: 30,
                value: raw,
            }
        })
        .collect();
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, "gCInteraction_PS"),
            unknown3: 1,
            unknown4: 0,
            class_version: 88,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(vec![88, 0, 0, 0, 0, 0]),
        }),
    }
}

#[test]
fn dialog_final_guard_refuses_late_names_scripts_caps_peers_flags_and_value_edits_atomically() {
    use crate::{
        archive::Archive,
        document,
        lrent::{PropertyId, new_guid},
        references,
        tple::{TemplateEntity, TemplateSet, Tple},
        vfs::GameVfs,
    };
    let root = std::env::temp_dir().join(format!(
        "risen-dialog-guards-{}",
        crate::props::format_guid(&new_guid(), true)
    ));
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("data/common/templates")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"),"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
    let path = root.join("data/common/templates/dialog.tple");
    let (dialog, mut strings) = donor_fixture();
    let interaction = interaction_fixture(&mut strings);
    let make_set = |o: PropertyObject| {
        let b = o.body.as_ref().unwrap();
        TemplateSet {
            id: b.class_version,
            class: b.class,
            object: o,
            magic: 0xDEADC0DE,
        }
    };
    let entity = |sets| TemplateEntity {
        version: 217,
        id: PropertyId {
            guid: new_guid(),
            extra: 0,
        },
        flags: vec![1; 8],
        ref_template: None,
        render_alpha: 1.,
        view_range: 1.,
        insert_type: 0,
        name: StrRef(0),
        position: [0.; 3],
        rotation: [0., 0., 0., 1.],
        old_a: vec![],
        data_changed: 0,
        old_b: vec![],
        tail: vec![0, 0, 0, 100],
        sets,
    };
    let source = Tple {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        version: 1,
        entities: vec![
            entity(vec![]),
            entity(vec![make_set(interaction), make_set(dialog)]),
        ],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let donor = super::super::Donor::from_template(&source, 1, "gCDialog_PS").unwrap();
    let mut baseline = source.clone();
    baseline.entities[1].sets.pop();
    let before = baseline.write();
    std::fs::write(&path, &before).unwrap();
    let vfs = GameVfs::open(&root).unwrap();
    let index = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    struct NoAssets;
    impl super::super::Resources for NoAssets {
        fn resource(&mut self, _: &super::super::ResourceRef) -> Result<String> {
            panic!("Dialog needs no resource lookup")
        }
        fn bounds(&mut self, _: &str, _: &str) -> Result<Option<([f32; 6], String)>> {
            panic!("Dialog needs no bounds lookup")
        }
    }
    let p = super::super::plan_template_with_name_dependencies(
        &baseline,
        &[super::super::Edit::Add(donor)],
        &mut NoAssets,
        &index,
        "data/common/templates/dialog.tple",
    )
    .unwrap();
    for mode in [
        "name",
        "actor",
        "script",
        "flags",
        "missing",
        "capability",
        "modifier",
        "peer",
        "duplicate",
    ] {
        let mut after = Tple::read(p.after_bytes()).unwrap();
        let mut pool = after.strings().to_vec();
        let expected = match mode {
            "name" => {
                after.entities[1].name = intern(&mut pool, "LateQuestOwner");
                "names an owner"
            }
            "actor" => {
                let mut o = after.entities[1].sets[1].object.clone();
                let b = o.body.as_mut().unwrap();
                b.class = intern(&mut pool, "gCCharacterMovement_PS");
                b.props.list.clear();
                after.entities[1].sets.push(make_set(o));
                "forbidden character peer"
            }
            "script" => {
                let o = &mut after.entities[1].sets[0].object;
                field(o, &pool, "TouchScript")
                    .set_typed(
                        &mut pool,
                        &Value::StringProxy(Some("QuestTouch".into())),
                        None,
                    )
                    .unwrap();
                "scriptless"
            }
            "flags" => {
                after.entities[1].flags[3] = 0;
                "save-relevant"
            }
            "missing" => {
                after.entities[1].sets.remove(0);
                "gCInteraction_PS"
            }
            "capability" => {
                field(&mut after.entities[1].sets[1].object, &pool, "TeachEnabled").value = vec![1];
                "gCNPC_PS"
            }
            "modifier" => {
                field(&mut after.entities[1].sets[1].object, &pool, "SaleModifier").value =
                    0f32.to_le_bytes().to_vec();
                "trade modifier"
            }
            "peer" => {
                field(
                    &mut after.entities[1].sets[0].object,
                    &pool,
                    "InteractionCounter",
                )
                .value = 1i32.to_le_bytes().to_vec();
                "retained peer"
            }
            _ => {
                let duplicate = after.entities[1].sets[1].clone();
                after.entities[1].sets.push(duplicate);
                "duplicate final"
            }
        };
        after.archive.strings = pool;
        let mut save =
            document::Plan::write(&root, &path, Some(before.clone()), after.write(), false)
                .unwrap();
        save.guard_references(p.reference_guard.clone().unwrap())
            .unwrap();
        let err = save.apply().unwrap_err().to_string();
        assert!(err.contains(expected), "{mode}: {err}");
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(!root.join("risen-mods/backup").exists());
    }
    // The unmodified addition is still saveable after all refused transactions.
    p.save_plan(&document::Target::file(&vfs, &path, &before), None)
        .unwrap()
        .apply()
        .unwrap();
    // A merged standalone output must also participate in final incoming-reference checks.
    let current = Tple::read(&std::fs::read(&path).unwrap()).unwrap();
    let mut other = baseline.clone();
    for e in &mut other.entities {
        e.id.guid = new_guid();
    }
    let other_path = root.join("data/common/templates/other.tple");
    std::fs::write(&other_path, other.write()).unwrap();
    let vfs = GameVfs::open(&root).unwrap();
    let index = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let remove = super::super::plan_template_with_name_dependencies(
        &current,
        &[super::super::Edit::Remove("gCDialog_PS".into())],
        &mut NoAssets,
        &index,
        "data/common/templates/dialog.tple",
    )
    .unwrap();
    let stage = root.join("risen-mods/build/staged");
    let staged_owner = stage.join("removed.tple");
    let mut changed_other = other.clone();
    let mut pool = changed_other.strings().to_vec();
    field(
        &mut changed_other.entities[1].sets[0].object,
        &pool,
        "Owner",
    )
    .set_typed(
        &mut pool,
        &Value::EntityProxy(Some(current.entities[1].id)),
        None,
    )
    .unwrap();
    changed_other.archive.strings = pool;
    let mut save = remove
        .save_plan(
            &document::Target::file(&vfs, &path, &current.write()),
            Some(&staged_owner),
        )
        .unwrap();
    let mut link = document::Plan::write(
        &root,
        &stage.join("other.tple"),
        None,
        changed_other.write(),
        false,
    )
    .unwrap();
    link.stage_reference_document("data/common/templates/other.tple")
        .unwrap();
    save.merge(link).unwrap();
    assert!(
        save.apply()
            .unwrap_err()
            .to_string()
            .contains("block the class removal")
    );
    assert!(!stage.exists());
    assert_eq!(std::fs::read(&path).unwrap(), current.write());
    assert_eq!(std::fs::read(&other_path).unwrap(), other.write());
    // Two different staged outputs of the same virtual source cannot choose a winner.
    let mut save = remove
        .save_plan(
            &document::Target::file(&vfs, &path, &current.write()),
            Some(&staged_owner),
        )
        .unwrap();
    let mut duplicate = document::Plan::write(
        &root,
        &stage.join("duplicate.tple"),
        None,
        remove.after_bytes().to_vec(),
        false,
    )
    .unwrap();
    duplicate
        .stage_reference_document("data/common/templates/dialog.tple")
        .unwrap();
    save.merge(duplicate).unwrap();
    assert!(
        save.apply()
            .unwrap_err()
            .to_string()
            .contains("multiple outputs")
    );
    assert!(!stage.exists());
    // Replacement on an existing actor: a late Party binding or a peer string rename must
    // fail even when the NPC/Inventory class conditions are satisfied.
    let mut actor = source.clone();
    for (class, version, raw) in [
        ("gCNPC_PS", 80, vec![80, 0]),
        (
            "gCInventory_PS",
            212,
            vec![212, 0, 2, 0, 1, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0],
        ),
    ] {
        let mut o = actor.entities[1].sets[1].object.clone();
        let b = o.body.as_mut().unwrap();
        b.class = intern(&mut actor.archive.strings, class);
        b.class_version = version;
        b.props.list.clear();
        b.data = ClassData::Raw(raw);
        actor.entities[1].sets.push(make_set(o));
    }
    let actor_bytes = actor.write();
    std::fs::write(&path, &actor_bytes).unwrap();
    let mut edited_source = source.clone();
    field(
        &mut edited_source.entities[1].sets[1].object,
        source.strings(),
        "SaleModifier",
    )
    .value = 0.3f32.to_le_bytes().to_vec();
    let donor = super::super::Donor::from_template(&edited_source, 1, "gCDialog_PS").unwrap();
    let vfs = GameVfs::open(&root).unwrap();
    let index = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let p = super::super::plan_template_with_name_dependencies(
        &actor,
        &[super::super::Edit::Replace(donor)],
        &mut NoAssets,
        &index,
        "data/common/templates/dialog.tple",
    )
    .unwrap();
    let backup_dir = root.join("risen-mods/backup/document-edits");
    let backup_count = std::fs::read_dir(&backup_dir).unwrap().count();
    for mode in ["party", "strings"] {
        let mut after = Tple::read(p.after_bytes()).unwrap();
        let expected = if mode == "party" {
            let strings = after.strings().to_vec();
            field(
                &mut after.entities[1].sets[1].object,
                &strings,
                "PartyEnabled",
            )
            .value = vec![1];
            "Party/Mob/Slavery bindings"
        } else {
            let at = after
                .archive
                .strings
                .iter()
                .position(|s| s == "InteractionCounter")
                .unwrap();
            after.archive.strings[at] = "ChangedCounter".into();
            "string bindings"
        };
        let mut save = document::Plan::write(
            &root,
            &path,
            Some(actor_bytes.clone()),
            after.write(),
            false,
        )
        .unwrap();
        save.guard_references(p.reference_guard.clone().unwrap())
            .unwrap();
        assert!(
            save.apply().unwrap_err().to_string().contains(expected),
            "{mode}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), actor_bytes);
        assert_eq!(
            std::fs::read_dir(&backup_dir).unwrap().count(),
            backup_count
        );
    }
    let resolved = std::fs::canonicalize(&root).unwrap();
    assert_eq!(
        resolved.parent().unwrap(),
        std::fs::canonicalize(std::env::temp_dir()).unwrap()
    );
    assert!(
        resolved
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("risen-dialog-guards-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
