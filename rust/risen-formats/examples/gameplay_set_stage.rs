//! Review/stage donor edits to a mounted template. No game write unless --install is explicit.
//! gameplay_set_stage GAME TARGET [--add CLASS DONOR | --replace CLASS DONOR | --remove CLASS]...
//!                    [--out FILE | --install]
use risen_formats::{
    document::Target,
    property_sets::{self as ps, Donor, Edit},
    references,
    tple::Tple,
    vfs::GameVfs,
};
use serde_json::json;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let usage = "gameplay_set_stage GAME TARGET [--add CLASS DONOR | --replace CLASS DONOR | --remove CLASS]... [--out FILE | --install]";
    let mut args = std::env::args().skip(1);
    let game = PathBuf::from(args.next().ok_or(usage)?);
    let target = args.next().ok_or(usage)?;
    let mut vfs = GameVfs::open(&game)?;
    let mut edits = Vec::new();
    let mut descriptions = Vec::new();
    let (mut out, mut install) = (None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--add" | "--replace" => {
                let class = args.next().ok_or(usage)?;
                let source = args.next().ok_or(usage)?;
                let entry = vfs.find("data/common/templates", &source)?;
                let template = Tple::read(&vfs.read(entry)?)?;
                let donor = Donor::from_template(&template, 1, &class)?;
                descriptions.push(json!({"operation":arg,"class":class,"donor":entry.path}));
                edits.push(if arg == "--add" {
                    Edit::Add(donor)
                } else {
                    Edit::Replace(donor)
                });
            }
            "--remove" => {
                let class = args.next().ok_or(usage)?;
                descriptions.push(json!({"operation":arg,"class":class}));
                edits.push(Edit::Remove(class));
            }
            "--out" if out.is_none() => out = Some(PathBuf::from(args.next().ok_or(usage)?)),
            "--install" if !install => install = true,
            _ => return Err(usage.into()),
        }
    }
    if edits.is_empty() || (out.is_some() && install) {
        return Err(usage.into());
    }
    let entry = vfs.find("data/common/templates", &target)?;
    let bytes = vfs.read(entry)?;
    let template = Tple::read(&bytes)?;
    let target = Target::mounted(&vfs, entry, &bytes)?;
    let path = entry.path.clone();
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let operation =
        ps::plan_template_with_name_dependencies(&template, &edits, &mut vfs, &refs, &path)?;
    let classes: Vec<_> = operation
        .report()
        .changes
        .iter()
        .map(|change| json!({"class":change.class_name,"native_id":change.type_id}))
        .collect();
    let (size, required_templates, required_names) = (
        operation.after_bytes().len(),
        operation.report().validated_template_references.len(),
        operation.report().validated_name_references.len(),
    );
    let backup = if install || out.is_some() {
        operation
            .save_plan(&target, out.as_deref())?
            .apply()?
            .backup
    } else {
        None
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"target":path,"edits":descriptions,
        "mode":if install { "installed" } else if out.is_some() { "staged" } else { "dry_run" },
        "out":out,"before_bytes":bytes.len(),"after_bytes":size,"changes":classes,
        "required_templates":required_templates,"required_names":required_names,"backup":backup}))?
    );
    Ok(())
}
