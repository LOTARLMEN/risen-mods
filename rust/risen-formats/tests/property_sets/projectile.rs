use super::*;
use risen_formats::{
    property_sets::projectile::{self as pr, ProjectileLayout},
    references,
};
const CLASS: &str = pr::CLASS;

fn library(titles: &[&str]) -> Vec<u8> {
    let mut strings = Vec::new();
    let mut w = Writer::default();
    w.bytes(b"V001\x01");
    w.u32(titles.len() as u32);
    for title in titles {
        w.bytes(&[0; 8]);
        w.u16(intern(&mut strings, title).0);
    }
    for _ in titles {
        object(&mut strings, "gCEffectCommandSequence2", 1, ClassData::Raw(vec![1, 0]), vec![])
            .write(&mut w);
    }
    Archive { version: 1, body: w.buf, table_version: 1, strings }.write()
}
fn game() -> ReferenceGame {
    let game = ReferenceGame::new();
    std::fs::write(game.0.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/library\n").unwrap();
    let path = game.0.join("data/compiled/library/compiled_effects.bin");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, library(&["eff_projectile_Release_Arrow_01.xeff", "Eff_New.xeff"])).unwrap();
    game
}
/// Embedded bCObjectBase flight path object: version 201, properties, no class data.
fn flight_path(s: &mut Vec<String>, fields: &[(&str, &str)]) -> Vec<u8> {
    let list = fields
        .iter()
        .map(|&(name, ty)| prop(s, name, ty, if ty == "float" { floats(&[0.25]) } else { vec![1, 0, 0] }))
        .collect();
    let mut w = Writer::default();
    w.u16(pr::FLIGHT_PATH_VERSION);
    w.sized(|w| Properties { version: pr::FLIGHT_PATH_VERSION, list }.write(w));
    w.buf
}
/// The edited set is always property_sets[0]; `peers` follow it unchanged.
fn owner(layout: ProjectileLayout, peers: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let fields = ProjectileLayout::ALL.iter().find(|(x, _)| *x == layout).unwrap().1;
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let text = |s: &mut Vec<String>, t: &str| intern(s, t).0.to_le_bytes().to_vec();
            let value = match name {
                "StartVelocity" => floats(&[5000.0]),
                "PivotOffset" => floats(&[-90.0]),
                "PivotStuckOffset" => floats(&[-70.0]),
                "FlightPathType" => [vec![1, 0], 0u32.to_le_bytes().to_vec()].concat(),
                "FlightPathBallistic" => flight_path(s, pr::BALLISTIC_FIELDS),
                "FlightPathSeeking" => flight_path(s, pr::SEEKING_FIELDS),
                "EnableSweepTest" | "EnableSpining" => vec![1],
                "SweepTestRadius" => floats(&[30.0]),
                "ShootEffect" => text(s, "eff_projectile_Release_Arrow_01"),
                "ShootScript" => [vec![1, 0, 1], text(s, "OnShoot_Base")].concat(),
                "OnIntersectScript" => [vec![1, 0, 1], text(s, "OnIntersect_Arrow")].concat(),
                "OnHitScript" => [vec![1, 0, 1], text(s, "Arrow_OnHit")].concat(),
                "DistanceToImpact" => floats(&[0.0]),
                "SpiningSpeed" => floats(&[0.0, 0.0, 720.0]),
                _ => unreachable!("{name}"),
            };
            prop(s, name, ty, value)
        })
        .collect();
    let mut sets = vec![object(s, CLASS, 1, ClassData::Raw(vec![]), list)];
    for peer in peers {
        sets.push(object(s, peer, 1, ClassData::Raw(vec![]), vec![]));
    }
    l.context_mut().unwrap().entities[1].property_sets = sets
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn arrow() -> Lrent {
    owner(ProjectileLayout::Current, &["eCIlluminated_PS", "eCMesh_PS", "gCDamage_PS", "gCInteraction_PS", "gCItem_PS"])
}
fn spell() -> Lrent {
    owner(ProjectileLayout::WithoutDistanceToImpact, &["gCDamage_PS", "gCEffect_PS", "gCInteraction_PS"])
}
fn set(l: &mut Lrent, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let list = &mut l.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list;
    let p = list.iter_mut().find(|p| strings[p.name.0 as usize] == name).unwrap();
    p.set_typed(&mut strings, &value, None).unwrap();
    l.archive.strings = strings;
}
fn set_gravity(l: &mut Lrent, v: f32) {
    let mut strings = l.strings().to_vec();
    let list = &mut l.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list;
    let p = list.iter_mut().find(|p| strings[p.name.0 as usize] == "FlightPathBallistic").unwrap();
    let Value::Object(mut o) = p.typed(&strings).unwrap() else { unreachable!() };
    *o.get_mut("Gravity").unwrap() = Value::Float(v);
    p.set_typed(&mut strings, &Value::Object(o), None).unwrap();
    l.archive.strings = strings;
}
fn with(l: &Lrent, changes: &[(&str, Value)]) -> Lrent {
    let mut source = l.clone();
    for (name, value) in changes {
        set(&mut source, name, value.clone());
    }
    source
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(l, 1, edits, &mut Assets::default(), &game.graph(), "data/common/projects/World/owner.lrent")
}
fn replace(l: &Lrent, source: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(l, &[Edit::Replace(Donor::from_layer(source, 1, CLASS)?)], game)
}
fn changes() -> Vec<(&'static str, Value)> {
    vec![
        ("StartVelocity", Value::Float(4200.0)),
        ("PivotOffset", Value::Float(-10.0)),
        ("PivotStuckOffset", Value::Float(-20.0)),
        ("EnableSweepTest", Value::Bool(false)),
        ("SweepTestRadius", Value::Float(12.0)),
        ("ShootEffect", Value::String("eff_new".into())),
        ("ShootScript", Value::StringProxy(None)),
        ("OnIntersectScript", Value::StringProxy(Some("OnIntersect_Magic".into()))),
        ("OnHitScript", Value::StringProxy(Some("OnHit_Missile".into()))),
    ]
}
fn changed(l: &Lrent) -> Lrent {
    let mut source = with(l, &changes());
    set_gravity(&mut source, -981.0);
    source
}

#[test]
fn projectile_planners_replace_reviewed_values_on_reviewed_owners() {
    let game = game();
    for l in [arrow(), spell(), owner(ProjectileLayout::WithoutSpining, &["eCStrip_PS", "gCDamage_PS", "gCEffect_PS"]), owner(ProjectileLayout::Current, &["gCEffect_PS"])] {
        let path = game.write("owner", &l);
        assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
        for change in changes() {
            let source = with(&l, std::slice::from_ref(&change));
            assert_eq!(replace(&l, &source, &game).unwrap().after_bytes(), source.write(), "{}", change.0);
        }
        let source = changed(&l);
        let p = replace(&l, &source, &game).unwrap();
        assert_eq!(p.after_bytes(), source.write());
        assert!(p.report().bounds.is_none());
        game.write("owner", &source);
        let cleared = with(&source, &[("ShootEffect", Value::String(String::new())), ("OnIntersectScript", Value::StringProxy(None))]);
        assert_eq!(replace(&source, &cleared, &game).unwrap().after_bytes(), cleared.write());
        game.write("owner", &l);
        assert_eq!(std::fs::read(path).unwrap(), l.write());
    }
    let l = arrow();
    game.write("owner", &l);
    let spin = with(&l, &[("EnableSpining", Value::Bool(false)), ("SpiningSpeed", Value::Vector3([1.0, -2.0, 3.0]))]);
    assert_eq!(replace(&l, &spin, &game).unwrap().after_bytes(), spin.write());
}

#[test]
fn projectile_plans_refuse_values_layouts_owners_presence_and_mixed_edits() {
    let game = game();
    let l = arrow();
    let path = game.write("owner", &l);
    for (field, value, expected) in [
        ("StartVelocity", Value::Float(0.0), "StartVelocity"),
        ("SweepTestRadius", Value::Float(-1.0), "SweepTestRadius"),
        ("ShootEffect", Value::String("eff_missing".into()), "effect library"),
        ("ShootEffect", Value::String("eff_new ".into()), "effect library"),
        ("ShootScript", Value::StringProxy(Some("Fireball_Shoot".into())), "ShootScript"),
        ("OnIntersectScript", Value::StringProxy(Some("onintersect_arrow".into())), "OnIntersectScript"),
        ("OnHitScript", Value::StringProxy(Some("OnShoot_Base".into())), "OnHitScript"),
        ("DistanceToImpact", Value::Float(3.0), "frozen"),
    ] {
        let error = replace(&l, &with(&l, &[(field, value)]), &game).unwrap_err();
        assert!(error.contains(expected), "{field}: {error}");
    }
    let mut type_change = l.clone();
    type_change.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list[3].value =
        [vec![1, 0], 1u32.to_le_bytes().to_vec()].concat();
    assert!(replace(&l, &type_change, &game).unwrap_err().contains("FlightPathType is frozen"));
    // R1: a donor in another layout (adding properties) and the legacy layout refuse.
    let shorter = owner(ProjectileLayout::WithoutDistanceToImpact, &["eCIlluminated_PS", "eCMesh_PS", "gCDamage_PS", "gCInteraction_PS", "gCItem_PS"]);
    assert!(replace(&shorter, &l, &game).is_err());
    let legacy = owner(ProjectileLayout::WithoutSweepTest, &["gCDamage_PS", "gCEffect_PS", "gCInteraction_PS"]);
    game.write("owner", &legacy);
    assert!(replace(&legacy, &with(&legacy, &[("StartVelocity", Value::Float(1.0))]), &game).unwrap_err().contains("legacy"));
    game.write("owner", &l);
    let d = Donor::from_layer(&l, 1, CLASS).unwrap();
    for edit in [Edit::Add(d.clone()), Edit::Remove(CLASS.into())] {
        assert!(plan(&l, &[edit], &game).unwrap_err().contains("adding/removing"));
    }
    assert!(plan(&l, &[Edit::Replace(d), Edit::Remove("gCItem_PS".into())], &game).unwrap_err().contains("mixed"));
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    // R6 owners: only the 7 stock peer signatures.
    for (peers, expected) in [
        (&["gCDamage_PS"][..], "signature"),
        (&["eCIlluminated_PS", "eCMesh_PS", "gCDamage_PS", "gCItem_PS"][..], "signature"),
        (&["gCDamage_PS", "gCEffect_PS", "gCNPC_PS"][..], "gCNPC_PS"),
        (&[][..], "signature"),
    ] {
        let o = owner(ProjectileLayout::Current, peers);
        game.write("owner", &o);
        let error = replace(&o, &changed(&o), &game).unwrap_err();
        assert!(error.contains(expected), "{peers:?}: {error}");
    }
    // The mounted library is mandatory.
    game.write("owner", &l);
    std::fs::remove_file(game.0.join("data/compiled/library/compiled_effects.bin")).unwrap();
    assert!(replace(&l, &changed(&l), &game).is_err());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn projectile_layer_and_template_plans_save_read_back_and_restore() {
    for (is_template, l) in [(false, arrow()), (true, arrow()), (false, spell()), (true, spell())] {
        let game = game();
        let source = changed(&l);
        let (p, before, path) = if is_template {
            let t = template(&l);
            let path = game.0.join("data/common/templates/owner.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let d = Donor::from_template(&template(&source), 1, CLASS).unwrap();
            assert!(ps::plan_template(&t, &[Edit::Replace(d.clone())], &mut Assets::default()).unwrap_err().contains("snapshot"));
            let p = ps::plan_template_with_name_dependencies(&t, &[Edit::Replace(d)], &mut Assets::default(), &refs, "data/common/templates/owner.tple").unwrap();
            assert_eq!(p.after_bytes(), template(&source).write());
            (p, t.write(), path)
        } else {
            let path = game.write("owner", &l);
            let p = replace(&l, &source, &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        let vfs = GameVfs::open(&game.0).unwrap();
        let staged = if is_template { "risen-mods/build/staged/projectile.tple" } else { "risen-mods/build/staged/projectile.lrent" };
        for out in [Some(game.0.join(staged)), None] {
            let saved = p.save_plan(&Target::file(&vfs, &path, &before), out.as_deref()).unwrap().apply().unwrap();
            assert_eq!(std::fs::read(out.as_ref().unwrap_or(&path)).unwrap(), p.after_bytes());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before);
            if let Some(out) = out {
                assert!(!out.exists());
            }
        }
    }
}
