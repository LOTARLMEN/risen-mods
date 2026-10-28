use super::*;
use risen_formats::references;
const CLASS: &str = "gCParty_PS";
const MEMBER_TYPE: &str = "bTPropertyContainer<enum gEPartyMemberType>";

#[derive(Clone, Copy)]
struct Values<'a> {
    member_type: u32,
    waiting: u8,
    rejoin: u8,
    area: &'a str,
}
const STOCK: Values = Values {
    member_type: 0,
    waiting: 0,
    rejoin: 0,
    area: "",
};

/// v3 class data: empty party name, IsLeader, proxy of the owner itself (stock shape).
fn class_data(l: &Lrent, is_leader: u8) -> Vec<u8> {
    let id = l.entities()[1].id;
    let mut raw = vec![3, 0, 0, 0, is_leader, 1, 0, 1];
    raw.extend(id.guid);
    raw.extend(id.extra.to_le_bytes());
    raw
}
fn party(l: &mut Lrent, v: Values, is_leader: u8) -> PropertyObject {
    let data = class_data(l, is_leader);
    let s = &mut l.archive.strings;
    // Index 0 is the empty string the stock name/area point at.
    assert_eq!(s[0], "Entity");
    let empty = intern(s, "");
    assert_eq!(data[2..4], [0, 0]);
    let mut data = data;
    data[2..4].copy_from_slice(&empty.0.to_le_bytes());
    let area = intern(s, v.area).0.to_le_bytes().to_vec();
    let list = vec![
        prop(
            s,
            "PartyMemberType",
            MEMBER_TYPE,
            [vec![0xc9, 0], v.member_type.to_le_bytes().to_vec()].concat(),
        ),
        prop(s, "Waiting", "bool", vec![v.waiting]),
        prop(s, "AutoRejoin", "bool", vec![v.rejoin]),
        prop(s, "PartyArea", "bCString", area),
    ];
    object(s, CLASS, 3, ClassData::Raw(data), list)
}
fn sets(objects: Vec<PropertyObject>) -> Vec<EntityPropertySet> {
    objects
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version as _,
            object,
            magic: 0xDEADC0DE,
        })
        .collect()
}
fn owner_with(v: Values) -> Lrent {
    let mut l = layer(&[]);
    let party = party(&mut l, v, 0);
    // This is an opaque-free peer fixture, not an actor construction claim.
    let npc = object(
        &mut l.archive.strings,
        "gCNPC_PS",
        1,
        ClassData::Raw(vec![]),
        vec![],
    );
    l.context_mut().unwrap().entities[1].property_sets = sets(vec![party, npc]);
    l
}
fn owner() -> Lrent {
    owner_with(STOCK)
}
fn with(l: &Lrent, v: Values) -> Lrent {
    let mut l = l.clone();
    let party = party(&mut l, v, 0);
    l.context_mut().unwrap().entities[1].property_sets[0].object = party;
    l
}
fn changed(l: &Lrent) -> Lrent {
    with(
        l,
        Values {
            member_type: 1,
            waiting: 1,
            ..STOCK
        },
    )
}
/// A second project layer with one eCArea_StringProperty_PS naming `names`.
fn areas(names: &[&str]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let mut value = vec![1];
    value.extend((names.len() as u32).to_le_bytes());
    for name in names {
        value.extend(intern(s, name).0.to_le_bytes());
    }
    let list = vec![prop(
        s,
        "PropertyNameList",
        "bTObjArray<class bCString>",
        value,
    )];
    let area = object(
        s,
        "eCArea_StringProperty_PS",
        1,
        ClassData::Raw(vec![]),
        list,
    );
    l.context_mut().unwrap().entities[1].property_sets = sets(vec![area]);
    l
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

#[test]
fn party_plan_applies_the_narrow_rule_table() {
    let game = ReferenceGame::new();
    game.write("areas", &areas(&["Camp", "Harbour"]));
    let l = owner();
    let path = game.write("owner", &l);
    let replace = |source: &Lrent| plan(&l, &[Edit::Replace(donor(source, CLASS))], &game);
    assert_eq!(replace(&l).unwrap().after_bytes(), l.write());
    let mut accepted: Vec<Values> = (0..7)
        .map(|member_type| Values {
            member_type,
            ..STOCK
        })
        .collect();
    accepted.extend([
        Values {
            waiting: 1,
            ..STOCK
        },
        Values { rejoin: 1, ..STOCK },
        Values {
            area: "Camp",
            ..STOCK
        },
        Values {
            member_type: 2,
            waiting: 1,
            rejoin: 1,
            area: "Harbour",
        },
    ]);
    for v in accepted {
        let source = with(&l, v);
        let p = replace(&source).unwrap_or_else(|e| panic!("{}/{}: {e}", v.member_type, v.area));
        assert_eq!(p.after_bytes(), source.write());
        assert!(p.report().bounds.is_none());
    }
    // Noncanonical bools are already refused when the donor is decoded, before the policy.
    for (v, expected) in [
        (
            Values {
                member_type: 7,
                ..STOCK
            },
            "PartyMemberType must be 0..6",
        ),
        (
            Values {
                waiting: 2,
                ..STOCK
            },
            "noncanonical boolean",
        ),
        (
            Values {
                rejoin: 255,
                ..STOCK
            },
            "noncanonical boolean",
        ),
        (
            Values {
                area: "camp",
                ..STOCK
            },
            "is not an eCArea_StringProperty_PS name",
        ),
        (
            Values {
                area: "Nowhere",
                ..STOCK
            },
            "is not an eCArea_StringProperty_PS name",
        ),
    ] {
        let err = Donor::from_layer(&with(&l, v), 1, CLASS)
            .and_then(|d| plan(&l, &[Edit::Replace(d)], &game))
            .unwrap_err();
        assert!(err.contains(expected), "{}: {err}", v.area);
    }
    // Class data (party name, IsLeader, owner proxy) and the enum container header are fixed.
    let mut leader = l.clone();
    let party = party(&mut leader, STOCK, 1);
    leader.context_mut().unwrap().entities[1].property_sets[0].object = party;
    assert!(replace(&leader).unwrap_err().contains("not editable"));
    let mut header = changed(&l);
    header.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list[0]
        .value[0] = 0xc8;
    assert!(replace(&header).unwrap_err().contains("container header"));
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn party_plan_refuses_wrappers_owners_presence_mixed_edits_and_missing_snapshot() {
    let game = ReferenceGame::new();
    let l = owner();
    let path = game.write("owner", &l);
    let d = donor(&changed(&l), CLASS);
    assert!(
        ps::plan_layer(&l, 1, &[Edit::Replace(d.clone())], &mut Assets::default())
            .unwrap_err()
            .contains("snapshot")
    );
    let mut wrapped = changed(&l);
    wrapped.context_mut().unwrap().entities[1].property_sets[0].magic ^= 1;
    assert!(plan(&l, &[Edit::Replace(donor(&wrapped, CLASS))], &game)
        .unwrap_err()
        .contains("wrapper/header"));
    for (edits, expected) in [
        (vec![Edit::Remove(CLASS.into())], "adding/removing Party"),
        (vec![Edit::Add(d.clone())], "adding/removing Party"),
        (
            vec![Edit::Replace(d.clone()), Edit::Remove("gCNPC_PS".into())],
            "cannot be mixed",
        ),
    ] {
        let err = plan(&l, &edits, &game).unwrap_err();
        assert!(err.contains(expected), "{err}");
    }
    for class in ["gCItem_PS", "Unreviewed_PS"] {
        let mut no_npc = l.clone();
        let class_ref = intern(&mut no_npc.archive.strings, class);
        no_npc.context_mut().unwrap().entities[1].property_sets[1]
            .object
            .body
            .as_mut()
            .unwrap()
            .class = class_ref;
        game.write("owner", &no_npc);
        assert!(plan(&no_npc, &[Edit::Replace(d.clone())], &game).is_err());
    }
    game.write("owner", &l);
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn party_layer_and_template_changes_save_and_restore() {
    for is_template in [false, true] {
        let game = ReferenceGame::new();
        let l = owner();
        let source = changed(&l);
        let (p, before, path) = if is_template {
            let t = template(&l);
            let path = game.0.join("data/common/templates/owner.tple");
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, t.write()).unwrap();
            let vfs = GameVfs::open(&game.0).unwrap();
            let refs = references::Index::from_vfs(&vfs, "data/common/projects").unwrap();
            let d = Donor::from_template(&template(&source), 1, CLASS).unwrap();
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
            let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
            assert_eq!(p.after_bytes(), source.write());
            (p, l.write(), path)
        };
        let vfs = GameVfs::open(&game.0).unwrap();
        for out in [
            Some(game.0.join(if is_template {
                "risen-mods/build/staged/party.tple"
            } else {
                "risen-mods/build/staged/party.lrent"
            })),
            None,
        ] {
            let saved = p
                .save_plan(&Target::file(&vfs, &path, &before), out.as_deref())
                .unwrap()
                .apply()
                .unwrap();
            assert_eq!(
                std::fs::read(out.as_ref().unwrap_or(&path)).unwrap(),
                p.after_bytes()
            );
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before);
            if let Some(out) = out {
                assert!(!out.exists());
            }
        }
    }
}
