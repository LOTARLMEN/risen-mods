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
    assert_eq!(super::super::profile(CLASS), None);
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
