//! Read-only Particle and tree boundary dependencies; no runtime/edit authorization.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds::{self, tree}, lrent::Creator, props::ClassData, strs::StrWalk, value::Value, vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize, owners: Counts, schemas: Counts, payloads: Counts,
    particles_instanced: Counts, resources: Counts, samples: BTreeMap<String, String>,
    resource_headers: BTreeMap<String, String>, scope: String,
    tree_cache_entries: usize, tree_resources: usize, matching_cache_headers: usize,
    tree_headers: BTreeMap<String, [u32; 6]>, tree_stored_comparison: Counts,
    typed_noops: Counts, layouts_accepted: Counts, layouts_refused: Counts, partial_diagnostics: Counts,
    instanced_particle_owners: Vec<InstancedParticleOwner>,
}
#[derive(Serialize)]
struct InstancedParticleOwner {
    path: String,
    index: usize,
    name: String,
    id: String,
    authored_creator: Option<String>,
}
fn add(c: &mut Counts, key: impl Into<String>) { *c.entry(key.into()).or_default() += 1; }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("runtime_boundary_survey GAME")?;
    let vfs = GameVfs::open(game)?; let docs = census::documents(&vfs)?;
    let mut r = Report { files: docs.len(), scope: "Read-only authored Particle/SpeedTree frames and resource observations. Live buffers/master instances and resource loaded state are not implied by this census.".into(), ..Report::default() };
    let cache_entry = vfs.find("data/compiled/speedtrees", "compiled_speedtrees.bin")?;
    let cache_bytes = vfs.read(cache_entry)?;
    let cache = tree::cache_boundaries(&cache_bytes)?; r.tree_cache_entries = cache.len();
    let mut trees = BTreeMap::new();
    for entry in vfs.files("data/compiled/speedtrees", "._xspt") {
        let bytes = vfs.read(entry)?; let b = tree::resource_boundary(&bytes)?;
        assert_eq!(risen_formats::resource::boundary(&bytes), Some(b));
        let file = entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        let stem = file.strip_suffix("._xspt").unwrap();
        assert_eq!(cache.get(stem).ok_or("missing tree cache key")?.map(f32::to_bits), b.map(f32::to_bits), "{file}");
        let snapshot = tree::TreeResourceSnapshot { state: 1, boundary: b };
        assert_eq!(tree::preview_cached_boundary(Some(snapshot))?.map(|box_| box_.map(f32::to_bits)), Some(b.map(f32::to_bits)), "{file}");
        r.tree_resources += 1; r.matching_cache_headers += 1;
        r.tree_headers.insert(file.clone(), b.map(f32::to_bits));
        assert!(trees.insert(file, (b, entry.path.clone())).is_none());
        assert_eq!(vfs.read(entry)?, bytes, "tree source changed");
    }
    assert_eq!(r.tree_resources, cache.len());
    for (path, doc) in &docs {
        for at in doc.owners() {
            let (objects, strings) = match doc {
                Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(), l.strings()),
                Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(), t.strings()),
            };
            for o in objects {
                let class = o.class(strings);
                if !["eCParticle_PS", "eCSpeedTree_PS", "eCSpeedTreeBBMesh_PS"].contains(&class) { continue; }
                add(&mut r.owners, format!("{class}/{}", doc.kind()));
                let body = o.body.as_ref().unwrap(); let ClassData::Raw(raw) = &body.data else { return Err("raw data required".into()); };
                let key = format!("{class}/outer{}/wire{}", body.class_version, u16::from_le_bytes(raw[..2].try_into()?));
                add(&mut r.schemas, format!("{key}/{}", body.props.list.iter().map(|p| format!("{}:{}", strings[p.name.0 as usize], strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                add(&mut r.payloads, format!("{key}/len{}", raw.len()));
                r.samples.entry(key.clone()).or_insert(format!("{path}#{at}"));
                if class != "eCSpeedTreeBBMesh_PS" {
                    let mut copy=o.clone(); let before=format!("{copy:?}");
                    let mut noop=|_: &mut risen_formats::archive::StrRef| {};
                    let mut walk=StrWalk::new(strings,&mut noop); walk.object(&mut copy);
                    if walk.unknown.is_empty() {add(&mut r.layouts_accepted,class);}
                    else {add(&mut r.layouts_refused,format!("{key}/{:?}",walk.unknown));}
                    assert_eq!(format!("{copy:?}"),before);
                }
                for p in &body.props.list {
                    let value=p.typed(strings)?; let mut copy=p.clone(); let mut pool=strings.to_vec();
                    copy.set_typed(&mut pool,&value,None)?;
                    assert_eq!(copy.value,p.value); assert_eq!(pool,strings);add(&mut r.typed_noops,class);
                }
                if class == "eCParticle_PS" {
                    let value = body.props.typed(strings, "Instanced")?;
                    add(&mut r.particles_instanced, format!("{key}/{value:?}"));
                    if value == Value::Bool(true) {
                        let (name, id, creator) = match doc {
                            Document::Layer(layer) => {
                                let owner = &layer.entities()[at];
                                let creator = match &owner.creator {
                                    Creator::Proxy(proxy) => proxy.id,
                                    Creator::Old { id, .. } => *id,
                                };
                                (strings[usize::from(owner.name.0)].as_str(), owner.id, creator)
                            }
                            Document::Template(template) => {
                                let owner = &template.entities[at];
                                (template.name(owner), owner.id, None)
                            }
                        };
                        r.instanced_particle_owners.push(InstancedParticleOwner {
                            path: path.clone(),
                            index: at,
                            name: name.to_owned(),
                            id: id.text(),
                            authored_creator: creator.map(|id| id.text()),
                        });
                    }
                    if body.class_version == 2 {
                        r.resource_headers.insert("legacy_particle_raw".into(), raw.iter().map(|b| format!("{b:02x}")).collect());
                    }
                    let b=bounds::object_bounds(&[o],strings,|_,_| panic!("particle callback cannot use a resource header"))?;
                    assert!(b.approximate);add(&mut r.partial_diagnostics,class);
                }
                if class == "eCSpeedTree_PS" {
                    let file = risen_formats::bounds::string_value(o, strings, "ResourceFilePath").ok_or("tree path")?;
                    add(&mut r.resources, file);
                    let compiled=tree::resource_name(o,strings)?;
                    let (header,_)=trees.get(&compiled.to_ascii_lowercase()).ok_or("tree resource missing")?;
                    let b=bounds::object_bounds(&[o],strings,|scope,name| {
                        assert_eq!(scope,"data/compiled/speedtrees");
                        Ok(trees.get(&name.to_ascii_lowercase()).cloned())
                    })?;
                    assert!(b.approximate);assert_eq!(b.local_box.map(f32::to_bits),header.map(f32::to_bits));
                    add(&mut r.partial_diagnostics,class);
                    if let Document::Layer(l)=doc {
                        add(&mut r.tree_stored_comparison, if l.entities()[at].local_box.map(f32::to_bits)==header.map(f32::to_bits) {
                            "same_bits"}else{"different_other_sources_or_authored_state"});
                    }
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    assert_eq!(vfs.read(cache_entry)?,cache_bytes,"tree cache changed");
    println!("{}", serde_json::to_string_pretty(&r)?); Ok(())
}
