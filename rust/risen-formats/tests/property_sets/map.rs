use super::*;
use risen_formats::{property_sets::map as m, references, tab::{Column, Tab}};

const LOC_INI: &str = "[hud2]\nprefix=hud2\ncsv=#G3:/Data/Raw/Strings/hud2.csv\n\
                       bin=#G3:/Data/Compiled/Strings/hud2.tab\n";

fn game() -> ReferenceGame {
    let game = ReferenceGame::new();
    std::fs::write(game.0.join("bin/mountlist_packed.ini"), "[Root]\nRootPath=..\nNoPhysical=false\n[Packed]\ndata/common/projects\ndata/common/templates\ndata/compiled/strings\n").unwrap();
    std::fs::create_dir_all(game.0.join("data/ini")).unwrap();
    std::fs::write(game.0.join("data/ini/loc.ini"), LOC_INI).unwrap();
    let tab = Tab {
        version: 1,
        format: 1,
        filetime: 0,
        columns: vec![Column {
            version: 1,
            name: "ID".into(),
            rows: ["HUD2_Written_Map_Default", "HUD2_Written_Map_Harbour", "HUD2_Written_ToolTip_Player"]
                .map(String::from)
                .into(),
        }],
    };
    let path = game.0.join("data/compiled/strings/hud2.tab");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, tab.write()).unwrap();
    game
}
/// The edited set is always property_sets[0]; `peers` follow it unchanged.
fn owner(class: &str, peers: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let (fields, version, data) = if class == m::INFO_CLASS {
        (m::INFO_FIELDS, 1, m::INFO_DATA)
    } else {
        (m::MAP_FIELDS, 2, m::MAP_DATA)
    };
    let list = fields
        .iter()
        .map(|&(name, ty)| {
            let text = |s: &mut Vec<String>, t: &str| intern(s, t).0.to_le_bytes().to_vec();
            let value = match name {
                "Marker" => vec![1, 0, 0, 0, 0],
                "MapImage" => text(s, "map_overlay_target_default"),
                "Title" => text(s, "HUD2_Written_Map_Harbour"),
                "Image" => text(s, "map_harbour"),
                "ToolTip" | "DefaultMarkerImage" => text(s, ""),
                "CalcRotation" => vec![0],
                "MapTopLeft" => [(-1.5f32).to_le_bytes(), 2.0f32.to_le_bytes()].concat(),
                "MapBottomRight" => [3.0f32.to_le_bytes(), (-4.0f32).to_le_bytes()].concat(),
                "CanUse" => vec![1, 0, 0],
                "Priority" => 30i32.to_le_bytes().to_vec(),
                _ => unreachable!("{name}"),
            };
            prop(s, name, ty, value)
        })
        .collect();
    let mut sets = vec![object(s, class, version, ClassData::Raw(data.to_vec()), list)];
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
fn npc() -> Lrent {
    owner(m::INFO_CLASS, &["gCNPC_PS"])
}
fn item() -> Lrent {
    owner(m::CLASS, &["gCItem_PS"])
}
fn set(l: &mut Lrent, name: &str, value: Value) {
    let mut strings = l.strings().to_vec();
    let p = l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == name)
        .unwrap();
    p.set_typed(&mut strings, &value, None).unwrap();
    l.archive.strings = strings;
}
fn with(l: &Lrent, changes: &[(&str, Value)]) -> Lrent {
    let mut source = l.clone();
    for (name, value) in changes {
        set(&mut source, name, value.clone());
    }
    source
}
fn class_of(l: &Lrent) -> String {
    let o = &l.context().unwrap().entities[1].property_sets[0].object;
    o.class(l.strings()).to_owned()
}
fn plan(l: &Lrent, edits: &[Edit], game: &ReferenceGame) -> ps::Result<ps::Plan> {
    ps::plan_layer_in_project(
        l,
        1,
        edits,
        &mut Assets::default(),
        &game.graph(),
        "data/common/projects/World/owner.lrent",
    )
}
fn replace(l: &Lrent, source: &Lrent, game: &ReferenceGame) -> ps::Result<ps::Plan> {
    let d = Donor::from_layer(source, 1, &class_of(source))?;
    plan(l, &[Edit::Replace(d)], game)
}
fn info_changes() -> Vec<(&'static str, Value)> {
    vec![
        ("MapImage", Value::String("map_marker_player".into())),
        ("ToolTip", Value::String("hud2_written_tooltip_player".into())),
        ("CalcRotation", Value::Bool(true)),
    ]
}
fn map_changes() -> Vec<(&'static str, Value)> {
    vec![
        ("Title", Value::String("HUD2_Written_Map_Default".into())),
        ("MapTopLeft", Value::Vector2([-100., 50.])),
        ("MapBottomRight", Value::Vector2([900., -950.])),
        ("CanUse", Value::StringProxy(Some("CanUse_Map_Vulcan".into()))),
        ("Priority", Value::Integer(0)),
    ]
}

#[test]
fn map_planners_replace_reviewed_values_on_reviewed_owners() {
    let game = game();
    for (l, changes) in [
        (npc(), info_changes()),
        (owner(m::INFO_CLASS, &["gCAIHelper_FreePoint_PS", "gCAIHelper_Label_PS"]), info_changes()),
        (item(), map_changes()),
        (owner(m::CLASS, &["gCItem_PS", "gCInteraction_PS", "eCIlluminated_PS"]), map_changes()),
    ] {
        let path = game.write("owner", &l);
        assert_eq!(replace(&l, &l, &game).unwrap().after_bytes(), l.write());
        for change in &changes {
            let source = with(&l, std::slice::from_ref(change));
            assert_eq!(replace(&l, &source, &game).unwrap().after_bytes(), source.write(), "{}", change.0);
        }
        let source = with(&l, &changes);
        let p = replace(&l, &source, &game).unwrap();
        assert_eq!(p.after_bytes(), source.write());
        assert!(p.report().bounds.is_none());
        // Values are cleared back to an empty ToolTip / absent CanUse.
        game.write("owner", &source);
        if class_of(&l) == m::INFO_CLASS {
            let cleared = with(&source, &[("ToolTip", Value::String(String::new()))]);
            assert_eq!(replace(&source, &cleared, &game).unwrap().after_bytes(), cleared.write());
        } else {
            let absent = with(&source, &[("CanUse", Value::StringProxy(None))]);
            assert_eq!(replace(&source, &absent, &game).unwrap().after_bytes(), absent.write());
        }
        game.write("owner", &l);
        assert_eq!(std::fs::read(path).unwrap(), l.write());
    }
}

#[test]
fn map_plans_refuse_values_owners_presence_and_mixed_edits() {
    let game = game();
    let (info, map) = (npc(), item());
    let info_cases = [
        ("MapImage", Value::String("map_titan".into()), "MapImage"),
        ("MapImage", Value::String("Map_Marker_Player".into()), "MapImage"),
        ("ToolTip", Value::String("HUD2_Missing".into()), "ToolTip"),
        ("ToolTip", Value::String(" HUD2_Written_ToolTip_Player".into()), "ToolTip"),
        ("ToolTip", Value::String("hud2:HUD2_Written_ToolTip_Player".into()), "ToolTip"),
    ];
    let map_cases = [
        ("Title", Value::String(String::new()), "Title"),
        ("Title", Value::String("HUD2_Missing".into()), "Title"),
        ("Image", Value::String("map_titan".into()), "frozen"),
        ("DefaultMarkerImage", Value::String("x".into()), "frozen"),
        ("MapBottomRight", Value::Vector2([3., 5.]), "bounds"),
        ("MapTopLeft", Value::Vector2([3., -4.]), "bounds"),
        ("CanUse", Value::StringProxy(Some("Rtn_Titan_01".into())), "CanUse"),
        ("CanUse", Value::StringProxy(Some("canuse_map_vulcan".into())), "CanUse"),
        ("Priority", Value::Integer(-1), "Priority"),
    ];
    for (l, cases) in [(&info, &info_cases[..]), (&map, &map_cases[..])] {
        let path = game.write("owner", l);
        for (field, value, expected) in cases {
            let error = replace(l, &with(l, &[(field, value.clone())]), &game).unwrap_err();
            assert!(error.contains(expected), "{field}: {error}");
        }
        let d = Donor::from_layer(l, 1, &class_of(l)).unwrap();
        for edit in [Edit::Add(d.clone()), Edit::Remove(class_of(l))] {
            assert!(plan(l, &[edit], &game).unwrap_err().contains("adding/removing"));
        }
        let peer = Edit::Remove(if class_of(l) == m::INFO_CLASS { "gCNPC_PS" } else { "gCItem_PS" }.into());
        assert!(plan(l, &[Edit::Replace(d), peer], &game).unwrap_err().contains("mixed"));
        assert_eq!(std::fs::read(path).unwrap(), l.write());
    }
    // R5 owners: unreviewed peers, Item on a MapInfo owner, missing NPC/FreePoint/Item.
    for (l, expected) in [
        (owner(m::INFO_CLASS, &["gCNPC_PS", "gCItem_PS"]), "gCItem_PS is not reviewed"),
        (owner(m::INFO_CLASS, &["gCNPC_PS", "eCMesh_PS"]), "eCMesh_PS is not reviewed"),
        (owner(m::INFO_CLASS, &["gCAIHelper_Label_PS"]), "must carry"),
        (owner(m::CLASS, &["gCNPC_PS"]), "gCNPC_PS is not reviewed"),
        (owner(m::CLASS, &["eCMesh_PS"]), "must carry"),
    ] {
        game.write("owner", &l);
        let changes = if class_of(&l) == m::INFO_CLASS { info_changes() } else { map_changes() };
        let error = replace(&l, &with(&l, &changes), &game).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
    // The catalogue is mandatory: without loc.ini no MapInfo/Map plan is accepted.
    game.write("owner", &info);
    std::fs::remove_file(game.0.join("data/ini/loc.ini")).unwrap();
    assert!(replace(&info, &with(&info, &info_changes()), &game).unwrap_err().contains("loc.ini"));
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn map_layer_and_template_plans_save_read_back_and_restore() {
    for (is_template, l) in [(false, npc()), (true, npc()), (false, item()), (true, item())] {
        let game = game();
        let changes = if class_of(&l) == m::INFO_CLASS { info_changes() } else { map_changes() };
        let source = with(&l, &changes);
        let class = class_of(&l);
        let (p, before, path) = if is_template {
            let t = template(&l);
            let path = game.0.join("data/common/templates/owner.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let d = Donor::from_template(&template(&source), 1, &class).unwrap();
            assert!(
                ps::plan_template(&t, &[Edit::Replace(d.clone())], &mut Assets::default())
                    .unwrap_err()
                    .contains("snapshot")
            );
            let p = ps::plan_template_with_name_dependencies(
                &t,
                &[Edit::Replace(d)],
                &mut Assets::default(),
                &refs,
                "data/common/templates/owner.tple",
            )
            .unwrap();
            assert_eq!(p.after_bytes(), template(&source).write());
            (p, t.write(), path)
        } else {
            let path = game.write("owner", &l);
            let p = replace(&l, &source, &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        let vfs = GameVfs::open(&game.0).unwrap();
        let staged = if is_template { "risen-mods/build/staged/map.tple" } else { "risen-mods/build/staged/map.lrent" };
        for out in [Some(game.0.join(staged)), None] {
            let saved = p
                .save_plan(&Target::file(&vfs, &path, &before), out.as_deref())
                .unwrap()
                .apply()
                .unwrap();
            assert_eq!(std::fs::read(out.as_ref().unwrap_or(&path)).unwrap(), p.after_bytes());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before);
            if let Some(out) = out {
                assert!(!out.exists());
            }
        }
    }
}
