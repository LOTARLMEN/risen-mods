//! Read-only Item/Interaction prerequisites and template-target shapes in the mounted corpus.
use risen_formats::{
    bin_io::Reader,
    lrent::Lrent,
    property_sets::{self, ResourceKind, ResourceRef, Resources},
    props::{ClassData, PropertyObject},
    references::{self, Resolution},
    tple::Tple,
    value::Value,
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Default, Serialize)]
struct Survey {
    files: usize,
    owners: BTreeMap<String, usize>,
    item_icons: BTreeMap<String, usize>,
    item_state: BTreeMap<String, usize>,
    icon_resources: BTreeMap<String, usize>,
    icon_refusals: BTreeMap<String, String>,
    interactions: BTreeMap<String, usize>,
    interaction_fields: BTreeMap<String, BTreeMap<String, usize>>,
    template_targets: BTreeMap<String, usize>,
    non_item_target_samples: BTreeMap<String, String>,
    /// check_base_schema over every Item/Interaction set: "class ok" or "class: error".
    base_schema: BTreeMap<String, usize>,
    legacy_focus_priority: BTreeMap<String, usize>,
    /// Owner-level state next to Item: template flags, layer geometry flag vs offline policy.
    owner_flags: BTreeMap<String, usize>,
}
impl Survey {
    fn owner(
        &mut self,
        objects: &[&PropertyObject],
        strings: &[String],
        saved: Option<u8>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let get = |class: &str, field: &str| {
            objects
                .iter()
                .find(|o| o.class(strings) == class)
                .and_then(|o| o.body.as_ref())
                .and_then(|b| b.props.typed(strings, field).ok())
        };
        let item = objects.iter().any(|o| o.class(strings) == "gCItem_PS");
        for object in objects
            .iter()
            .filter(|o| matches!(o.class(strings), "gCItem_PS" | "gCInteraction_PS"))
        {
            let class = object.class(strings);
            let key = match property_sets::check_base_schema(object, strings) {
                Ok(()) => format!("{class} ok"),
                Err(e) => format!("{class}: {e}"),
            };
            *self.base_schema.entry(key).or_default() += 1;
            let body = object.body.as_ref().unwrap();
            if class == "gCInteraction_PS" && body.class_version < 88 {
                *self
                    .legacy_focus_priority
                    .entry(format!(
                        "version={} {:?}",
                        body.class_version,
                        body.props.typed(strings, "FocusPriority").ok()
                    ))
                    .or_default() += 1;
            }
        }
        if let Some(interaction) = objects
            .iter()
            .find(|o| o.class(strings) == "gCInteraction_PS")
        {
            let key = format!(
                "Item={item} NPC={} Inventory={} UseType={:?} ItemUse={:?}",
                objects.iter().any(|o| o.class(strings) == "gCNPC_PS"),
                objects.iter().any(|o| o.class(strings) == "gCInventory_PS"),
                get("gCInteraction_PS", "UseType"),
                get("gCItem_PS", "UseType")
            );
            *self.owners.entry(key).or_default() += 1;
            let body = interaction.body.as_ref().unwrap();
            let ClassData::Raw(raw) = &body.data else {
                return Err("non-raw interaction".into());
            };
            let mut reader = Reader::new(raw);
            let version = reader.u16()?;
            let count = reader.u32()?;
            for _ in 0..count {
                let object = PropertyObject::read(&mut reader, strings)?;
                let nested = object.body.as_ref().ok_or("empty nested interaction")?;
                let data = match &nested.data {
                    ClassData::Raw(raw) => raw,
                    _ => return Err("non-raw nested interaction".into()),
                };
                *self
                    .interactions
                    .entry(format!(
                        "owner={version}, class={}, version={}, data={data:?}",
                        object.class(strings),
                        nested.class_version
                    ))
                    .or_default() += 1;
                for p in &nested.props.list {
                    *self
                        .interaction_fields
                        .entry(strings[p.name.0 as usize].clone())
                        .or_default()
                        .entry(strings[p.ty.0 as usize].clone())
                        .or_default() += 1;
                }
            }
            assert_eq!(reader.remaining(), 0);
        }
        if item {
            if let Some(Value::String(icon)) = get("gCItem_PS", "IconImage") {
                *self.item_icons.entry(icon).or_default() += 1;
            }
            let body = objects
                .iter()
                .find(|o| o.class(strings) == "gCItem_PS")
                .unwrap()
                .body
                .as_ref()
                .unwrap();
            let ClassData::Raw(raw) = &body.data else {
                unreachable!()
            };
            *self
                .item_state
                .entry(format!(
                    "version={} data={raw:?} saved={saved:?}",
                    body.class_version
                ))
                .or_default() += 1;
        }
        Ok(())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("gameplay_base_survey GAME")?;
    let mut vfs = GameVfs::open(&game)?;
    let mut survey = Survey::default();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let written = if entry.path.to_ascii_lowercase().ends_with(".lrent") {
            let l = Lrent::read(&bytes)?;
            for e in l.entities() {
                let classes: Vec<_> = e
                    .property_sets
                    .iter()
                    .map(|s| s.object.class(l.strings()))
                    .collect();
                let policy = classes.iter().any(|c| {
                    matches!(
                        *c,
                        "eCMesh_PS"
                            | "eCAnimation_PS"
                            | "eCCollisionShape_PS"
                            | "eCSpeedTree_PS"
                            | "gCNPC_PS"
                            | "gCItem_PS"
                    )
                });
                *survey
                    .owner_flags
                    .entry(format!(
                        "layer Item={} b3={} policy={} saved={:?}",
                        classes.contains(&"gCItem_PS"),
                        e.unknown_b3,
                        u8::from(policy),
                        e.save_game_relevant
                    ))
                    .or_default() += 1;
                survey.owner(
                    &e.property_sets
                        .iter()
                        .map(|s| &s.object)
                        .collect::<Vec<_>>(),
                    l.strings(),
                    e.save_game_relevant,
                )?;
            }
            l.write()
        } else {
            let t = Tple::read(&bytes)?;
            for e in &t.entities {
                *survey
                    .owner_flags
                    .entry(format!(
                        "template Item={} Interaction={} flags={:?}",
                        e.sets
                            .iter()
                            .any(|s| s.object.class(t.strings()) == "gCItem_PS"),
                        e.sets
                            .iter()
                            .any(|s| s.object.class(t.strings()) == "gCInteraction_PS"),
                        e.flags
                    ))
                    .or_default() += 1;
                survey.owner(
                    &e.sets.iter().map(|s| &s.object).collect::<Vec<_>>(),
                    t.strings(),
                    None,
                )?;
            }
            t.write()
        };
        assert_eq!(written, bytes, "{}", entry.path);
        survey.files += 1;
    }
    for (icon, owners) in &survey.item_icons {
        if icon.is_empty() {
            continue;
        }
        let reference = ResourceRef {
            class_name: "gCItem_PS".into(),
            field: "IconImage".into(),
            kind: ResourceKind::GuiBitmap,
            name: icon.clone(),
        };
        match vfs.resource(&reference) {
            Ok(resource) => {
                *survey.icon_resources.entry(resource).or_default() += owners;
            }
            Err(error) => {
                survey.icon_refusals.insert(icon.clone(), error);
            }
        }
    }
    let index = references::Index::from_vfs(&vfs, "data/common/projects")?;
    for reference in index.references().iter().filter(|r| {
        r.source.field.contains("/gCItem_PS/") || r.source.field.contains("/gCRecipe_PS/")
    }) {
        let field = reference
            .source
            .field
            .split('/')
            .find(|p| p.starts_with("properties["))
            .unwrap_or("raw");
        let (class, sample) = match index.resolve(reference.target) {
            Resolution::Unique(node) if node.classes.iter().any(|c| c == "gCItem_PS") => {
                ("Item", None)
            }
            Resolution::Unique(node) => (
                "NoItem",
                Some(format!(
                    "{}#{} {:?}",
                    node.document, node.entity, node.classes
                )),
            ),
            Resolution::Missing => ("Missing", None),
            Resolution::Ambiguous(_) => ("Ambiguous", None),
        };
        *survey
            .template_targets
            .entry(format!("{field} -> {class}"))
            .or_default() += 1;
        if let Some(sample) = sample {
            survey
                .non_item_target_samples
                .entry(field.into())
                .or_insert(sample);
        }
    }
    println!("{}", serde_json::to_string_pretty(&survey)?);
    Ok(())
}
