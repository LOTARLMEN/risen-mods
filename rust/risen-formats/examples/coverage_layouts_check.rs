//! Evidence for reference-only layouts. Samples go solely to an explicit new output directory.
use risen_formats::{lrent::Lrent, props::ClassData, tple::Tple, vfs::GameVfs};
use serde_json::json;
use std::{collections::BTreeMap, path::PathBuf};
const CLASSES: &[&str] = &[
    "eCPortalRoom_PS",
    "eCOccluder_PS",
    "eCVegetation_PS",
    "eCVegetation_Mesh",
    "eCSpeedTreeBBMesh_PS",
    "gCSectorPersistence_PS",
    "eCLightStreaks_PS",
    "eCParticle_PS",
];
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let vfs = GameVfs::open(args.next().ok_or("coverage_layouts_check GAME NEW_OUT")?)?;
    let out = PathBuf::from(args.next().ok_or("missing output")?);
    if out.exists() {
        return Err("output must not exist".into());
    }
    std::fs::create_dir_all(&out)?;
    let mut groups = BTreeMap::<String, serde_json::Value>::new();
    let mut census = BTreeMap::<String, usize>::new();
    for file in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(file)?;
        let (strings, sets): (Vec<_>, Vec<_>) = if file.path.ends_with(".lrent") {
            let l = Lrent::read(&bytes)?;
            assert_eq!(l.write(), bytes);
            (
                l.strings().to_vec(),
                l.entities()
                    .iter()
                    .enumerate()
                    .flat_map(|(i, e)| e.property_sets.iter().map(move |s| (i, s.object.clone())))
                    .collect(),
            )
        } else {
            let t = Tple::read(&bytes)?;
            assert_eq!(t.write(), bytes);
            (
                t.strings().to_vec(),
                t.entities
                    .iter()
                    .enumerate()
                    .flat_map(|(i, e)| e.sets.iter().map(move |s| (i, s.object.clone())))
                    .collect(),
            )
        };
        for (entity, set) in sets {
            let class = set.class(&strings);
            if !CLASSES.contains(&class) {
                continue;
            }
            let body = set.body.as_ref().ok_or("empty")?;
            let ClassData::Raw(raw) = &body.data else {
                continue;
            };
            let version = raw
                .get(..2)
                .map(|b| u16::from_le_bytes(b.try_into().unwrap()));
            let key = format!("{class}:v{version:?}:{}", raw.len());
            *census.entry(key.clone()).or_default() += 1;
            if groups.contains_key(&key) {
                continue;
            }
            let id = groups.len();
            std::fs::write(out.join(format!("{id:04}-{class}.bin")), raw)?;
            groups.insert(key,json!({"id":id,"document":file.path,"entity":entity,"class":class,"version":version,"bytes":raw.len(),
                "prefix":raw.iter().take(64).map(|b|format!("{b:02x}")).collect::<Vec<_>>().join(" "),
                "strings":strings,"properties":body.props.list.iter().map(|p|json!({"name":strings[p.name.0 as usize],"ty":strings[p.ty.0 as usize],"bytes":p.value})).collect::<Vec<_>>()}));
        }
    }
    std::fs::write(
        out.join("samples.json"),
        serde_json::to_vec_pretty(&groups)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&census)?);
    Ok(())
}
