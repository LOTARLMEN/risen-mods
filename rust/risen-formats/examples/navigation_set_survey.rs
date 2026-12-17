//! Read-only mounted navigation wire census; a layout observation does not authorize edits.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    property_sets::navigation::{self, CLASSES},
    props::ClassData,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Class {
    sets: usize,
    valid_schemas: usize,
    kinds: Counts,
    headers: Counts,
    layouts: Counts,
    raw_frames: Counts,
    schema_frames: Counts,
    raw_timestamp_bits: Counts,
    scalar_values: BTreeMap<String, Counts>,
    peers: Counts,
    samples: BTreeMap<String, String>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    typed_noops: usize,
    classes: BTreeMap<String, Class>,
}
fn bump(c: &mut Counts, key: impl Into<String>) {
    *c.entry(key.into()).or_default() += 1;
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("navigation_set_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let mut report = Report::default();
    for (path, doc) in census::documents(&vfs)? {
        report.files += 1;
        for at in doc.owners() {
            let peers = doc.classes(at);
            for class in CLASSES.iter().filter(|c| peers.iter().any(|p| p == **c)) {
                let sample = format!("{path}#{at}");
                let o = doc.object(at, class);
                let b = o.body.as_ref().ok_or("empty navigation set")?;
                let s = report.classes.entry((*class).into()).or_default();
                s.sets += 1;
                navigation::check_navigation_schema(&o, doc.strings())?;
                s.valid_schemas += 1;
                bump(&mut s.kinds, doc.kind());
                bump(
                    &mut s.headers,
                    format!(
                        "v{} u1={} u2={} u3={} u4={} cv={} u5={} pv={}",
                        o.version,
                        b.unknown1,
                        b.unknown2,
                        b.unknown3,
                        b.unknown4,
                        b.class_version,
                        b.unknown5,
                        b.props.version
                    ),
                );
                let layout = b
                    .props
                    .list
                    .iter()
                    .map(|p| {
                        format!(
                            "{}:{}:v{}",
                            doc.strings()[p.name.0 as usize],
                            doc.strings()[p.ty.0 as usize],
                            p.version
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                bump(&mut s.layouts, &layout);
                s.samples.entry(layout.clone()).or_insert(sample.clone());
                let ClassData::Raw(raw) = &b.data else {
                    return Err("nonraw navigation data".into());
                };
                let frame = if raw.len() >= 2 {
                    format!(
                        "v{}/{}bytes",
                        u16::from_le_bytes(raw[..2].try_into().unwrap()),
                        raw.len()
                    )
                } else {
                    format!("short {}bytes", raw.len())
                };
                bump(&mut s.raw_frames, &frame);
                if raw.len() >= 2 {
                    bump(
                        &mut s.schema_frames,
                        format!(
                            "{}/{}/{}",
                            b.class_version,
                            u16::from_le_bytes(raw[..2].try_into().unwrap()),
                            layout
                        ),
                    );
                }
                s.samples.entry(frame).or_insert(sample);
                if raw.len() == 10 {
                    bump(
                        &mut s.raw_timestamp_bits,
                        format!("{:016x}", u64::from_le_bytes(raw[2..].try_into().unwrap())),
                    );
                }
                for peer in peers.iter().filter(|p| p.as_str() != *class) {
                    bump(&mut s.peers, peer);
                }
                let mut strings = doc.strings().to_vec();
                for p in &b.props.list {
                    let value = p.typed(&strings)?;
                    let mut copy = p.clone();
                    assert!(!copy.set_typed(&mut strings, &value, None)?.changed);
                    assert_eq!(copy.value, p.value);
                    assert_eq!(strings, doc.strings());
                    report.typed_noops += 1;
                    let text = if p.value.len() <= 24 {
                        format!("{value:?}")
                    } else {
                        format!("{} bytes", p.value.len())
                    };
                    bump(
                        s.scalar_values
                            .entry(strings[p.name.0 as usize].clone())
                            .or_default(),
                        text,
                    );
                }
            }
        }
        assert_eq!(
            vfs.read(vfs.find("data/common", &path)?)?,
            doc.bytes(),
            "input changed: {path}"
        );
    }
    assert_eq!(report.classes.len(), CLASSES.len());
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
