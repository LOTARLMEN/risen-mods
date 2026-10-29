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

#[test]
fn projectile_final_save_refuses_late_owner_changes_and_reloads_the_mounted_library() {
    use crate::{
        archive::Archive,
        lrent::PropertyId,
        property_sets::effect::tests::library_bytes,
        references::{Builder, Key, Namespace},
        tple::{TemplateEntity, TemplateSet, Tple},
    };
    let (stock, mut strings) = fixture(ProjectileLayout::Current);
    // Reviewed signature {gCEffect_PS}; the peer stays an empty retained set.
    let mut peer = stock.clone();
    let b = body(&mut peer);
    b.class = intern(&mut strings, "gCEffect_PS");
    b.props.list.clear();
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
        entities: vec![entity(1, vec![]), entity(2, vec![stock.clone(), peer])],
        hierarchy: vec![(0, 1), (-1, -1)],
    };
    let mut changed = original.clone();
    let name = intern(&mut changed.archive.strings, "EFF_NEW");
    let list = &mut body(&mut changed.entities[1].sets[0].object).props.list;
    list[8].value = name.0.to_le_bytes().to_vec();
    list[0].value = float(75.0);
    let bytes = library_bytes(&["eff_projectile_Release_Arrow_01.xeff", "Eff_New.xeff"]);
    let library = crate::property_sets::effect::EffectLibrary::parse(&bytes).unwrap();
    let old = crate::property_sets::template_entries(&original.entities[1].sets);
    let entries = crate::property_sets::template_entries(&changed.entities[1].sets);
    let mut policy =
        SavePolicy::new(old.first(), &entries, changed.strings(), true, &library).unwrap();
    let index = |t: &Tple| {
        let mut b = Builder::new();
        b.add_template("data/common/templates/projectile.tple", t)
            .unwrap();
        b.finish()
    };
    let key = Key {
        namespace: Namespace::Template,
        guid: [2; 16],
    };
    policy.bind_owner(&index(&original), key).unwrap();
    policy.validate(&index(&changed), key, &library).unwrap();
    let mut unused = changed.clone();
    unused.archive.strings.push("Unused".into());
    policy.validate(&index(&unused), key, &library).unwrap();
    let root = std::env::temp_dir().join(format!(
        "risen-projectile-atomic-{}",
        crate::props::format_guid(&crate::lrent::new_guid(), true)
    ));
    let path = root.join("data/common/templates/projectile.tple");
    let lib_path = root.join("data/compiled/library/compiled_effects.bin");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(lib_path.parent().unwrap()).unwrap();
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/mountlist_packed.ini"),
        "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/library\n").unwrap();
    std::fs::write(&path, original.write()).unwrap();
    std::fs::write(&lib_path, &bytes).unwrap();
    let mut vfs = crate::vfs::GameVfs::open(&root).unwrap();
    let refs = crate::references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
    let donor = crate::property_sets::Donor::from_template(&changed, 1, CLASS).unwrap();
    let plan = crate::property_sets::plan_template_with_name_dependencies(
        &original,
        &[crate::property_sets::Edit::Replace(donor)],
        &mut vfs,
        &refs,
        "data/common/templates/projectile.tple",
    )
    .unwrap();
    assert!(refs.effect_library().unwrap().contains("EFF_NEW"));
    assert_eq!(plan.after_bytes(), changed.write());
    let script = |late: &mut Tple, index: usize, text: &str| {
        let s = intern(&mut late.archive.strings, text);
        body(&mut late.entities[1].sets[0].object).props.list[index].value =
            [vec![1, 0, 1], s.0.to_le_bytes().to_vec()].concat();
    };
    for mode in 0..31 {
        let mut late = changed.clone();
        fn list(late: &mut Tple) -> &mut Vec<Property> {
            &mut body(&mut late.entities[1].sets[0].object).props.list
        }
        match mode {
            0 => late = original.clone(),
            1 => late.entities[1].sets[1].magic ^= 1,
            2 => late.entities[1].sets[0].magic ^= 1,
            3 => late.entities[1].flags[0] ^= 1,
            4 => late.entities[1].position[1] = 10.,
            5 => late.entities[1].name = intern(&mut late.archive.strings, "Late"),
            6 => late.hierarchy = vec![(-1, -1)],
            7 => late.entities[0].position[1] = 10.,
            8 => late.archive.strings[name.0 as usize] = "eff_new".into(), // still resolves
            9 => {
                let missing = intern(&mut late.archive.strings, "Missing");
                list(&mut late)[8].value = missing.0.to_le_bytes().to_vec();
            }
            10 => list(&mut late)[0].value = float(0.0),
            11 => list(&mut late)[7].value = float(-1.0),
            12 => script(&mut late, 9, "Fireball_Shoot"),
            13 => script(&mut late, 10, "OnHit_Missile"),
            14 => script(&mut late, 11, "Fireball_OnHit"),
            15 => list(&mut late)[3].value = [vec![1, 0], 0u32.to_le_bytes().to_vec()].concat(),
            16 => list(&mut late)[12].value = float(5.0),
            // Allowed by R2 but not planned: frames must stay exactly planned.
            17 => list(&mut late)[1].value = float(1.0),
            18 => list(&mut late)[13].value = vec![0],
            19 => list(&mut late)[14].value = [float(0.0), float(0.0), float(1.0)].concat(),
            20 => {
                let raw = flight_path(&mut late.archive.strings, BALLISTIC_FIELDS, 7);
                list(&mut late)[4].value = raw;
            }
            21 => list(&mut late)[6].value = vec![0],
            22 => list(&mut late).truncate(13),
            23 => body(&mut late.entities[1].sets[0].object).data = ClassData::Raw(vec![1, 0]),
            24 => {
                late.entities[1].sets.remove(0);
            }
            25 => {
                late.entities[1].sets.remove(1);
            }
            26 => {
                let class = intern(&mut late.archive.strings, "gCItem_PS");
                late.entities[1].sets[1].class = class;
                body(&mut late.entities[1].sets[1].object).class = class;
            }
            27 => {
                let duplicate = StrRef(late.archive.strings.len() as u16);
                late.archive.strings.push("StartVelocity".into());
                list(&mut late)[0].name = duplicate;
            }
            28 => late.entities[1].sets[0].id ^= 1,
            29 => list(&mut late)[0].value = float(80.0),
            _ => late.entities[0].flags[0] ^= 1,
        }
        let err = policy.validate(&index(&late), key, &library).unwrap_err();
        assert!(err.contains(CLASS), "late {mode}: {err}");
        let mut save =
            crate::document::Plan::write(&root, &path, Some(original.write()), late.write(), false)
                .unwrap();
        save.guard_references(plan.reference_guard.clone().unwrap())
            .unwrap();
        let err = save.apply().unwrap_err().to_string();
        assert!(err.contains(CLASS), "late save {mode}: {err}");
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
        assert!(!root.join("risen-mods/backup").exists());
    }
    // Owner frames remain exactly planned. Only a fresh mounted-library recheck can catch this.
    let removed = library_bytes(&["eff_projectile_Release_Arrow_01.xeff", "Removed.xeff"]);
    let removed_library = crate::property_sets::effect::EffectLibrary::parse(&removed).unwrap();
    assert!(
        policy
            .validate(&index(&changed), key, &removed_library)
            .unwrap_err()
            .contains("effect library")
    );
    for missing in [false, true] {
        if missing {
            std::fs::remove_file(&lib_path).unwrap();
        } else {
            std::fs::write(&lib_path, &removed).unwrap();
        }
        // Prove that the plan's cached library would still approve the target.
        assert!(refs.effect_library().unwrap().contains("EFF_NEW"));
        for out in [None, Some(root.join("risen-mods/build/staged/late.tple"))] {
            let save = plan
                .save_plan(
                    &crate::document::Target::file(&vfs, &path, &original.write()),
                    out.as_deref(),
                )
                .unwrap();
            let err = save.apply().unwrap_err().to_string();
            assert!(err.to_ascii_lowercase().contains("effect"), "{err}");
            assert_eq!(std::fs::read(&path).unwrap(), original.write());
            if let Some(out) = out {
                assert!(!out.exists());
            }
            assert!(!root.join("risen-mods/backup").exists());
        }
        std::fs::write(&lib_path, &bytes).unwrap();
    }
    // The planned state saves atomically and restores; the restored state saves again.
    for out in [Some(root.join("risen-mods/build/staged/ok.tple")), None] {
        let saved = plan
            .save_plan(
                &crate::document::Target::file(&vfs, &path, &original.write()),
                out.as_deref(),
            )
            .unwrap()
            .apply()
            .unwrap();
        assert_eq!(
            std::fs::read(out.as_ref().unwrap_or(&path)).unwrap(),
            changed.write()
        );
        crate::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), original.write());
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
            .starts_with("risen-projectile-atomic-")
    );
    std::fs::remove_dir_all(resolved).unwrap();
}
