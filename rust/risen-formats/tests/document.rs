use risen_formats::{
    document::{self, Plan, Target},
    project::{self, Scope},
    tab::{Column, Tab},
    vfs::GameVfs,
};
use std::path::PathBuf;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "risen-document-test-{}",
            risen_formats::props::format_guid(&risen_formats::lrent::new_guid(), true)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
    fn vfs(&self, physical: bool) -> GameVfs {
        self.file("bin/mountlist_packed.ini", format!(
            "[Root]\nRootPath=..\nNoPhysical={}\n[Packed]\ndata/common/projects\ndata/compiled/strings\n",
            !physical).as_bytes());
        GameVfs::open(&self.0).unwrap()
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let path = std::fs::canonicalize(&self.0).unwrap();
        assert_eq!(
            path.parent(),
            Some(
                std::fs::canonicalize(std::env::temp_dir())
                    .unwrap()
                    .as_path()
            )
        );
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("risen-document-test-")
        );
        std::fs::remove_dir_all(path).unwrap();
    }
}

const OLD: &[u8] = b"; keep comment\r\n[Sector.List]\r\nExisting=true\r\n";
const NEW: &[u8] = b"; keep comment\r\n[Sector.List]\r\nExisting=false\r\n";

fn table(text: &str) -> Vec<u8> {
    Tab {
        version: 1,
        format: 1,
        filetime: 0x11223344,
        columns: vec![
            Column {
                version: 1,
                name: "ID".into(),
                rows: vec!["KEY".into()],
            },
            Column {
                version: 1,
                name: "Russian_Text".into(),
                rows: vec![text.into()],
            },
        ],
    }
    .write()
}

#[test]
fn multi_document_save_reports_bytes_and_restores_created_and_replaced_files() {
    let t = Temp::new();
    let existing = t.file("data/common/projects/World/World.wrldatasc", OLD);
    let added = t.0.join("data/compiled/strings/items.tab");
    let mut plan = Plan::write(&t.0, &existing, Some(OLD.to_vec()), NEW.to_vec(), false).unwrap();
    plan.merge(Plan::write(&t.0, &added, None, table("Текст"), true).unwrap())
        .unwrap();
    assert!(plan.is_installed());
    assert_eq!(plan.files().len(), 2);
    assert!(!t.0.join("risen-mods").exists());
    let report = plan.apply().unwrap();
    assert_eq!(report.files[0].before.as_deref(), Some(OLD));
    assert_eq!(report.files[0].after.as_deref(), Some(NEW));
    assert!(report.files[1].before.is_none());
    assert_eq!(
        Tab::read(report.files[1].after.as_ref().unwrap())
            .unwrap()
            .columns[1]
            .rows[0],
        "Текст"
    );
    let backup = report.backup.unwrap();
    assert!(project::restore(&backup, false).is_err());
    assert!(project::restore_assets(&backup, false).is_err());
    project::restore_documents(&backup, false).unwrap();
    project::restore_documents(&backup, false).unwrap();
    assert_eq!(std::fs::read(existing).unwrap(), OLD);
    assert!(!added.exists());
}

#[test]
fn remove_override_is_distinct_from_deleting_an_archive_entity_and_restore_is_protected() {
    let t = Temp::new();
    let dest = t.file("data/common/projects/World/World.wrldatasc", OLD);
    let report = Plan::remove_override(&t.0, &dest).unwrap().apply().unwrap();
    assert!(!dest.exists());
    assert!(report.files[0].after.is_none());
    assert!(Plan::remove_override(&t.0, &dest).is_err());
    std::fs::write(&dest, NEW).unwrap();
    let backup = report.backup.unwrap();
    assert!(project::restore_documents(&backup, false).is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), NEW);
    std::fs::remove_file(&dest).unwrap();
    project::restore_documents(&backup, false).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), OLD);
    assert!(Plan::remove_override(&t.0, &t.file("scratch.wrldatasc", OLD)).is_err());
}

#[test]
fn stale_read_baseline_and_create_only_race_refuse_before_any_backup_or_partial_write() {
    let t = Temp::new();
    let existing = t.file("data/common/projects/World.wrldatasc", OLD);
    let added = t.0.join("data/compiled/strings/new.tab");
    let mut plan = Plan::write(&t.0, &existing, Some(OLD.to_vec()), NEW.to_vec(), false).unwrap();
    plan.merge(Plan::write(&t.0, &added, None, table("new"), true).unwrap())
        .unwrap();
    std::fs::write(&existing, b"[Sector.List]\nOther=true\n").unwrap();
    assert!(plan.apply().is_err());
    assert!(!added.exists());
    assert!(!t.0.join("risen-mods").exists());
    let plan = Plan::write(&t.0, &added, None, table("new"), true).unwrap();
    std::fs::create_dir_all(added.parent().unwrap()).unwrap();
    std::fs::write(&added, table("concurrent")).unwrap();
    assert!(plan.apply().is_err());
    assert_eq!(std::fs::read(added).unwrap(), table("concurrent"));
    assert!(!t.0.join("risen-mods").exists());
}

#[test]
fn opened_target_keeps_read_baseline_and_nophysical_cannot_be_bypassed_with_explicit_output() {
    let t = Temp::new();
    let dest = t.file("data/common/projects/World.wrldatasc", OLD);
    let vfs = t.vfs(true);
    let entry = vfs.find("data/common/projects", "World.wrldatasc").unwrap();
    let target = Target::mounted(&vfs, entry, &vfs.read(entry).unwrap()).unwrap();
    std::fs::write(&dest, NEW).unwrap();
    assert!(target.plan(NEW.to_vec(), None).unwrap().apply().is_err());
    let vfs = t.vfs(false);
    let target = Target::file(&vfs, &dest, NEW);
    assert!(target.plan(OLD.to_vec(), Some(&dest)).is_err());
    let output = t.0.join("risen-mods/build/new/scratch.wrldatasc");
    let plan = target.plan(OLD.to_vec(), Some(&output)).unwrap();
    assert!(!output.parent().unwrap().exists());
    let report = plan.apply().unwrap();
    assert_eq!(std::fs::read(&output).unwrap(), OLD);
    project::restore_documents(&report.backup.unwrap(), false).unwrap();
    assert!(!output.exists());
}

#[test]
fn unchanged_save_has_no_backup_and_malformed_or_wrongly_scoped_outputs_are_refused() {
    let t = Temp::new();
    let dest = t.file("data/common/projects/World.wrldatasc", OLD);
    let report = Plan::write(&t.0, &dest, Some(OLD.to_vec()), OLD.to_vec(), false)
        .unwrap()
        .apply()
        .unwrap();
    assert!(report.backup.is_none());
    assert!(report.files.is_empty());
    assert!(!t.0.join("risen-mods").exists());
    for path in [
        "bin/x.lrent",
        "data/common/templates/x.tab",
        "data/compiled/strings/x.tple",
        "data/common/projects/x.dll",
        "data/common/projects/NUL.wrldatasc",
    ] {
        assert!(
            Plan::write(&t.0, &t.0.join(path), None, OLD.to_vec(), true).is_err(),
            "{path}"
        );
    }
    for ext in ["lrent", "tple", "tab", "sec", "wrl", "wrldatasc"] {
        assert!(document::validate(&format!("x.{ext}"), b"invalid").is_err());
    }
    assert!(project::scoped_path(&t.0, "sub/x.tab", Scope::File).is_err());
    assert!(project::scoped_path(&t.0, "data/common/projects/x.wrl", Scope::World).is_err());
    assert!(project::scoped_path(&t.0, "data/common/templates/x.tple", Scope::Assets).is_err());
    assert!(project::scoped_path(&t.0, "data/common/projects/x.wrl", Scope::Documents).is_ok());
    assert!(project::scoped_path(&t.0, "data/common/templates/x.tple", Scope::Documents).is_ok());
}

#[test]
fn invalid_tab_string_lengths_are_refused_instead_of_silently_wrapping_u16() {
    let t = Temp::new();
    let bytes = table(&"x".repeat(65536));
    assert!(
        Plan::write(
            &t.0,
            &t.0.join("data/compiled/strings/a.tab"),
            None,
            bytes,
            true
        )
        .is_err()
    );
    assert!(!t.0.join("data").exists());
}

#[test]
#[cfg(windows)]
fn junction_output_is_refused_before_resolving_it_as_an_unrelated_staging_path() {
    use std::os::windows::process::CommandExt;
    let t = Temp::new();
    let outside = Temp::new();
    let junction = t.0.join("redirect");
    let result = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&junction)
        .arg(&outside.0)
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        Plan::write(
            &t.0,
            &junction.join("x.wrldatasc"),
            None,
            NEW.to_vec(),
            true
        )
        .is_err()
    );
    assert!(!outside.0.join("x.wrldatasc").exists());
    std::fs::remove_dir(junction).unwrap();
    let backup_link = t.0.join("risen-mods");
    let result = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&backup_link)
        .arg(&outside.0)
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert!(result.status.success());
    let output = t.0.join("data/common/projects/x.wrldatasc");
    assert!(
        Plan::write(&t.0, &output, None, NEW.to_vec(), true)
            .unwrap()
            .apply()
            .is_err()
    );
    assert!(!output.exists());
    assert!(!outside.0.join("backup").exists());
    std::fs::remove_dir(backup_link).unwrap();
}
