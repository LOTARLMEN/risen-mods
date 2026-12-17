//! Mounted presence census for reviewed non-corpus editor callback families.
#[path = "census/mod.rs"]
mod census;
use risen_formats::vfs::GameVfs;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Report {
    files: usize,
    owners: usize,
    sets: usize,
    classes: BTreeMap<String, usize>,
    all_owner_classes: BTreeMap<String, usize>,
    scope: &'static str,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("editor_boundary_survey GAME")?;
    let vfs = GameVfs::open(game)?;
    let docs = census::documents(&vfs)?;
    let mut report = Report {
        files: docs.len(), owners: 0, sets: 0,
        classes: ["eCEditorEntityPropertySet", "eCVegetationBrush_PS", "gCDummyVisualBase_PS",
            "gCEditorEntityPropertySet", "gCEntityDummyVisual_PS", "gCPropertyDummyVisual_PS"]
            .into_iter().map(|c| (c.to_owned(), 0)).collect(),
        all_owner_classes: BTreeMap::new(),
        scope: "Exact mounted document presence census only. Absence does not establish schemas, callback inputs, caller output initialization or runtime behavior.",
    };
    for (path, doc) in &docs {
        for at in doc.owners() {
            report.owners += 1;
            for class in doc.classes(at) {
                report.sets += 1;
                if let Some(count) = report.classes.get_mut(&class) { *count += 1; }
                *report.all_owner_classes.entry(class).or_default() += 1;
            }
        }
        assert_eq!(vfs.read(vfs.find("data/common", path)?)?, doc.bytes(), "source changed: {path}");
    }
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
