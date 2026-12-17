//! Read-only Mover/LightStreaks/Vegetation callback dependencies.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bin_io::Reader,bounds::{self,special},props::{ClassData,PropertyObject},vfs::GameVfs};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write;
type Counts=BTreeMap<String,usize>;
#[derive(Default,Serialize)]
struct Report{files:usize,owners:Counts,schemas:Counts,payloads:Counts,nested:Counts,samples:BTreeMap<String,String>,scope:String,
    cached:Counts,cache_errors:Counts,stored_comparison:Counts,typed_noops:Counts,nested_typed_noops:usize,
    mover_profile_count:usize,mover_animation_count:usize,partial:Counts,cases:Vec<Case>,streak_mesh_comparison:Counts,
    #[serde(skip_serializing_if = "Option::is_none")]
    vegetation_load:Option<VegetationLoad>,
    #[serde(skip_serializing_if = "Option::is_none")]
    light_streaks:Option<LightStreaks>}
#[derive(Default,Serialize)]
struct VegetationLoad {
    dimensions: Counts,
    versions: BTreeMap<u16, usize>,
    rebuilds_grid: usize,
    matching_owner_boxes: usize,
}
#[derive(Serialize)]
struct LightStreaks {
    owner: String,
    mesh: String,
    wire_hex: String,
    polygon_count: u32,
    cached_bits: [u32; 6],
    polygon_bits: [u32; 6],
    widened_polygon_bits: [u32; 6],
    mesh_bits: [u32; 6],
    length_bits: [u32; 2],
    rebuilt_bits: [[u32; 6]; 2],
}
#[derive(Serialize)]
struct Case{mesh_bits:[u32;6],length_bits:u32,widened_bits:Option<[u32;6]>}
fn add(c:&mut Counts,key:impl Into<String>){*c.entry(key.into()).or_default()+=1;}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args = std::env::args().skip(1);
    let game = args.next().ok_or("special_boundary_survey GAME [--vegetation-load|--light-streaks]")?;
    let mode = args.next();
    if !matches!(mode.as_deref(), None | Some("--vegetation-load" | "--light-streaks")) || args.next().is_some() {
        return Err("unknown special_boundary_survey argument".into());
    }
    let vegetation_load = (mode.as_deref() == Some("--vegetation-load")).then(VegetationLoad::default);
    let light_streaks = mode.as_deref() == Some("--light-streaks");
    let vfs=GameVfs::open(game)?;let docs=census::documents(&vfs)?;
    let mut r=Report{files:docs.len(),vegetation_load,scope:"Read-only callback/frame observations. No runtime application mode or cached-box rebuild inferred.".into(),..Report::default()};
    for(path,doc)in &docs{
        for at in doc.owners(){
            let(objects,strings)=match doc{
                Document::Layer(l)=>(l.entities()[at].property_sets.iter().map(|s|&s.object).collect::<Vec<_>>(),l.strings()),
                Document::Template(t)=>(t.entities[at].sets.iter().map(|s|&s.object).collect(),t.strings()),
            };
            for o in objects{
                let class=o.class(strings);if !["eCMover_PS","eCLightStreaks_PS","eCVegetation_PS"].contains(&class){continue;}
                add(&mut r.owners,format!("{class}/{}",doc.kind()));let b=o.body.as_ref().unwrap();
                let ClassData::Raw(raw)=&b.data else{return Err("raw expected".into());};
                let key=format!("{class}/outer{}/wire{}",b.class_version,u16::from_le_bytes(raw[..2].try_into()?));
                add(&mut r.schemas,format!("{key}/{}",b.props.list.iter().map(|p|format!("{}:{}",strings[p.name.0 as usize],strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                add(&mut r.payloads,format!("{key}/len{}",raw.len()));r.samples.entry(key).or_insert(format!("{path}#{at}"));
                for p in &b.props.list{
                    let value=p.typed(strings)?;let mut copy=p.clone();let mut pool=strings.to_vec();
                    copy.set_typed(&mut pool,&value,None)?;assert_eq!(copy.value,p.value);assert_eq!(pool,strings);add(&mut r.typed_noops,class);
                }
                if class=="eCMover_PS"{
                    let classes=special::mover_animation_classes(o,strings)?;r.mover_profile_count+=1;r.mover_animation_count+=classes.len();
                    let mut reader=Reader::new(raw);reader.u16()?;let count=reader.u32()?;
                    for _ in 0..count{let a=PropertyObject::read(&mut reader,strings)?;let body=a.body.as_ref().unwrap();
                        add(&mut r.nested,format!("{}/{}",a.class(strings),body.props.list.iter().map(|p|format!("{}:{}",strings[p.name.0 as usize],strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                        for p in &body.props.list{let value=p.typed(strings)?;let mut copy=p.clone();let mut pool=strings.to_vec();
                            copy.set_typed(&mut pool,&value,None)?;assert_eq!(copy.value,p.value);assert_eq!(pool,strings);r.nested_typed_noops+=1;}}
                }else{
                    match special::cached_boundary(o,strings){
                        Ok(box_)=>{
                            add(&mut r.cached,class);
                            if let Document::Layer(l)=doc{add(&mut r.stored_comparison,format!("{class}/{}",if l.entities()[at].local_box.map(f32::to_bits)==box_.map(f32::to_bits){"same_bits"}else{"different_preserved"}));}
                            if class=="eCLightStreaks_PS"{
                                let file=bounds::string_value(o,strings,"Mesh").ok_or("streak mesh name")?;
                                let name=bounds::mesh_lod::compiled_mesh_name(file);let entry=vfs.find("data/common/meshes",&name)?;
                                let bytes=vfs.read(entry)?;let mesh=risen_formats::resource::boundary(&bytes).ok_or("streak mesh Boundary")?;
                                let [length]=bounds::floats::<1>(o,strings,"MaxLenght").ok_or("MaxLenght")?;
                                let rebuilt=special::streak_mesh_boundary(mesh,length)?;
                                add(&mut r.streak_mesh_comparison,if rebuilt.map(f32::to_bits)==box_.map(f32::to_bits){"same_bits"}else{"different_preserved"});
                                if light_streaks {
                                    let mesh_boundary = risen_formats::resource::static_mesh_boundary(&bytes)?;
                                    assert_eq!(mesh_boundary.map(f32::to_bits), mesh.map(f32::to_bits));
                                    let fixture = light_streaks_fixture(o, strings, raw, mesh_boundary, length,
                                        box_, (format!("{path}#{at}"), name))?;
                                    assert!(r.light_streaks.replace(fixture).is_none(), "more than one LightStreaks fixture");
                                }
                                assert_eq!(vfs.read(entry)?,bytes);
                            }
                        }
                        Err(e)=>{let key=format!("{class}/{e}");add(&mut r.cache_errors,&key);r.samples.entry(key).or_insert(format!("{path}#{at}"));}
                    }
                }
                let got=bounds::object_bounds(&[o],strings,|_,_|panic!("special callback does not read a resource"))?;
                assert!(got.approximate);add(&mut r.partial,class);
                if let Ok(box_)=special::cached_boundary(o,strings){assert_eq!(got.local_box.map(f32::to_bits),box_.map(f32::to_bits));}
                if class == "eCVegetation_PS" && let Some(load) = &mut r.vegetation_load {
                    let preview = special::preview_vegetation_load(o, strings)?;
                    *load.versions.entry(preview.grid_version).or_default() += 1;
                    add(&mut load.dimensions, format!("{} -> {}", preview.stored_node_dimension, preview.authored_node_dimension));
                    load.rebuilds_grid += usize::from(preview.rebuilds_grid);
                    if let Document::Layer(layer) = doc {
                        let owner_box = layer.entities()[at].local_box;
                        load.matching_owner_boxes += usize::from(preview.boundary.map(f32::to_bits) == owner_box.map(f32::to_bits));
                    }
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common",path)?)?,doc.bytes(),"source changed: {path}");
    }
    assert!(!light_streaks || r.light_streaks.is_some(), "missing LightStreaks fixture");
    for(mesh,length)in [([-1.,-2.,-3.,4.,5.,6.],2.),([0.;6],0.),([-0.;6],0.),
        ([10.,20.,30.,40.,50.,60.],200.),([f32::MAX;6],f32::MAX),([-1e17;3].into_iter().chain([1e17;3]).collect::<Vec<_>>().try_into().unwrap(),1e16)]{
        r.cases.push(Case{mesh_bits:mesh.map(f32::to_bits),length_bits:length.to_bits(),widened_bits:special::streak_mesh_boundary(mesh,length).ok().map(|b|b.map(f32::to_bits))});
    }
    println!("{}",serde_json::to_string_pretty(&r)?);Ok(())
}

fn light_streaks_fixture(
    object: &PropertyObject,
    strings: &[String],
    wire: &[u8],
    mesh: [f32; 6],
    length: f32,
    cached: [f32; 6],
    (owner, mesh_name): (String, String),
) -> Result<LightStreaks, Box<dyn std::error::Error>> {
    use special::{StreakBoundaryAction as Action, StreakMeshOutcome as Mesh};
    let lengths = [length, 37.];
    let polygon = special::streak_polygon_boundary(object, strings)?.ok_or("empty LightStreaks polygon list")?;
    let widened_polygon = special::streak_mesh_boundary(polygon, length)?;
    let mut changed = object.clone();
    changed.body.as_mut().unwrap().props.list[1].value = lengths[1].to_le_bytes().to_vec();
    let mut rebuilt_bits = [[0; 6]; 2];
    for (bits, source) in rebuilt_bits.iter_mut().zip([object, &changed]) {
        let hold = special::preview_streak_property_change(source, strings, "MaxLenght", false, None)?;
        assert_eq!(hold.boundary.map(f32::to_bits), cached.map(f32::to_bits));
        assert_eq!(hold.action, Action::DiscardRenderBuffers);
        let rebuild = special::preview_streak_property_change(source, strings, "Mesh", false,
            Some(Mesh::Rebuilt { resource_boundary: mesh }))?;
        assert_eq!(rebuild.action, Action::RebuildFromMesh);
        *bits = rebuild.boundary.map(f32::to_bits);
    }
    let mut wire_hex = String::with_capacity(wire.len() * 2);
    for byte in wire {
        write!(wire_hex, "{byte:02x}")?;
    }
    Ok(LightStreaks {
        owner,
        mesh: mesh_name,
        wire_hex,
        polygon_count: u32::from_le_bytes(wire[2..6].try_into()?),
        cached_bits: cached.map(f32::to_bits),
        polygon_bits: polygon.map(f32::to_bits),
        widened_polygon_bits: widened_polygon.map(f32::to_bits),
        mesh_bits: mesh.map(f32::to_bits),
        length_bits: lengths.map(f32::to_bits),
        rebuilt_bits,
    })
}
