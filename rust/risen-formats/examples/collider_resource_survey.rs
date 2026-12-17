//! Separate collision inline/catalogue/indexed/cooked observations; no native loading.
#[path = "census/mod.rs"]
mod census;
use risen_formats::{bounds::{valid_box, collider::resource::{self,Header}}, collision,
    property_sets::collider, resource::compiled_name, vfs::GameVfs, xcom::CollisionMesh};
use serde::Serialize;
use std::collections::BTreeMap;
type Counts = BTreeMap<String,usize>;
#[derive(Default, Serialize)]
struct Report {
    files:usize, resources:usize, catalogue_entries:usize, shapes:usize, mesh_requests:usize,
    headers:Counts, catalogue_comparison:Counts, indexed_vs_cooked:Counts,
    requests:Counts, request_indexed_validity:Counts,
    observations:BTreeMap<String,serde_json::Value>,
    catalogue_keys:Vec<String>,
    scope:String,
}
fn add(c:&mut Counts,k:impl Into<String>){*c.entry(k.into()).or_default()+=1;}
fn bits(h:&Header)->serde_json::Value {
    serde_json::json!([h.is_convex,h.boundary.map(f32::to_bits),h.sub_boundaries.iter().map(|b|b.map(f32::to_bits)).collect::<Vec<_>>()])
}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let game=std::env::args().nth(1).ok_or("collider_resource_survey GAME")?;
    let vfs=GameVfs::open(game)?;
    let docs=census::documents(&vfs)?;
    let catalogue=vfs.find("data/common/physics","compiled_collision_meshes.bin")?;
    let catalogue_bytes=vfs.read(catalogue)?;
    let cache=resource::cached_headers(&catalogue_bytes)?;
    let mut report=Report{files:docs.len(),catalogue_entries:cache.len(),scope:"Read-only strict CM00 inline/catalogue frames, raw aggregate/indexed boxes and decoded cooked geometry retained separately. Indexed absence means native output retention, not cooked or aggregate fallback. Native prefetch/load/cooking/shape state is not inferred from successful reads or equal headers; no source repair or structural/save policy change.".into(),..Report::default()};
    report.catalogue_keys = cache.keys().cloned().collect();
    eprintln!("CM00 catalogue key samples: {:?}", report.catalogue_keys.iter().take(3).collect::<Vec<_>>());
    let mut resources=BTreeMap::new();
    for entry in vfs.files("data/common/physics","._xcom") {
        let bytes=vfs.read(entry)?;
        let header=resource::inline_header(&bytes)?;
        let cooked=CollisionMesh::read(&bytes)?;
        let name=entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        // CM00 catalogue keys are extensionless in this mounted snapshot. Keep
        // that observed comparison key visible; do not claim native resolution.
        let catalogue_key=name.strip_suffix("._xcom").ok_or("collision resource without compiled suffix")?;
        let cached=cache.get(catalogue_key);
        add(&mut report.catalogue_comparison,match cached {Some(c) if bits(c)==bits(&header)=>"same_bits",Some(_)=>"different",None=>"absent"});
        add(&mut report.headers,format!("aggregate/{}",if valid_box(header.boundary){"valid"}else{"invalid_or_nonfinite"}));
        add(&mut report.headers,format!("sub_count/{}",header.sub_boundaries.len()));
        add(&mut report.headers,format!("IsConvex/{}",header.is_convex));
        let mut meshes=Vec::new();
        for mesh in &cooked.meshes {
            let indexed=u16::try_from(mesh.index).ok().and_then(|i|header.indexed_boundary(i));
            add(&mut report.indexed_vs_cooked,match indexed {
                None=>"absent",Some(b) if !valid_box(b)=>"invalid_or_nonfinite",
                Some(b) if b.map(f32::to_bits)==mesh.bounds.map(f32::to_bits)=>"same_bits",Some(_)=>"different",
            });
            meshes.push(serde_json::json!({"kind":format!("{:?}",mesh.kind),"index":mesh.index,
                "indexed_bits":indexed.map(|b|b.map(f32::to_bits)),"cooked_bits":mesh.bounds.map(f32::to_bits)}));
        }
        report.observations.insert(entry.path.clone(),serde_json::json!({"catalogue_key":catalogue_key,"inline":bits(&header),"catalogue":cached.map(bits),"meshes":meshes}));
        resources.insert(entry.path.to_ascii_lowercase(),(header,cooked,bytes));report.resources+=1;
    }
    let mut resolved_requests = BTreeMap::<String, Result<String,String>>::new();
    let mut basenames = BTreeMap::<String,Vec<String>>::new();
    for entry in vfs.files("data/common/physics", "") {
        basenames.entry(entry.path.rsplit('/').next().unwrap().to_ascii_lowercase())
            .or_default().push(entry.path.clone());
    }
    for (path,d) in &docs {
        for at in d.owners() {
            if !d.classes(at).iter().any(|c|c==collider::CLASS){continue;}
            let o=d.object(at,collider::CLASS);collider::check_collider_schema(&o,d.strings())?;
            for shape in collision::shapes(&o,d.strings())? {
                report.shapes+=1;
                let Some(name)=shape.mesh else{continue;};report.mesh_requests+=1;
                let request=compiled_name(&name,"_xcom");
                // Keep exact requested spelling and cache immutable VFS lookup outcomes.
                let resolved = resolved_requests.entry(request.clone()).or_insert_with(|| {
                    let spec = match basenames.get(&request.to_ascii_lowercase()).map(Vec::as_slice) {
                        Some([path]) => path.as_str(), _ => request.as_str(),
                    };
                    vfs.find("data/common/physics",spec).map(|entry|entry.path.clone()).map_err(|e|e.to_string())
                });
                match resolved {
                    Err(e)=>add(&mut report.requests,format!("unresolved/{e}")),
                    Ok(path)=>{
                        let (header,cooked,_)=resources.get(&path.to_ascii_lowercase()).ok_or("resolved collision resource outside census")?;
                        let index=shape.resource_index.ok_or("missing collision resource index")?;
                        let kind=if shape.kind==1{risen_formats::xcom::Kind::Triangle}else{risen_formats::xcom::Kind::Convex};
                        add(&mut report.requests,if cooked.get(kind,usize::from(index)).is_some(){"resolved_cooked_kind_index"}else{"missing_cooked_kind_index"});
                        add(&mut report.request_indexed_validity,match header.indexed_boundary(index){None=>"absent",Some(b)if valid_box(b)=>"valid",Some(_)=>"invalid_or_nonfinite"});
                    }
                }
            }
        }
        let entry=vfs.find("data/common",path)?;assert_eq!(vfs.read(entry)?,d.bytes(),"source changed: {path}");
    }
    for entry in vfs.files("data/common/physics","._xcom"){
        assert_eq!(vfs.read(entry)?,resources[&entry.path.to_ascii_lowercase()].2,"resource changed: {}",entry.path);
    }
    assert_eq!(vfs.read(catalogue)?,catalogue_bytes,"catalogue changed");
    eprintln!("Collider resources: {} exact documents; {} unchanged resources",report.files,report.resources);
    println!("{}",serde_json::to_string_pretty(&report)?);Ok(())
}
