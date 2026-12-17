//! Strict authored navigation callback census; no XNAV graph or edit authorization.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{archive::StrRef, bounds::{self, navigation}, props::{ClassData, ObjectBody, Properties, Property, PropertyObject}, value::Value, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Serialize)]
struct Case { class: String, points: Vec<[f32; 3]>, radii: Vec<f32>, box_bits: [u32; 6] }
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: Counts,
    accepted: Counts,
    schema_frames: Counts,
    point_counts: Counts,
    stored_comparison: Counts,
    origin_only: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
    cases: Vec<Case>,
    scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn array(items: impl IntoIterator<Item = Vec<f32>>) -> Vec<u8> {
    let items: Vec<_> = items.into_iter().collect();
    let mut b = vec![1]; b.extend((items.len() as u32).to_le_bytes());
    for item in items { b.extend(item.into_iter().flat_map(f32::to_le_bytes)); } b
}
fn probe(class: &str, points: Vec<[f32; 3]>, radii: Vec<f32>) -> Result<Case, String> {
    let cat: serde_json::Value = serde_json::from_str(include_str!("../data/navigation-schemas-rev2045.json")).unwrap();
    let c = &cat["classes"][class]; let schema = c["schemas"].as_array().unwrap().last().unwrap();
    let mut strings = vec![class.to_owned()];
    let mut fields = Vec::new();
    for f in schema["fields"].as_array().unwrap() {
        let name = f[0].as_str().unwrap(); let ty = f[1].as_str().unwrap();
        let value = match (name, ty) {
            ("Point", _) => array(points.iter().map(|p| p.to_vec())),
            ("OffsetPose", _) => array(points.iter().map(|p| [p.to_vec(), vec![0.,0.,0.,1.]].concat())),
            ("Radius", "bTValArray<float>") | ("PointRadius", _) => array(radii.iter().map(|r| vec![*r])),
            (_, "float") => 1000f32.to_le_bytes().to_vec(),
            (_, "bCVector") => vec![0; 12], (_, "bool") => vec![1], (_, "eCEntityProxy") => vec![1,0,0],
            (_, ty) if ty.starts_with("bTPropertyContainer<") => [vec![201,0], vec![0;4]].concat(),
            _ => vec![1,0,0,0,0],
        };
        let at = strings.len() as u16; strings.extend([name.to_owned(), ty.to_owned()]);
        fields.push(Property { name: StrRef(at), ty: StrRef(at+1), version: 30, value });
    }
    let mut raw = (schema["wire_version"].as_u64().unwrap() as u16).to_le_bytes().to_vec();
    if c["raw_len"] == 10 { raw.extend([0xff,0x80,1,2,3,4,5,6]); }
    let o = PropertyObject { version: 1, body: Some(ObjectBody { unknown1: 1, unknown2: 1, class: StrRef(0),
        unknown3: 1, unknown4: 0, class_version: 1, unknown5: 201,
        props: Properties { version: 201, list: fields }, data: ClassData::Raw(raw) }) };
    let b = navigation::local_boundary(&o, &strings)?;
    Ok(Case { class: class.into(), points, radii, box_bits: b.map(f32::to_bits) })
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("navigation_boundary_survey GAME")?;
    let vfs = GameVfs::open(&game)?; let docs = census::documents(&vfs)?;
    eprintln!("Navigation boundaries: {} exact mounted documents", docs.len());
    let mut r = Report { files: docs.len(), scope: "Read-only native boundary callbacks on strict authored navigation frames, preserving raw dates and unused values. Stored owner comparisons do not repair aggregates or prove polygon/path legality, XNAV load correspondence, runtime traversal or structural edit eligibility.".into(), ..Report::default() };
    for (path, doc) in &docs {
        for at in doc.owners() {
            let (objects, strings) = match doc {
                Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings()),
                Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(), t.strings()),
            };
            for o in objects {
                let class = o.class(strings); if !navigation::CLASSES.contains(&class) { continue; }
                let location = format!("{path}#{at}/{class}");
                add(&mut r.owners, format!("{class}/{}", if doc.is_layer() { "layer" } else { "template" }));
                let b = o.body.as_ref().unwrap();
                let ClassData::Raw(raw) = &b.data else { return Err("navigation raw payload".into()); };
                add(&mut r.schema_frames, format!("{class}/outer{}/wire{}", b.class_version, u16::from_le_bytes(raw[..2].try_into()?)));
                match navigation::local_boundary(o, strings) {
                    Ok(box_) => {
                        add(&mut r.accepted, class);
                        let name = if class == "gCNavOffset_PS" { "OffsetPose" } else { "Point" };
                        let Value::Array(points) = b.props.typed(strings, name)? else { return Err("point array".into()); };
                        add(&mut r.point_counts, format!("{class}/{}", points.len()));
                        if box_ == [0.;6] { add(&mut r.origin_only, class); }
                        let aggregate = bounds::object_bounds(&[o], strings, |_, _| panic!("navigation callback has no resource"))?;
                        assert!(!aggregate.approximate && aggregate.local_box.map(f32::to_bits) == box_.map(f32::to_bits));
                        if let Document::Layer(l) = doc {
                            let stored = l.entities()[at].local_box;
                            add(&mut r.stored_comparison, format!("{class}/{}", if stored.map(f32::to_bits) == box_.map(f32::to_bits) {
                                "same_bits" } else { "different_other_sources_or_authored_state" }));
                        }
                    }
                    Err(error) => { let key = format!("{class}/{error}"); add(&mut r.errors, &key); r.samples.entry(key).or_insert(location); }
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    for (class, points, radii) in [
        ("gCNavOffset_PS", vec![], vec![]),
        ("gCNavOffset_PS", vec![[10.,20.,30.],[-2.,-3.,-4.]], vec![]),
        ("gCNavOffset_PS", vec![[-0.;3]], vec![]),
        ("gCNavZone_PS", vec![[10.,20.,30.]], vec![]),
        ("gCNegZone_PS", vec![[10.,20.,30.],[-10.,-20.,-30.]], vec![]),
        ("gCNavZone_PS", vec![[0.;3]], vec![]),
        ("gCNavPath_PS", vec![[10.,20.,30.]], vec![2.]),
        ("gCPrefPath_PS", vec![[-10.,-20.,-30.],[10.,20.,30.]], vec![3.,2.]),
        ("gCNavPath_PS", vec![[0.;3]], vec![0.]),
        ("gCNavPath_PS", vec![[-0.;3]], vec![0.]),
        ("gCNavPath_PS", vec![[1e17;3]], vec![1e16]),
        ("gCNavZone_PS", vec![[10.,20.,30.],[10.,20.,30.]], vec![]),
    ] { r.cases.push(probe(class, points, radii)?); }
    println!("{}", serde_json::to_string_pretty(&r)?); Ok(())
}
