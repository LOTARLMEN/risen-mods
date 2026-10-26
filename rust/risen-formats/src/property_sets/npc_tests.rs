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
fn fixture(layout: NpcLayout, version: u16) -> (PropertyObject, Vec<String>) {
    let mut strings = vec!["".into()];
    let list = layout
        .fields()
        .into_iter()
        .map(|(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "bCString" => vec![0, 0],
                "bool" => vec![0],
                "int" | "float" => vec![0; 4],
                "eCEntityProxy" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect();
    let object = PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(&mut strings, "gCNPC_PS"),
            unknown3: 1,
            unknown4: 0,
            class_version: version,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(version.to_le_bytes().to_vec()),
        }),
    };
    (object, strings)
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn npc_all_eight_reviewed_layouts_and_versions_preserve_bytes() {
    for (layout, version, fields, old) in [
        (NpcLayout::Current, 80, 31, 0),
        (NpcLayout::Current, 79, 31, 0),
        (NpcLayout::BeforeBravery, 79, 29, 0),
        (NpcLayout::BeforeEffects, 79, 27, 0),
        (NpcLayout::BeforeLastReason, 79, 26, 0),
        (NpcLayout::DeprecatedSpellFields, 79, 28, 0),
        (NpcLayout::LegacyFight, 78, 30, 3),
        (NpcLayout::LegacyAttackReason, 78, 29, 6),
        (NpcLayout::LegacyBearing, 78, 29, 7),
    ] {
        let (o, mut strings) = fixture(layout, version);
        let before = bytes(&o);
        let data = check_npc_schema(&o, &strings).unwrap();
        assert_eq!((data.layout, data.class_version), (layout, version));
        assert_eq!(data.legacy_enum_fields.len(), old);
        assert_eq!(o.body.as_ref().unwrap().props.list.len(), fields);
        let mut copy = o.clone();
        let pool = strings.clone();
        for p in &mut copy.body.as_mut().unwrap().props.list {
            let value = p.typed(&strings).unwrap();
            assert!(!p.set_typed(&mut strings, &value, None).unwrap().changed);
        }
        assert_eq!(strings, pool);
        assert_eq!(bytes(&o), before);
        assert_eq!(bytes(&copy), before);
    }
}

#[test]
fn npc_refuses_missing_duplicate_reordered_unknown_and_mistyped_fields() {
    let (o, strings) = fixture(NpcLayout::Current, 80);
    let before = bytes(&o);
    for which in 0..6 {
        let mut copy = o.clone();
        let b = copy.body.as_mut().unwrap();
        match which {
            0 => {
                b.props.list.remove(0);
            }
            1 => {
                b.props.list.push(b.props.list[0].clone());
            }
            2 => b.props.list.swap(0, 1),
            3 => b.props.list[0].name = StrRef(65535),
            4 => b.props.list[0].ty = b.props.list[2].ty,
            _ => b.props.list[0].version = 29,
        }
        assert!(
            check_npc_schema(&copy, &strings)
                .unwrap_err()
                .contains("property list")
        );
    }
    assert_eq!(bytes(&o), before);
}

#[test]
fn npc_refuses_unknown_headers_class_data_and_unreviewed_version_layout_pairs() {
    for which in 0..13 {
        let (mut o, mut strings) = fixture(NpcLayout::Current, 80);
        let b = o.body.as_mut().unwrap();
        match which {
            0 => o.version = 2,
            1 => b.unknown1 = 2,
            2 => b.unknown2 = 0,
            3 => b.unknown3 = 2,
            4 => b.unknown4 = 1,
            5 => b.unknown5 = 200,
            6 => b.props.version = 200,
            7 => {
                b.class_version = 81;
                b.data = ClassData::Raw(vec![81, 0]);
            }
            8 => b.data = ClassData::Raw(vec![79, 0]),
            9 => b.data = ClassData::Raw(vec![80, 0, 0]),
            10 => b.data = ClassData::Raw(vec![80]),
            11 => {
                b.class_version = 78;
                b.data = ClassData::Raw(vec![78, 0]);
            }
            _ => b.class = intern(&mut strings, "gCItem_PS"),
        }
        assert!(check_npc_schema(&o, &strings).is_err(), "case {which}");
    }
    let (mut o, strings) = fixture(NpcLayout::BeforeEffects, 80);
    assert!(check_npc_schema(&o, &strings).is_err());
    o.body = None;
    assert!(check_npc_schema(&o, &strings).is_err());
}

#[test]
fn npc_refuses_nonfinite_and_malformed_values_without_modifying_inputs() {
    for (name, raw) in [
        ("LastDistToTarget", f32::NAN.to_le_bytes().to_vec()),
        ("LastDistToTarget", f32::INFINITY.to_le_bytes().to_vec()),
        ("GuardPoint", vec![1, 0, 1]),
        ("Voice", vec![255, 255]),
        ("Guild", vec![1, 0, 0, 0, 0]),
    ] {
        let (mut o, strings) = fixture(NpcLayout::Current, 80);
        o.body
            .as_mut()
            .unwrap()
            .props
            .list
            .iter_mut()
            .find(|p| strings[p.name.0 as usize] == name)
            .unwrap()
            .value = raw;
        let before = bytes(&o);
        assert!(check_npc_schema(&o, &strings).is_err(), "{name}");
        assert_eq!(bytes(&o), before);
    }
}

#[test]
fn npc_legacy_enum_numbers_and_types_are_retained_without_new_domains() {
    let (mut o, mut strings) = fixture(NpcLayout::LegacyBearing, 78);
    let p = o
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "LastPlayerCrime")
        .unwrap();
    p.value = [vec![1, 0], 0xf1234567u32.to_le_bytes().to_vec()].concat();
    let before = p.value.clone();
    assert_eq!(
        p.typed(&strings).unwrap(),
        Value::Enum {
            name: "gEPlayerCrime".into(),
            value: 0xf1234567
        }
    );
    assert!(
        p.set_typed(
            &mut strings,
            &Value::Enum {
                name: "gEPlayerCrime".into(),
                value: 1
            },
            None
        )
        .is_err()
    );
    assert_eq!(p.value, before);
    assert_eq!(
        check_npc_schema(&o, &strings)
            .unwrap()
            .legacy_enum_fields
            .len(),
        7
    );
    // Relabelling the historical field as a current enum cannot create a hybrid layout.
    o.body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "LastPlayerCrime")
        .unwrap()
        .ty = intern(&mut strings, "bTPropertyContainer<enum gECrime>");
    assert!(check_npc_schema(&o, &strings).is_err());
}

#[test]
fn npc_donors_reject_legacy_domains_and_transient_or_guard_state() {
    let (o, strings) = fixture(NpcLayout::Current, 80);
    validate_npc_donor(&o, &strings).unwrap();
    let (old, old_strings) = fixture(NpcLayout::BeforeBravery, 79);
    assert!(
        validate_npc_donor(&old, &old_strings)
            .unwrap_err()
            .contains("complete property list")
    );
    for (name, raw) in [
        (
            "Guild",
            [vec![1, 0], 0xffffu32.to_le_bytes().to_vec()].concat(),
        ),
        (
            "LastPlayerCrime",
            [vec![1, 0], 1u32.to_le_bytes().to_vec()].concat(),
        ),
        (
            "GuardPoint",
            [vec![1, 0, 1], vec![7; 16], vec![0; 4]].concat(),
        ),
        (
            "CurrentTargetEntity",
            [vec![1, 0, 1], vec![7; 16], vec![0; 4]].concat(),
        ),
        ("DefeatedByPlayer", vec![1]),
        ("LastFightTimestamp", 1f32.to_le_bytes().to_vec()),
    ] {
        let mut bad = o.clone();
        bad.body
            .as_mut()
            .unwrap()
            .props
            .list
            .iter_mut()
            .find(|p| strings[p.name.0 as usize] == name)
            .unwrap()
            .value = raw;
        let before = bytes(&bad);
        let error = validate_npc_donor(&bad, &strings).unwrap_err();
        assert!(
            error.contains(name) || error.contains("enum value"),
            "{name}: {error}"
        );
        assert_eq!(bytes(&bad), before);
    }
}

#[test]
fn npc_final_save_guards_reject_late_names_character_peers_and_missing_dependencies() {
    use crate::{
        archive::Archive,
        document,
        lrent::{PropertyId, new_guid},
        references,
        tple::{TemplateEntity, TemplateSet, Tple},
        vfs::GameVfs,
    };
    let root = std::env::temp_dir().join(format!(
        "risen-npc-guards-{}",
        crate::props::format_guid(&new_guid(), true)
    ));
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("data/common/projects")).unwrap();
    std::fs::create_dir_all(root.join("data/common/templates")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n").unwrap();
    let (npc, strings) = fixture(NpcLayout::Current, 80);
    let entity = |id, sets| TemplateEntity {
        version: 217,
        id: PropertyId { guid: id, extra: 0 },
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
    let class = npc.body.as_ref().unwrap().class;
    let t = Tple {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        version: 1,
        entities: vec![
            entity(new_guid(), vec![]),
            entity(
                new_guid(),
                vec![TemplateSet {
                    id: 80,
                    class,
                    object: npc,
                    magic: 0xDEADC0DE,
                }],
            ),
        ],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let path = root.join("data/common/templates/npc.tple");
    let bytes = t.write();
    std::fs::write(&path, &bytes).unwrap();
    let vfs = GameVfs::open(&root).unwrap();
    let index = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let key = references::Key {
        namespace: references::Namespace::Template,
        guid: t.entities[1].id.guid,
    };
    let mut guard = index
        .save_guard(&std::collections::BTreeSet::new())
        .unwrap();
    guard.require_unnamed(&index, key).unwrap();
    guard
        .require_absent_classes(&index, key, &["gCCharacterMovement_PS"])
        .unwrap();
    guard
        .require_classes(&index, [(key, "gCNPC_PS".into())])
        .unwrap();
    for mode in ["rename", "actor", "missing"] {
        let mut changed = t.clone();
        let expected = match mode {
            "rename" => {
                changed.entities[1].name = intern(&mut changed.archive.strings, "LateQuestActor");
                "names an owner"
            }
            "actor" => {
                let class = intern(&mut changed.archive.strings, "gCCharacterMovement_PS");
                let mut o = changed.entities[1].sets[0].object.clone();
                let b = o.body.as_mut().unwrap();
                b.class = class;
                b.class_version = 1;
                b.props.list.clear();
                b.data = ClassData::Raw(vec![1, 0]);
                changed.entities[1].sets.push(TemplateSet {
                    id: 1,
                    class,
                    object: o,
                    magic: 0xDEADC0DE,
                });
                "forbidden character peer"
            }
            _ => {
                changed.entities[1].sets.clear();
                "required gCNPC_PS"
            }
        };
        let mut save =
            document::Plan::write(&root, &path, Some(bytes.clone()), changed.write(), false)
                .unwrap();
        save.guard_references(guard.clone()).unwrap();
        let error = match save.apply() {
            Err(e) => e.to_string(),
            Ok(_) => panic!("{mode}: invalid final save accepted"),
        };
        assert!(error.contains(expected), "{mode}: {error}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(!root.join("risen-mods/backup").exists());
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
            .starts_with("risen-npc-guards-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
