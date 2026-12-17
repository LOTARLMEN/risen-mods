//! Header and transaction fixtures only; no fixture is installed in the real game.
use super::*;
use risen_formats::bounds::{object_bounds_with_loader, mesh_lod::is_lod_name};
use std::path::{Path, PathBuf};

fn write(root: &Path, path: &str, bytes: &[u8]) -> PathBuf {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}
fn cache(entries: &[(String, [f32; 6])]) -> Vec<u8> {
    let mut strings = Vec::new();
    let mut body = Writer::default();
    body.bytes(b"GH04"); body.u32(entries.len() as u32);
    for (name, boundary) in entries {
        let p = prop(&mut strings, "Boundary", "bCBox", floats(boundary));
        let o = object(&mut strings, "eCMeshResource2", 1, ClassData::Raw(Vec::new()), vec![p]);
        body.bytes(b"MS02"); o.write(&mut body);
        intern(&mut strings, name).write(&mut body);
        body.u32(0); body.bytes(&[0; 16]);
    }
    Archive { version: 1, body: body.buf, table_version: 1, strings }.write()
}
fn inline(boundary: [f32; 6]) -> Vec<u8> {
    inline_with_boundaries(&[boundary])
}

fn inline_with_boundaries(boundaries: &[[f32; 6]]) -> Vec<u8> {
    let fields: Vec<_> = boundaries.iter().map(|b| ("Boundary", "bCBox", floats(b))).collect();
    static_mesh_file(&fields)
}
fn name(level: usize) -> String { format!("model_L{level:02}") }
fn box_for(level: usize) -> [f32; 6] {
    let n = level as f32;
    [10. * n, 20. * n, 30. * n, 11. * n, 21. * n, 31. * n]
}
fn game(levels: &[usize]) -> ReferenceGame {
    let game = ReferenceGame::new();
    let mount = game.0.join("bin/mountlist_packed.ini");
    let mut ini = std::fs::read_to_string(&mount).unwrap(); ini.push_str("data/common/meshes\n");
    std::fs::write(mount, ini).unwrap();
    let entries: Vec<_> = levels.iter().map(|&n| (name(n), box_for(n))).collect();
    write(&game.0, "data/common/meshes/compiled_meshes.bin", &cache(&entries));
    for &n in levels { write(&game.0, &format!("data/common/meshes/{}._xmsh", name(n)), &inline(box_for(n))); }
    game
}
fn mesh_layer() -> Lrent {
    mesh_layer_named("model_L01.xmsh")
}
fn mesh_layer_named(name: &str) -> Lrent {
    let mut l = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let file = intern(&mut l.archive.strings, name);
    l.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap()
        .props.list[0].value = file.0.to_le_bytes().to_vec();
    l
}
fn state(root: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut result = std::collections::BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(path) = pending.pop() {
        for entry in std::fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() { pending.push(entry.path()); }
            else { result.insert(entry.path(), std::fs::read(entry.path()).unwrap()); }
        }
    }
    result
}

#[test]
fn lod_chains_stop_at_first_gap_cap_at_four_and_keep_source_bytes() {
    for (levels, count) in [(&[1][..], 1), (&[1,3][..], 1), (&[1,2,3][..], 3), (&[1,2,3,4,5][..], 4)] {
        let game = game(levels);
        let before = state(&game.0);
        let mut vfs = GameVfs::open(&game.0).unwrap();
        let checked = vfs.mesh_lods("#g3:/data/raw/model_L01.xmsh").unwrap().unwrap();
        assert_eq!(checked.sources().len(), count);
        assert_eq!(checked.local_box(), [10.,20.,30.,11.*count as f32,21.*count as f32,31.*count as f32]);
        let l = mesh_layer();
        let objects = l.entities()[1].property_sets.iter().map(|s| &s.object).collect::<Vec<_>>();
        let b = object_bounds_with_loader(&objects, l.strings(), &mut vfs).unwrap();
        assert!(!b.approximate); assert_eq!(&b.local_box[..3], &[0.;3]);
        assert_eq!(state(&game.0), before);
    }
    assert!(is_lod_name("model_L01.xmsh"));
    assert!(!is_lod_name("model_l01.xmsh"));
    assert!(!is_lod_name("model_L02.xmsh"));
    assert!(is_lod_name("model.detail_L01.xmsh"));
    assert!(!is_lod_name("model.detail_L01"), "the native path splitter treats the last dot as an extension");
    assert_eq!(risen_formats::bounds::mesh_lod::compiled_mesh_name("#G3:/data/raw/model.detail_L01.xmsh"),"model.detail_L01._xmsh");
    assert_eq!(risen_formats::bounds::mesh_lod::compiled_mesh_name("model.detail_L01"),"model._xmsh");
}

#[test]
fn lod_cache_file_disagreement_ambiguity_and_malformed_headers_refuse() {
    for case in 0..8 {
        let game = game(&[1,2]);
        let resource = "data/common/meshes/model_L02._xmsh";
        match case {
            0 => { std::fs::remove_file(game.0.join(resource)).unwrap(); },
            1 => { write(&game.0, resource, &inline([0.;6])); },
            2 => { write(&game.0, resource, b"broken"); },
            3 => { write(&game.0, "data/common/meshes/sub/model_L02._xmsh", &inline(box_for(2))); },
            4 => { write(&game.0, "data/common/meshes/compiled_meshes.bin", &cache(&[(name(1),box_for(1))])); },
            5 => { write(&game.0, "data/common/meshes/compiled_meshes.bin", &cache(&[(name(1),box_for(1)),(name(1).to_uppercase(),box_for(1))])); },
            6 => { write(&game.0, resource, &inline([f32::NAN;6])); },
            _ => { let mut bytes=cache(&[(name(1),box_for(1))]); bytes.push(0x71); write(&game.0,"data/common/meshes/compiled_meshes.bin",&bytes); },
        }
        let before = state(&game.0);
        let vfs = GameVfs::open(&game.0).unwrap();
        assert!(vfs.mesh_lods("model_L01.xmsh").is_err(), "case {case}");
        assert_eq!(state(&game.0), before);
    }
}

#[test]
fn checked_lod_layer_and_template_saves_read_back_and_restore() {
    for is_template in [false, true] {
        for standalone in [false, true] {
            let game = game(&[1,2,3]);
            let mut vfs = GameVfs::open(&game.0).unwrap();
            let before = layer(&["eCMesh_PS", "gCEffect_PS"]);
            let source = mesh_layer();
            let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
            let t = template(&before);
            let (bytes, plan, path) = if is_template {
                (t.write(), ps::plan_template(&t, &[edit], &mut vfs).unwrap(), "data/common/templates/owner.tple")
            } else {
                (before.write(), ps::plan_layer(&before,1,&[edit],&mut vfs).unwrap(), "data/common/projects/World/owner.lrent")
            };
            let input = write(&game.0, path, &bytes);
            let out = standalone.then(|| game.0.join(if is_template { "risen-mods/build/staged.tple" } else { "risen-mods/build/staged.lrent" }));
            let target = Target::file(&vfs,&input,&bytes);
            let saved = plan.save_plan(&target,out.as_deref()).unwrap().apply().unwrap();
            let output = out.as_ref().unwrap_or(&input);
            let written = std::fs::read(output).unwrap();
            assert_eq!(written,plan.after_bytes());
            if is_template { assert_eq!(Tple::read(&written).unwrap().write(),written); }
            else { assert_eq!(Lrent::read(&written).unwrap().entities()[1].local_box,[0.,0.,0.,33.,63.,93.]); }
            risen_formats::project::restore_documents(saved.backup.as_ref().unwrap(),false).unwrap();
            assert_eq!(std::fs::read(&input).unwrap(),bytes);
            if let Some(out)=out { assert!(!out.exists()); }
        }
    }
}

#[test]
fn lod_final_save_rechecks_every_level_absence_cache_and_mounts_before_any_write() {
    for is_template in [false,true] {
    for standalone in [false,true] {
        for case in 0..7 {
            let game = game(&[1,2]);
            let mut vfs = GameVfs::open(&game.0).unwrap();
            let before = layer(&["eCMesh_PS","gCEffect_PS"]);
            let edit = Edit::Replace(donor(&mesh_layer(),"eCMesh_PS"));
            let t=template(&before);
            let (bytes,plan,path)=if is_template {
                (t.write(),ps::plan_template(&t,&[edit],&mut vfs).unwrap(),"data/common/templates/owner.tple")
            } else {
                (before.write(),ps::plan_layer(&before,1,&[edit],&mut vfs).unwrap(),"data/common/projects/World/owner.lrent")
            };
            let input=write(&game.0,path,&bytes);
            let out = standalone.then(|| game.0.join(if is_template {"risen-mods/build/absent/output.tple"} else {"risen-mods/build/absent/output.lrent"}));
            let save = plan.save_plan(&Target::file(&vfs,&input,&bytes),out.as_deref()).unwrap();
            match case {
                0 => { write(&game.0,"data/common/meshes/model_L01._xmsh",&inline([0.;6])); },
                1 => { let mut b=inline(box_for(2)); *b.last_mut().unwrap()=0x71; write(&game.0,"data/common/meshes/model_L02._xmsh",&b); },
                2 => { write(&game.0,"data/common/meshes/model_L03._xmsh",&inline(box_for(3))); },
                3 => { write(&game.0,"data/common/meshes/sub/model_L02._xmsh",&inline(box_for(2))); },
                4 => { write(&game.0,"data/common/meshes/compiled_meshes.bin",&cache(&[(name(1),box_for(1))])); },
                5 => { let p=game.0.join("bin/mountlist_packed.ini"); let mut b=std::fs::read(&p).unwrap(); b.push(b'\n'); std::fs::write(p,b).unwrap(); },
                _ => { std::fs::remove_file(game.0.join("data/common/meshes/model_L02._xmsh")).unwrap(); },
            }
            let current = state(&game.0);
            assert!(save.apply().is_err(),"case {case}/standalone{standalone}");
            assert_eq!(state(&game.0),current,"failure must not create backups or outputs");
            assert!(!game.0.join("risen-mods/backup").exists());
            if let Some(out)=out { assert!(!out.parent().unwrap().exists()); }
        }
    }
    }
}

#[test]
fn checked_lod_guards_survive_unrelated_composition_and_ignore_fifth_file() {
    let game=game(&[1,2,3,4]);
    let before=layer(&["eCMesh_PS","gCEffect_PS"]);
    let unrelated=layer(&["eCIlluminated_PS"]);
    let input=game.write("owner",&before);
    let other=game.write("other",&unrelated);
    let mut vfs=GameVfs::open(&game.0).unwrap();
    let plan=ps::plan_layer(&before,1,&[Edit::Replace(donor(&mesh_layer(),"eCMesh_PS"))],&mut vfs).unwrap();
    let mut save=plan.save_plan(&Target::file(&vfs,&input,&before.write()),None).unwrap();
    let mut changed=unrelated.clone(); changed.context_mut().unwrap().entities[1].data_changed+=1;
    save.merge(Target::file(&vfs,&other,&unrelated.write()).plan(changed.write(),None).unwrap()).unwrap();
    write(&game.0,"data/common/meshes/model_L05._xmsh",&inline(box_for(5)));
    let saved=save.apply().unwrap();
    risen_formats::project::restore_documents(saved.backup.as_ref().unwrap(),false).unwrap();
    assert_eq!(std::fs::read(input).unwrap(),before.write());
    assert_eq!(std::fs::read(other).unwrap(),unrelated.write());
}

#[test]
fn merged_lod_plans_validate_each_chain_with_one_source_game() {
    for standalone in [false,true] {
        for invalidate_second in [false,true] {
            let game=game(&[1,2]);
            let entries=vec![(name(1),box_for(1)),(name(2),box_for(2)),("second_L01".into(),box_for(1))];
            write(&game.0,"data/common/meshes/compiled_meshes.bin",&cache(&entries));
            write(&game.0,"data/common/meshes/second_L01._xmsh",&inline(box_for(1)));
            let mut vfs=GameVfs::open(&game.0).unwrap();
            let mut plans=Vec::new();
            let mut inputs=Vec::new();
            for (i,file) in ["model_L01.xmsh","second_L01.xmsh"].iter().enumerate() {
                let before=layer(&["eCMesh_PS","gCEffect_PS"]);
                let input=game.write(&format!("owner{i}"),&before);
                let mut source=mesh_layer();
                let index=intern(&mut source.archive.strings,file);
                source.context_mut().unwrap().entities[1].property_sets[0].object.body.as_mut().unwrap()
                    .props.list[0].value=index.0.to_le_bytes().to_vec();
                let plan=ps::plan_layer(&before,1,&[Edit::Replace(donor(&source,"eCMesh_PS"))],&mut vfs).unwrap();
                let out=standalone.then(||game.0.join(format!("risen-mods/build/output{i}.lrent")));
                plans.push(plan.save_plan(&Target::file(&vfs,&input,&before.write()),out.as_deref()).unwrap());
                inputs.push((input,before.write(),out));
            }
            let mut save=plans.remove(0); save.merge(plans.remove(0)).unwrap();
            if invalidate_second {
                let mut bytes=inline(box_for(1)); *bytes.last_mut().unwrap()=0x72;
                write(&game.0,"data/common/meshes/second_L01._xmsh",&bytes);
                let current=state(&game.0);
                assert!(save.apply().is_err());
                assert_eq!(state(&game.0),current);
                assert!(!game.0.join("risen-mods/backup").exists());
            } else {
                let saved=save.apply().unwrap();
                risen_formats::project::restore_documents(saved.backup.as_ref().unwrap(),false).unwrap();
            }
            for (input,before,out) in inputs {
                assert_eq!(std::fs::read(input).unwrap(),before);
                if let Some(out)=out {assert!(!out.exists());}
            }
        }
    }
}

#[test]
fn inline_mesh_saves_recheck_the_mounted_resource() {
    const RESOURCE: &str = "data/common/meshes/single._xmsh";
    for is_template in [false, true] {
        for staged in [false, true] {
            for change in ["unrelated", "header", "payload", "removed", "ambiguous"] {
                let game = game(&[]);
                std::fs::remove_file(game.0.join("data/common/meshes/compiled_meshes.bin")).unwrap();
                let mesh_bytes = inline(box_for(1));
                let resource = write(&game.0, RESOURCE, &mesh_bytes);
                let mut vfs = GameVfs::open(&game.0).unwrap();
                let layer = layer(&["eCMesh_PS", "gCEffect_PS"]);
                let edit = Edit::Replace(donor(&mesh_layer_named("single.xmsh"), "eCMesh_PS"));
                let (bytes, plan, path, filename) = if is_template {
                    let template = template(&layer);
                    let plan = ps::plan_template(&template, &[edit], &mut vfs).unwrap();
                    (
                        template.write(),
                        plan,
                        "data/common/templates/owner.tple",
                        "owner.tple",
                    )
                } else {
                    let plan = ps::plan_layer(&layer, 1, &[edit], &mut vfs).unwrap();
                    (
                        layer.write(),
                        plan,
                        "data/common/projects/World/owner.lrent",
                        "owner.lrent",
                    )
                };
                assert!(plan.report().bounds.is_some());
                assert_ne!(plan.after_bytes(), &bytes);
                let input = write(&game.0, path, &bytes);
                let output = staged.then(|| game.0.join("risen-mods/staged").join(filename));
                let save = plan
                    .save_plan(&Target::file(&vfs, &input, &bytes), output.as_deref())
                    .unwrap();
                match change {
                    "unrelated" => {
                        write(&game.0, "data/common/meshes/other._xmsh", &mesh_bytes);
                        let saved = save.apply().unwrap();
                        let written = std::fs::read(output.as_ref().unwrap_or(&input)).unwrap();
                        assert_eq!(written, plan.after_bytes());
                        risen_formats::project::restore_documents(
                            &saved.backup.unwrap(),
                            false,
                        )
                        .unwrap();
                        assert_eq!(std::fs::read(&input).unwrap(), bytes);
                        assert!(output.as_ref().is_none_or(|path| !path.exists()));
                        continue;
                    }
                    "header" => std::fs::write(resource, inline(box_for(2))).unwrap(),
                    "payload" => {
                        let mut changed = mesh_bytes;
                        *changed.last_mut().unwrap() = 0x72;
                        std::fs::write(resource, changed).unwrap();
                    }
                    "removed" => std::fs::remove_file(resource).unwrap(),
                    "ambiguous" => {
                        write(&game.0, "data/common/meshes/sub/single._xmsh", &mesh_bytes);
                    }
                    _ => unreachable!(),
                }
                let before_save = state(&game.0);
                let error = save.apply().unwrap_err().to_string();
                assert!(error.contains("mesh"), "{change}: {error}");
                assert_eq!(state(&game.0), before_save);
                assert!(!game.0.join("risen-mods/backup").exists());
                assert!(output.is_none_or(|path| !path.parent().unwrap().exists()));
            }
        }
    }
}

#[test]
fn inline_mesh_planning_refuses_different_cached_boundaries() {
    let game = game(&[]);
    let inline_box = [0., 0., 0., 1., 1., 1.];
    write(&game.0, "data/common/meshes/single._xmsh", &inline(inline_box));
    let layer = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let source = mesh_layer_named("single.xmsh");
    for cached in [box_for(2), [-0., 0., 0., 1., 1., 1.]] {
        write(
            &game.0,
            "data/common/meshes/compiled_meshes.bin",
            &cache(&[("single".into(), cached)]),
        );
        let mut vfs = GameVfs::open(&game.0).unwrap();
        let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
        let error = ps::plan_layer(&layer, 1, &[edit], &mut vfs).unwrap_err();
        assert!(error.contains("cached and inline mesh boundaries disagree"));
    }
}

#[test]
fn inline_mesh_planning_refuses_incomplete_or_ambiguous_headers() {
    let game = game(&[]);
    let boundary = box_for(1);
    write(
        &game.0,
        "data/common/meshes/compiled_meshes.bin",
        &cache(&[("single".into(), boundary)]),
    );
    let layer = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let source = mesh_layer_named("single.xmsh");
    let duplicate = inline_with_boundaries(&[boundary, boundary]);
    let mut truncated = static_mesh_file(&[
        ("Boundary", "bCBox", floats(&boundary)),
        ("Opaque", "unknown", vec![0xaa; 3]),
    ]);
    let value_size_at = truncated.len() - 2 - 1 - 3 - 4;
    truncated[value_size_at..value_size_at + 4].copy_from_slice(&100u32.to_le_bytes());
    let mut wrong_revision = inline(boundary);
    wrong_revision[..8].copy_from_slice(b"GR01MA02");

    for (case, bytes) in [
        ("truncated property after Boundary", truncated),
        ("duplicate Boundary", duplicate),
        ("motion actor resource in mesh path", wrong_revision),
    ] {
        write(&game.0, "data/common/meshes/single._xmsh", &bytes);
        let baseline = state(&game.0);
        let mut vfs = GameVfs::open(&game.0).unwrap();
        let objects = source.entities()[1].property_sets.iter()
            .map(|set| &set.object).collect::<Vec<_>>();
        let error = object_bounds_with_loader(&objects, source.strings(), &mut vfs)
            .expect_err(case);
        assert!(error.contains("single._xmsh"), "{case}: {error}");
        let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
        let error = ps::plan_layer(&layer, 1, &[edit.clone()], &mut vfs)
            .err().unwrap_or_else(|| panic!("layer accepted {case}"));
        assert!(error.contains("single._xmsh"), "{case}: {error}");
        let error = ps::plan_template(&template(&layer), &[edit], &mut vfs)
            .err().unwrap_or_else(|| panic!("template accepted {case}"));
        assert!(error.contains("single._xmsh"), "{case}: {error}");
        assert_eq!(state(&game.0), baseline);
    }
}

#[test]
fn mesh_file_frame_errors_refuse_ordinary_and_lod_geometry_plans() {
    let game = game(&[1]);
    let layer = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let template = template(&layer);
    let boundary = box_for(1);
    write(&game.0, "data/common/meshes/compiled_meshes.bin", &cache(&[
        (name(1), boundary), ("single".into(), boundary),
    ]));
    let valid = inline(boundary);
    let payload_offset = u32::from_le_bytes(valid[16..20].try_into().unwrap());
    let object_size = u32::from_le_bytes(valid[12..16].try_into().unwrap());
    let body_size_at = 40 + 8 + "eCMeshResource2".len() + 7;
    for (offset, value, message) in [
        (8, 12, "object range"),
        (12, object_size - 1, "object body size"),
        (16, payload_offset - 1, "object range"),
        (16, valid.len() as u32, "payload range"),
        (20, 0, "payload range"),
        (20, u32::MAX, "payload range"),
        (body_size_at, 0, "object body size"),
    ] {
        let mut invalid = valid.clone();
        invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        for (file, resource) in [
            ("single.xmsh", "data/common/meshes/single._xmsh"),
            ("model_L01.xmsh", "data/common/meshes/model_L01._xmsh"),
        ] {
            write(&game.0, resource, &invalid);
            let baseline = state(&game.0);
            let mut vfs = GameVfs::open(&game.0).unwrap();
            let donor = donor(&mesh_layer_named(file), "eCMesh_PS");
            let error = ps::plan_layer(&layer, 1, &[Edit::Replace(donor.clone())], &mut vfs)
                .err().unwrap_or_else(|| panic!("layer accepted {file} with invalid {message}"));
            assert!(error.contains(message), "{file}: {error}");
            let error = ps::plan_template(&template, &[Edit::Replace(donor)], &mut vfs)
                .err().unwrap_or_else(|| panic!("template accepted {file} with invalid {message}"));
            assert!(error.contains(message), "{file}: {error}");
            assert_eq!(state(&game.0), baseline);
        }
    }
}

#[test]
fn inline_mesh_saves_recheck_only_the_relevant_cache_boundary() {
    let layer = layer(&["eCMesh_PS", "gCEffect_PS"]);
    let bytes = layer.write();
    let source = mesh_layer_named("single.xmsh");
    let boundary = box_for(1);
    for (before, after, allowed) in [
        (Some(boundary), Some(boundary), true),
        (None, None, true),
        (Some(boundary), Some(box_for(2)), false),
        (Some(boundary), None, false),
        (None, Some(boundary), false),
    ] {
        let game = game(&[]);
        let write_cache = |selected: Option<[f32; 6]>, unrelated: [f32; 6]| {
            let mut entries = vec![("other".into(), unrelated)];
            if let Some(box_) = selected {
                entries.push(("single".into(), box_));
            }
            write(&game.0, "data/common/meshes/compiled_meshes.bin", &cache(&entries));
        };
        write_cache(before, box_for(1));
        write(&game.0, "data/common/meshes/single._xmsh", &inline(boundary));
        let input = game.write("owner", &layer);
        let mut vfs = GameVfs::open(&game.0).unwrap();
        let edit = Edit::Replace(donor(&source, "eCMesh_PS"));
        let plan = ps::plan_layer(&layer, 1, &[edit], &mut vfs).unwrap();
        let output = game.0.join("risen-mods/staged/owner.lrent");
        let save = plan
            .save_plan(&Target::file(&vfs, &input, &bytes), Some(&output))
            .unwrap();
        write_cache(after, box_for(2));
        let before_save = state(&game.0);
        if allowed {
            let saved = save.apply().unwrap();
            assert_eq!(std::fs::read(&output).unwrap(), plan.after_bytes());
            risen_formats::project::restore_documents(&saved.backup.unwrap(), false).unwrap();
            assert!(!output.exists());
            assert_eq!(std::fs::read(&input).unwrap(), bytes);
        } else {
            let error = save.apply().unwrap_err().to_string();
            assert!(error.contains("cached mesh boundary changed"), "{error}");
            assert_eq!(state(&game.0), before_save);
        }
    }
}
