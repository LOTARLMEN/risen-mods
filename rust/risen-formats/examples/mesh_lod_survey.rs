//! Mounted LOD proof census plus sampled real-owner staged save/readback/restore.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{
    bounds::mesh_lod::{MeshLods, is_lod_name},
    document::Target,
    property_sets::{self as ps, Donor, Edit},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Chain {
    owners: usize,
    local_box: [f32; 6],
    sources: Vec<String>,
    primary: [f32; 6],
    expands_primary: bool,
}
#[derive(Default, Serialize)]
struct Report {
    files: usize,
    owners: usize,
    resource_eligible_owners: usize,
    chains: BTreeMap<String, Chain>,
    readonly: BTreeMap<String, usize>,
    staged_restores: BTreeMap<String, usize>,
    staged_policy_refusals: BTreeMap<String, usize>,
    staged_selection_excluded: usize,
    scope: String,
}
fn changed_donor(doc: &Document, at: usize, file: &str) -> Result<Donor, String> {
    let mut file=file.to_owned();
    // Keep the case-sensitive L01 suffix, while changing a real property value and
    // retaining the same case-insensitive native resource identity.
    let limit=file.len().saturating_sub(8);
    let Some(pos)=file.as_bytes().iter().take(limit).position(u8::is_ascii_alphabetic) else {
        return Err("no reviewed case-only donor name".into());
    };
    let old=file.as_bytes()[pos];
    file.replace_range(pos..pos+1,&char::from(if old.is_ascii_lowercase() { old.to_ascii_uppercase() } else { old.to_ascii_lowercase() }).to_string());
    let mut changed=doc.clone();
    let (strings,object)=match &mut changed {
        Document::Layer(l)=>{
            let e=&mut l.context_mut().unwrap().entities[at];
            let index=e.property_sets.iter().position(|s|s.object.class(doc.strings())=="eCMesh_PS").unwrap();
            // Split mutable access through the public archive/context fields in two steps.
            let value=(l.archive.strings.len() as u16).to_le_bytes().to_vec();
            l.archive.strings.push(file);
            let strings=doc.strings();
            let object=&mut l.context_mut().unwrap().entities[at].property_sets[index].object;
            (strings,(object,value))
        },
        Document::Template(t)=>{
            let value=(t.archive.strings.len() as u16).to_le_bytes().to_vec();
            t.archive.strings.push(file);
            let object=&mut t.entities[at].sets.iter_mut().find(|s|s.object.class(doc.strings())=="eCMesh_PS").unwrap().object;
            (doc.strings(),(object,value))
        },
    };
    let (object,value)=object;
    object.body.as_mut().unwrap().props.list.iter_mut().find(|p|strings[p.name.0 as usize]=="MeshFileName").unwrap().value=value;
    changed.donor(at,"eCMesh_PS")
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root=std::env::args().nth(1).ok_or("mesh_lod_survey GAME STAGE")?;
    let stage=std::path::absolute(std::env::args().nth(2).ok_or("stage directory required")?)?;
    let mut vfs=GameVfs::open(&root)?;
    let docs=census::documents(&vfs)?;
    eprintln!("LOD census: {} mounted documents loaded",docs.len());
    let mut r=Report { files:docs.len(),scope:"Native L01 boundary/header proof census. Cache/file agreement is required; unsupported sources are read-only. Case-only property replacements sample existing owner policies and staged transactions, not every possible edit or runtime rendering.".into(),..Report::default() };
    let mut proofs=BTreeMap::<String,MeshLods>::new();
    for (path,doc) in &docs {
        for at in doc.owners() {
            let classes=doc.classes(at);
            if !classes.iter().any(|c|c=="eCMesh_PS") {continue;}
            let object=doc.object(at,"eCMesh_PS");
            let Some(file)=risen_formats::bounds::string_value(&object,doc.strings(),"MeshFileName") else {continue};
            if !is_lod_name(file) {continue;}
            r.owners+=1;
            let key=risen_formats::bounds::mesh_lod::compiled_mesh_name(file).to_ascii_lowercase();
            let proof=match vfs.mesh_lods(file) {
                Ok(Some(p))=>p,
                Ok(None)=>return Err("LOD candidate unexpectedly has no proof".into()),
                Err(e)=>{*r.readonly.entry(e).or_default()+=1;continue},
            };
            r.resource_eligible_owners+=1;
            let primary=proof.primary_box();
            let chain=r.chains.entry(key.clone()).or_insert_with(||Chain {owners:0,local_box:proof.local_box(),sources:proof.sources().to_vec(),
                primary,expands_primary:proof.local_box()!=primary});
            chain.owners+=1;
            proofs.entry(key).or_insert(proof);
            let kind=doc.kind();
            if r.staged_restores.get(kind).copied().unwrap_or(0)>0 {continue;}
            // Select a bounded sample of the already reviewed visual-owner families.
            // This is not an operation eligibility census; skip definitely unrelated
            // peers before cloning a potentially very large layer just to get a refusal.
            if classes.iter().any(|c| !["eCMesh_PS","eCIlluminated_PS","gCEffect_PS","eCCollisionShape_PS",
                "eCAudioEmitter_PS","eCBillboard_PS","eCDecal_PS","eCStrip_PS"].contains(&c.as_str())) {
                r.staged_selection_excluded+=1;
                continue;
            }
            let donor=match changed_donor(doc,at,file) {Ok(d)=>d,Err(e)=>{*r.staged_policy_refusals.entry(e).or_default()+=1;continue}};
            let plan=match doc {
                Document::Layer(l)=>ps::plan_layer(l,at,&[Edit::Replace(donor)],&mut vfs),
                Document::Template(t)=>ps::plan_template(t,&[Edit::Replace(donor)],&mut vfs),
            };
            let plan=match plan {Ok(p)=>p,Err(e)=>{*r.staged_policy_refusals.entry(e).or_default()+=1;continue}};
            if plan.report().bounds.is_none() || plan.report().changes.is_empty() {return Err("staged LOD probe made no geometric plan".into());}
            let entry=vfs.find("data/common",path)?;
            let before=doc.bytes();
            let target=Target::mounted(&vfs,entry,&before)?;
            let output=stage.join(if doc.is_layer(){"staged-layer.lrent"}else{"staged-template.tple"});
            if output.exists(){return Err("staged survey output already exists".into());}
            let saved=plan.save_plan(&target,Some(&output))?.apply()?;
            if std::fs::read(&output)?!=plan.after_bytes(){return Err("staged LOD readback differs".into());}
            risen_formats::document::validate(path,plan.after_bytes())?;
            risen_formats::project::restore_documents(saved.backup.as_ref().ok_or("missing staged backup")?,false)?;
            if output.exists(){return Err("LOD restore left a staged output".into());}
            *r.staged_restores.entry(kind.into()).or_default()+=1;
        }
    }
    eprintln!("LOD census: {} owners, {} resources eligible, {} unique proofs; checking sources",r.owners,r.resource_eligible_owners,proofs.len());
    risen_formats::bounds::mesh_lod::verify_sources(proofs.values())?;
    eprintln!("LOD census: checking {} original document baselines",docs.len());
    let fresh=GameVfs::open(&root)?;
    for(path,doc)in&docs{assert_eq!(fresh.read(fresh.find("data/common",path)?)?,doc.bytes());}
    println!("{}",serde_json::to_string_pretty(&r)?);
    Ok(())
}
