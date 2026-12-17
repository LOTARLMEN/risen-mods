//! Weather callback model and explicitly approximate stored portal/occluder boxes.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{archive::StrRef, bounds::{self, spatial}, props::{ClassData, ObjectBody, Properties, Property, PropertyObject}, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Serialize)]
struct Case { shape: u32, dimension_bits: [u32; 3], box_bits: Option<[u32; 6]> }
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: Counts,
    layouts: Counts,
    weather: Counts,
    shape_payload_versions: Counts,
    cached: Counts,
    stored_comparison: Counts,
    mesh_names: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
    cases: Vec<Case>,
    scope: String,
}
fn add(counts: &mut Counts, key: impl Into<String>) { *counts.entry(key.into()).or_default() += 1; }
fn probe(shape: u32, dimensions: [f32; 3]) -> Case {
    let strings: Vec<String> = [spatial::WEATHER, "Shape", "bTPropertyContainer<enum eEWeatherZoneShape>",
        "OuterRadius", "float", "OuterExtends", "bCVector"].map(str::to_owned).to_vec();
    let fields = [(1, 2, [vec![201, 0], shape.to_le_bytes().to_vec()].concat()),
        (3, 4, dimensions[0].to_le_bytes().to_vec()),
        (5, 6, dimensions.into_iter().flat_map(f32::to_le_bytes).collect())];
    let o = PropertyObject { version: 1, body: Some(ObjectBody { unknown1: 1, unknown2: 1,
        class: StrRef(0), unknown3: 1, unknown4: 0, class_version: 1, unknown5: 201,
        props: Properties { version: 201, list: fields.into_iter().map(|(n, t, value)| Property {
            name: StrRef(n), ty: StrRef(t), version: 30, value }).collect() }, data: ClassData::Raw(vec![1, 0]) }) };
    Case { shape, dimension_bits: dimensions.map(f32::to_bits),
        box_bits: spatial::weather_boundary(&o, &strings).ok().map(|b| b.map(f32::to_bits)) }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("spatial_boundary_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    eprintln!("Spatial boundaries: {} exact mounted documents", docs.len());
    let mut r = Report { files: docs.len(), scope: "Read-only weather callback on canonical consumed fields. Portal/occluder boxes are stored-cache diagnostics only: mesh/world-matrix rebuilding is unproven and aggregate inspection must remain approximate. Original document bytes and unrelated arrays/BSP/proxies are retained; no structural profile, native Engine execution, runtime or save compatibility claim.".into(), ..Report::default() };
    for (path, doc) in &docs {
        for at in doc.owners() {
            let (objects, strings) = match doc {
                Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings()),
                Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(), t.strings()),
            };
            for o in objects {
                let class = o.class(strings);
                if ![spatial::WEATHER, spatial::OCCLUDER, spatial::ROOM].contains(&class) { continue; }
                let location = format!("{path}#{at}/{class}");
                add(&mut r.owners, format!("{class}/{}", if doc.is_layer() { "layer" } else { "template" }));
                let b = o.body.as_ref().unwrap();
                add(&mut r.layouts, format!("{class}/outer{}/{}", b.class_version,
                    b.props.list.iter().map(|p| format!("{}:{}", strings[p.name.0 as usize], strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                let result = if class == spatial::WEATHER {
                    let shape = bounds::enum_value(o, strings, "Shape").ok_or("missing weather Shape")?;
                    let bytes = bounds::value(o, strings, "Shape").ok_or("missing Shape wire")?;
                    add(&mut r.shape_payload_versions, u16::from_le_bytes(bytes[..2].try_into()?).to_string());
                    let result = spatial::weather_boundary(o, strings);
                    if result.is_ok() { add(&mut r.weather, format!("shape{shape}/exact_authored")); }
                    result
                } else {
                    if let Some(name) = bounds::string_value(o, strings, "MeshFileName") {
                        add(&mut r.mesh_names, format!("{class}/{}", if name.is_empty() { "empty" } else { "nonempty" }));
                    } else { add(&mut r.mesh_names, format!("{class}/unreadable")); }
                    spatial::cached_boundary(o, strings).map(|cached| {
                        add(&mut r.cached, format!("{class}/v{}/approximate", cached.payload_version));
                        cached.local_box
                    })
                };
                match result {
                    Ok(box_) => if let Document::Layer(l) = doc {
                        let stored = l.entities()[at].local_box;
                        add(&mut r.stored_comparison, format!("{class}/{}", if stored.map(f32::to_bits) == box_.map(f32::to_bits) {
                            "same_bits" } else { "different_other_sources_or_authored_state" }));
                    },
                    Err(error) => {
                        let key = format!("{class}/{error}"); add(&mut r.errors, &key);
                        r.samples.entry(key).or_insert(location);
                    }
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    for (shape, d) in [(0, [5.; 3]), (1, [2., 3., 4.]), (2, [5.; 3]), (3, [2., 3., 4.]),
        (0, [0.; 3]), (1, [0.; 3]), (2, [0.; 3]), (3, [0.; 3]),
        (1, [2., -3., 4.]), (2, [f32::MAX; 3]), (3, [-0.; 3]), (3, [-2., 3., 4.])] {
        r.cases.push(probe(shape, d));
    }
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
