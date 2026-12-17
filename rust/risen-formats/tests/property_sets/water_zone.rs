use super::*;
use risen_formats::property_sets::water_zone as wz;
const CLASS: &str = wz::CLASS;

fn owner(peers: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let fields = wz::FIELDS.iter().map(|&(name, ty)| {
        let value = match name {
            "SubZones" => vec![1, 0, 0, 0, 0],
            "UseWadeMovement" => vec![1],
            "EffectMaterial" => intern(s, "water").0.to_le_bytes().to_vec(),
            "DepthRange" => floats(&[200.0]),
            "OnContact" | "EmitterTemplate" => vec![1, 0, 0],
            // Retained unresolved runtime cache, as in stock.
            "Emitter" => [vec![1, 0, 1], vec![77; 16], vec![0; 4]].concat(),
            _ => unreachable!(),
        };
        prop(s, name, ty, value)
    }).collect();
    let mut objects = vec![object(s, CLASS, 79, ClassData::Raw(vec![1, 0]), fields)];
    objects.extend(peers.iter().map(|c| object(s, c, 1, ClassData::Raw(vec![]), vec![])));
    l.context_mut().unwrap().entities[1].property_sets = objects.into_iter().map(|object| EntityPropertySet {
        unknown: object.body.as_ref().unwrap().class_version, object, magic: 0xDEADC0DE,
    }).collect();
    l
}
fn water() -> Lrent { owner(&["eCMesh_PS", "eCIlluminated_PS"]) }
fn with(l: &Lrent, changes: &[(&str, Value)]) -> Lrent {
    let mut l = l.clone();
    let mut strings = l.strings().to_vec();
    for (name, value) in changes {
        let fields = &mut l.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap().props.list;
        fields.iter_mut().find(|p| strings[p.name.0 as usize] == *name).unwrap().set_typed(&mut strings, value, None).unwrap();
    }
    l.archive.strings = strings;
    l
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(l, 1, edits, &mut Assets::default(), &game.graph(), "data/common/projects/World/owner.lrent")
}
fn replace(l: &Lrent, d: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    plan(l, &[Edit::Replace(Donor::from_layer(d, 1, CLASS)?)], game)
}
fn emitter(game: &ReferenceGame, guid: [u8; 16]) {
    let mut t = template(&layer(&[]));
    t.entities[1].id.guid = guid;
    let path = game.0.join("data/common/templates/emitter.tple");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, t.write()).unwrap();
}
fn changes() -> Vec<(&'static str, Value)> {
    vec![
        ("UseWadeMovement", Value::Bool(false)),
        ("DepthRange", Value::Float(150.0)),
        ("EffectMaterial", Value::String("lava".into())),
        ("OnContact", Value::StringProxy(Some("OnTouchLava".into()))),
        ("EmitterTemplate", Value::EntityProxy(Some(PropertyId { guid: wz::EMITTER_TEMPLATES[0].1, extra: 0 }))),
    ]
}

#[test]
fn water_zone_planners_replace_all_reviewed_fields_and_retain_missing_emitter() {
    let game = ReferenceGame::new();
    let l = water();
    game.write("owner", &l);
    emitter(&game, wz::EMITTER_TEMPLATES[0].1);
    assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
    for change in changes() {
        let source = with(&l, &[change]);
        assert_eq!(replace(&l, &source, &game).unwrap().after_bytes(), source.write());
    }
    let source = with(&l, &changes());
    let p = replace(&l, &source, &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    assert!(p.report().bounds.is_none());
    game.write("owner", &source);
    let cleared = with(&source, &[("OnContact", Value::StringProxy(None)), ("EmitterTemplate", Value::EntityProxy(None))]);
    assert_eq!(replace(&source, &cleared, &game).unwrap().after_bytes(), cleared.write());
}

#[test]
fn water_zone_refuses_values_frozen_fields_presence_templates_and_wrong_owners() {
    let game = ReferenceGame::new();
    let l = water();
    let path = game.write("owner", &l);
    for (field, value, expected) in [
        ("DepthRange", Value::Float(0.0), "DepthRange"),
        ("EffectMaterial", Value::String("Water".into()), "stock material"),
        ("OnContact", Value::StringProxy(Some("ontouchlava".into())), "contact script"),
        ("EmitterTemplate", Value::EntityProxy(Some(PropertyId { guid: [33; 16], extra: 0 })), "stock emitter"),
        ("EmitterTemplate", Value::EntityProxy(Some(PropertyId { guid: wz::EMITTER_TEMPLATES[0].1, extra: 0 })), "mounted templates"),
        ("Emitter", Value::EntityProxy(None), "frozen"),
    ] {
        let err = replace(&l, &with(&l, &[(field, value)]), &game).unwrap_err();
        assert!(err.contains(expected), "{field}: {err}");
    }
    let mut d = l.clone();
    d.context_mut().unwrap().entities[1].property_sets[0].magic += 1;
    assert!(replace(&l, &d, &game).unwrap_err().contains("wrapper"));
    let donor = Donor::from_layer(&l, 1, CLASS).unwrap();
    for edit in [Edit::Add(donor.clone()), Edit::Remove(CLASS.into())] {
        assert!(plan(&l, &[edit], &game).unwrap_err().contains("adding/removing"));
    }
    assert!(plan(&l, &[Edit::Replace(donor.clone()), Edit::Remove("eCMesh_PS".into())], &game).unwrap_err().contains("mixed"));
    assert!(ps::plan_layer(&l, 1, &[Edit::Replace(donor)], &mut Assets::default()).unwrap_err().contains("snapshot"));
    assert_eq!(std::fs::read(path).unwrap(), l.write());
    for peers in [&[][..], &["eCMesh_PS"][..], &["eCMesh_PS", "eCIlluminated_PS", "gCNPC_PS"][..]] {
        let l = owner(peers);
        game.write("owner", &l);
        assert!(replace(&l, &with(&l, &[("DepthRange", Value::Float(100.0))]), &game).is_err());
    }
    let t = template(&l);
    let donor = Donor::from_template(&t, 1, CLASS).unwrap();
    assert!(ps::plan_template(&t, &[Edit::Replace(donor)], &mut Assets::default()).unwrap_err().contains("template owners"));
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn water_zone_layer_saves_read_back_and_restore_in_staging_and_installed_tree() {
    let game = ReferenceGame::new();
    let l = water();
    let path = game.write("owner", &l);
    emitter(&game, wz::EMITTER_TEMPLATES[0].1);
    let d = with(&l, &changes());
    let p = replace(&l, &d, &game).unwrap();
    let vfs = GameVfs::open(&game.0).unwrap();
    for out in [Some(game.0.join("risen-mods/build/staged/water.lrent")), None] {
        let saved = p.save_plan(&Target::file(&vfs, &path, &l.write()), out.as_deref()).unwrap().apply().unwrap();
        let bytes = std::fs::read(out.as_ref().unwrap_or(&path)).unwrap();
        assert_eq!(Lrent::read(&bytes).unwrap().write(), d.write());
        risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), l.write());
        if let Some(out) = out { assert!(!out.exists()); }
    }
}
