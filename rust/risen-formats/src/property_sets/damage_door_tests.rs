use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
    value::Value,
};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}
fn fixture(class: &str, version: u16, fields: &[Field]) -> (PropertyObject, Vec<String>) {
    let mut strings = vec!["".into()];
    let list = fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "long" => vec![0; 4],
                "float" => 1f32.to_le_bytes().to_vec(),
                "eCEntityProxy" | "eCScriptProxyScript" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect();
    let class = intern(&mut strings, class);
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class,
                unknown3: 1,
                unknown4: 0,
                class_version: version,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(version.to_le_bytes().to_vec()),
            }),
        },
        strings,
    )
}
fn cases() -> Vec<(PropertyObject, Vec<String>)> {
    vec![
        fixture("gCDamage_PS", 77, DAMAGE_LEGACY),
        fixture("gCDamage_PS", 78, DAMAGE_CURRENT),
        fixture("gCDoor_PS", 1, DOOR),
    ]
}
fn schema(o: &PropertyObject, strings: &[String]) -> Result<()> {
    if o.class(strings) == "gCDoor_PS" {
        check_door_schema(o, strings)
    } else {
        check_damage_schema(o, strings).map(|_| ())
    }
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn damage_door_reading_and_typed_noops_preserve_wire_bytes() {
    for (mut o, mut strings) in cases() {
        schema(&o, &strings).unwrap();
        let before = bytes(&o);
        let pool = strings.clone();
        for p in &mut o.body.as_mut().unwrap().props.list {
            let v = p.typed(&strings).unwrap();
            assert!(!p.set_typed(&mut strings, &v, None).unwrap().changed);
        }
        assert_eq!(bytes(&o), before);
        assert_eq!(strings, pool);
    }
    let (legacy, strings) = fixture("gCDamage_PS", 77, DAMAGE_LEGACY);
    assert_eq!(
        check_damage_schema(&legacy, &strings).unwrap(),
        DamageLayout::LegacyWithoutMultiplier
    );
    assert!(legacy.typed(&strings, "DamageMultiplier").is_err());
}

#[test]
fn damage_door_refuse_unknown_missing_duplicate_reordered_and_mistyped_fields() {
    for (original, strings) in cases() {
        for which in 0..6 {
            let mut o = original.clone();
            let mut pool = strings.clone();
            let list = &mut o.body.as_mut().unwrap().props.list;
            match which {
                0 => {
                    list.pop();
                }
                1 => {
                    list.push(list[0].clone());
                }
                2 => list[0].name = intern(&mut pool, "UnknownField"),
                3 => list[0].ty = intern(&mut pool, "long"),
                4 => list[0].version = 29,
                _ => {
                    if list.len() > 1 {
                        list.swap(0, 1);
                    } else {
                        list.clear();
                    }
                }
            }
            let before = bytes(&o);
            assert!(
                schema(&o, &pool).is_err(),
                "{} case {which}",
                original.class(&strings)
            );
            assert_eq!(bytes(&o), before);
        }
    }
}

#[test]
fn damage_door_refuse_unreviewed_headers_payloads_and_version_list_combinations() {
    for (original, strings) in cases() {
        for which in 0..14 {
            let mut o = original.clone();
            let b = o.body.as_mut().unwrap();
            match which {
                0 => o.version = 2,
                1 => b.unknown1 = 0,
                2 => b.unknown2 = 0,
                3 => b.unknown3 = 0,
                4 => b.unknown4 = 1,
                5 => b.unknown5 = 200,
                6 => b.props.version = 200,
                7 => b.class_version = 79,
                8 => b.data = ClassData::Raw(vec![0, 0]),
                9 => {
                    if let ClassData::Raw(raw) = &mut b.data {
                        raw.push(0);
                    }
                }
                10 => b.props.list[0].value.pop().map(|_| ()).unwrap(),
                11 => b.props.list[0].value.push(0),
                12 => b.class = StrRef(u16::MAX),
                _ => {
                    b.class_version = if b.class_version == 77 { 78 } else { 77 };
                    b.data = ClassData::Raw(b.class_version.to_le_bytes().to_vec());
                }
            }
            assert!(schema(&o, &strings).is_err(), "case {which}");
        }
    }
    let (o, strings) = fixture("gCDoor_PS", 1, DOOR);
    assert!(check_damage_schema(&o, &strings).is_err());
    let (o, strings) = fixture("gCDamage_PS", 78, DAMAGE_CURRENT);
    assert!(check_door_schema(&o, &strings).is_err());
    assert!(
        check_door_schema(
            &PropertyObject {
                version: 1,
                body: None
            },
            &[]
        )
        .is_err()
    );
    assert!(
        check_damage_schema(
            &PropertyObject {
                version: 1,
                body: None
            },
            &[]
        )
        .is_err()
    );
}

#[test]
fn damage_door_unknown_enum_values_are_readable_without_an_edit_domain() {
    for (mut o, strings) in cases() {
        let p = &mut o.body.as_mut().unwrap().props.list[0];
        p.value[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
        let before = bytes(&o);
        schema(&o, &strings).unwrap();
        let p = &o.body.as_ref().unwrap().props.list[0];
        assert!(matches!(
            p.typed(&strings).unwrap(),
            Value::Enum {
                value: u32::MAX,
                ..
            }
        ));
        assert_eq!(bytes(&o), before);
    }
}

#[test]
fn damage_door_raw_unknown_enums_do_not_become_donors_and_arithmetic_stays_bounded() {
    for (mut o, strings) in cases() {
        o.body.as_mut().unwrap().props.list[0].value[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
        let result = if o.class(&strings) == "gCDoor_PS" {
            validate_door_donor(&o, &strings)
        } else {
            validate_damage_donor(&o, &strings)
        };
        assert!(result.is_err());
    }
    for amount in [i32::MIN, -1, 201, i32::MAX] {
        let (mut o, strings) = fixture("gCDamage_PS", 78, DAMAGE_CURRENT);
        o.body.as_mut().unwrap().props.list[3].value = amount.to_le_bytes().to_vec();
        assert!(validate_damage_donor(&o, &strings).is_err());
    }
    let (mut physics, strings) = fixture("gCDamage_PS", 78, DAMAGE_CURRENT);
    physics.body.as_mut().unwrap().props.list[0].value[2..6].copy_from_slice(&7u32.to_le_bytes());
    check_damage_schema(&physics, &strings).unwrap();
    assert!(validate_damage_donor(&physics, &strings).is_err());
    for multiplier in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MAX] {
        let (mut o, strings) = fixture("gCDamage_PS", 78, DAMAGE_CURRENT);
        o.body.as_mut().unwrap().props.list[4].value = multiplier.to_le_bytes().to_vec();
        assert!(validate_damage_donor(&o, &strings).is_err());
    }
}

fn interaction_fixture(strings: &mut Vec<String>) -> PropertyObject {
    let spec = "AttachedSlotScript:eCScriptProxyScript CanAttachSlotScript:eCScriptProxyScript DamageScript:eCScriptProxyScript DetachedSlotScript:eCScriptProxyScript EnterROIScript:eCScriptProxyScript ExitROIScript:eCScriptProxyScript FocusNameBone:bCString FocusNameType:gEFocusNameType FocusPriority:gEFocusPriority FocusPriorityScript:eCScriptProxyScript FocusViewOffset:bCVector FocusWorldOffset:bCVector GroundBias:bool InteractionCounter:int IntersectScript:eCScriptProxyScript Owner:eCEntityProxy RoutineTask:gCScriptProxyAIState Slots:slots Spell:eCTemplateEntityProxy TouchScript:eCScriptProxyScript TriggerScript:eCScriptProxyScript UntouchScript:eCScriptProxyScript UntriggerScript:eCScriptProxyScript UseType:gEInteractionUseType";
    let list = spec
        .split_whitespace()
        .map(|f| {
            let (name, ty) = f.split_once(':').unwrap();
            let raw = match ty {
                "bCString" => intern(strings, "").0.to_le_bytes().to_vec(),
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
fn damage_door_final_composed_save_rechecks_values_bindings_presence_peers_and_strings() {
    use crate::{
        document, references,
        tple::{TemplateEntity, TemplateSet, Tple},
        vfs::GameVfs,
    };
    struct NoAssets;
    impl super::super::Resources for NoAssets {
        fn resource(&mut self, _: &super::super::ResourceRef) -> Result<String> {
            panic!("unexpected resource lookup")
        }
        fn bounds(&mut self, _: &str, _: &str) -> Result<Option<([f32; 6], String)>> {
            panic!("unexpected bounds lookup")
        }
    }
    let root = std::env::temp_dir().join(format!(
        "risen-damage-door-guards-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("data/common/templates")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"),"[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
    let path = root.join("data/common/templates/owner.tple");
    for class in ["gCDamage_PS", "gCDoor_PS"] {
        let (o, mut strings) = if class == "gCDamage_PS" {
            fixture(class, 78, DAMAGE_CURRENT)
        } else {
            fixture(class, 1, DOOR)
        };
        let empty = intern(&mut strings, "");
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
            id: crate::lrent::PropertyId {
                guid: crate::lrent::new_guid(),
                extra: 0,
            },
            flags: vec![1; 8],
            ref_template: None,
            render_alpha: 1.,
            view_range: 1.,
            insert_type: 0,
            name: empty,
            position: [0.; 3],
            rotation: [0., 0., 0., 1.],
            old_a: vec![],
            data_changed: 0,
            old_b: vec![],
            tail: vec![0, 0, 0, 100],
            sets,
        };
        let t = Tple {
            archive: crate::archive::Archive {
                version: 1,
                body: vec![],
                table_version: 1,
                strings,
            },
            version: 1,
            entities: vec![entity(vec![]), entity(vec![make_set(o)])],
            hierarchy: vec![(0, 1), (-1, -1)],
        };
        let before = t.write();
        std::fs::write(&path, &before).unwrap();
        let mut source = t.clone();
        // Door has only Status; a wrapper change exercises a real guarded replacement
        // without changing physical state. The final guard must still pin Status.
        if class == "gCDamage_PS" {
            source.entities[1].sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list[3]
                .value = 10i32.to_le_bytes().to_vec();
        } else {
            source.entities[1].sets[0].magic = 0xABCD1234;
        }
        let donor = super::super::Donor::from_template(&source, 1, class).unwrap();
        let vfs = GameVfs::open(&root).unwrap();
        let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
        let p = super::super::plan_template_with_name_dependencies(
            &t,
            &[super::super::Edit::Replace(donor)],
            &mut NoAssets,
            &refs,
            "data/common/templates/owner.tple",
        )
        .unwrap();
        for mode in [
            "value",
            "binding",
            "presence",
            "peer",
            "strings",
            "wrapper",
            "outer_class",
        ] {
            let mut after = Tple::read(p.after_bytes()).unwrap();
            match mode {
                "value" => {
                    let b = after.entities[1].sets[0].object.body.as_mut().unwrap();
                    if class == "gCDamage_PS" {
                        b.props.list[3].value = 201i32.to_le_bytes().to_vec();
                    } else {
                        b.props.list[0].value[2..6].copy_from_slice(&1u32.to_le_bytes());
                    }
                }
                "binding" => {
                    let n = intern(&mut after.archive.strings, "LateDamageScript");
                    let b = after.entities[1].sets[0].object.body.as_mut().unwrap();
                    if class == "gCDamage_PS" {
                        b.props.list[5].value =
                            [vec![1, 0, 1], n.0.to_le_bytes().to_vec()].concat();
                    } else {
                        b.props.list[0].value[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                    }
                }
                "presence" => after.entities[1].sets.clear(),
                "peer" => {
                    let mut o = after.entities[1].sets[0].object.clone();
                    let b = o.body.as_mut().unwrap();
                    b.class = intern(&mut after.archive.strings, "eCIlluminated_PS");
                    b.props.list.clear();
                    after.entities[1].sets.push(make_set(o));
                }
                "wrapper" => after.entities[1].sets[0].id += 1,
                "outer_class" => {
                    after.entities[1].sets[0].class =
                        intern(&mut after.archive.strings, "DifferentOuterClass")
                }
                _ => {
                    after.archive.strings[empty.0 as usize] = "LateStringMeaning".into();
                }
            }
            let mut save =
                document::Plan::write(&root, &path, Some(before.clone()), after.write(), false)
                    .unwrap();
            save.guard_references(p.reference_guard.clone().unwrap())
                .unwrap();
            let e = save.apply().unwrap_err().to_string();
            let expected = match mode {
                "value" if class == "gCDamage_PS" => "DamageAmount outside",
                "value" => "Status differs",
                "binding" if class == "gCDamage_PS" => "DamageType/DamageScript bindings",
                "binding" => "unknown Status",
                "presence" => "final presence",
                "peer" => "retained peers",
                "wrapper" => "wrapper class version differs",
                "outer_class" => "template outer class differs",
                _ => "string bindings",
            };
            assert!(e.contains(expected), "{class}/{mode}: {e}");
            assert_eq!(std::fs::read(&path).unwrap(), before, "{class}/{mode}");
            assert!(!root.join("risen-mods/backup").exists());
        }
        // Presence policies must be rechecked on the final authored values, rather
        // than trusting only the class names recorded when the operation was planned.
        let mut source = t.clone();
        if class == "gCDoor_PS" {
            source.entities[1].sets[0]
                .object
                .body
                .as_mut()
                .unwrap()
                .props
                .list[0]
                .value[2..6]
                .copy_from_slice(&1u32.to_le_bytes());
        }
        let interaction = interaction_fixture(&mut source.archive.strings);
        source.entities[1].sets.insert(0, make_set(interaction));
        let donor = super::super::Donor::from_template(&source, 1, class).unwrap();
        let mut baseline = source.clone();
        baseline.entities[1].sets.pop();
        let before = baseline.write();
        std::fs::write(&path, &before).unwrap();
        let vfs = GameVfs::open(&root).unwrap();
        let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
        let p = super::super::plan_template_with_name_dependencies(
            &baseline,
            &[super::super::Edit::Add(donor)],
            &mut NoAssets,
            &refs,
            "data/common/templates/owner.tple",
        )
        .unwrap();
        for mode in [
            "name",
            "script",
            "flags",
            "peer",
            "peer_wrapper",
            "value",
            "hierarchy",
        ] {
            if class == "gCDamage_PS" && mode == "flags" {
                continue;
            }
            let mut after = Tple::read(p.after_bytes()).unwrap();
            let expected = match mode {
                "name" => {
                    after.entities[1].name = intern(&mut after.archive.strings, "LateQuestDoor");
                    "names an owner"
                }
                "script" => {
                    let n = intern(&mut after.archive.strings, "QuestTouch");
                    let pool = after.strings().to_vec();
                    let list = &mut after.entities[1].sets[0]
                        .object
                        .body
                        .as_mut()
                        .unwrap()
                        .props
                        .list;
                    list.iter_mut()
                        .find(|p| pool[p.name.0 as usize] == "TouchScript")
                        .unwrap()
                        .value = [vec![1, 0, 1], n.0.to_le_bytes().to_vec()].concat();
                    "scriptless"
                }
                "flags" => {
                    after.entities[1].flags[3] = 0;
                    "save-relevant"
                }
                "peer" => {
                    let mut o = after.entities[1].sets[1].object.clone();
                    let b = o.body.as_mut().unwrap();
                    b.class = intern(&mut after.archive.strings, "eCRigidBody_PS");
                    b.props.list.clear();
                    after.entities[1].sets.push(make_set(o));
                    "neutral owner cannot retain"
                }
                "peer_wrapper" => {
                    after.entities[1].sets[0].magic = 0x12345678;
                    "retained peers"
                }
                "hierarchy" => {
                    let mut extra = after.entities[0].clone();
                    extra.id.guid = crate::lrent::new_guid();
                    after.entities.push(extra);
                    after.hierarchy = vec![(0, 2), (2, 1), (-1, -1)];
                    "neutral hierarchy"
                }
                _ => {
                    let b = after.entities[1].sets[1].object.body.as_mut().unwrap();
                    if class == "gCDamage_PS" {
                        b.props.list[3].value = 10i32.to_le_bytes().to_vec();
                    } else {
                        b.props.list[0].value[2..6].copy_from_slice(&0u32.to_le_bytes());
                    }
                    if class == "gCDamage_PS" {
                        "neutral authored"
                    } else {
                        "Status differs"
                    }
                }
            };
            let mut save =
                document::Plan::write(&root, &path, Some(before.clone()), after.write(), false)
                    .unwrap();
            save.guard_references(p.reference_guard.clone().unwrap())
                .unwrap();
            let e = save.apply().unwrap_err().to_string();
            assert!(e.contains(expected), "{class}/addition/{mode}: {e}");
            assert_eq!(std::fs::read(&path).unwrap(), before);
            assert!(!root.join("risen-mods/backup").exists());
        }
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
            .starts_with("risen-damage-door-guards-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
