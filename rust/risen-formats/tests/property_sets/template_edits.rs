use super::*;
use risen_formats::{document, project, references};
use std::path::PathBuf;

const SCOPE: &str = "data/common/templates";
const PROJECTS: &str = "data/common/projects";
const CLASS: &str = "eCIlluminated_PS";
const OWNER: &str = "owner.tple";

fn named_template(name: &str, classes: &[&str]) -> Tple {
    let mut t = template(&layer(classes));
    t.entities[0].name = t.archive.intern(&format!("{name}.tple"));
    t.entities[1].name = t.archive.intern(name);
    t
}

fn write_template(game: &ReferenceGame, name: &str, template: &Tple) -> PathBuf {
    let path = game.0.join(SCOPE).join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, template.write()).unwrap();
    path
}

fn open(game: &ReferenceGame) -> (GameVfs, references::Index) {
    let vfs = GameVfs::open(&game.0).unwrap();
    let refs = references::Index::from_vfs(&vfs, PROJECTS).unwrap();
    (vfs, refs)
}

#[test]
fn name_value_and_set_edits_keep_identity_and_restore_exactly() {
    let game = ReferenceGame::new();
    let mut original = named_template("Owner", &[CLASS]);
    let comment = original.archive.intern("Original comment");
    let label = prop(
        &mut original.archive.strings,
        "Label",
        "bCString",
        comment.0.to_le_bytes().to_vec(),
    );
    let duplicate = StrRef(original.archive.strings.len() as u16);
    original.archive.strings.push("Probe".into());
    let properties = &mut original.entities[1].sets[0]
        .object
        .body
        .as_mut()
        .unwrap()
        .props
        .list;
    properties[0].name = duplicate;
    properties.push(label);
    let path = write_template(&game, OWNER, &original);
    let (mut vfs, refs) = open(&game);
    let mut donor = Donor::from_template(&original, 1, CLASS).unwrap();
    assert!(
        donor
            .set_property("Probe", &Value::Bool(true), None)
            .is_err()
    );
    assert!(
        donor
            .set_property("Missing", &Value::Float(3.), None)
            .is_err()
    );
    donor
        .set_property("Probe", &Value::Float(3.), None)
        .unwrap();
    donor
        .set_property("Label", &Value::String("New comment".into()), None)
        .unwrap();
    let plan = ps::plan_template_edit(
        &mut vfs,
        &refs,
        OWNER,
        Some("Renamed"),
        &[Edit::Replace(donor)],
        None,
    )
    .unwrap();
    assert_eq!(plan.files().len(), 1);
    let edited = Tple::read(plan.files()[0].after.as_ref().unwrap()).unwrap();
    assert_eq!(edited.name(&edited.entities[1]), "Renamed");
    assert_eq!(edited.name(&edited.entities[0]), "Owner.tple");
    assert_eq!(edited.entities[1].id, original.entities[1].id);
    assert_eq!(edited.entities[0].id, original.entities[0].id);
    assert_eq!(
        edited.entities[1].data_changed,
        original.entities[1].data_changed
    );
    assert_eq!(edited.hierarchy, original.hierarchy);
    assert!(edited.strings().starts_with(original.strings()));
    let old = &original.entities[1].sets[0].object;
    let changed = &edited.entities[1].sets[0].object;
    assert_eq!(
        changed.typed(edited.strings(), "Probe").unwrap(),
        Value::Float(3.)
    );
    assert_eq!(changed.body.as_ref().unwrap().props.list[0].name, duplicate);
    assert_eq!(
        changed.typed(edited.strings(), "Label").unwrap(),
        Value::String("New comment".into())
    );
    let raw = |object: &PropertyObject| match &object.body.as_ref().unwrap().data {
        ClassData::Raw(bytes) => bytes.clone(),
        _ => panic!("expected lighting bytes"),
    };
    assert_eq!(raw(changed), raw(old));
    assert_eq!(std::fs::read(&path).unwrap(), original.write());
    let saved = plan.apply().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), edited.write());

    let (mut vfs, refs) = open(&game);
    let removed = ps::plan_template_edit(
        &mut vfs,
        &refs,
        OWNER,
        None,
        &[Edit::Remove(CLASS.into())],
        None,
    )
    .unwrap()
    .apply()
    .unwrap();
    assert!(
        Tple::read(&std::fs::read(&path).unwrap()).unwrap().entities[1]
            .sets
            .is_empty()
    );
    let (mut vfs, refs) = open(&game);
    let added = ps::plan_template_edit(
        &mut vfs,
        &refs,
        OWNER,
        None,
        &[Edit::Add(Donor::from_template(&edited, 1, CLASS).unwrap())],
        None,
    )
    .unwrap()
    .apply()
    .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), edited.write());
    for report in [added, removed, saved] {
        project::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    }
    assert_eq!(std::fs::read(path).unwrap(), original.write());
}

#[test]
fn template_edit_refuses_invalid_names_and_changed_final_graph() {
    let game = ReferenceGame::new();
    let original = named_template("Owner", &[CLASS]);
    let owner = write_template(&game, OWNER, &original);
    let other = named_template("Taken", &[]);
    let other_path = write_template(&game, "other.tple", &other);
    let (mut vfs, refs) = open(&game);
    for (name, reason) in [
        ("taken", "already in use"),
        ("../Bad", "ASCII"),
        ("Owner", "no changes"),
    ] {
        let error = ps::plan_template_edit(&mut vfs, &refs, OWNER, Some(name), &[], None)
            .err()
            .unwrap();
        assert!(error.to_string().contains(reason), "{error}");
    }
    let mut edits =
        ps::plan_template_edit(&mut vfs, &refs, OWNER, Some("Renamed"), &[], None).unwrap();
    let mut duplicate = other.clone();
    duplicate.entities[1].name = duplicate.archive.intern("RENAMED");
    edits
        .merge(
            document::Plan::write(
                &game.0,
                &other_path,
                Some(other.write()),
                duplicate.write(),
                false,
            )
            .unwrap(),
        )
        .unwrap();
    assert!(
        edits
            .apply()
            .err()
            .unwrap()
            .to_string()
            .contains("already in use")
    );
    assert_eq!(std::fs::read(&owner).unwrap(), original.write());
    assert_eq!(std::fs::read(&other_path).unwrap(), other.write());

    let stale = ps::plan_template_edit(&mut vfs, &refs, OWNER, Some("Renamed"), &[], None).unwrap();
    let mut later = other.clone();
    later.entities[1].data_changed += 1;
    std::fs::write(&other_path, later.write()).unwrap();
    assert!(
        stale
            .apply()
            .err()
            .unwrap()
            .to_string()
            .contains("changed before save")
    );
    assert_eq!(std::fs::read(&owner).unwrap(), original.write());
    assert_eq!(std::fs::read(&other_path).unwrap(), later.write());
    assert!(!game.0.join("risen-mods").exists());
}

#[test]
fn template_rename_will_not_break_or_capture_an_authored_name() {
    let game = ReferenceGame::new();
    let owner = named_template("Owner", &[]);
    let path = write_template(&game, OWNER, &owner);
    for target in ["Owner", "Renamed"] {
        let mut source = layer(&[CLASS]);
        let name = source.archive.intern(target);
        add_reference(
            &mut source,
            "Target",
            "eCEntityStringProxy",
            [vec![1, 0, 1], name.0.to_le_bytes().to_vec()].concat(),
        );
        game.write("reference", &source);
        let (mut vfs, refs) = open(&game);
        let error = ps::plan_template_edit(&mut vfs, &refs, OWNER, Some("Renamed"), &[], None)
            .err()
            .unwrap();
        assert!(
            error.to_string().contains("authored name reference"),
            "{error}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), owner.write());
    }
}

#[test]
#[ignore = "reads the installed template corpus through RISEN_GAME"]
fn mounted_template_edit_stages_and_restores_stock_archive_source() {
    let game = std::env::var_os("RISEN_GAME").expect("set RISEN_GAME to the game directory");
    let mut vfs = GameVfs::open(game).unwrap();
    let refs = references::Index::from_vfs(&vfs, PROJECTS).unwrap();
    let entry = vfs.find(SCOPE, "It_Axe_Ogre.tple").unwrap();
    assert!(matches!(
        entry.source,
        risen_formats::vfs::Source::Packed { .. }
    ));
    let before = vfs.read(entry).unwrap();
    let scratch = ReferenceGame::new();
    let out = scratch.0.join("renamed.tple");
    let plan = ps::plan_template_edit(
        &mut vfs,
        &refs,
        "It_Axe_Ogre.tple",
        Some("It_Axe_Ogre_TemplateEditTest"),
        &[],
        Some(&out),
    )
    .unwrap();
    assert!(!plan.is_installed());
    let report = plan.apply().unwrap();
    let changed = std::fs::read(&out).unwrap();
    let after = Tple::read(&changed).unwrap();
    assert_eq!(after.write(), changed);
    assert_eq!(
        after.name(after.template().unwrap()),
        "It_Axe_Ogre_TemplateEditTest"
    );
    let mut reverted = after;
    let original = Tple::read(&before).unwrap();
    reverted.entities[1].name = original.entities[1].name;
    reverted.archive.strings.truncate(original.strings().len());
    assert_eq!(reverted.write(), before);
    project::restore_documents(report.backup.as_ref().unwrap(), false).unwrap();
    assert!(!out.exists());
    let fresh = GameVfs::open(&vfs.root).unwrap();
    refs.verify_vfs(&fresh).unwrap();
    println!(
        "{} exact mounted reference documents, including {} templates",
        refs.document_count(),
        fresh.files(SCOPE, ".tple").count()
    );
}
