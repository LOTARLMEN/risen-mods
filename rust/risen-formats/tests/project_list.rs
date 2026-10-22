//! Serialized gCProject fixtures in the stock layout (empty Worlds property, names in the
//! class data); no installed game required.
use risen_formats::bin_io::Writer;
use risen_formats::project_list::ProjectList;

const STRINGS: [&str; 8] = [
    "gCProject", "Worlds", "bTRefPtrArray<class gCWorld *>", "ActiveWorld", "bCString", "",
    "IsPersistable", "bool",
];

fn fixture(class_data: &[u8], worlds: &[&str]) -> Vec<u8> {
    let mut props = Writer::default();
    props.u16(201); props.u32(3);
    props.u16(1); props.u16(2); props.u16(30); props.u32(0);
    props.u16(3); props.u16(4); props.u16(30); props.u32(2); props.u16(5);
    props.u16(6); props.u16(7); props.u16(30); props.u32(1); props.u8(1);
    let mut body = Writer::default();
    body.u32(0xD0DE_FADE);
    body.u16(1); body.u8(1);
    body.u16(1); body.u8(1); body.u16(0);
    body.u16(1); body.u8(0); body.u16(200); body.u16(201);
    body.u32((props.buf.len() + class_data.len()) as u32);
    body.bytes(&props.buf);
    body.bytes(class_data);
    let mut w = Writer::default();
    w.bytes(b"GENOMFLE"); w.u16(1); w.u32(14 + body.buf.len() as u32);
    w.bytes(&body.buf);
    w.u32(0xDEAD_BEEF); w.u8(1); w.u32((STRINGS.len() + worlds.len()) as u32);
    for s in STRINGS.iter().chain(worlds) {
        w.u16(s.len() as u16); w.bytes(s.as_bytes());
    }
    w.buf
}

fn names(version: u16, count: i32, refs: &[u16]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(version); w.u32(count as u32);
    for &r in refs { w.u16(r); }
    w.buf
}

fn stock() -> Vec<u8> {
    let worlds = ["World", "Work_Import_Meshes", "Testlevel", "Testlevel_Plane", "Testlevel_Physics"];
    fixture(&names(200, 5, &[8, 9, 10, 11, 12]), &worlds)
}

#[test]
fn stock_layout_round_trips_and_lists_names_in_order() {
    let bytes = stock();
    let list = ProjectList::read(&bytes).unwrap();
    assert_eq!(list.write(), bytes);
    assert_eq!(list.data_version, 200);
    assert_eq!(
        list.world_names(),
        ["World", "Work_Import_Meshes", "Testlevel", "Testlevel_Plane", "Testlevel_Physics"]
    );
    assert!(list.lists("testlevel_plane"));
    assert!(!list.lists("Fresh"));
}

#[test]
fn added_world_keeps_existing_entries_and_strings() {
    let list = ProjectList::read(&stock()).unwrap();
    let added = list.with_world("Fresh").unwrap();
    let reread = ProjectList::read(&added.write()).unwrap();
    assert_eq!(reread.world_names().last(), Some(&"Fresh"));
    assert_eq!(reread.world_names()[..5], list.world_names()[..]);
    assert_eq!(reread.archive.strings[..13], list.archive.strings[..]);
    assert_eq!(reread.archive.strings.len(), 14);
    // An existing string slot is reused, not duplicated.
    let reused = list.with_world("bool").unwrap();
    assert_eq!(reused.archive.strings.len(), 13);
    assert_eq!(reused.world_names().last(), Some(&"bool"));
}

#[test]
fn duplicate_or_invalid_names_are_refused() {
    let list = ProjectList::read(&stock()).unwrap();
    for name in ["World", "WORLD", "testlevel", "", "Bad\nName", "Wörld\u{100}"] {
        assert!(list.with_world(name).is_err(), "{name:?}");
    }
    // Empty entries are skipped natively, so they do not block a name.
    let with_empty = ProjectList::read(&fixture(&names(200, 2, &[5, 8]), &["World"])).unwrap();
    assert_eq!(with_empty.world_names(), ["", "World"]);
    assert!(!with_empty.lists(""));
    assert!(with_empty.with_world("Fresh").is_ok());
}

#[test]
fn malformed_class_data_is_refused_but_unknown_version_reads() {
    let w = ["World"];
    assert!(ProjectList::read(&fixture(&names(200, 2, &[8]), &w)).is_err());
    assert!(ProjectList::read(&fixture(&names(200, -1, &[]), &w)).is_err());
    assert!(ProjectList::read(&fixture(&names(200, 1, &[99]), &w)).is_err());
    let mut trailing = names(200, 1, &[8]);
    trailing.push(0);
    assert!(ProjectList::read(&fixture(&trailing, &w)).is_err());
    let other = ProjectList::read(&fixture(&names(201, 1, &[8]), &w)).unwrap();
    assert_eq!(ProjectList::read(&other.write()).unwrap().world_names(), ["World"]);
    assert!(other.with_world("Fresh").is_err());
}
