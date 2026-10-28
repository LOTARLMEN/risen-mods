use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Properties, Property},
};

fn fixture(version: u16) -> (PropertyObject, Vec<String>, [i32; SKILL_COUNT]) {
    let values = std::array::from_fn(|i| match i {
        0 => i32::MIN,
        1 => i32::MAX,
        2 => -1,
        3 => 0,
        _ => i as i32 * 17 - 200,
    });
    let mut raw = version.to_le_bytes().to_vec();
    for value in values {
        raw.extend(value.to_le_bytes());
    }
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class: StrRef(1),
                unknown3: 1,
                unknown4: 0,
                class_version: version,
                unknown5: 201,
                props: Properties {
                    version: 201,
                    list: vec![],
                },
                data: ClassData::Raw(raw),
            }),
        },
        vec!["".into(), CLASS.into()],
        values,
    )
}
fn bytes(object: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    object.write(&mut w);
    w.buf
}

#[test]
fn skills_observed_versions_decode_all_signed_words_without_changes() {
    for version in [1, 4] {
        let (object, strings, values) = fixture(version);
        let before = bytes(&object);
        let pool = strings.clone();
        let data = check_skills_schema(&object, &strings).unwrap();
        assert_eq!(data.version, version);
        assert_eq!(data.base_values, values);
        assert_eq!(bytes(&object), before);
        assert_eq!(strings, pool);
        // Schema acceptance alone authorizes nothing; edits go through SavePolicy rules.
        assert_eq!(super::super::profile(CLASS), Some(false));
    }
}

#[test]
fn skills_refuse_every_truncated_extended_or_unreviewed_payload_without_rewriting() {
    for version in [1, 4] {
        let (object, strings, _) = fixture(version);
        for length in (0..CLASS_DATA_BYTES).chain(CLASS_DATA_BYTES + 1..=CLASS_DATA_BYTES + 8) {
            let mut bad = object.clone();
            let ClassData::Raw(raw) = &mut bad.body.as_mut().unwrap().data else {
                unreachable!()
            };
            raw.resize(length, 0);
            let before = bytes(&bad);
            assert!(
                check_skills_schema(&bad, &strings).is_err(),
                "v{version}, length {length}"
            );
            assert_eq!(bytes(&bad), before);
        }
        for outer in [0, 1, 2, 3, 4, 5, u16::MAX] {
            for inner in [0, 1, 2, 3, 4, 5, u16::MAX] {
                if outer == version && inner == version {
                    continue;
                }
                let mut bad = object.clone();
                let body = bad.body.as_mut().unwrap();
                body.class_version = outer;
                let ClassData::Raw(raw) = &mut body.data else {
                    unreachable!()
                };
                raw[..2].copy_from_slice(&inner.to_le_bytes());
                if (outer, inner) == (1, 1) || (outer, inner) == (4, 4) {
                    continue;
                }
                let before = bytes(&bad);
                assert!(
                    check_skills_schema(&bad, &strings).is_err(),
                    "versions {outer}/{inner}"
                );
                assert_eq!(bytes(&bad), before);
            }
        }
    }
}

#[test]
fn skills_refuse_missing_bodies_wrong_classes_headers_and_nonempty_properties() {
    let (object, strings, _) = fixture(4);
    let mut empty = object.clone();
    empty.body = None;
    assert!(check_skills_schema(&empty, &strings).is_err());
    for mode in 0..10 {
        let mut bad = object.clone();
        let body = bad.body.as_mut().unwrap();
        match mode {
            0 => bad.version = 2,
            1 => body.class = StrRef(0),
            2 => body.class = StrRef(u16::MAX),
            3 => body.unknown1 = 0,
            4 => body.unknown2 = 0,
            5 => body.unknown3 = 0,
            6 => body.unknown4 = 1,
            7 => body.unknown5 = 200,
            8 => body.props.version = 200,
            _ => body.props.list.push(Property {
                name: StrRef(0),
                ty: StrRef(0),
                version: 30,
                value: vec![],
            }),
        }
        let before = bytes(&bad);
        assert!(check_skills_schema(&bad, &strings).is_err(), "mode {mode}");
        assert_eq!(bytes(&bad), before);
    }
}

#[test]
fn native_domain_table_and_xp_relation() {
    // Pinned against Game.dll/Script_Game.dll by tools/check-gameplay-skills-domain.py.
    assert_eq!(NATIVE_RANGES[STAT_LV], (1, -1));
    assert!(PROTECTIONS.clone().all(|i| NATIVE_RANGES[i] == (-1, -1)));
    assert_eq!(NATIVE_RANGES[7..10], [(0, 200); 3]);
    assert_eq!(NATIVE_RANGES[21], (0, 4));
    assert_eq!(
        [0, 1, 2, 10, 40].map(xp_next),
        [500, 1500, 3000, 33000, 430500]
    );
    assert!(xp_next(2929) <= i64::from(i32::MAX) && xp_next(2930) > i64::from(i32::MAX));
}

fn valid_words() -> [i32; SKILL_COUNT] {
    let mut v = [0; SKILL_COUNT];
    v[..9].copy_from_slice(&[300, 0, 5, 0, 0, 300, 0, 50, 40]);
    v
}
fn with_words(object: &PropertyObject, values: &[i32; SKILL_COUNT]) -> PropertyObject {
    let mut object = object.clone();
    let body = object.body.as_mut().unwrap();
    let mut raw = body.class_version.to_le_bytes().to_vec();
    for v in values {
        raw.extend(v.to_le_bytes());
    }
    body.data = ClassData::Raw(raw);
    object
}

#[test]
fn skills_final_policy_retains_planned_frames_peers_owner_ancestors_and_strings() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let (stock, mut strings, _) = fixture(4);
    let skills = with_words(&stock, &valid_words());
    strings.push("gCNPC_PS".into());
    let mut npc = skills.clone();
    let b = npc.body.as_mut().unwrap();
    b.class = StrRef((strings.len() - 1) as u16);
    b.class_version = 1;
    b.data = ClassData::Raw(Vec::new());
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
    let original = Tple {
        archive: Archive {
            version: 1,
            body: vec![],
            table_version: 1,
            strings,
        },
        version: 1,
        entities: vec![entity(1, vec![]), entity(2, vec![skills.clone(), npc])],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let mut stronger = valid_words();
    stronger[7] = 150;
    let mut changed = original.clone();
    changed.entities[1].sets[0].object = with_words(&skills, &stronger);
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let mut policy = SavePolicy::new(old.first(), &entries, changed.strings(), true).unwrap();
    let index = |t: &Tple| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/skills.tple", t)
            .unwrap();
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: [2; 16],
    };
    policy.bind_owner(&index(&original), key).unwrap();
    policy.validate(&index(&changed), key).unwrap();
    let root = std::env::temp_dir().join(format!(
        "risen-skills-atomic-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    let path = root.join("data/common/templates/skills.tple");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(
        root.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\n",
    )
    .unwrap();
    std::fs::write(&path, original.write()).unwrap();
    let mut vfs = crate::vfs::GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = crate::property_sets::Donor::from_template(&changed, 1, CLASS).unwrap();
    let plan = crate::property_sets::plan_template_with_name_dependencies(
        &original,
        &[crate::property_sets::Edit::Replace(donor)],
        &mut vfs,
        &refs,
        "data/common/templates/skills.tple",
    )
    .unwrap();
    assert_eq!(plan.after_bytes(), changed.write());
    let mut overpowered = stronger;
    overpowered[7] = 201;
    for mode in 0..11 {
        let mut late = changed.clone();
        match mode {
            0 => late.entities[1].sets[0].object = skills.clone(),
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
            9 => late.entities[1].sets[0].object = with_words(&skills, &overpowered),
            _ => {
                late.entities[1].sets.remove(0);
            }
        }
        assert!(policy.validate(&index(&late), key).is_err(), "late {mode}");
        let mut save =
            crate::document::Plan::write(&root, &path, Some(original.write()), late.write(), false)
                .unwrap();
        save.guard_references(plan.reference_guard.clone().unwrap())
            .unwrap();
        assert!(save.apply().is_err(), "late save {mode}");
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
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
            .starts_with("risen-skills-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
