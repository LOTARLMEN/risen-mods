//! Read-only gCInventory_PS survey over the mounted corpus: class-data layout, stack and slot
//! records, template targets, owners (notes/gameplay-inventory-review.md).
use risen_formats::{
    lrent::Lrent,
    property_sets::inventory::{check_inventory_schema, parse_inventory},
    props::ClassData,
    references,
    tple::Tple,
    value::{ObjectValue, Value},
    vfs::GameVfs,
};
use serde::Serialize;
use std::collections::BTreeMap;

type Counts = BTreeMap<String, usize>;

#[derive(Default, Serialize)]
struct Survey {
    sets: usize,
    layer_sets: usize,
    template_sets: usize,
    parse: Counts,
    /// check_inventory_schema results.
    schema: Counts,
    amount_max: i64,
    class_version: Counts,
    set_fields: Counts,
    stack_flag: Counts,
    stacks_per_set: Counts,
    slots_per_set: Counts,
    stack_headers: Counts,
    stack_layouts: Counts,
    /// Field values per "record.field"; templates are reported by target class.
    values: BTreeMap<String, Counts>,
    slot_headers: Counts,
    slot_layouts: Counts,
    slot_index: Counts,
    /// Slot order/duplicates and agreement with equipped stacks.
    slot_order: Counts,
    equip: Counts,
    owner_save: Counts,
    owner_classes: Counts,
    /// "index: template name prefix" for slot records (names truncated at the first '_' group).
    slot_templates: Counts,
    /// Item Category of stack and slot targets.
    target_category: Counts,
    /// Interaction script values per owner Inventory presence: script -> [with, without]. Only
    /// scripts used by at least one Inventory owner (owner rule for removal/Interaction edits).
    inventory_scripts: BTreeMap<String, [usize; 2]>,
    /// Owners with gCNPC_PS but no gCInventory_PS (the NPC owner rule refuses removal).
    npc_without_inventory: Vec<String>,
    samples: BTreeMap<String, String>,
}

fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}

fn template_class(refs: &references::Index, value: &Value) -> String {
    match value {
        Value::EntityProxy(Some(id)) => match refs.require(references::Key {
            namespace: references::Namespace::Template,
            guid: id.guid,
        }) {
            Ok(node) => format!(
                "template item={}",
                node.classes.iter().any(|c| c == "gCItem_PS")
            ),
            Err(_) => "unresolved template".into(),
        },
        other => format!("{other:?}"),
    }
}

fn record(s: &mut Survey, refs: &references::Index, kind: &str, o: &ObjectValue, at: &str) {
    let header = format!(
        "v{} props_v{} class_data={}",
        o.version(),
        o.properties_version(),
        o.class_data()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    let layout: Vec<_> = o
        .fields()
        .iter()
        .map(|f| format!("{}:{}:v{}", f.name(), f.type_name(), f.version()))
        .collect();
    let (headers, layouts) = if kind == "stack" {
        (&mut s.stack_headers, &mut s.stack_layouts)
    } else {
        (&mut s.slot_headers, &mut s.slot_layouts)
    };
    bump(headers, header);
    let layout = layout.join(",");
    s.samples
        .entry(format!("{kind} {layout}"))
        .or_insert(at.into());
    bump(layouts, layout);
    for f in o.fields() {
        let text = match f.value() {
            v @ Value::EntityProxy(_) if f.type_name() == "eCTemplateEntityProxy" => {
                template_class(refs, v)
            }
            Value::EntityProxy(Some(_)) => "Some(entity)".into(),
            Value::Integer(n) if f.name() == "Amount" => match n {
                i64::MIN..=-1 => "negative".into(),
                0..=10 => n.to_string(),
                11..=100 => "11..100".into(),
                _ => ">100".into(),
            },
            v => format!("{v:?}"),
        };
        bump(
            s.values.entry(format!("{kind}.{}", f.name())).or_default(),
            text,
        );
    }
}

fn field<'a>(o: &'a ObjectValue, name: &str) -> Option<&'a Value> {
    o.fields()
        .iter()
        .find(|f| f.name() == name)
        .map(|f| f.value())
}

/// Script values of the owner's Interaction root fields and nested gCInteraction accessors.
fn interaction_scripts(
    interaction: &risen_formats::props::PropertyObject,
    strings: &[String],
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let body = interaction.body.as_ref().unwrap();
    let mut out = Vec::new();
    let mut add =
        |props: &risen_formats::props::Properties| -> Result<(), Box<dyn std::error::Error>> {
            for p in &props.list {
                if let Value::String(text) | Value::StringProxy(Some(text)) = p.typed(strings)?
                    && !text.is_empty()
                {
                    out.push(text);
                }
            }
            Ok(())
        };
    add(&body.props)?;
    let ClassData::Raw(raw) = &body.data else {
        return Ok(out);
    };
    let mut reader = risen_formats::bin_io::Reader::new(raw);
    reader.u16()?;
    for _ in 0..reader.u32()? {
        let nested = risen_formats::props::PropertyObject::read(&mut reader, strings)?;
        add(&nested.body.as_ref().unwrap().props)?;
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("inventory_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut s = Survey::default();
    let mut scripts: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let layer = entry.path.to_ascii_lowercase().ends_with(".lrent");
        let (strings, owners, saves): (
            Vec<String>,
            Vec<Vec<risen_formats::props::PropertyObject>>,
            Vec<String>,
        ) = if layer {
            let l = Lrent::read(&bytes)?;
            assert_eq!(l.write(), bytes);
            let o = l
                .entities()
                .iter()
                .map(|e| e.property_sets.iter().map(|s| s.object.clone()).collect())
                .collect();
            let saves = l
                .entities()
                .iter()
                .map(|e| format!("layer SaveGameRelevant={:?}", e.save_game_relevant))
                .collect();
            (l.strings().to_vec(), o, saves)
        } else {
            let t = Tple::read(&bytes)?;
            assert_eq!(t.write(), bytes);
            let o = t
                .entities
                .iter()
                .map(|e| e.sets.iter().map(|s| s.object.clone()).collect())
                .collect();
            let saves = t
                .entities
                .iter()
                .map(|e| format!("template flags={:?}", e.flags))
                .collect();
            (t.strings().to_vec(), o, saves)
        };
        for (at, objects) in owners.iter().enumerate() {
            let has = objects.iter().any(|o| o.class(&strings) == "gCInventory_PS");
            if !has && objects.iter().any(|o| o.class(&strings) == "gCNPC_PS") {
                s.npc_without_inventory.push(format!("{}#{at}", entry.path));
            }
            if let Some(interaction) = objects
                .iter()
                .find(|o| o.class(&strings) == "gCInteraction_PS")
            {
                let mut names = interaction_scripts(interaction, &strings)?;
                names.sort();
                names.dedup();
                for name in names {
                    scripts.entry(name).or_default()[usize::from(!has)] += 1;
                }
            }
            let Some(inventory) = objects
                .iter()
                .find(|o| o.class(&strings) == "gCInventory_PS")
            else {
                continue;
            };
            let place = format!("{}#{at}", entry.path);
            s.sets += 1;
            if layer {
                s.layer_sets += 1;
            } else {
                s.template_sets += 1;
            }
            bump(&mut s.owner_save, saves[at].clone());
            let classes: Vec<_> = objects.iter().map(|o| o.class(&strings)).collect();
            bump(&mut s.owner_classes, classes.join(","));
            let body = inventory.body.as_ref().unwrap();
            bump(&mut s.class_version, body.class_version.to_string());
            for p in &body.props.list {
                bump(
                    &mut s.set_fields,
                    format!(
                        "{}:{}={:?}",
                        strings[p.name.0 as usize],
                        strings[p.ty.0 as usize],
                        p.typed(&strings)?
                    ),
                );
            }
            let ClassData::Raw(raw) = &body.data else {
                bump(&mut s.parse, "class data not raw");
                continue;
            };
            let data = match parse_inventory(raw, &strings) {
                Ok(data) => data,
                Err(e) => {
                    s.samples.entry(format!("refused {e}")).or_insert(place);
                    bump(&mut s.parse, format!("refused: {e}"));
                    continue;
                }
            };
            bump(&mut s.parse, "ok");
            match check_inventory_schema(inventory, &strings) {
                Ok(_) => bump(&mut s.schema, "valid"),
                Err(e) => {
                    s.samples
                        .entry(format!("schema {e}"))
                        .or_insert(place.clone());
                    bump(&mut s.schema, format!("refused: {e}"));
                }
            }
            for stack in &data.stacks {
                if let Some(Value::Integer(n)) = field(stack, "Amount") {
                    s.amount_max = s.amount_max.max(*n);
                }
            }
            bump(&mut s.stack_flag, data.stack_flag.to_string());
            bump(&mut s.stacks_per_set, data.stacks.len().min(20).to_string());
            bump(
                &mut s.slots_per_set,
                format!(
                    "v{} flag={:?} n={}",
                    data.slot_version,
                    data.slot_flag,
                    data.slots.len()
                ),
            );
            for stack in &data.stacks {
                record(&mut s, &refs, "stack", stack, &place);
            }
            let mut previous = None;
            for (index, slot) in &data.slots {
                if let Some(Value::EntityProxy(Some(id))) = field(slot, "Template")
                    && let Ok(node) = refs.require(references::Key {
                        namespace: references::Namespace::Template,
                        guid: id.guid,
                    })
                {
                    let prefix: Vec<_> = node.name.split('_').take(2).collect();
                    bump(
                        &mut s.slot_templates,
                        format!("{index}: {}", prefix.join("_")),
                    );
                }
                bump(&mut s.slot_index, index.to_string());
                record(&mut s, &refs, "slot", slot, &place);
                if previous.is_some_and(|p| p >= *index) {
                    bump(&mut s.slot_order, "not strictly increasing");
                }
                previous = Some(*index);
            }
            // Equipped stacks vs slot records (by EquipSlot value and template).
            for stack in &data.stacks {
                let Some(Value::Enum { value, .. }) = field(stack, "EquipSlot") else {
                    continue;
                };
                if *value == 0 {
                    continue;
                }
                let template = field(stack, "Template");
                let slot = data.slots.iter().find(|(i, _)| *i == *value);
                let key = match slot {
                    None => format!("equip {value}: no slot"),
                    Some((_, slot)) if field(slot, "Template") == template => {
                        format!("equip {value}: slot template matches")
                    }
                    Some(_) => format!("equip {value}: slot template differs"),
                };
                bump(&mut s.equip, key);
            }
            for (index, slot) in &data.slots {
                let template = field(slot, "Template");
                let equipped = data.stacks.iter().any(|stack| {
                    matches!(field(stack, "EquipSlot"), Some(Value::Enum { value, .. }) if value == index)
                        && field(stack, "Template") == template
                });
                bump(
                    &mut s.equip,
                    format!("slot {index}: matching equipped stack={equipped}"),
                );
            }
        }
    }
    s.inventory_scripts = scripts.into_iter().filter(|(_, n)| n[0] > 0).collect();
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
