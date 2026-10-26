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
fn fixture(layout: MovementLayout) -> (PropertyObject, Vec<String>) {
    let mut strings = vec!["".into()];
    let class = intern(&mut strings, CLASS);
    let list = fields(layout)
        .iter()
        .map(|name| {
            let ty = field_type(name);
            Property {
                name: intern(&mut strings, name),
                ty: intern(&mut strings, ty),
                version: 30,
                value: if ty == "bool" {
                    vec![0]
                } else {
                    1f32.to_le_bytes().to_vec()
                },
            }
        })
        .collect();
    (
        PropertyObject {
            version: 1,
            body: Some(ObjectBody {
                unknown1: 1,
                unknown2: 1,
                class,
                unknown3: 1,
                unknown4: 0,
                class_version: 79,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(vec![79, 0]),
            }),
        },
        strings,
    )
}
fn bytes(o: &PropertyObject) -> Vec<u8> {
    let mut w = Writer::default();
    o.write(&mut w);
    w.buf
}

#[test]
fn movement_missing_upgrade_retains_old_field_bytes_wrappers_and_drops_only_skipped_inertia() {
    for layout in [
        MovementLayout::LegacyAnimationInertia,
        MovementLayout::WithoutFallDampingAndLevitation,
        MovementLayout::WithoutLevitationModifier,
    ] {
        let (old, mut strings) = fixture(layout);
        let mut current = old.clone();
        let old_fields = current.body.as_ref().unwrap().props.list.clone();
        current.body.as_mut().unwrap().props.list = CURRENT
            .iter()
            .map(|name| {
                if let Some(p) = old_fields
                    .iter()
                    .find(|p| strings[p.name.0 as usize] == *name)
                {
                    p.clone()
                } else {
                    let bits = MISSING_DEFAULTS.iter().find(|(n, _)| n == name).unwrap().1;
                    Property {
                        name: intern(&mut strings, name),
                        ty: intern(&mut strings, "float"),
                        version: 30,
                        value: bits.to_le_bytes().to_vec(),
                    }
                }
            })
            .collect();
        for template in [false, true] {
            let entry = |object: PropertyObject| super::super::Entry {
                version: 79,
                class: template.then_some(object.body.as_ref().unwrap().class),
                magic: 0xDEADC0DE,
                object,
            };
            let before = entry(old.clone());
            let after = entry(current.clone());
            SavePolicy::check_missing_field_upgrade(&before, &after, &strings, template, layout)
                .unwrap();
            for mode in 0..5 {
                let mut bad = after.clone();
                match mode {
                    0 => bad.magic ^= 1,
                    1 => bad.object.body.as_mut().unwrap().unknown1 ^= 1,
                    2 => {
                        bad.object.body.as_mut().unwrap().props.list[1].value =
                            (-0f32).to_le_bytes().to_vec()
                    }
                    _ => {
                        bad.object
                            .body
                            .as_mut()
                            .unwrap()
                            .props
                            .list
                            .iter_mut()
                            .find(|p| strings[p.name.0 as usize] == "LevitationModifier")
                            .unwrap()
                            .value = if mode == 3 {
                            1f32.to_le_bytes().to_vec()
                        } else {
                            vec![0; 3]
                        }
                    }
                }
                assert!(
                    SavePolicy::check_missing_field_upgrade(
                        &before, &bad, &strings, template, layout
                    )
                    .is_err(),
                    "{layout:?}/{template}/{mode}"
                );
            }
        }
        // Only the natively skipped name is dropped: a dropped retained field still refuses.
        let mut short = current.clone();
        short.body.as_mut().unwrap().props.list.remove(0);
        let entry = |object: PropertyObject| super::super::Entry {
            version: 79,
            class: None,
            magic: 0xDEADC0DE,
            object,
        };
        assert!(
            SavePolicy::check_missing_field_upgrade(
                &entry(old.clone()),
                &entry(short),
                &strings,
                false,
                layout
            )
            .is_err(),
            "{layout:?}"
        );
    }
}

#[test]
fn movement_final_policy_rechecks_planned_frames_owner_ancestors_and_string_meanings() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let (a, b) = (0..PROFILES.len())
        .find_map(|a| {
            (a + 1..PROFILES.len())
                .find(|&b| {
                    CURRENT
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| !SPEEDS.contains(n))
                        .all(|(i, _)| PROFILES[a][i] == PROFILES[b][i])
                })
                .map(|b| (a, b))
        })
        .unwrap();
    let (mut movement, mut strings) = fixture(MovementLayout::Current);
    for (p, v) in movement
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .zip(&PROFILES[a])
    {
        p.value = v.clone();
    }
    let mut sets = Vec::new();
    for &class in REQUIRED {
        let class = intern(&mut strings, class);
        sets.push(TemplateSet {
            id: 1,
            class,
            magic: 0xDEADC0DE,
            object: PropertyObject {
                version: 1,
                body: Some(ObjectBody {
                    unknown1: 1,
                    unknown2: 1,
                    class,
                    unknown3: 1,
                    unknown4: 0,
                    class_version: 1,
                    unknown5: 201,
                    props: Properties {
                        version: 201,
                        list: Vec::new(),
                    },
                    data: ClassData::Raw(Vec::new()),
                }),
            },
        });
    }
    sets.push(TemplateSet {
        id: 79,
        class: movement.body.as_ref().unwrap().class,
        magic: 0xDEADC0DE,
        object: movement,
    });
    let name = intern(&mut strings, "Mover");
    let entity = |id, sets| TemplateEntity {
        version: 217,
        id: PropertyId {
            guid: [id; 16],
            extra: 0,
        },
        flags: vec![1; 8],
        ref_template: None,
        render_alpha: 1.0,
        view_range: 1.0,
        insert_type: 0,
        name,
        position: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        old_a: Vec::new(),
        data_changed: 0,
        old_b: Vec::new(),
        tail: vec![0, 0, 0, 0],
        sets,
    };
    let original = Tple {
        archive: Archive {
            version: 1,
            body: Vec::new(),
            table_version: 1,
            strings,
        },
        version: 1,
        entities: vec![entity(1, Vec::new()), entity(2, sets)],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let before = original.write();
    let mut changed = original.clone();
    for (p, v) in changed.entities[1]
        .sets
        .last_mut()
        .unwrap()
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .zip(&PROFILES[b])
    {
        p.value = v.clone();
    }
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let mut policy = SavePolicy::new(old.last(), &entries, changed.strings(), true).unwrap();
    let index = |t: &Tple| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/mover.tple", t)
            .unwrap();
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: [2; 16],
    };
    policy.bind_owner(&index(&original), key).unwrap();
    policy.validate(&index(&changed), key).unwrap();
    for mode in 0..10 {
        let mut late = changed.clone();
        match mode {
            0 => {
                late.entities[1].sets.last_mut().unwrap().object =
                    original.entities[1].sets.last().unwrap().object.clone()
            }
            1 => late.entities[1].sets[0].magic ^= 1,
            2 => late.entities[1].sets.last_mut().unwrap().magic ^= 1,
            3 => late.entities[1].flags[0] ^= 1,
            4 => late.entities[1].position[1] = 10.0,
            5 => late.entities[1].name = crate::archive::StrRef(0),
            6 => late.hierarchy = vec![(-1, -1)],
            7 => late.entities[0].position[1] = 10.0,
            8 => late.archive.strings[0] = "Different meaning".into(),
            _ => late.entities[1].ref_template = Some(late.entities[1].id),
        }
        assert!(
            policy.validate(&index(&late), key).is_err(),
            "late mode {mode}"
        );
    }
    assert_eq!(original.write(), before);
}

#[test]
fn character_movement_four_lists_and_typed_noops_keep_exact_bytes_and_absent_fields() {
    for (&layout, count) in LAYOUTS.iter().zip([58, 56, 55, 57]) {
        let (mut o, mut strings) = fixture(layout);
        let before = bytes(&o);
        let pool = strings.clone();
        assert_eq!(
            check_character_movement_schema(&o, &strings).unwrap(),
            layout
        );
        assert_eq!(o.body.as_ref().unwrap().props.list.len(), count);
        for p in &mut o.body.as_mut().unwrap().props.list {
            let value = p.typed(&strings).unwrap();
            assert!(!p.set_typed(&mut strings, &value, None).unwrap().changed);
        }
        assert_eq!(bytes(&o), before);
        assert_eq!(strings, pool);
        assert!(o.typed(&strings, "ApplyGravity").is_err());
        assert_eq!(
            o.typed(&strings, "LevitationModifier").is_ok(),
            layout == MovementLayout::Current
        );
        assert_eq!(
            o.typed(&strings, "AniVelocityInertia").is_ok(),
            layout == MovementLayout::LegacyAnimationInertia
        );
    }
}

#[test]
fn character_movement_refuses_missing_duplicate_reordered_mistyped_and_unobserved_lists() {
    for &layout in LAYOUTS {
        let (original, strings) = fixture(layout);
        for mode in 0..7 {
            let mut o = original.clone();
            let mut pool = strings.clone();
            let list = &mut o.body.as_mut().unwrap().props.list;
            match mode {
                0 => {
                    list.pop();
                }
                1 => list.push(list[0].clone()),
                2 => list.swap(0, 1),
                3 => list[0].name = intern(&mut pool, "ApplyGravity"),
                4 => list[1].ty = intern(&mut pool, "long"),
                5 => list[0].version = 29,
                _ => {
                    let first = list[0].clone();
                    list.push(Property {
                        name: intern(&mut pool, "Unreviewed"),
                        ..first
                    });
                }
            }
            let before = bytes(&o);
            assert!(
                check_character_movement_schema(&o, &pool).is_err(),
                "{layout:?}/{mode}"
            );
            assert_eq!(bytes(&o), before);
        }
    }
    // Having either missing member of the fall-damping pair alone is not an observed list.
    for name in ["FallXZDecceleration", "FallXZDeccelerationWarmUpTime"] {
        let (mut o, strings) = fixture(MovementLayout::Current);
        o.body
            .as_mut()
            .unwrap()
            .props
            .list
            .retain(|p| strings[p.name.0 as usize] != name);
        assert!(check_character_movement_schema(&o, &strings).is_err());
    }
}

#[test]
fn character_movement_refuses_headers_versions_class_data_and_invalid_scalar_encodings() {
    for &layout in LAYOUTS {
        let (original, strings) = fixture(layout);
        for mode in 0..16 {
            let mut o = original.clone();
            let b = o.body.as_mut().unwrap();
            match mode {
                0 => o.version = 2,
                1 => b.unknown1 = 0,
                2 => b.unknown2 = 0,
                3 => b.unknown3 = 0,
                4 => b.unknown4 = 1,
                5 => b.unknown5 = 200,
                6 => b.props.version = 200,
                7 => b.class_version = 78,
                8 => b.data = ClassData::Raw(vec![78, 0]),
                9 => b.data = ClassData::Raw(vec![79, 0, 0]),
                10 => b.data = ClassData::Raw(vec![79]),
                11 => b.props.list[0].value = vec![2],
                12 => b.props.list[0].value.push(0),
                13 => {
                    b.props.list[1].value.pop();
                }
                14 => b.props.list[1].value.push(0),
                _ => b.class = StrRef(u16::MAX),
            }
            assert!(
                check_character_movement_schema(&o, &strings).is_err(),
                "{layout:?}/{mode}"
            );
        }
    }
    assert!(
        check_character_movement_schema(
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
fn character_movement_inspection_keeps_signed_floats_and_refuses_nonfinite_without_rewriting() {
    let (mut o, strings) = fixture(MovementLayout::Current);
    for bits in [
        (-2000f32).to_bits(),
        (-0f32).to_bits(),
        f32::INFINITY.to_bits(),
        0x7fc0abcd,
    ] {
        o.body.as_mut().unwrap().props.list[1].value = bits.to_le_bytes().to_vec();
        let before = bytes(&o);
        let result = check_character_movement_schema(&o, &strings);
        if f32::from_bits(bits).is_finite() {
            result.unwrap();
        } else {
            assert!(result.unwrap_err().contains("nonfinite"));
        }
        assert_eq!(bytes(&o), before);
    }
    let (o, strings) = fixture(MovementLayout::LegacyAnimationInertia);
    assert_eq!(
        o.typed(&strings, "AniVelocityInertia").unwrap(),
        Value::Float(1.0)
    );
    assert!(o.typed(&strings, "FallXZDecceleration").is_err());
}
