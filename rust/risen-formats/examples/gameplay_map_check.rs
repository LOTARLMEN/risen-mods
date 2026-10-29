//! Full mounted MapInfo/Map replacement/refusal census and optional isolated save/restore.
#[path = "census/mod.rs"]
mod census;
use census::{Check, Document};
use risen_formats::{
    document::Target,
    loc::LocCatalogue,
    property_sets::{Donor, Edit, map as m},
    props::PropertyObject,
    references,
    value::Value,
    vfs::GameVfs,
};
use std::collections::BTreeSet;
const CLASSES: [&str; 2] = [m::INFO_CLASS, m::CLASS];
/// Mounted localisation keys used by the changed probes (checked against the catalogue in main).
const TOOL_TIP: &str = "HUD2_Written_ToolTip_Player";
const TITLES: [&str; 2] = ["HUD2_Written_Map_Default", "HUD2_Written_ToolTip_Player"];
const MISSING_KEY: &str = "__RISEN_UNRESOLVED_LOC__";
/// Field changes for the typed writer.
type Changes = Vec<(&'static str, Value)>;

fn short(class: &str) -> &'static str {
    if class == m::INFO_CLASS { "mapinfo" } else { "map" }
}
fn object_mut<'a>(d: &'a mut Document, at: usize, class: &str, strings: &[String]) -> &'a mut PropertyObject {
    let mut sets: Vec<_> = match d {
        Document::Layer(l) => l.context_mut().unwrap().entities[at]
            .property_sets
            .iter_mut()
            .map(|s| &mut s.object)
            .collect(),
        Document::Template(t) => t.entities[at].sets.iter_mut().map(|s| &mut s.object).collect(),
    };
    let at = sets.iter().position(|o| o.class(strings) == class).unwrap();
    sets.swap_remove(at)
}
/// `d` with the given fields of `class` on `at` set through the typed writer (strings appended).
fn with(d: &Document, at: usize, class: &str, changes: &[(&str, Value)]) -> Result<Document, String> {
    let mut out = d.clone();
    let mut strings = d.strings().to_vec();
    let object = object_mut(&mut out, at, class, d.strings());
    for (name, value) in changes {
        let p = object
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .iter_mut()
            .find(|p| strings[p.name.0 as usize] == *name)
            .unwrap();
        p.set_typed(&mut strings, value, None).map_err(|e| e.to_string())?;
    }
    match &mut out {
        Document::Layer(l) => l.archive.strings = strings,
        Document::Template(t) => t.archive.strings = strings,
    }
    Ok(out)
}
fn donor(d: &Document, at: usize, class: &str, changes: &[(&str, Value)]) -> Result<Donor, String> {
    with(d, at, class, changes)?.donor(at, class)
}
/// Every reviewed field differs from the stock value and stays inside R2–R4.
fn allowed(d: &Document, at: usize, class: &str) -> Result<(Changes, Vec<usize>), String> {
    let o = d.object(at, class);
    if class == m::INFO_CLASS {
        let v = m::check_map_info_schema(&o, d.strings())?;
        let image = m::MAP_IMAGES.iter().find(|i| **i != v.map_image).unwrap();
        let tool_tip = if v.tool_tip.is_empty() { TOOL_TIP } else { "" };
        Ok((
            vec![
                ("MapImage", Value::String((*image).into())),
                ("ToolTip", Value::String(tool_tip.into())),
                ("CalcRotation", Value::Bool(!v.calc_rotation)),
            ],
            vec![0, 1, 2],
        ))
    } else {
        let v = m::check_map_schema(&o, d.strings())?;
        let title = if v.title.eq_ignore_ascii_case(TITLES[0]) { TITLES[1] } else { TITLES[0] };
        let [left, top] = v.top_left;
        let [right, bottom] = v.bottom_right;
        let can_use = match v.can_use {
            Some(_) => None,
            None => Some(m::ALLOWED_CAN_USE[0].into()),
        };
        let priority = if v.priority < i64::from(i32::MAX) { v.priority + 1 } else { 0 };
        Ok((
            vec![
                ("Title", Value::String(title.into())),
                ("MapTopLeft", Value::Vector2([left - 1., top + 1.])),
                ("MapBottomRight", Value::Vector2([right + 1., bottom - 1.])),
                ("CanUse", Value::StringProxy(can_use)),
                ("Priority", Value::Integer(priority)),
            ],
            vec![1, 4, 5, 6, 7],
        ))
    }
}
/// Single-field R2–R4 violations; each must be refused on every owner.
fn refused_values(d: &Document, at: usize, class: &str) -> Result<Changes, String> {
    Ok(if class == m::INFO_CLASS {
        vec![
            ("MapImage", Value::String("__RISEN_UNKNOWN_BITMAP__".into())),
            ("ToolTip", Value::String(MISSING_KEY.into())),
        ]
    } else {
        let v = m::check_map_schema(&d.object(at, class), d.strings())?;
        let image = if v.image == "map_titan" { "map_world" } else { "map_titan" };
        vec![
            ("Title", Value::String(MISSING_KEY.into())),
            ("Title", Value::String(String::new())),
            ("Image", Value::String(image.into())),
            ("MapBottomRight", Value::Vector2(v.top_left)),
            ("CanUse", Value::StringProxy(Some("__RISEN_UNREGISTERED_SCRIPT__".into()))),
            ("Priority", Value::Integer(-1)),
        ]
    })
}
fn is_eligible(d: &Document, at: usize, class: &str) -> bool {
    let (peers, required): (_, &[&str]) = if class == m::INFO_CLASS {
        (m::INFO_PEERS, &["gCNPC_PS", "gCAIHelper_FreePoint_PS"])
    } else {
        (m::MAP_PEERS, &["gCItem_PS"])
    };
    let classes = d.classes(at);
    classes.iter().all(|c| peers.contains(&c.as_str()))
        && classes.iter().any(|c| required.contains(&c.as_str()))
}
fn reparse(bytes: &[u8], layer: bool) -> Result<Document, String> {
    let d = if layer {
        Document::Layer(risen_formats::lrent::Lrent::read(bytes).map_err(|e| e.to_string())?)
    } else {
        Document::Template(risen_formats::tple::Tple::read(bytes).map_err(|e| e.to_string())?)
    };
    assert_eq!(d.bytes(), bytes);
    Ok(d)
}
fn changed_replace(
    vfs: &mut GameVfs,
    refs: &references::Index,
    path: &str,
    d: &Document,
    at: usize,
    class: &str,
    before_bytes: &[u8],
) -> Result<(), String> {
    let (changes, expected) = allowed(d, at, class)?;
    let p = d.plan(at, &[Edit::Replace(donor(d, at, class, &changes)?)], vfs, Some((refs, path)))?;
    assert_ne!(p.after_bytes(), before_bytes);
    assert_eq!(p.report().changes.len(), 1);
    assert!(p.report().bounds.is_none());
    let mut changed = reparse(p.after_bytes(), d.is_layer())?;
    let old = d.object(at, class);
    let new = changed.object(at, class);
    let (a, b) = (&old.body.as_ref().unwrap().props.list, &new.body.as_ref().unwrap().props.list);
    let different: Vec<_> = (0..a.len()).filter(|&i| a[i].value != b[i].value).collect();
    assert_eq!(different, expected);
    // Restore only the allowed value payloads. Comparing the whole document now proves
    // metadata/markers/wrappers/peers/poses/other entities and original string indices unchanged.
    let strings = changed.strings().to_vec();
    let list = &mut object_mut(&mut changed, at, class, &strings).body.as_mut().unwrap().props.list;
    for i in different {
        list[i].value = a[i].value.clone();
    }
    let mut restored = changed;
    restored.truncate_strings(d.strings().len());
    assert_eq!(restored.bytes(), before_bytes);
    Ok(())
}
fn owners(vfs: &mut GameVfs, refs: &references::Index, path: &str, d: &Document) -> Result<Check<()>, String> {
    let mut check = Check::default();
    // The original bytes are shared by every owner in this document, avoiding repeated baseline writes.
    let before = d.bytes();
    for at in d.owners() {
        for class in CLASSES {
            if !d.classes(at).iter().any(|c| c == class) {
                continue;
            }
            let key = |op: &str| format!("{}/{}/{op}", short(class), d.kind());
            *check.owners.entry(format!("{}/{}", short(class), d.kind())).or_default() += 1;
            let sample = format!("{path}#{at}");
            let result = d
                .plan(at, &[Edit::Replace(d.donor(at, class)?)], vfs, Some((refs, path)))
                .map(|p| assert_eq!(p.after_bytes(), before));
            assert_eq!(result.is_ok(), is_eligible(d, at, class), "{sample}: no-op {result:?}");
            check.record(key("noop"), result, &sample);
            let result = changed_replace(vfs, refs, path, d, at, class, &before);
            assert_eq!(result.is_ok(), is_eligible(d, at, class), "{sample}: {result:?}");
            check.record(key("changed_all_fields"), result, &sample);
            for (field, value) in refused_values(d, at, class)? {
                let result = d
                    .plan(
                        at,
                        &[Edit::Replace(donor(d, at, class, &[(field, value)])?)],
                        vfs,
                        Some((refs, path)),
                    )
                    .map(|_| ());
                assert!(result.is_err(), "{sample}: {field}");
                check.record(key("refused_value"), result, &sample);
            }
            let result = d.plan(at, &[Edit::Remove(class.into())], vfs, Some((refs, path))).map(|_| ());
            assert!(result.is_err(), "{sample}: removal");
            check.record(key("remove"), result, &sample);
        }
    }
    Ok(check)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("gameplay_map_check GAME [STAGE]")?;
    let stage = std::env::args().nth(2).map(std::path::PathBuf::from);
    let mut vfs = GameVfs::open(&game)?;
    let docs = census::documents(&vfs)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let loc = LocCatalogue::load(&vfs)?;
    assert!(loc.contains(TOOL_TIP) && TITLES.iter().all(|t| loc.contains(t)) && !loc.contains(MISSING_KEY));
    let mut check = Check::<()>::default();
    for part in census::parallel(&game, &docs, |vfs, path, d| owners(vfs, &refs, path, d))? {
        check.merge(part);
    }
    check.files = docs.len();
    for class in CLASSES {
        assert!(check.operations.keys().any(|k| k.starts_with(&format!("{}/", short(class)))
            && k.ends_with("/changed_all_fields")));
        // Additions are refused on owners without the set (first three in document order).
        let (source, at) = docs
            .iter()
            .find_map(|(_, d)| d.owners().find(|&at| d.classes(at).iter().any(|c| c == class)).map(|at| (d, at)))
            .ok_or("no owner")?;
        let donor = source.donor(at, class)?;
        let mut additions = 0;
        'docs: for (path, doc) in &docs {
            for at in doc.owners().filter(|&at| !doc.classes(at).iter().any(|c| c == class)) {
                let result = doc.plan(at, &[Edit::Add(donor.clone())], &mut vfs, Some((&refs, path))).map(|_| ());
                assert!(result.is_err());
                check.record(format!("{}/{}/add", short(class), doc.kind()), result, &format!("{path}#{at}"));
                additions += 1;
                if additions == 3 {
                    break 'docs;
                }
            }
        }
        assert_eq!(additions, 3);
    }
    if let Some(stage) = stage {
        let mut done = BTreeSet::new();
        for (path, d) in &docs {
            for at in d.owners() {
                for class in CLASSES {
                    let kind = (short(class), d.kind());
                    if done.contains(&kind) || !d.classes(at).iter().any(|c| c == class) || !is_eligible(d, at, class) {
                        continue;
                    }
                    let (changes, _) = allowed(d, at, class)?;
                    let p = d.plan(
                        at,
                        &[Edit::Replace(donor(d, at, class, &changes)?)],
                        &mut vfs,
                        Some((&refs, path)),
                    )?;
                    let out = stage.join(format!("{}.{}", kind.0, if d.is_layer() { "lrent" } else { "tple" }));
                    assert!(!out.exists(), "use a fresh stage");
                    let entry = vfs.find("data/common", path)?;
                    let target = Target::mounted(&vfs, entry, &d.bytes())?;
                    let saved = p.save_plan(&target, Some(&out))?.apply()?;
                    let after = std::fs::read(&out)?;
                    assert_eq!(after, p.after_bytes());
                    reparse(&after, d.is_layer())?;
                    risen_formats::project::restore_documents(&saved.backup.ok_or("no staged backup")?, false)?;
                    assert!(!out.exists());
                    check.record(format!("{}/{}/staged_save_restore", kind.0, kind.1), Ok(()), &format!("{path}#{at}"));
                    done.insert(kind);
                }
            }
        }
        // Every (class, kind) that has an eligible mounted owner was saved and restored.
        let owned: BTreeSet<_> = check
            .operations
            .keys()
            .filter_map(|k| k.strip_suffix("/changed_all_fields"))
            .map(String::from)
            .collect();
        let saved: BTreeSet<_> = done.iter().map(|(c, k)| format!("{c}/{k}")).collect();
        assert_eq!(owned, saved);
    }
    let fresh = GameVfs::open(&game)?;
    for (path, d) in &docs {
        assert_eq!(fresh.read(fresh.find("data/common", path)?)?, d.bytes());
    }
    println!("{}", serde_json::to_string_pretty(&check)?);
    Ok(())
}
