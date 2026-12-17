//! Read-only mounted collision PS/nested-shape wire census; no edit policy is inferred.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{
    bin_io::Reader,
    property_sets::collider,
    props::{ClassData, PropertyObject},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;
const CLASS: &str = "eCCollisionShape_PS";
#[derive(Default, Serialize)]
struct Layout {
    count: usize,
    header: Vec<u16>,
    fields: Vec<(String, String, u16)>,
    raw_versions: BTreeMap<u16, usize>,
    raw_lengths: BTreeMap<usize, usize>,
    sample: String,
}
#[derive(Default, Serialize)]
struct NonfiniteSample {
    source: String,
    components: Vec<(String, usize, String)>,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: BTreeMap<String, usize>,
    typed_noops: usize,
    shapes: usize,
    shape_counts: BTreeMap<usize, usize>,
    shape_types: BTreeMap<u32, usize>,
    shape_base_versions: BTreeMap<u16, usize>,
    nonfinite_raw_shape_floats: usize,
    nonfinite_samples: Vec<NonfiniteSample>,
    layouts: BTreeMap<String, Layout>,
}
fn inspect(
    o: &PropertyObject,
    strings: &[String],
    sample: &str,
    report: &mut Report,
) -> Result<(), String> {
    let b = o.body.as_ref().ok_or("empty collision object")?;
    let ClassData::Raw(raw) = &b.data else {
        return Err("non-raw collision data".into());
    };
    let header = vec![
        o.version,
        b.unknown1,
        b.unknown2.into(),
        b.unknown3,
        b.unknown4.into(),
        b.class_version,
        b.unknown5,
        b.props.version,
    ];
    let fields: Vec<_> = b
        .props
        .list
        .iter()
        .map(|p| {
            (
                strings[p.name.0 as usize].clone(),
                strings[p.ty.0 as usize].clone(),
                p.version,
            )
        })
        .collect();
    let label = format!(
        "{}: {:?}: {:?}",
        o.class(strings),
        header,
        fields.iter().map(|f| &f.0).collect::<Vec<_>>()
    );
    let l = report.layouts.entry(label).or_insert_with(|| Layout {
        header,
        fields,
        sample: sample.into(),
        ..Layout::default()
    });
    l.count += 1;
    *l.raw_lengths.entry(raw.len()).or_default() += 1;
    *l.raw_versions
        .entry(Reader::new(raw).u16().map_err(|e| e.to_string())?)
        .or_default() += 1;
    for p in &b.props.list {
        let mut strings_after = strings.to_vec();
        let typed = p.typed(strings).map_err(|e| e.to_string())?;
        let mut copy = p.clone();
        copy.set_typed(&mut strings_after, &typed, None)
            .map_err(|e| e.to_string())?;
        assert_eq!(copy.value, p.value);
        assert_eq!(strings_after, strings);
        report.typed_noops += 1;
    }
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args()
        .nth(1)
        .ok_or("physics_collider_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let mut report = Report {
        files: docs.len(),
        ..Report::default()
    };
    for (path, d) in &docs {
        for at in d
            .owners()
            .filter(|&at| d.classes(at).iter().any(|c| c == CLASS))
        {
            let object = d.object(at, CLASS);
            let checked = collider::check_collider_schema(&object, d.strings())?;
            let sample = format!("{path}#{at}");
            inspect(&object, d.strings(), &sample, &mut report)?;
            *report.owners.entry(d.kind().into()).or_default() += 1;
            let ClassData::Raw(raw) = &object.body.as_ref().unwrap().data else {
                unreachable!()
            };
            let mut r = Reader::new(raw);
            assert_eq!(r.u16()?, 63);
            let count = r.u32()? as usize;
            assert_eq!(checked.shapes.len(), count);
            assert!(count <= r.remaining() / 3);
            *report.shape_counts.entry(count).or_default() += 1;
            for index in 0..count {
                let shape = PropertyObject::read(&mut r, d.strings())?;
                assert_eq!(shape.class(d.strings()), "eCCollisionShape");
                inspect(
                    &shape,
                    d.strings(),
                    &format!("{sample}/shape{index}"),
                    &mut report,
                )?;
                let kind = risen_formats::bounds::enum_value(&shape, d.strings(), "ShapeType")
                    .ok_or("no ShapeType")?;
                *report.shape_types.entry(kind).or_default() += 1;
                let checked = &checked.shapes[index];
                assert_eq!(checked.kind, kind);
                if !checked.nonfinite.is_empty() {
                    report.nonfinite_samples.push(NonfiniteSample {
                        source: format!("{sample}/shape{index}"),
                        components: checked
                            .nonfinite
                            .iter()
                            .map(|c| (c.region.into(), c.offset, format!("{:08x}", c.bits)))
                            .collect(),
                    });
                }
                let ClassData::Raw(raw) = &shape.body.as_ref().unwrap().data else {
                    unreachable!()
                };
                let payload_end = match kind {
                    1 | 6 => 6,
                    3 => 62,
                    4 => 58,
                    5 => 18,
                    _ => return Err("unreviewed shape type".into()),
                };
                assert_eq!(raw.len(), payload_end + 38);
                let base_version =
                    u16::from_le_bytes(raw[payload_end..payload_end + 2].try_into().unwrap());
                *report.shape_base_versions.entry(base_version).or_default() += 1;
                for value in raw[payload_end + 2..].as_chunks::<4>().0.iter().chain(
                    raw[2..if matches!(kind, 1 | 6) {
                        2
                    } else {
                        payload_end
                    }]
                        .as_chunks::<4>()
                        .0
                        .iter(),
                ) {
                    report.nonfinite_raw_shape_floats +=
                        usize::from(!f32::from_le_bytes(*value).is_finite());
                }
                report.shapes += 1;
            }
            assert_eq!(r.remaining(), 0);
        }
    }
    assert_eq!(
        report
            .nonfinite_samples
            .iter()
            .map(|sample| sample.components.len())
            .sum::<usize>(),
        report.nonfinite_raw_shape_floats
    );
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
