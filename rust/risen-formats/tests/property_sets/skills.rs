use super::*;
use risen_formats::references;
const CLASS: &str = "gCSkills_PS";

/// HP 300/300, MP 0/0, LV 5, XP/LP 0, STR 50, DEX 40, protections 10, Sword 2.
fn words() -> [i32; 34] {
    let mut v = [0; 34];
    v[..9].copy_from_slice(&[300, 0, 5, 0, 0, 300, 0, 50, 40]);
    v[10..16].fill(10);
    v[16] = 2;
    v
}
fn raw(values: &[i32; 34]) -> Vec<u8> {
    let mut raw = 4u16.to_le_bytes().to_vec();
    for v in values {
        raw.extend(v.to_le_bytes());
    }
    raw
}
fn owner_with(values: &[i32; 34]) -> Lrent {
    let mut l = layer(&[]);
    let s = &mut l.archive.strings;
    let skills = object(s, CLASS, 4, ClassData::Raw(raw(values)), vec![]);
    // This is an opaque-free peer fixture, not an actor construction claim.
    let npc = object(s, "gCNPC_PS", 1, ClassData::Raw(vec![]), vec![]);
    l.context_mut().unwrap().entities[1].property_sets = [skills, npc]
        .into_iter()
        .map(|object| EntityPropertySet {
            unknown: object.body.as_ref().unwrap().class_version as _,
            object,
            magic: 0xDEADC0DE,
        })
        .collect();
    l
}
fn owner() -> Lrent {
    owner_with(&words())
}
fn with(l: &Lrent, changes: &[(usize, i32)]) -> Lrent {
    let mut v = words();
    for &(i, value) in changes {
        v[i] = value;
    }
    let mut l = l.clone();
    l.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .data = ClassData::Raw(raw(&v));
    l
}
fn changed(l: &Lrent) -> Lrent {
    with(l, &[(7, 150), (0, 400), (5, 400)])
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
fn skills_plan_applies_the_narrow_rule_table() {
    let game = ReferenceGame::new();
    let l = owner();
    let path = game.write("owner", &l);
    let replace = |source: &Lrent| plan(&l, &[Edit::Replace(donor(source, CLASS))], &game);
    assert_eq!(replace(&l).unwrap().after_bytes(), l.write());
    for accepted in [
        &[(7, 150), (0, 400), (5, 400)][..],
        &[(7, 200), (8, 0), (9, 200)],
        &[(0, 1), (5, 1)],
        &[(1, 50), (6, 100)],
        &[(2, 1), (3, 1499)],
        &[(2, 40), (3, 430_499)],
        &[(4, 30), (10, 0), (15, 1_000_000)],
        &[(16, 10), (21, 4), (25, 3), (33, 1)],
        &[(2, 2929)],
    ] {
        let source = with(&l, accepted);
        let p = replace(&source).unwrap_or_else(|e| panic!("{accepted:?}: {e}"));
        assert_eq!(p.after_bytes(), source.write(), "{accepted:?}");
        assert!(p.report().bounds.is_none());
    }
    for (refused, expected) in [
        (&[(10, -1)][..], "below the allowed minimum"),
        (&[(7, -5)], "below the allowed minimum"),
        (&[(2, 0)], "below the allowed minimum"),
        (&[(7, 201)], "exceeds 200"),
        (&[(21, 5)], "exceeds 4"),
        (&[(25, 4)], "exceeds 3"),
        (&[(26, 2)], "exceeds 1"),
        (&[(10, 1_000_001)], "exceeds 1000000"),
        (&[(2, 2930)], "exceeds 2929"),
        (&[(0, 301)], "current HP <= Stat_HP"),
        (&[(5, 299)], "current HP <= Stat_HP"),
        (&[(0, 0), (5, 0)], "Stat_HP >= 1"),
        (&[(1, 1)], "current MP <= Stat_MP"),
        (&[(1, 101), (6, 100)], "current MP <= Stat_MP"),
        (&[(3, 15000)], "next level threshold"),
        (&[(2, 1), (3, 1500)], "next level threshold"),
    ] {
        let err = replace(&with(&l, refused)).unwrap_err();
        assert!(err.contains(expected), "{refused:?}: {err}");
    }
    assert_eq!(std::fs::read(&path).unwrap(), l.write());
    assert!(!game.0.join("risen-mods/backup").exists());
}

#[test]
fn skills_unchanged_authored_outliers_stay_valid_but_are_not_donor_permissions() {
    let game = ReferenceGame::new();
    // Authored LV 0, -1 protections and Stat_HP 0 with current MP above Stat_MP exist in stock
    // data (notes/gameplay-skills-review.md); an edit of other words keeps them.
    let mut odd = words();
    odd[2] = 0;
    odd[10] = -1;
    odd[0] = 0;
    odd[5] = 0;
    odd[1] = 100;
    let l = owner_with(&odd);
    game.write("owner", &l);
    let mut source = odd;
    source[7] = 120;
    let source = {
        let mut s = l.clone();
        s.context_mut().unwrap().entities[1].property_sets[0]
            .object
            .body
            .as_mut()
            .unwrap()
            .data = ClassData::Raw(raw(&source));
        s
    };
    let p = plan(&l, &[Edit::Replace(donor(&source, CLASS))], &game).unwrap();
    assert_eq!(p.after_bytes(), source.write());
    // A stock-looking donor cannot carry those outliers into an ordinary recipient.
    let ordinary = owner();
    game.write("owner", &ordinary);
    assert!(plan(&ordinary, &[Edit::Replace(donor(&l, CLASS))], &game).is_err());
}

#[test]
fn skills_plan_refuses_versions_wrappers_owners_presence_mixed_edits_and_missing_snapshot() {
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
    assert!(
        plan(&l, &[Edit::Replace(donor(&wrapped, CLASS))], &game)
            .unwrap_err()
            .contains("wrapper/header")
    );
    let mut v1 = changed(&l);
    v1.context_mut().unwrap().entities[1].property_sets[0].unknown = 1;
    let body = v1.context_mut().unwrap().entities[1].property_sets[0]
        .object
        .body
        .as_mut()
        .unwrap();
    body.class_version = 1;
    if let ClassData::Raw(raw) = &mut body.data {
        raw[0] = 1;
    }
    assert!(
        plan(&l, &[Edit::Replace(donor(&v1, CLASS))], &game)
            .unwrap_err()
            .contains("class version")
    );
    for edits in [
        vec![Edit::Remove(CLASS.into())],
        vec![Edit::Add(d.clone())],
        vec![Edit::Replace(d.clone()), Edit::Remove("gCNPC_PS".into())],
    ] {
        assert!(plan(&l, &edits, &game).is_err());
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
fn skills_layer_and_template_changes_save_and_restore() {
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
                "risen-mods/build/staged/skills.tple"
            } else {
                "risen-mods/build/staged/skills.lrent"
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
