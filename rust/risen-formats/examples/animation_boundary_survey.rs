//! Authored Animation/BodyPart/billboard dependencies, without runtime pose inference.
#[path = "census/mod.rs"]
mod census;
use census::Document;
use risen_formats::{bounds::{self,animation}, lrent::EMPTY_BOX, props::ClassData, vfs::GameVfs};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;
type Counts = BTreeMap<String, usize>;
#[derive(Default, Serialize)]
struct Report {
    files: usize, owners: Counts, schemas: Counts, payloads: Counts,
    resources: Counts, samples: BTreeMap<String,String>, bb_raw: String, scope: String,
    accepted_frames:Counts, typed_noops:Counts, diagnostics:Counts, stored_comparison:Counts,
    actor_files:usize, actor_cache_entries:usize, cache_comparison:Counts, actor_header_errors:Counts,
    resource_binding_errors:Counts, billboard_counts:[usize;2], cases:Vec<Case>,
}
#[derive(Serialize)]
struct Case {pose_bits:[u32;6], expanded_bits:Option<[u32;6]>}
fn add(c: &mut Counts, key: impl Into<String>) { *c.entry(key.into()).or_default() += 1; }
fn pose_snapshots() -> serde_json::Value {
    use animation::ActorBoundarySnapshot;

    let pose = [-0., -5., -2., 4., 5., 8.];
    let fallback = [0., -4., -1., 5., 4., 7.];
    let actor = ActorBoundarySnapshot { pose: Some(pose), fallback };
    let missing = ActorBoundarySnapshot { pose: None, fallback };
    let point = ActorBoundarySnapshot { pose: Some([1.; 6]), fallback };
    let empty = ActorBoundarySnapshot { pose: Some(EMPTY_BOX), fallback: EMPTY_BOX };
    let sentinel = ActorBoundarySnapshot { pose: Some([0., 0., 0., 1., -f32::MAX, 1.]), fallback };
    let line = ActorBoundarySnapshot { pose: Some([0., 0., -0., 0., 0., 12.]), fallback };
    let overflow = ActorBoundarySnapshot { pose: Some([-f32::MAX, 0., 0., f32::MAX, 1., 1.]), fallback };
    let part_pose = ActorBoundarySnapshot {
        pose: Some([-3., -15., -1., 7., 8., 10.]),
        fallback: [-2., -2., -6., 6., 5., 9.],
    };
    let part_missing = ActorBoundarySnapshot { pose: None, fallback: [-2., -2., -8., 8., 30., 9.] };
    let part_point = ActorBoundarySnapshot { pose: Some([100.; 6]), fallback: [-1., -1., -1., 6., 8., 9.] };
    let one_part = [part_pose];
    let parts = [part_pose, part_missing, part_point, empty];
    let minus_zero = ActorBoundarySnapshot { pose: None, fallback: [-0., -2., -5., 4., 4., 7.] };
    let plus_zero = ActorBoundarySnapshot { pose: None, fallback: [0., -2., -5., 4., 4., 7.] };
    let right = ActorBoundarySnapshot { pose: Some([1., -5., -2., 4., 5., 8.]), fallback: EMPTY_BOX };
    let minus_first = [minus_zero, plus_zero];
    let plus_first = [plus_zero, minus_zero];

    let snapshot_bits = |snapshot: &ActorBoundarySnapshot| json!({
        "pose_bits": snapshot.pose.map(|p| p.map(f32::to_bits)),
        "fallback_bits": snapshot.fallback.map(f32::to_bits),
    });
    let cases: [(&str, ActorBoundarySnapshot, u8, i32, &[ActorBoundarySnapshot]); 14] = [
        ("absent_actor", missing, 4, 1, &parts),
        ("point_pose", point, 0, 0, &parts),
        ("one_sentinel_endpoint", sentinel, 0, 0, &parts),
        ("empty_fallback", empty, 0, 0, &parts),
        ("ordinary_without_parts", actor, 0, 0, &[]),
        ("ordinary_with_one_part", actor, 0, 0, &one_part),
        ("ordinary_with_parts", actor, 2, 0, &parts),
        ("line_pose", line, 0, 0, &[]),
        ("flag_expansion", actor, 4, 0, &parts),
        ("count_expansion", actor, 0, 1, &parts),
        ("negative_count_expansion", actor, 0, -1, &parts),
        ("expand_overflow", overflow, 4, 0, &[]),
        ("merge_minus_zero_first", right, 0, 0, &minus_first),
        ("merge_plus_zero_first", right, 0, 0, &plus_first),
    ];
    json!(cases.map(|(name, actor, flags, count, parts)| {
        let boundary = animation::preview_animation_boundary(actor, flags, count, parts);
        assert_eq!(boundary.is_err(), name == "expand_overflow", "{name}");
        json!({
            "name": name,
            "actor": snapshot_bits(&actor),
            "flags": flags,
            "static_pose_count": count,
            "parts": parts.iter().map(snapshot_bits).collect::<Vec<_>>(),
            "boundary_bits": boundary.ok().map(|b| b.map(f32::to_bits)),
        })
    }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("animation_boundary_survey GAME")?;
    if game == "--pose-snapshots" {
        println!("{}", serde_json::to_string_pretty(&pose_snapshots())?);
        return Ok(());
    }
    let vfs = GameVfs::open(game)?; let docs = census::documents(&vfs)?;
    let mut r = Report { files: docs.len(), scope: "Read-only authored Animation/BodyPart and tree billboard resource dependencies. No live actor poses, attachment membership or loaded-state equivalence inferred.".into(), ..Report::default() };
    let cache_entry=vfs.find("data/compiled/animations","compiled_motion_actors.bin")?;
    let cache_bytes=vfs.read(cache_entry)?;let cache=animation::cache_boundaries(&cache_bytes)?;
    r.actor_cache_entries=cache.len();let mut headers=BTreeMap::new();
    for entry in vfs.files("data/compiled/animations","._xmac"){
        let bytes=vfs.read(entry)?;r.actor_files+=1;
        let name=entry.path.rsplit('/').next().unwrap().to_ascii_lowercase();
        match animation::resource_boundary(&bytes){
            Ok(b)=>{
                assert_eq!(risen_formats::resource::boundary(&bytes),Some(b));
                let stem=name.strip_suffix("._xmac").unwrap();
                add(&mut r.cache_comparison,match cache.get(stem){
                    Some(c) if c.map(f32::to_bits)==b.map(f32::to_bits)=>"same_bits",
                    Some(_)=>"different_preserved",None=>"file_only_preserved"});
                assert!(headers.insert(name,(b,entry.path.clone())).is_none());
            }
            Err(e)=>{add(&mut r.actor_header_errors,e);}
        }
        assert_eq!(vfs.read(entry)?,bytes,"actor resource changed");
    }
    for (path,doc) in &docs {
        for at in doc.owners() {
            let (objects, strings) = match doc {
                Document::Layer(l) => (l.entities()[at].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>(),l.strings()),
                Document::Template(t) => (t.entities[at].sets.iter().map(|s| &s.object).collect(),t.strings()),
            };
            for o in objects {
                let class = o.class(strings);
                if !["eCAnimation_PS","eCBodyPart_PS","eCSpeedTreeBBMesh_PS"].contains(&class) { continue; }
                add(&mut r.owners, format!("{class}/{}",doc.kind()));
                let b=o.body.as_ref().unwrap(); let ClassData::Raw(raw)=&b.data else{return Err("raw required".into());};
                let key=format!("{class}/outer{}/wire{}",b.class_version,u16::from_le_bytes(raw[..2].try_into()?));
                add(&mut r.schemas,format!("{key}/{}",b.props.list.iter().map(|p|format!("{}:{}",strings[p.name.0 as usize],strings[p.ty.0 as usize])).collect::<Vec<_>>().join(",")));
                add(&mut r.payloads,format!("{key}/len{}",raw.len()));
                let name=bounds::string_value(o,strings,if class=="eCSpeedTreeBBMesh_PS"{"MeshFileName"}else{"ResourceFilePath"}).ok_or("resource name")?;
                add(&mut r.resources,format!("{class}/{name}"));
                r.samples.entry(key).or_insert(format!("{path}#{at}"));
                if class=="eCSpeedTreeBBMesh_PS"{ r.bb_raw=raw.iter().map(|b|format!("{b:02x}")).collect(); }
                for p in &b.props.list{
                    let value=p.typed(strings)?;let mut copy=p.clone();let mut pool=strings.to_vec();
                    copy.set_typed(&mut pool,&value,None)?;assert_eq!(copy.value,p.value);assert_eq!(pool,strings);
                    add(&mut r.typed_noops,class);
                }
                let resource=if class=="eCSpeedTreeBBMesh_PS"{
                    let d=animation::billboard_data(o,strings)?;r.billboard_counts=[d.records,d.vectors];
                    animation::billboard_resource_name(o,strings)?
                }else{animation::resource_name(o,strings)?};
                add(&mut r.accepted_frames,class);
                if class=="eCBodyPart_PS"{
                    let got=bounds::object_bounds(&[o],strings,|_,_|panic!("BodyPart virtual callback is base-invalid"))?;
                    assert!(got.approximate);assert_eq!(got.sources,vec!["default 1 m cube (unresolved bounds)"]);
                    add(&mut r.diagnostics,"BodyPart/base_invalid_not_helper");
                    if !headers.contains_key(&resource.to_ascii_lowercase()){
                        add(&mut r.resource_binding_errors,format!("{class}/{resource}"));
                    }
                }else{
                    let supplied=if class=="eCAnimation_PS"{headers.get(&resource.to_ascii_lowercase()).cloned()}
                    else{
                        let e=vfs.find("data/common/meshes",&resource)?;let bytes=vfs.read(e)?;
                        let box_=risen_formats::resource::boundary(&bytes).ok_or("BB mesh Boundary missing")?;
                        assert_eq!(vfs.read(e)?,bytes);Some((box_,e.path.clone()))
                    };
                    if supplied.is_none(){add(&mut r.resource_binding_errors,format!("{class}/{resource}"));}
                    let got=bounds::object_bounds(&[o],strings,|scope,name|{
                        assert_eq!(name,resource);
                        assert_eq!(scope,if class=="eCAnimation_PS"{"data/compiled/animations"}else{"data/common/meshes"});
                        Ok(supplied.clone())
                    })?;
                    assert!(got.approximate);add(&mut r.diagnostics,format!("{class}/partial_header"));
                    if let Some((box_,_))=supplied{
                        assert_eq!(got.local_box.map(f32::to_bits),box_.map(f32::to_bits));
                        if let Document::Layer(l)=doc{
                            add(&mut r.stored_comparison,format!("{class}/{}",if l.entities()[at].local_box.map(f32::to_bits)==box_.map(f32::to_bits){"same_bits"}else{"different_preserved"}));
                        }
                    }
                }
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common",path)?)?,doc.bytes(),"source changed: {path}");
    }
    assert_eq!(vfs.read(cache_entry)?,cache_bytes,"actor cache changed");
    for pose in [[-1.,-2.,-3.,4.,5.,6.],[0.;6],[-0.;6],[100.,200.,300.,101.,202.,303.],
        [-1e17,-2e17,-3e17,4e17,5e17,6e17],[-f32::MAX;3].into_iter().chain([f32::MAX;3]).collect::<Vec<_>>().try_into().unwrap(),
        [f32::from_bits(0x3f800001),-1e-20,0.,f32::from_bits(0x3f800005),1e-20,1e-30],
        [-100.,0.,0.,100.,0.,0.]]{
        r.cases.push(Case{pose_bits:pose.map(f32::to_bits),expanded_bits:animation::expanded_pose_box(pose).ok().map(|b|b.map(f32::to_bits))});
    }
    println!("{}",serde_json::to_string_pretty(&r)?);Ok(())
}
