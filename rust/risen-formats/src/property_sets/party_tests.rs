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
const OWNER: PropertyId = PropertyId {
    guid: [7; 16],
    extra: 0,
};
/// `name` indexes the fixture table: 0 = "", 1 = "Bandits".
fn current(name: u16, is_leader: u8, owner: &PropertyId) -> Vec<u8> {
    let mut raw = 3u16.to_le_bytes().to_vec();
    raw.extend(name.to_le_bytes());
    raw.extend([is_leader, 1, 0, 1]);
    raw.extend(owner.guid);
    raw.extend(owner.extra.to_le_bytes());
    raw
}
fn fixture(version: u16, fields: &[(&str, &str)], data: Vec<u8>) -> (PropertyObject, Vec<String>) {
    // Index 1 is reserved for the party name of `current` fixtures.
    let mut strings = vec![String::new(), "Bandits".into()];
    let list = fields
        .iter()
        .map(|&(name, ty)| Property {
            name: intern(&mut strings, name),
            ty: intern(&mut strings, ty),
            version: 30,
            value: match ty {
                "bCString" => vec![0, 0],
                "bool" => vec![0],
                "eCEntityProxy" => vec![1, 0, 0],
                _ => vec![1, 0, 0, 0, 0, 0],
            },
        })
        .collect();
    let class = intern(&mut strings, CLASS);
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
                data: ClassData::Raw(data),
            }),
        },
        strings,
    )
}
fn bytes(object: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    object.write(&mut w);
    w.buf
}
fn raw_mut(object: &mut PropertyObject) -> &mut Vec<u8> {
    match &mut object.body.as_mut().unwrap().data {
        ClassData::Raw(raw) => raw,
        _ => unreachable!(),
    }
}

#[test]
fn party_observed_layouts_decode_without_changes() {
    let named = current(1, 1, &OWNER);
    for (version, fields, data, layout, member) in [
        (
            3,
            CURRENT_FIELDS,
            current(0, 0, &OWNER),
            PartyLayout::Current,
            Some(("", false)),
        ),
        (
            3,
            CURRENT_FIELDS,
            named,
            PartyLayout::Current,
            Some(("Bandits", true)),
        ),
        (
            3,
            CURRENT_FIELDS_NO_REJOIN,
            current(0, 0, &OWNER),
            PartyLayout::CurrentWithoutAutoRejoin,
            Some(("", false)),
        ),
        (
            1,
            LEGACY_V1_FIELDS,
            LEGACY_V1_DATA.to_vec(),
            PartyLayout::LegacyV1,
            None,
        ),
        (
            2,
            LEGACY_V2_FIELDS,
            LEGACY_V2_DATA.to_vec(),
            PartyLayout::LegacyV2,
            None,
        ),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let before = bytes(&object);
        let data = check_party_schema(&object, &strings).unwrap();
        assert_eq!((data.version, data.layout), (version, layout));
        assert_eq!(
            data.member.as_ref().map(|m| (m.name.as_str(), m.is_leader)),
            member
        );
        if let Some(m) = &data.member {
            assert_eq!(m.owner, OWNER);
        }
        assert_eq!(check_owner_proxy(&data, &OWNER), Ok(()));
        assert_eq!(bytes(&object), before);
    }
    // Schema acceptance alone authorizes nothing; edits go through SavePolicy rules.
    assert_eq!(super::super::profile(CLASS), Some(false));
}

#[test]
fn party_refuses_unobserved_payloads_and_layouts() {
    let cases: Vec<(&str, Box<dyn Fn(&mut PropertyObject, &mut Vec<String>)>)> = vec![
        (
            "unreviewed class version 0",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().class_version = 0;
                *raw_mut(o) = vec![0, 0];
            }),
        ),
        (
            "unreviewed class version 4",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().class_version = 4;
                raw_mut(o)[0] = 4;
            }),
        ),
        (
            "unreviewed v3 class data",
            Box::new(|o, _| raw_mut(o)[0] = 4),
        ),
        (
            "unreviewed v3 class data",
            Box::new(|o, _| raw_mut(o).push(0)),
        ),
        (
            "party name index out of range",
            Box::new(|o, _| raw_mut(o)[2] = 0xff),
        ),
        ("IsLeader is not 0/1", Box::new(|o, _| raw_mut(o)[4] = 2)),
        (
            "unreviewed owner proxy header",
            Box::new(|o, _| raw_mut(o)[5] = 2),
        ),
        (
            "unreviewed owner proxy header",
            Box::new(|o, _| raw_mut(o)[7] = 0),
        ),
        // An absent proxy as native would write it (3 bytes) changes the payload length.
        (
            "unreviewed v3 class data",
            Box::new(|o, _| {
                let raw = raw_mut(o);
                raw[7] = 0;
                raw.truncate(8);
            }),
        ),
        (
            "unreviewed property list/type/version",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list.pop();
            }),
        ),
        (
            "unreviewed property list/type/version",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list[0].version = 31;
            }),
        ),
        (
            "invalid Waiting",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().props.list[1].value = vec![0, 0];
            }),
        ),
        (
            "unreviewed object/property header",
            Box::new(|o, _| {
                o.body.as_mut().unwrap().unknown5 = 200;
            }),
        ),
        (
            "wrong class",
            Box::new(|o, s| {
                let class = intern(s, "gCSkills_PS");
                o.body.as_mut().unwrap().class = class;
            }),
        ),
    ];
    for (reason, change) in cases {
        let (mut object, mut strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
        change(&mut object, &mut strings);
        let before = bytes(&object);
        let error = check_party_schema(&object, &strings).unwrap_err();
        assert!(error.contains(reason), "{reason}: {error}");
        assert_eq!(bytes(&object), before);
    }
    // Legacy versions only with their exact observed payload and list.
    for (version, fields, data) in [
        (1, LEGACY_V1_FIELDS, vec![1, 0, 1, 1, 0, 0, 0]),
        (1, LEGACY_V1_FIELDS, vec![1, 0, 0, 0, 0, 0, 0]),
        (1, CURRENT_FIELDS, LEGACY_V1_DATA.to_vec()),
        (2, LEGACY_V2_FIELDS, vec![2, 0, 0]),
        (2, CURRENT_FIELDS, LEGACY_V2_DATA.to_vec()),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let error = check_party_schema(&object, &strings).unwrap_err();
        assert!(error.contains("legacy layout"), "{error}");
    }
}

#[test]
fn party_owner_proxy_must_be_the_owning_entity() {
    let (object, strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
    let data = check_party_schema(&object, &strings).unwrap();
    for other in [
        PropertyId {
            guid: [8; 16],
            extra: 0,
        },
        PropertyId {
            guid: OWNER.guid,
            extra: 1,
        },
    ] {
        assert!(check_owner_proxy(&data, &other)
            .unwrap_err()
            .contains("owner proxy is not the owning entity"));
    }
    // v1/v2 carry no owner proxy.
    let (object, strings) = fixture(1, LEGACY_V1_FIELDS, LEGACY_V1_DATA.to_vec());
    let data = check_party_schema(&object, &strings).unwrap();
    assert_eq!(
        check_owner_proxy(
            &data,
            &PropertyId {
                guid: [8; 16],
                extra: 0
            }
        ),
        Ok(())
    );
}

#[test]
fn party_values_refuse_legacy_layouts_and_property_list_changes() {
    for (version, fields, data) in [
        (1, LEGACY_V1_FIELDS, LEGACY_V1_DATA.to_vec()),
        (2, LEGACY_V2_FIELDS, LEGACY_V2_DATA.to_vec()),
    ] {
        let (object, strings) = fixture(version, fields, data);
        let err = check_party_values(&object, &object, &strings).unwrap_err();
        assert!(err.contains("legacy layouts"), "{err}");
    }
    let (full, strings) = fixture(3, CURRENT_FIELDS, current(0, 0, &OWNER));
    assert_eq!(check_party_values(&full, &full, &strings), Ok(None));
    // Same string table: drop AutoRejoin to get the CurrentWithoutAutoRejoin list.
    let mut short = full.clone();
    short.body.as_mut().unwrap().props.list.remove(2);
    let err = check_party_values(&full, &short, &strings).unwrap_err();
    assert!(err.contains("property list"), "{err}");
}

/// Party v3 set owned by `owner` with the plain values; `area` is interned into `strings`.
fn party_with(
    strings: &mut Vec<String>,
    owner: &PropertyId,
    member_type: u32,
    waiting: u8,
    area: &str,
    is_leader: u8,
) -> PropertyObject {
    let (mut object, fixture_strings) = fixture(3, CURRENT_FIELDS, current(0, is_leader, owner));
    // The fixture table is a prefix of every table built here.
    if strings.is_empty() {
        strings.clone_from(&fixture_strings);
    }
    assert!(strings.starts_with(&fixture_strings[..]));
    let area = intern(strings, area);
    let list = &mut object.body.as_mut().unwrap().props.list;
    list[0].value[2..6].copy_from_slice(&member_type.to_le_bytes());
    list[1].value = vec![waiting];
    list[3].value = area.0.to_le_bytes().to_vec();
    object
}

#[test]
fn party_final_policy_rechecks_frames_rules_and_merged_project_areas() {
    use crate::{
        archive::Archive,
        document::Plan,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let owner = PropertyId {
        guid: [2; 16],
        extra: 0,
    };
    let mut strings = Vec::new();
    let stock = party_with(&mut strings, &owner, 0, 0, "", 0);
    let class = |strings: &mut Vec<String>, name: &str, list| PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, name),
            unknown3: 1,
            unknown4: 0,
            class_version: 1,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(Vec::new()),
        }),
    };
    let npc = class(&mut strings, "gCNPC_PS", vec![]);
    let entity = |id, objects: Vec<PropertyObject>| TemplateEntity {
        version: 217,
        id: PropertyId {
            guid: [id; 16],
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
        sets: objects
            .into_iter()
            .map(|object| TemplateSet {
                id: object.body.as_ref().unwrap().class_version as _,
                class: object.body.as_ref().unwrap().class,
                object,
                magic: 0xDEADC0DE,
            })
            .collect(),
    };
    let tple = |strings: Vec<String>, entities, hierarchy| Tple {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        version: 1,
        entities,
        hierarchy,
    };
    // A separate project template names the areas (eCArea_StringProperty_PS PropertyNameList).
    let areas = |names: &[&str]| {
        let mut s = vec![String::new()];
        let mut value = vec![1];
        value.extend((names.len() as u32).to_le_bytes());
        for name in names {
            value.extend(intern(&mut s, name).0.to_le_bytes());
        }
        let list = vec![Property {
            name: intern(&mut s, "PropertyNameList"),
            ty: intern(&mut s, "bTObjArray<class bCString>"),
            version: 30,
            value,
        }];
        let area = class(&mut s, AREA_CLASS, list);
        tple(s, vec![entity(3, vec![area])], vec![(-1, -1)])
    };
    let original = tple(
        strings.clone(),
        vec![entity(1, vec![]), entity(2, vec![stock.clone(), npc])],
        vec![(0, 1), (-1, -1)],
    );
    let with = |member_type, area, is_leader| {
        let mut t = original.clone();
        t.entities[1].sets[0].object =
            party_with(&mut t.archive.strings, &owner, member_type, 1, area, is_leader);
        t
    };
    let changed = with(2, "Camp", 0);
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let index = |owner: &Tple, areas: Option<&Tple>| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/party.tple", owner)
            .unwrap();
        if let Some(areas) = areas {
            b.add_template("data/common/templates/areas.tple", areas)
                .unwrap();
        }
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: owner.guid,
    };
    let full = areas(&["Camp", "Harbour"]);
    let without_camp = areas(&["Harbour"]);
    let mut policy = SavePolicy::new(old.first(), &entries, changed.strings(), true).unwrap();
    // R6 is judged when the owner binds (plan time), not only at final save.
    let err = policy
        .clone()
        .bind_owner(&index(&original, Some(&without_camp)), key)
        .unwrap_err();
    assert!(err.contains("is not an eCArea_StringProperty_PS name"), "{err}");
    policy.bind_owner(&index(&original, Some(&full)), key).unwrap();
    policy.validate(&index(&changed, Some(&full)), key).unwrap();
    // Frames are unchanged here, so only the project-area recheck can refuse.
    for areas in [Some(&without_camp), None] {
        let err = policy.validate(&index(&changed, areas), key).unwrap_err();
        assert!(err.contains("is not an eCArea_StringProperty_PS name"), "{err}");
    }

    let root = std::env::temp_dir().join(format!(
        "risen-party-atomic-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    let path = root.join("data/common/templates/party.tple");
    let areas_path = root.join("data/common/templates/areas.tple");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(
        root.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n",
    )
    .unwrap();
    std::fs::write(&path, original.write()).unwrap();
    std::fs::write(&areas_path, full.write()).unwrap();
    let mut vfs = crate::vfs::GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = crate::property_sets::Donor::from_template(&changed, 1, CLASS).unwrap();
    let plan = crate::property_sets::plan_template_with_name_dependencies(
        &original,
        &[crate::property_sets::Edit::Replace(donor)],
        &mut vfs,
        &refs,
        "data/common/templates/party.tple",
    )
    .unwrap();
    assert_eq!(plan.after_bytes(), changed.write());
    let guarded = |dest: &std::path::Path, before: Option<Vec<u8>>, after: Vec<u8>| {
        let mut save = Plan::write(&root, dest, before, after, false).unwrap();
        save.guard_references(plan.reference_guard.clone().unwrap())
            .unwrap();
        save
    };
    for mode in 0..13 {
        let mut late = changed.clone();
        match mode {
            0 => late = original.clone(),
            1 => late.entities[1].sets[1].magic ^= 1,
            2 => late.entities[1].sets[0].magic ^= 1,
            3 => late.entities[1].flags[0] ^= 1,
            4 => late.entities[1].position[1] = 10.,
            5 => {
                late.archive.strings.push("Late".into());
                late.entities[1].name = StrRef((late.archive.strings.len() - 1) as u16);
            }
            6 => late.hierarchy = vec![(-1, -1)],
            7 => late.entities[0].position[1] = 10.,
            8 => late.archive.strings[0] = "DifferentMeaning".into(),
            9 => late = with(MEMBER_TYPES, "Camp", 0),
            10 => late = with(2, "camp", 0),
            11 => late = with(2, "Camp", 1),
            _ => {
                late.entities[1].sets.remove(0);
            }
        }
        assert!(
            policy.validate(&index(&late, Some(&full)), key).is_err(),
            "late {mode}"
        );
        let save = guarded(&path, Some(original.write()), late.write());
        assert!(save.apply().is_err(), "late save {mode}");
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert!(!root.join("risen-mods/backup").exists());
    }
    // The planned owner bytes, merged with an edit that drops or deletes the named area.
    for drop_area in [true, false] {
        let mut save = guarded(&path, Some(original.write()), changed.write());
        let other = if drop_area {
            Plan::write(&root, &areas_path, Some(full.write()), without_camp.write(), false)
        } else {
            Plan::remove_override(&root, &areas_path)
        }
        .unwrap();
        save.merge(other).unwrap();
        let err = save.apply().unwrap_err().to_string();
        assert!(
            err.contains("is not an eCArea_StringProperty_PS name"),
            "{drop_area}: {err}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert_eq!(std::fs::read(&areas_path).unwrap(), full.write());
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
            .starts_with("risen-party-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
