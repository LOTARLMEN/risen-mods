//! Container/index fixtures deliberately keep entity/image/module payloads opaque.
use flate2::{Compression, write::ZlibEncoder};
use risen_formats::{
    bin_io::Writer,
    savegame::{Limits, SaveGame},
};
use std::io::Write;
#[path = "savegame/references.rs"]
mod saved_references;

struct Fixture {
    raw: Vec<u8>,
    world: usize,
    modules: usize,
    origin: usize,
    legacy: usize,
    index: usize,
    entry_offsets: [usize; 2],
    blocks: [usize; 2],
    image_length: usize,
    extra_length: usize,
}
fn word(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn string(w: &mut Writer, text: &str) {
    w.u16(text.len() as u16);
    w.bytes(text.as_bytes());
}
fn fixture(version: u32, keys: [&str; 2], gap: &[u8]) -> Fixture {
    fixture_with_blocks(version, keys, gap, [(1, &[21, 22]), (2, &[31, 32, 33])])
}
fn fixture_with_blocks(
    version: u32,
    keys: [&str; 2],
    gap: &[u8],
    contents: [(u32, &[u8]); 2],
) -> Fixture {
    let mut w = Writer::default();
    w.bytes(b"RISNSG01");
    for _ in 0..5 {
        w.u32(0);
    }
    word(&mut w.buf, 16, 28);
    w.u32(version);
    if version == 2 {
        let title: Vec<u16> = "Тест 🐚".encode_utf16().collect();
        w.u16((title.len() * 2) as u16);
        for c in title {
            w.u16(c);
        }
    }
    for field in [7, 8, 9, 10, 11, 12] {
        w.u32(field);
    }
    string(&mut w, "FixtureWorld");
    let image_length = w.buf.len();
    w.u32(3);
    w.bytes(&[91, 92, 93]);
    let extra_length = w.buf.len();
    w.u32(12);
    w.bytes(&[77; 12]);
    w.bytes(&[64, 65]); // Opaque module preload, distinct from metadata.
    let world = w.buf.len();
    word(&mut w.buf, 20, world as u32);
    w.u32(1);
    w.u32(0);
    w.u32(0);
    w.u32(0);
    let origin = w.buf.len();
    w.u8(1);
    w.u32(2);
    w.bytes(&[1; 16]);
    w.u32(3);
    w.bytes(&[2; 16]);
    w.u32(4);
    w.bytes(gap);
    let mut blocks = [0; 2];
    for (i, (count, payload)) in contents.iter().enumerate() {
        blocks[i] = w.buf.len();
        w.u32(payload.len() as u32);
        w.u32(*count);
        w.bytes(payload);
    }
    let legacy = w.buf.len();
    w.u32(0);
    let index = w.buf.len();
    w.u8(1);
    w.u32(2);
    let mut entry_offsets = [0; 2];
    for i in [1, 0] {
        // Index order need not be physical block order.
        string(&mut w, keys[i]);
        entry_offsets[i] = w.buf.len();
        w.u32((blocks[i] - origin) as u32);
    }
    let modules = w.buf.len();
    word(&mut w.buf, 24, modules as u32);
    w.bytes(&[81, 82, 83]);
    word(&mut w.buf, world + 4, (index - origin) as u32);
    word(&mut w.buf, world + 8, (legacy - origin) as u32);
    Fixture {
        raw: w.buf,
        world,
        modules,
        origin,
        legacy,
        index,
        entry_offsets,
        blocks,
        image_length,
        extra_length,
    }
}

fn record(w: &mut Writer, id: u8, native: bool, payload: &[u8]) {
    for value in [id, id.wrapping_add(1), id.wrapping_add(2)] {
        w.bytes(&[value; 16]);
        w.u32(value as u32 + 100);
    }
    w.u8(native as u8);
    w.u32(payload.len() as u32);
    w.bytes(payload);
}

fn entity_payload(geometry: bool, sets: &[(u16, u8, &[u8])]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(214);
    w.u8(geometry as u8);
    if geometry {
        w.bytes(&[0xff; 232]);
    } // Preserve even NaN bit patterns, no float conversion.
    w.u8(sets.len() as u8);
    for (version, kind, data) in sets {
        w.u16(*version);
        w.u8(*kind);
        w.u32(data.len() as u32);
        w.bytes(data);
    }
    w.buf
}
fn save_with_payload(payload: &[u8]) -> SaveGame {
    let mut records = Writer::default();
    record(&mut records, 12, true, payload);
    SaveGame::read(
        &fixture_with_blocks(
            1,
            ["First.lrent", "Empty.lrent"],
            &[],
            [(1, &records.buf), (0, &[])],
        )
        .raw,
    )
    .unwrap()
}
fn saved_object(class: &str, props: bool, class_data: &[u8]) -> Vec<u8> {
    let mut w = Writer::default();
    w.bytes(&[1, 0, 1, 1, 0, 1]); // Accessor version/presence, type descriptor version/flag.
    string(&mut w, class);
    w.u16(1);
    w.u8(0);
    w.u16(1);
    w.u16(201);
    w.sized(|w| {
        w.u16(201);
        w.u32(if props { 2 } else { 0 });
        if props {
            for _ in 0..2 {
                // Duplicate names remain visible, no assumed winner.
                string(w, "Flag");
                string(w, "bool");
                w.u16(37);
                w.u32(2);
                w.bytes(&[0xff, 0x80]);
            }
        }
        w.bytes(class_data);
    });
    w.buf
}
fn sector_states() -> Vec<u8> {
    let mut w = Writer::default();
    w.u16(1);
    w.u8(1);
    w.u32(3);
    for (name, enabled) in [("Sector_é", true), ("sector_é", false), ("", true)] {
        w.u16(1);
        w.u16(name.chars().count() as u16);
        for c in name.chars() {
            w.u8(c as u8);
        }
        w.u8(enabled as u8);
    }
    w.buf
}

#[test]
fn saved_payloads_keep_envelopes_inline_objects_and_sector_states_without_guessing_native_data() {
    use risen_formats::savegame::{SetEncoding, set_profiles};
    assert_eq!(set_profiles().len(), 19);
    assert!(
        set_profiles()
            .windows(2)
            .all(|w| w[0].type_id < w[1].type_id)
    );
    let persistence = saved_object("gCSectorPersistence_PS", false, &sector_states());
    let item = saved_object("gCItem_PS", true, &[0xaa, 0xbb, 0xcc]);
    for geometry in [false, true] {
        let bytes = entity_payload(
            geometry,
            &[
                (99, 250, &item),
                (1, 88, &persistence),
                (999, 39, &item),
                (1, 100, &[]),
                (1, 88, &persistence),
            ],
        );
        let save = save_with_payload(&bytes);
        let record = &save.entity_records("First.lrent").unwrap().unwrap()[0];
        let payload = record.decode_payload().unwrap().unwrap();
        assert_eq!(payload.version, 214);
        assert_eq!(payload.geometry.map(|g| g.len()), geometry.then_some(232));
        assert_eq!(payload.bytes.as_ptr(), record.payload.as_ptr());
        assert_eq!(
            payload.range(),
            record.range().start + 65..record.range().end
        );
        assert_eq!(payload.sets.len(), 5);
        let opaque = &payload.sets[0];
        assert!(opaque.profile().is_none() && opaque.object().unwrap().is_none());
        assert_eq!(opaque.payload, item); // Accessor-shaped unknown data is still opaque.
        assert_eq!(
            payload.sets[3].profile().unwrap().encoding,
            SetEncoding::Native
        );
        assert!(payload.sets[3].object().unwrap().is_none());
        let set = &payload.sets[2];
        assert_eq!(set.version, 999); // Header version does not choose the native read branch.
        let object = set.object().unwrap().unwrap().object.unwrap();
        assert!(set.object_with_limit(1).is_err());
        assert!(set.object_with_limit(2).is_ok());
        assert_eq!(object.class_version, 1);
        assert_eq!(object.properties.len(), 2);
        assert_eq!(object.properties[0].name, "Flag");
        assert_eq!(object.properties[1].name, "Flag");
        assert_eq!(object.properties[0].ty, "bool");
        assert_eq!(object.properties[0].version, 37);
        assert_eq!(object.properties[0].value, [0xff, 0x80]);
        assert_eq!(
            object.properties[0].value.as_ptr(),
            save.logical_bytes()[object.properties[0].range.start..].as_ptr()
        );
        assert_eq!(object.class_data, [0xaa, 0xbb, 0xcc]);
        assert_eq!(
            object.class_data.as_ptr(),
            save.logical_bytes()[object.class_data_range.start..].as_ptr()
        );
        assert_eq!(
            set.payload.as_ptr(),
            save.logical_bytes()[set.range().start + 7..].as_ptr()
        );
        let entries = payload.sets[1].sector_persistence().unwrap().unwrap();
        assert!(payload.sets[1].sector_persistence_with_limit(2).is_err());
        assert!(payload.sets[1].sector_persistence_with_limit(3).is_ok());
        assert!(payload.sets[1].references_with_limits(risen_formats::savegame::SavedReferenceLimits {items:2,depth:16}).is_err());
        assert!(payload.sets[1].references_with_limits(risen_formats::savegame::SavedReferenceLimits {items:3,depth:16}).is_ok());
        assert_eq!(
            entries
                .iter()
                .map(|e| (e.name.as_str(), e.enabled))
                .collect::<Vec<_>>(),
            [("Sector_é", true), ("sector_é", false), ("", true)]
        );
        assert_eq!(
            entries,
            payload.sets[4]
                .sector_persistence()
                .unwrap()
                .unwrap()
                .into_iter()
                .map(|mut e| {
                    let offset = payload.sets[4].range().start - payload.sets[1].range().start;
                    e.range = e.range.start - offset..e.range.end - offset;
                    e
                })
                .collect::<Vec<_>>()
        );
    }
    for (bytes, present, object) in [(&[1, 0, 0][..], false, false)] {
        let save = save_with_payload(&entity_payload(false, &[(1, 39, bytes)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        let accessor = payload.sets[0].object().unwrap().unwrap();
        assert_eq!(
            (accessor.present, accessor.object.is_some()),
            (present, object)
        );
    }
    assert!(
        save_with_payload(&[])
            .entity_records("First.lrent")
            .unwrap()
            .unwrap()[0]
            .decode_payload()
            .unwrap()
            .is_none()
    );
}

#[test]
fn saved_payload_bounds_versions_flags_and_semantic_refusals_are_checked_at_logical_offsets() {
    let persistence = saved_object("gCSectorPersistence_PS", false, &sector_states());
    let good = entity_payload(true, &[(1, 88, &persistence)]);
    let mut bad = Vec::new();
    for (at, value) in [(0, 215), (2, 2), (235, 255)] {
        let mut b = good.clone();
        b[at] = value;
        bad.push(b);
    }
    let mut size = good.clone();
    word(&mut size, 239, u32::MAX);
    bad.push(size);
    let mut tail = good.clone();
    tail.push(42);
    bad.push(tail);
    for prefix in 1..good.len() {
        bad.push(good[..prefix].to_vec());
    }
    for bytes in bad {
        let save = save_with_payload(&bytes);
        let record = &save.entity_records("First.lrent").unwrap().unwrap()[0];
        let error = record.decode_payload().unwrap_err();
        assert!(error.offset >= record.range().start + 65 && error.offset <= record.range().end);
    }
    let mut bad = Vec::new();
    for prefix in 0..persistence.len() {
        bad.push(persistence[..prefix].to_vec());
    }
    for (at, value) in [(0, 2), (2, 2), (3, 2), (5, 2), (5, 0), (8, b'X')] {
        let mut b = persistence.clone();
        b[at] = value;
        bad.push(b);
    }
    let mut tail = persistence.clone();
    tail.push(42);
    bad.push(tail);
    for bytes in bad {
        let save = save_with_payload(&entity_payload(false, &[(1, 88, &bytes)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        let set = &payload.sets[0];
        let error = set.object().unwrap_err();
        assert!(error.offset >= set.range().start + 7 && error.offset <= set.range().end);
        assert_eq!(set.payload, bytes); // Failed opt-in parse retains every opaque byte.
    }
    for mutation in 0..5 {
        let mut data = sector_states();
        match mutation {
            0 => data[0] = 2,
            1 => word(&mut data, 3, u32::MAX),
            2 => data[7] = 2,
            3 => *data.last_mut().unwrap() = 2,
            _ => data.push(42),
        }
        let object = saved_object("gCSectorPersistence_PS", false, &data);
        let save = save_with_payload(&entity_payload(false, &[(1, 88, &object)]));
        let payload = save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap();
        assert!(payload.sets[0].object().is_ok());
        assert!(payload.sets[0].sector_persistence().is_err());
    }
    // A property object with the right shape but the wrong concrete class refuses.
    let wrong = saved_object("gCItem_PS", false, &sector_states());
    let save = save_with_payload(&entity_payload(false, &[(1, 88, &wrong)]));
    assert!(
        save.entity_records("First.lrent").unwrap().unwrap()[0]
            .decode_payload()
            .unwrap()
            .unwrap()
            .sets[0]
            .object()
            .is_err()
    );
}

#[test]
fn entity_headers_preserve_ids_metadata_spawn_branch_and_opaque_payloads() {
    let mut w = Writer::default();
    record(&mut w, 4, true, &[20, 0, 255]);
    record(&mut w, 8, false, &[44, 45]);
    w.bytes(&[0; 65]); // Native writer can leave a zero-size placeholder header.
    let f = fixture_with_blocks(
        2,
        ["First.lrent", "Empty.lrent"],
        &[],
        [(3, &w.buf), (0, &[])],
    );
    for stored in [&f.raw, &compressed(&f.raw)] {
        let save = SaveGame::read(stored).unwrap();
        let records = save.entity_records("First.lrent").unwrap().unwrap();
        assert_eq!(records.len(), 3);
        let first = &records[0];
        assert_eq!(first.id.guid, [4; 16]);
        assert_eq!(first.id.extra, 104);
        assert_eq!(first.parent_id.guid, [5; 16]);
        assert_eq!(first.parent_id.extra, 105);
        assert_eq!(first.creator_id.guid, [6; 16]);
        assert_eq!(first.creator_id.extra, 106);
        assert!(first.native_savegame_entity);
        assert!(!records[1].native_savegame_entity);
        assert_eq!(first.payload, [20, 0, 255]);
        assert_eq!(records[1].payload, [44, 45]);
        assert!(records[2].payload.is_empty());
        assert_eq!(records[2].id.guid, [0; 16]);
        assert_eq!(first.range(), f.blocks[0] + 8..f.blocks[0] + 8 + 68);
        assert_eq!(records[2].range().end, f.blocks[1]);
        assert_eq!(
            first.payload.as_ptr(),
            save.logical_bytes()[first.range().start + 65..].as_ptr()
        );
        assert!(
            save.entity_records("Empty.lrent")
                .unwrap()
                .unwrap()
                .is_empty()
        );
        assert!(save.entity_records("first.lrent").unwrap().is_none());
        assert!(save.entity_records_with_limit("First.lrent", 2).is_err());
        assert!(save.entity_records_with_limit("First.lrent", 3).is_ok());
        assert_eq!(save.logical_bytes().len(), f.raw.len());
    }
}

#[test]
fn malformed_entity_headers_refuse_without_hiding_the_container_index() {
    let mut w = Writer::default();
    record(&mut w, 4, true, &[77]);
    let f = fixture_with_blocks(
        1,
        ["First.lrent", "Empty.lrent"],
        &[],
        [(1, &w.buf), (0, &[])],
    );
    let mut cases = Vec::new();
    for (at, value) in [
        (f.blocks[0] + 4, 0),
        (f.blocks[0] + 4, u32::MAX),
        (f.blocks[0] + 8 + 61, u32::MAX),
    ] {
        let mut bad = f.raw.clone();
        word(&mut bad, at, value);
        cases.push(bad);
    }
    let mut bad = f.raw.clone();
    bad[f.blocks[0] + 8 + 60] = 2;
    cases.push(bad);
    for n in 0..w.buf.len() {
        cases.push(
            fixture_with_blocks(
                1,
                ["First.lrent", "Empty.lrent"],
                &[],
                [(1, &w.buf[..n]), (0, &[])],
            )
            .raw,
        );
    }
    for bad in cases {
        let save = SaveGame::read(&bad).unwrap();
        let error = save.entity_records("First.lrent").unwrap_err();
        assert!(error.offset >= f.blocks[0] + 8);
        assert!(error.offset <= save.logical_bytes().len());
        assert!(
            save.entity_records("Empty.lrent")
                .unwrap()
                .unwrap()
                .is_empty()
        );
        assert_eq!(save.logical_bytes(), bad);
    }
}
fn compressed(raw: &[u8]) -> Vec<u8> {
    let mut stored = raw[..28].to_vec();
    word(&mut stored, 8, 2);
    let mut zlib = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib.write_all(&raw[28..]).unwrap();
    stored.extend(zlib.finish().unwrap());
    stored
}

#[test]
fn raw_and_compressed_profiles_keep_metadata_exact_keys_and_opaque_ranges() {
    for version in [1, 2] {
        for packed in [false, true] {
            let f = fixture(version, ["First.lrent", "FIRST.lrent"], &[51, 52]);
            let stored = if packed {
                compressed(&f.raw)
            } else {
                f.raw.clone()
            };
            let save = SaveGame::read(&stored).unwrap();
            assert_eq!(save.metadata().version, version);
            assert_eq!(
                save.metadata().title.as_deref(),
                (version == 2).then_some("Тест 🐚")
            );
            assert_eq!(save.metadata().fields, [7, 8, 9, 10, 11, 12]);
            assert_eq!(save.metadata().world_name, "FixtureWorld");
            assert_eq!(save.metadata().extra, [77; 12]);
            assert_eq!(save.thumbnail_bytes(), [91, 92, 93]);
            assert_eq!(save.preload_bytes(), [64, 65]);
            assert_eq!(save.module_bytes(), [81, 82, 83]);
            assert_eq!(save.removed_entities().len(), 2);
            assert_eq!(save.removed_entities()[1].extra, 4);
            assert_eq!(save.layers()[0].filename, "FIRST.lrent");
            assert_eq!(save.layers()[0].record_count, 2);
            assert_eq!(
                save.layer_bytes("First.lrent").unwrap(),
                &f.raw[f.blocks[0]..f.blocks[1]]
            );
            assert_eq!(
                save.layer_bytes("FIRST.lrent").unwrap(),
                &f.raw[f.blocks[1]..f.legacy]
            );
            assert!(save.layer_bytes("first.lrent").is_none());
            let gap = save.unindexed_world_ranges();
            assert_eq!(gap.len(), 1);
            assert_eq!(&save.logical_bytes()[gap[0].clone()], [51, 52]);
            let mut logical = f.raw.clone();
            word(&mut logical, 8, if packed { 2 } else { 0 });
            assert_eq!(save.logical_bytes(), logical);
        }
    }
}

#[test]
fn malformed_headers_indices_metadata_and_overlaps_refuse() {
    let f = fixture(2, ["one.lrent", "two.lrent"], &[]);
    let mut cases = Vec::new();
    for (name, at, value) in [
        ("flags", 8, 1),
        ("reserved", 12, 1),
        ("metadata offset", 16, 29),
        ("world offset", 20, f.modules as u32),
        ("modules offset", 24, u32::MAX),
        ("metadata version", 28, 3),
        ("image size", f.image_length, u32::MAX),
        ("extension size", f.extra_length, 13),
        ("world version", f.world, 2),
        ("removed offset", f.world + 12, 1),
        ("removed count", f.origin + 1, u32::MAX),
        ("legacy", f.legacy, 1),
        ("layer count", f.index + 1, u32::MAX),
        ("block offset", f.entry_offsets[0], 0),
        ("payload size", f.blocks[0], u32::MAX),
        (
            "overlap",
            f.entry_offsets[1],
            (f.blocks[0] - f.origin) as u32,
        ),
    ] {
        let mut bad = f.raw.clone();
        word(&mut bad, at, value);
        cases.push((name, bad));
    }
    for (name, at) in [
        ("magic", 0),
        ("removed header", f.origin),
        ("index header", f.index),
    ] {
        let mut bad = f.raw.clone();
        bad[at] = 0;
        cases.push((name, bad));
    }
    let mut odd = f.raw.clone();
    odd[32] = 1;
    cases.push(("odd unicode length", odd));
    let mut unicode = f.raw.clone();
    unicode[34..36].copy_from_slice(&0xd800u16.to_le_bytes());
    cases.push(("unpaired surrogate", unicode));
    cases.push((
        "duplicate exact key",
        fixture(2, ["same.lrent", "same.lrent"], &[]).raw,
    ));
    for (name, bad) in cases {
        assert!(SaveGame::read(&bad).is_err(), "{name}");
    }
    for n in 0..f.modules {
        assert!(SaveGame::read(&f.raw[..n]).is_err(), "prefix {n}");
    }
    assert!(
        SaveGame::read_with_limits(
            &f.raw,
            Limits {
                layer_count: 1,
                ..Limits::default()
            }
        )
        .is_err()
    );
}

#[test]
fn zlib_requires_complete_checksum_consumption_and_bounded_output() {
    let f = fixture(2, ["one.lrent", "two.lrent"], &[]);
    let packed = compressed(&f.raw);
    for n in 0..packed.len() {
        assert!(
            SaveGame::read(&packed[..n]).is_err(),
            "compressed prefix {n}"
        );
    }
    let mut corrupt = packed.clone();
    *corrupt.last_mut().unwrap() ^= 1;
    assert!(SaveGame::read(&corrupt).is_err());
    let mut trailing = packed.clone();
    trailing.push(0);
    assert!(SaveGame::read(&trailing).is_err());
    for stored in [&f.raw, &packed] {
        assert!(
            SaveGame::read_with_limits(
                stored,
                Limits {
                    decoded_bytes: f.raw.len(),
                    ..Limits::default()
                }
            )
            .is_ok()
        );
        for limit in [0, 27, f.raw.len() - 1] {
            assert!(
                SaveGame::read_with_limits(
                    stored,
                    Limits {
                        decoded_bytes: limit,
                        ..Limits::default()
                    }
                )
                .is_err()
            );
        }
    }
}
