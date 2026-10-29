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
fn string(strings: &mut Vec<String>, text: &str) -> Vec<u8> {
    intern(strings, text).0.to_le_bytes().to_vec()
}
fn proxy(strings: &mut Vec<String>, text: Option<&str>) -> Vec<u8> {
    match text {
        Some(text) => [vec![1, 0, 1], string(strings, text)].concat(),
        None => vec![1, 0, 0],
    }
}
fn float(v: f32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}
/// Embedded flight path object; `which` != 0 corrupts its header/list for refusal tests.
fn flight_path(strings: &mut Vec<String>, fields: &[(&str, &str)], which: usize) -> Vec<u8> {
    let mut list: Vec<Property> = fields
        .iter()
        .map(|&(field, ty)| Property {
            name: intern(strings, field),
            ty: intern(strings, ty),
            version: 30,
            value: match ty {
                "float" => float(0.5),
                // eCEntityProxy: version u16 1, invalid flag 0 (empty proxy).
                _ => vec![1, 0, 0],
            },
        })
        .collect();
    match which {
        1 => list[0].version = 29,
        2 => list.push(list[0].clone()),
        3 => list[0].ty = intern(strings, "int"),
        // Same field name bound to a duplicate string: the schema accepts, the bytes differ.
        7 => {
            strings.push(fields[0].0.into());
            list[0].name = StrRef((strings.len() - 1) as u16);
        }
        _ => {}
    }
    let mut w = Writer::default();
    w.u16(if which == 4 { 200 } else { FLIGHT_PATH_VERSION });
    w.sized(|w| {
        Properties {
            version: if which == 5 { 200 } else { FLIGHT_PATH_VERSION },
            list,
        }
        .write(w);
        if which == 6 {
            w.u16(201);
        }
    });
    w.buf
}
fn fixture(layout: ProjectileLayout) -> (PropertyObject, Vec<String>) {
    let mut strings = vec![String::new()];
    let fields = ProjectileLayout::ALL
        .iter()
        .find(|(l, _)| *l == layout)
        .unwrap()
        .1;
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let value = match name {
                "StartVelocity" => float(50.0),
                "PivotOffset" => float(-90.0),
                "PivotStuckOffset" => float(-70.0),
                "FlightPathType" => [vec![1, 0], 1u32.to_le_bytes().to_vec()].concat(),
                "FlightPathBallistic" => flight_path(&mut strings, BALLISTIC_FIELDS, 0),
                "FlightPathSeeking" => flight_path(&mut strings, SEEKING_FIELDS, 0),
                "EnableSweepTest" | "EnableSpining" => vec![1],
                "SweepTestRadius" => float(30.0),
                "ShootEffect" => string(&mut strings, "eff_projectile_Release_Arrow_01"),
                "ShootScript" => proxy(&mut strings, Some("OnShoot_Base")),
                "OnIntersectScript" => proxy(&mut strings, None),
                "OnHitScript" => proxy(&mut strings, Some("Arrow_OnHit")),
                "DistanceToImpact" => float(0.0),
                "SpiningSpeed" => [float(1.0), float(2.0), float(3.0)].concat(),
                _ => unreachable!("{name}"),
            };
            Property {
                name: intern(&mut strings, name),
                ty: intern(&mut strings, ty),
                version: 30,
                value,
            }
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
                class_version: 1,
                unknown5: 201,
                props: Properties { version: 201, list },
                data: ClassData::Raw(vec![]),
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
fn body(o: &mut PropertyObject) -> &mut ObjectBody {
    o.body.as_mut().unwrap()
}

#[test]
fn projectile_observed_layouts_decode_without_changing_bytes() {
    assert_eq!(super::super::profile(CLASS), Some(false));
    for (layout, fields) in ProjectileLayout::ALL {
        let (o, strings) = fixture(layout);
        let before = bytes(&o);
        let data = check_projectile_schema(&o, &strings).unwrap();
        assert_eq!(bytes(&o), before);
        assert_eq!(data.layout, layout);
        assert_eq!(
            (
                data.start_velocity,
                data.pivot_offset,
                data.pivot_stuck_offset
            ),
            (50.0, -90.0, -70.0)
        );
        assert_eq!(data.flight_path_type, 1);
        assert_eq!(
            data.ballistic,
            Ballistic {
                velocity_loss: 0.5,
                deactivation_velocity: 0.5,
                gravity: 0.5
            }
        );
        assert_eq!(data.seeking_target, None);
        assert_eq!(data.shoot_effect, "eff_projectile_Release_Arrow_01");
        assert_eq!(
            (
                data.shoot_script.as_deref(),
                data.on_intersect_script.as_deref(),
                data.on_hit_script.as_deref()
            ),
            (Some("OnShoot_Base"), None, Some("Arrow_OnHit"))
        );
        let has = |name| fields.iter().any(|(f, _)| *f == name);
        assert_eq!(data.enable_sweep_test.is_some(), has("EnableSweepTest"));
        assert_eq!(
            data.sweep_test_radius,
            has("SweepTestRadius").then_some(30.0)
        );
        assert_eq!(
            data.distance_to_impact,
            has("DistanceToImpact").then_some(0.0)
        );
        assert_eq!(data.enable_spining, has("EnableSpining").then_some(true));
        assert_eq!(
            data.spining_speed,
            has("SpiningSpeed").then_some([1.0, 2.0, 3.0])
        );
    }
}

#[test]
fn projectile_schema_refuses_unreviewed_headers_lists_values_and_flight_paths() {
    type Mutate = fn(&mut PropertyObject, &mut Vec<String>);
    let cases: &[(Mutate, &str)] = &[
        (|o, _| body(o).class_version = 2, "class version"),
        (
            |o, _| body(o).data = ClassData::Raw(vec![1, 0]),
            "class data",
        ),
        (|o, _| body(o).unknown5 = 200, "header"),
        (|o, _| o.version = 2, "header"),
        (|o, s| body(o).class = intern(s, "gCMap_PS"), "wrong class"),
        (|o, _| body(o).props.list.swap(0, 1), "property list"),
        (|o, _| body(o).props.list[14].version = 29, "property list"),
        (
            |o, s| body(o).props.list[0].ty = intern(s, "double"),
            "property list",
        ),
        (
            // A gap the corpus does not have: only the sweep pair is dropped from the middle.
            |o, _| {
                body(o).props.list.remove(12);
            },
            "property list",
        ),
        (
            |o, _| {
                let list = &mut body(o).props.list;
                list.truncate(11);
            },
            "property list",
        ),
        (
            |o, _| body(o).props.list[3].value = [vec![1, 0], 2u32.to_le_bytes().to_vec()].concat(),
            "FlightPathType",
        ),
        (
            |o, _| body(o).props.list[6].value = vec![],
            "invalid EnableSweepTest",
        ),
        (
            |o, s| body(o).props.list[4].value = flight_path(s, SEEKING_FIELDS, 0),
            "gCFlightPathBallistic property list",
        ),
    ];
    for (i, (mutate, expected)) in cases.iter().enumerate() {
        let (mut o, mut strings) = fixture(ProjectileLayout::Current);
        mutate(&mut o, &mut strings);
        let error = check_projectile_schema(&o, &strings).unwrap_err();
        assert!(error.contains(expected), "case {i} {expected}: {error}");
    }
    for which in 1..=6 {
        for (index, fields) in [(4, BALLISTIC_FIELDS), (5, SEEKING_FIELDS)] {
            let (mut o, mut strings) = fixture(ProjectileLayout::Current);
            let raw = flight_path(&mut strings, fields, which);
            body(&mut o).props.list[index].value = raw;
            assert!(
                check_projectile_schema(&o, &strings).is_err(),
                "flight path case {which} at {index}"
            );
        }
    }
}

fn library() -> crate::property_sets::effect::EffectLibrary {
    let titles = ["eff_projectile_Release_Arrow_01.xeff", "Eff_New.xeff"];
    crate::property_sets::effect::EffectLibrary::parse(
        &crate::property_sets::effect::tests::library_bytes(&titles),
    )
    .unwrap()
}
fn index(o: &PropertyObject, strings: &[String], name: &str) -> usize {
    o.body
        .as_ref()
        .unwrap()
        .props
        .list
        .iter()
        .position(|p| strings[p.name.0 as usize] == name)
        .unwrap()
}
fn set(o: &mut PropertyObject, strings: &mut Vec<String>, name: &str, value: Value) {
    let at = index(o, strings, name);
    body(o).props.list[at]
        .set_typed(strings, &value, None)
        .unwrap();
}
fn set_raw(o: &mut PropertyObject, strings: &[String], name: &str, raw: Vec<u8>) {
    let at = index(o, strings, name);
    body(o).props.list[at].value = raw;
}
fn set_ballistic(o: &mut PropertyObject, strings: &mut Vec<String>, field: &str, v: f32) {
    let at = index(o, strings, "FlightPathBallistic");
    let Value::Object(mut ballistic) = body(o).props.list[at].typed(strings).unwrap() else {
        unreachable!()
    };
    *ballistic.get_mut(field).unwrap() = Value::Float(v);
    body(o).props.list[at]
        .set_typed(strings, &Value::Object(ballistic), None)
        .unwrap();
}

#[test]
fn projectile_values_accept_reviewed_replacements_in_non_legacy_layouts() {
    let library = library();
    for layout in [
        ProjectileLayout::Current,
        ProjectileLayout::WithoutSpining,
        ProjectileLayout::WithoutDistanceToImpact,
    ] {
        let (before, mut strings) = fixture(layout);
        assert_eq!(
            check_projectile_values(&before, &before, &strings, &library).unwrap(),
            Vec::<&str>::new()
        );
        let mut after = before.clone();
        set(
            &mut after,
            &mut strings,
            "StartVelocity",
            Value::Float(75.0),
        );
        set(&mut after, &mut strings, "PivotOffset", Value::Float(10.0));
        set(
            &mut after,
            &mut strings,
            "PivotStuckOffset",
            Value::Float(-5.0),
        );
        for field in ["VelocityLoss", "DeactivationVelocity", "Gravity"] {
            set_ballistic(&mut after, &mut strings, field, -2.5);
        }
        set(
            &mut after,
            &mut strings,
            "EnableSweepTest",
            Value::Bool(false),
        );
        set(
            &mut after,
            &mut strings,
            "SweepTestRadius",
            Value::Float(12.5),
        );
        set(
            &mut after,
            &mut strings,
            "ShootEffect",
            Value::String("EFF_NEW".into()),
        );
        set(
            &mut after,
            &mut strings,
            "ShootScript",
            Value::StringProxy(None),
        );
        set(
            &mut after,
            &mut strings,
            "OnIntersectScript",
            Value::StringProxy(Some("OnIntersect_Magic".into())),
        );
        set(
            &mut after,
            &mut strings,
            "OnHitScript",
            Value::StringProxy(Some("OnHit_Missile".into())),
        );
        let mut expected = vec![
            "StartVelocity",
            "PivotOffset",
            "PivotStuckOffset",
            "FlightPathBallistic",
            "EnableSweepTest",
            "SweepTestRadius",
            "ShootEffect",
            "ShootScript",
            "OnIntersectScript",
            "OnHitScript",
        ];
        if layout == ProjectileLayout::Current {
            set(
                &mut after,
                &mut strings,
                "EnableSpining",
                Value::Bool(false),
            );
            set(
                &mut after,
                &mut strings,
                "SpiningSpeed",
                Value::Vector3([-1.0, 0.0, 9.5]),
            );
            expected.extend(["EnableSpining", "SpiningSpeed"]);
        }
        assert_eq!(
            check_projectile_values(&before, &after, &strings, &library).unwrap(),
            expected,
            "{layout:?}"
        );
        // Clearing ShootEffect is allowed.
        let mut cleared = before.clone();
        set(
            &mut cleared,
            &mut strings,
            "ShootEffect",
            Value::String(String::new()),
        );
        assert_eq!(
            check_projectile_values(&before, &cleared, &strings, &library).unwrap(),
            ["ShootEffect"]
        );
    }
    // An unchanged unresolved stock ShootEffect and unregistered stock scripts are retained.
    let (mut before, mut strings) = fixture(ProjectileLayout::Current);
    set(
        &mut before,
        &mut strings,
        "ShootEffect",
        Value::String("eff_missing".into()),
    );
    set(
        &mut before,
        &mut strings,
        "OnHitScript",
        Value::StringProxy(Some("Fireball_OnHit".into())),
    );
    let mut after = before.clone();
    set(&mut after, &mut strings, "StartVelocity", Value::Float(1.0));
    assert_eq!(
        check_projectile_values(&before, &after, &strings, &library).unwrap(),
        ["StartVelocity"]
    );
}

#[test]
fn projectile_values_refuse_out_of_domain_frozen_and_legacy_edits() {
    let library = library();
    type Mutate = fn(&mut PropertyObject, &mut Vec<String>);
    let cases: &[(Mutate, &str)] = &[
        (
            |o, s| set(o, s, "StartVelocity", Value::Float(0.0)),
            "StartVelocity must be > 0",
        ),
        (
            |o, s| set(o, s, "StartVelocity", Value::Float(-20.0)),
            "StartVelocity must be > 0",
        ),
        (
            |o, s| set_raw(o, s, "StartVelocity", float(f32::NAN)),
            "nonfinite",
        ),
        (
            |o, s| set_raw(o, s, "PivotOffset", float(f32::INFINITY)),
            "nonfinite",
        ),
        (
            |o, s| set(o, s, "SweepTestRadius", Value::Float(0.0)),
            "SweepTestRadius must be > 0",
        ),
        (
            |o, s| set(o, s, "SweepTestRadius", Value::Float(-1.0)),
            "SweepTestRadius must be > 0",
        ),
        (
            |o, s| {
                set_raw(
                    o,
                    s,
                    "SpiningSpeed",
                    [float(0.0), float(f32::NAN), float(0.0)].concat(),
                )
            },
            "nonfinite",
        ),
        (
            |o, s| set_raw(o, s, "EnableSpining", vec![2]),
            "noncanonical",
        ),
        (
            |o, s| set(o, s, "ShootEffect", Value::String("eff_missing".into())),
            "not in the effect library",
        ),
        (
            |o, s| set(o, s, "ShootEffect", Value::String(" eff_new".into())),
            "not in the effect library",
        ),
        (
            |o, s| set(o, s, "ShootEffect", Value::String("eff_new.xeff".into())),
            "not in the effect library",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "ShootScript",
                    Value::StringProxy(Some("Fireball_Shoot".into())),
                )
            },
            "ShootScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "ShootScript",
                    Value::StringProxy(Some("onshoot_base".into())),
                )
            },
            "ShootScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "ShootScript",
                    Value::StringProxy(Some("OnIntersect_Base".into())),
                )
            },
            "ShootScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "OnIntersectScript",
                    Value::StringProxy(Some("Fireball_OnIntersect".into())),
                )
            },
            "OnIntersectScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "OnIntersectScript",
                    Value::StringProxy(Some("Arrow_OnHit".into())),
                )
            },
            "OnIntersectScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "OnHitScript",
                    Value::StringProxy(Some("Fireball_OnHit".into())),
                )
            },
            "OnHitScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "OnHitScript",
                    Value::StringProxy(Some("OnShoot_Base".into())),
                )
            },
            "OnHitScript",
        ),
        (
            |o, s| {
                set(
                    o,
                    s,
                    "OnHitScript",
                    Value::StringProxy(Some("Arrow_OnHit ".into())),
                )
            },
            "OnHitScript",
        ),
        (
            |o, s| {
                set_raw(
                    o,
                    s,
                    "FlightPathType",
                    [vec![1, 0], 0u32.to_le_bytes().to_vec()].concat(),
                )
            },
            "FlightPathType is frozen",
        ),
        (
            |o, s| set(o, s, "DistanceToImpact", Value::Float(5.0)),
            "DistanceToImpact is frozen",
        ),
        (
            |o, s| {
                let raw = flight_path(s, SEEKING_FIELDS, 7);
                set_raw(o, s, "FlightPathSeeking", raw)
            },
            "FlightPathSeeking is frozen",
        ),
        (
            |o, s| {
                let raw = flight_path(s, BALLISTIC_FIELDS, 7);
                set_raw(o, s, "FlightPathBallistic", raw)
            },
            "FlightPathBallistic header/property bytes",
        ),
        (
            |o, s| {
                let at = index(o, s, "StartVelocity");
                s.push("StartVelocity".into());
                body(o).props.list[at].name = StrRef((s.len() - 1) as u16);
            },
            "metadata must stay byte-exact",
        ),
        (
            |o, _| body(o).props.list.truncate(13),
            "property list must stay unchanged",
        ),
    ];
    for (i, (mutate, expected)) in cases.iter().enumerate() {
        let (before, mut strings) = fixture(ProjectileLayout::Current);
        let mut after = before.clone();
        mutate(&mut after, &mut strings);
        let error = check_projectile_values(&before, &after, &strings, &library).unwrap_err();
        assert!(error.contains(expected), "case {i} {expected}: {error}");
    }
    // The legacy layout refuses even a no-op; changing the layout refuses in both directions.
    let (legacy, strings) = fixture(ProjectileLayout::WithoutSweepTest);
    assert!(
        check_projectile_values(&legacy, &legacy, &strings, &library)
            .unwrap_err()
            .contains("legacy layout")
    );
    let (current, strings) = fixture(ProjectileLayout::Current);
    let mut shorter = current.clone();
    body(&mut shorter).props.list.truncate(13);
    assert!(
        check_projectile_values(&shorter, &current, &strings, &library)
            .unwrap_err()
            .contains("property list must stay unchanged")
    );
}
