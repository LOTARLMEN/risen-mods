//! Read-only gCStateGraph_PS survey over the mounted corpus: object tree (states, actions,
//! transitions, event filters), class-data layouts, values, entity references, owners
//! (notes/gameplay-stategraph-review.md).
use risen_formats::{
    bin_io::Reader,
    lrent::Lrent,
    property_sets::state_graph::check_state_graph_schema,
    props::{ClassData, PropertyObject},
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
    /// check_state_graph_schema results; tolerated stock shapes of valid sets.
    schema: Counts,
    /// Class -> header "v.. class_v.. u1.. u2.. u3.. u4.. u5..".
    headers: BTreeMap<String, Counts>,
    /// Class -> property layout.
    layouts: BTreeMap<String, Counts>,
    /// Class -> class-data shape.
    class_data: BTreeMap<String, Counts>,
    /// "class.field" -> value summary.
    values: BTreeMap<String, Counts>,
    /// Class nesting "parent > child".
    nesting: Counts,
    states_per_set: Counts,
    actions_per_state: Counts,
    transitions_per_state: Counts,
    /// Default/OnEnter/transition targets vs state names.
    names: Counts,
    /// Entity references by place (self/local/external/missing/ambiguous).
    entity_refs: Counts,
    /// DefaultState values that name no state, with the set's state names.
    default_unmatched: Counts,
    owner_save: Counts,
    owner_classes: Counts,
    errors: Counts,
    samples: BTreeMap<String, String>,
}

fn bump(map: &mut Counts, key: impl Into<String>) {
    *map.entry(key.into()).or_default() += 1;
}

struct Ctx<'a> {
    strings: &'a [String],
    refs: &'a references::Index,
    document: &'a str,
    entity: usize,
    place: String,
    /// State names of the current set, and names used as targets.
    state_names: Vec<String>,
    targets: Vec<(String, String)>,
    /// TriggerTargets length and the target indices used by actions.
    trigger_count: Option<usize>,
    indices: Vec<(String, i64)>,
}

fn entity_place(ctx: &Ctx, guid: [u8; 16]) -> String {
    match ctx.refs.resolve(references::Key {
        namespace: references::Namespace::Entity,
        guid,
    }) {
        references::Resolution::Missing => "missing".into(),
        references::Resolution::Ambiguous(_) => "ambiguous".into(),
        references::Resolution::Unique(node) => {
            if node.document == ctx.document && node.entity == ctx.entity {
                "self".into()
            } else if node.document == ctx.document {
                "local".into()
            } else {
                "external".into()
            }
        }
    }
}

fn summarize(s: &mut Survey, ctx: &mut Ctx, key: &str, ty: &str, value: &Value) {
    let text = match value {
        Value::EntityProxy(Some(id)) => {
            let ns = if ty == "eCTemplateEntityProxy" {
                references::Namespace::Template
            } else {
                references::Namespace::Entity
            };
            let place = if ns == references::Namespace::Entity {
                entity_place(ctx, id.guid)
            } else {
                match ctx.refs.resolve(references::Key {
                    namespace: ns,
                    guid: id.guid,
                }) {
                    references::Resolution::Unique(n) => {
                        format!("template {}", n.classes.join("+"))
                    }
                    _ => "template unresolved".into(),
                }
            };
            bump(&mut s.entity_refs, format!("{key}: {place}"));
            if place == "missing" {
                s.samples
                    .entry(format!("missing {key}"))
                    .or_insert(ctx.place.clone());
            }
            format!("Some({place})")
        }
        Value::ReferenceArray(items) => {
            for item in items {
                match item.body() {
                    Some(body) => {
                        bump(&mut s.nesting, format!("{key} > {}", body.type_name()));
                        object_value(s, ctx, body);
                    }
                    None => bump(&mut s.nesting, format!("{key} > (empty)")),
                }
            }
            format!("ReferenceArray n={}", items.len().min(8))
        }
        Value::Array(items) => {
            let element = format!("{key}[]");
            for item in items {
                summarize(s, ctx, &element, "eCEntityProxy", &item.value);
            }
            if key == "gCStateGraph_PS.TriggerTargets" {
                ctx.trigger_count = Some(items.len());
            }
            format!("Array n={}", items.len().min(8))
        }
        Value::Object(o) => {
            object_value(s, ctx, o);
            format!("Object {}", o.type_name())
        }
        Value::String(t) | Value::StringProxy(Some(t)) => {
            if key.ends_with("Name") || key.contains("State") {
                ctx.targets.push((key.into(), t.clone()));
            }
            if t.is_empty() {
                "\"\"".into()
            } else if key.contains("Script") || key.contains("Ani") || key.contains("Effect") {
                format!("{t:?}")
            } else {
                "text".into()
            }
        }
        Value::Integer(n) if key.ends_with("TargetIndex") => {
            ctx.indices.push((key.into(), *n));
            n.to_string()
        }
        Value::Integer(n) => match n {
            -10..=10 => n.to_string(),
            _ => "|n|>10".into(),
        },
        Value::Float(f) => {
            if *f == 0.0 || *f == 1.0 || *f == -1.0 {
                f.to_string()
            } else {
                "float".into()
            }
        }
        Value::Opaque { type_name, bytes } => format!("Opaque {type_name} {}b", bytes.len()),
        v => {
            let t = format!("{v:?}");
            if t.len() > 80 { t[..80].into() } else { t }
        }
    };
    bump(s.values.entry(key.into()).or_default(), text);
}

fn object_value(s: &mut Survey, ctx: &mut Ctx, o: &ObjectValue) {
    let class = o.type_name().to_string();
    bump(
        s.headers.entry(class.clone()).or_default(),
        format!("objv{} propsv{}", o.version(), o.properties_version()),
    );
    let layout: Vec<_> = o
        .fields()
        .iter()
        .map(|f| format!("{}:{}:v{}", f.name(), f.type_name(), f.version()))
        .collect();
    bump(
        s.layouts.entry(class.clone()).or_default(),
        layout.join(","),
    );
    let data: String = o.class_data().iter().map(|b| format!("{b:02x}")).collect();
    bump(
        s.class_data.entry(class.clone()).or_default(),
        format!("raw {data}"),
    );
    for f in o.fields() {
        let key = format!("{class}.{}", f.name());
        summarize(s, ctx, &key, f.type_name(), f.value());
    }
}

fn objects(
    s: &mut Survey,
    ctx: &mut Ctx,
    parent: &str,
    r: &mut Reader,
) -> Result<usize, Box<dyn std::error::Error>> {
    let n = r.u32()? as usize;
    for _ in 0..n {
        let child = PropertyObject::read(r, ctx.strings)?;
        bump(
            &mut s.nesting,
            format!("{parent} > {}", child.class(ctx.strings)),
        );
        object(s, ctx, &child)?;
    }
    Ok(n)
}

fn object(
    s: &mut Survey,
    ctx: &mut Ctx,
    o: &PropertyObject,
) -> Result<(), Box<dyn std::error::Error>> {
    let strings = ctx.strings;
    let Some(body) = o.body.as_ref() else {
        bump(&mut s.errors, "empty object");
        return Ok(());
    };
    let class = o.class(strings).to_string();
    bump(
        s.headers.entry(class.clone()).or_default(),
        format!(
            "v{} class_v{} u1={} u2={} u3={} u4={} u5={} props_v{}",
            o.version,
            body.class_version,
            body.unknown1,
            body.unknown2,
            body.unknown3,
            body.unknown4,
            body.unknown5,
            body.props.version
        ),
    );
    let layout: Vec<_> = body
        .props
        .list
        .iter()
        .map(|p| {
            format!(
                "{}:{}:v{}",
                strings[p.name.0 as usize], strings[p.ty.0 as usize], p.version
            )
        })
        .collect();
    bump(
        s.layouts.entry(class.clone()).or_default(),
        layout.join(","),
    );
    for p in &body.props.list {
        let name = &strings[p.name.0 as usize];
        let ty = &strings[p.ty.0 as usize];
        let key = format!("{class}.{name}");
        if name == "States" {
            bump(
                s.values
                    .entry("gCStateGraph_PS.States raw".into())
                    .or_default(),
                p.value
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>(),
            );
        }
        match p.typed(strings) {
            Ok(v) => summarize(s, ctx, &key, ty, &v),
            Err(e) => bump(&mut s.errors, format!("{key}: {e}")),
        }
    }
    let ClassData::Raw(raw) = &body.data else {
        bump(s.class_data.entry(class).or_default(), "not raw");
        return Ok(());
    };
    let mut r = Reader::new(raw);
    let shape = if class == "gCStateGraph_PS" {
        let v = r.u16()?;
        let n = objects(s, ctx, &class, &mut r)?;
        bump(&mut s.states_per_set, n.min(20).to_string());
        format!("u16 {v}, objects")
    } else if class == "gCStateGraphState" {
        let v = r.u16()?;
        let rect = r.bytes(16)?;
        let rect: Vec<i32> = rect
            .chunks(4)
            .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        let rect = if rect.iter().all(|&x| x == 0) {
            "zero"
        } else {
            "set"
        };
        let n = objects(s, ctx, &class, &mut r)?;
        bump(&mut s.actions_per_state, n.min(20).to_string());
        let t = r.u32()?;
        bump(&mut s.transitions_per_state, t.min(20).to_string());
        let mut tv = Counts::new();
        for _ in 0..t {
            let v = r.u16()?;
            let i = r.u16()? as usize;
            bump(&mut tv, format!("v{v}"));
            let target = strings
                .get(i)
                .cloned()
                .unwrap_or_else(|| "<bad index>".into());
            ctx.targets.push(("transition".into(), target));
        }
        format!("u16 {v}, rect {rect}, actions, transitions {tv:?}")
    } else if class.starts_with("gCStateGraphAction") {
        let v = r.u16()?;
        objects(s, ctx, &class, &mut r)?;
        format!("u16 {v}, objects")
    } else {
        let data: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        r.bytes(raw.len())?;
        format!("raw {data}")
    };
    if r.remaining() != 0 {
        bump(
            &mut s.errors,
            format!("{class}: trailing {} bytes", r.remaining()),
        );
    }
    bump(s.class_data.entry(class.clone()).or_default(), shape);
    if class == "gCStateGraphState"
        && let Some(p) = body.props.get(strings, "Name")
        && let Ok(Value::String(t)) = p.typed(strings)
    {
        ctx.state_names.push(t);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("state_graph_survey GAME")?;
    let vfs = GameVfs::open(&game)?;
    let refs = references::Index::from_vfs(&vfs, "data/common/projects")?;
    let mut s = Survey::default();
    for entry in vfs
        .files("data/common/projects", ".lrent")
        .chain(vfs.files("data/common/templates", ".tple"))
    {
        let bytes = vfs.read(entry)?;
        let layer = entry.path.to_ascii_lowercase().ends_with(".lrent");
        let (strings, owners, saves): (Vec<String>, Vec<Vec<PropertyObject>>, Vec<String>) =
            if layer {
                let l = Lrent::read(&bytes)?;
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
        for (at, sets) in owners.iter().enumerate() {
            let Some(graph) = sets.iter().find(|o| o.class(&strings) == "gCStateGraph_PS") else {
                continue;
            };
            s.sets += 1;
            if layer {
                s.layer_sets += 1;
            } else {
                s.template_sets += 1;
            }
            bump(&mut s.owner_save, saves[at].clone());
            let classes: Vec<_> = sets.iter().map(|o| o.class(&strings)).collect();
            bump(&mut s.owner_classes, classes.join(","));
            let mut ctx = Ctx {
                strings: &strings,
                refs: &refs,
                document: &entry.path,
                entity: at,
                place: format!("{}#{at}", entry.path),
                state_names: Vec::new(),
                targets: Vec::new(),
                trigger_count: None,
                indices: Vec::new(),
            };
            match check_state_graph_schema(graph, &strings) {
                Ok(data) => {
                    bump(&mut s.schema, "valid");
                    if !data.default_resolves() {
                        bump(&mut s.schema, "valid: DefaultState names no state");
                    }
                    if data.out_of_range_indices() > 0 {
                        bump(&mut s.schema, "valid: target index outside TriggerTargets");
                    }
                    if data.trigger_targets.iter().any(Option::is_none) {
                        bump(&mut s.schema, "valid: null TriggerTargets entry");
                    }
                }
                Err(e) => {
                    s.samples
                        .entry(format!("schema {e}"))
                        .or_insert(ctx.place.clone());
                    bump(&mut s.schema, format!("refused: {e}"));
                }
            }
            if let Err(e) = object(&mut s, &mut ctx, graph) {
                bump(&mut s.errors, format!("set: {e}"));
                s.samples
                    .entry(format!("error {e}"))
                    .or_insert(ctx.place.clone());
            }
            let count = ctx.trigger_count.unwrap_or(0);
            for (key, index) in std::mem::take(&mut ctx.indices) {
                let range = match index {
                    -1 => "-1 (all targets)".to_string(),
                    i if i < -1 => "below -1".into(),
                    i if (i as usize) < count => "in range".into(),
                    _ => {
                        s.samples
                            .entry(format!("index out of range {key}"))
                            .or_insert(format!("{} {index}/{count}", ctx.place));
                        "out of range".into()
                    }
                };
                bump(&mut s.names, format!("{key}: {range}"));
            }
            let names = std::mem::take(&mut ctx.state_names);
            let mut sorted = names.clone();
            sorted.sort();
            sorted.dedup();
            if sorted.len() != names.len() {
                bump(&mut s.names, "duplicate state names");
            }
            for (key, target) in std::mem::take(&mut ctx.targets) {
                if key.ends_with(".Name") && key.starts_with("gCStateGraphState") {
                    continue;
                }
                let found = if target.is_empty() {
                    "empty"
                } else if names.iter().any(|n| n == &target) {
                    "state"
                } else if names.iter().any(|n| n.eq_ignore_ascii_case(&target)) {
                    "state (case differs)"
                } else {
                    s.samples
                        .entry(format!("unmatched {key}"))
                        .or_insert(format!("{} {target:?}", ctx.place));
                    if key == "gCStateGraph_PS.DefaultState" {
                        bump(&mut s.default_unmatched, format!("{target:?} in {names:?}"));
                    }
                    "no such state"
                };
                bump(&mut s.names, format!("{key}: {found}"));
            }
        }
    }
    println!("{}", serde_json::to_string_pretty(&s)?);
    Ok(())
}
