use risen_formats::{
    archive::StrRef,
    enums::{self, EnumStatus},
    props::Property,
    value::{EnumDomain, Value},
};
use std::collections::BTreeSet;

fn property(name: &str, number: u32) -> (Property, Vec<String>) {
    let strings = vec!["Test".into(), format!("bTPropertyContainer<enum {name}>")];
    let mut value = vec![0x34, 0x12];
    value.extend_from_slice(&number.to_le_bytes());
    (
        Property {
            name: StrRef(0),
            ty: StrRef(1),
            version: 77,
            value,
        },
        strings,
    )
}

#[test]
fn catalogues_are_sorted_disjoint_and_have_unique_names_and_deliberate_domains() {
    let schemas = enums::catalog();
    assert_eq!(schemas.len(), 66);
    assert_eq!(enums::unresolved().len(), 15);
    assert!(schemas.windows(2).all(|w| w[0].name() < w[1].name()));
    assert!(
        enums::unresolved()
            .windows(2)
            .all(|w| w[0].name < w[1].name)
    );
    assert_eq!(schemas.iter().filter(|s| s.mask().is_some()).count(), 1);
    for schema in schemas {
        assert_eq!(enums::schema(schema.name()).unwrap().name(), schema.name());
        assert!(!schema.members().is_empty());
        let names = schema
            .members()
            .iter()
            .map(|m| &m.name)
            .collect::<BTreeSet<_>>();
        assert_eq!(names.len(), schema.members().len());
        assert!(schema.observed().iter().all(|v| v.count > 0));
        assert!(
            schema
                .observed()
                .windows(2)
                .all(|w| w[0].value < w[1].value)
        );
        if let Some(mask) = schema.mask() {
            assert_eq!(schema.name(), "eERigidbody_Flag");
            assert_eq!(mask, 0xff);
            assert!(schema.members().iter().all(|m| m.value & !mask == 0));
        }
    }
    for unresolved in enums::unresolved() {
        assert!(enums::schema(&unresolved.name).is_none());
        assert!(!unresolved.observed.is_empty());
    }
    assert_eq!(enums::provenance().corpus_files, 3446);
    assert_eq!(enums::provenance().reference_sha256.len(), 64);
}

#[test]
fn every_label_is_exact_and_count_markers_cannot_be_selected_as_new_values() {
    let mut sentinels = 0;
    for schema in enums::catalog() {
        let old = schema
            .members()
            .iter()
            .find(|m| m.selectable)
            .unwrap()
            .value;
        for member in schema.members() {
            assert!(
                schema
                    .names_for_value(member.value)
                    .any(|n| n == member.name)
            );
            if member.selectable {
                assert_eq!(schema.value_by_name(&member.name), Some(member.value));
                assert!(schema.permits(old, member.value));
                assert_eq!(schema.status(member.value), EnumStatus::Known);
            } else {
                sentinels += 1;
                assert!(schema.value_by_name(&member.name).is_none());
                assert!(!schema.permits(old, member.value));
                assert_eq!(schema.status(member.value), EnumStatus::Sentinel);
            }
        }
    }
    assert_eq!(sentinels, 5);
    assert!(
        enums::schema("gEGender")
            .unwrap()
            .value_by_name("Male")
            .is_none()
    );
    assert!(enums::schema("gEGender ").is_none());
    assert!(enums::schema("GEGENDER").is_none());
    // This array-only enum uses these exact labels in the reference. Do not invent aliases
    // matching its type name or silently equate it with a similarly named enum.
    let direction = enums::schema("gEDirection").unwrap();
    assert_eq!(
        direction.value_by_name("eEVelocityDirectionFrom_World"),
        Some(4)
    );
    assert_eq!(direction.value_by_name("gEDirection_World"), None);
    let skill = enums::schema("gESkill").unwrap();
    assert_eq!(skill.value_by_name("gESkill_None"), Some(u32::MAX));
    assert_eq!(skill.status(u32::MAX), EnumStatus::Known);
    assert!(skill.permits(0, u32::MAX));
    assert!(!skill.permits(0, 34));
    let modifier = enums::schema("gESkillModifier").unwrap();
    assert_eq!(
        modifier.value_by_name("gESkillModifier_AddPercentOfMax"),
        Some(3)
    );
    assert!(!modifier.permits(0, 4));
    let playback = enums::schema("eEMoverPlayBackMode").unwrap();
    assert_eq!(
        playback.value_by_name("eEMoverPlayBackMode_PingPong"),
        Some(2)
    );
    assert!(!playback.permits(0, 3));
}

#[test]
fn sparse_values_and_flags_have_distinct_semantics_and_unknown_bits_survive() {
    let groups = enums::schema("eECollisionGroup").unwrap();
    assert!(!groups.permits(1, 0));
    assert_eq!(groups.value_by_name("eECollisionGroup_Static"), Some(1));
    assert!(!groups.permits(1, 21));
    assert!(!groups.permits(1, u32::MAX));
    let flags = enums::schema("eERigidbody_Flag").unwrap();
    for value in 0..=255 {
        assert!(flags.permits(0, value));
        assert_eq!(flags.status(value), EnumStatus::Known);
        assert!(flags.permits(0x100, 0x100 | value));
        assert!(!flags.permits(0x100, value));
    }
    assert_eq!(flags.status(0x101), EnumStatus::UnknownBits { bits: 0x100 });
    assert_eq!(flags.value_by_name("eERigidbody_Flag_FROZEN"), Some(0x7e));
}

#[test]
fn automatic_domains_preserve_headers_and_explicit_schemas_take_precedence() {
    let (mut p, mut s) = property("gEGender", 0);
    let value = Value::Enum {
        name: "gEGender".into(),
        value: 1,
    };
    let original = p.value.clone();
    let strings = s.clone();
    assert!(
        p.set_typed(
            &mut s,
            &value,
            Some(&EnumDomain::Values {
                name: "WrongType",
                values: &[0, 1]
            })
        )
        .is_err()
    );
    assert_eq!(p.value, original);
    assert_eq!(s, strings);
    let edit = p.set_typed(&mut s, &value, None).unwrap();
    assert!(edit.changed);
    assert_eq!(edit.before_bytes, original);
    assert_eq!(&p.value[..2], &[0x34, 0x12]);
    assert_eq!(p.version, 77);
    assert_eq!(p.typed(&s).unwrap(), value);
    let original = p.value.clone();
    assert!(
        p.set_typed(
            &mut s,
            &Value::Enum {
                name: "gEGender".into(),
                value: 2
            },
            None
        )
        .is_err()
    );
    assert_eq!(p.value, original);
    assert_eq!(s, strings);
}

#[test]
fn observed_unknown_number_does_not_become_an_allowed_target_and_noop_stays_exact() {
    let schema = enums::schema("eEPhysicRangeType").unwrap();
    let unknown = 466268392;
    assert!(
        schema
            .observed()
            .iter()
            .any(|v| v.value == unknown && v.count == 17)
    );
    assert_eq!(
        schema.status(unknown),
        EnumStatus::UnknownValue { value: unknown }
    );
    assert!(!schema.permits(1, unknown));
    let (mut p, mut s) = property(schema.name(), unknown);
    let original = p.value.clone();
    let value = p.typed(&s).unwrap();
    assert!(!p.set_typed(&mut s, &value, None).unwrap().changed);
    assert_eq!(p.value, original);
    p.set_typed(
        &mut s,
        &Value::Enum {
            name: schema.name().into(),
            value: 1,
        },
        None,
    )
    .unwrap();
    let before = p.value.clone();
    assert!(p.set_typed(&mut s, &value, None).is_err());
    assert_eq!(p.value, before);
}

#[test]
fn unresolved_types_never_alias_other_enums_or_gain_a_domain_from_observed_values() {
    for entry in enums::unresolved() {
        let old = entry.observed[0].value;
        let (mut p, mut s) = property(&entry.name, old);
        let original = p.value.clone();
        let strings = s.clone();
        let value = p.typed(&s).unwrap();
        assert!(!p.set_typed(&mut s, &value, None).unwrap().changed);
        assert!(
            p.set_typed(
                &mut s,
                &Value::Enum {
                    name: entry.name.clone(),
                    value: old ^ 1
                },
                None
            )
            .is_err()
        );
        assert_eq!(p.value, original);
        assert_eq!(s, strings);
    }
    let (mut p, mut s) = property("FutureEnum", 0);
    let value = Value::Enum {
        name: "FutureEnum".into(),
        value: 1,
    };
    assert!(p.set_typed(&mut s, &value, None).is_err());
    p.set_typed(
        &mut s,
        &value,
        Some(&EnumDomain::Values {
            name: "FutureEnum",
            values: &[0, 1],
        }),
    )
    .unwrap();
}
