//! gCStateGraph_PS (Game.dll OnRead 0x981d20 / OnWrite 0x981c80): strict read-only layout of
//! the state tree — states, actions, event filters, transitions
//! (notes/gameplay-stategraph-review.md).
use crate::{
    bin_io::Reader,
    props::{ClassData, Properties, PropertyObject},
    value::{ObjectValue, Value},
};
#[cfg(test)]
#[path = "state_graph_tests.rs"]
pub(super) mod tests;

pub type Result<T> = std::result::Result<T, String>;

const EVENT_TYPE: (&str, &str) = (
    "EventType",
    "bTPropertyContainer<enum gEStateGraphEventType>",
);
const EVENT_FILTER: (&str, &str) = (
    "EventFilter",
    "bTRefPtrArray<class gCStateGraphEventFilter *>",
);
const SCRIPT: &str = "eCScriptProxyScript";
/// (property name, type name) in stream order.
type Layout = &'static [(&'static str, &'static str)];
const FILTER_ARRAY: &str = "bTRefPropertyArray<class gCStateGraphEventFilter *>";

/// Reviewed action classes and their property layouts (corpus, all field versions 30). The
/// second layout of Trigger/Wait is legacy: `UntriggerOnExit` is not a native property name
/// (Game.dll registers `UnTriggerOnExit`), and the single old Wait has no WaitWhile* fields.
/// PauseAni/Stop/UnTrigger/Visibility exist natively but not in the corpus: unreviewed.
const ACTIONS: &[(&str, &[Layout])] = &[
    (
        "gCStateGraphActionCallScript",
        &[&[
            ("EnterScript", SCRIPT),
            ("ExitScript", SCRIPT),
            ("ProcessScript", SCRIPT),
            ("Wait", "bool"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionEventDispatcher",
        &[&[
            ("TriggerTargetIndex", "long"),
            ("DispatchEventSource", "bool"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionFollowState",
        &[&[
            ("InteruptCurrentState", "bool"),
            ("FollowStateName", "bCString"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionPlayAni",
        &[&[
            ("TimeOffset", "float"),
            ("Animation", "bCString"),
            ("Wait", "bool"),
            ("PauseAnimation", "bool"),
            ("StopAnimation", "bool"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionStartEffect",
        &[&[
            ("TimeOffset", "float"),
            ("Effect", "bCString"),
            ("StopEffect", "bool"),
            ("Wait", "bool"),
            ("Offset", "bCVector"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionTrigger",
        &[
            &[
                ("TimeOffset", "float"),
                ("TriggerTargetIndex", "long"),
                ("UnTriggerOnExit", "bool"),
                EVENT_TYPE,
                EVENT_FILTER,
            ],
            &[
                ("TimeOffset", "float"),
                ("TriggerTargetIndex", "long"),
                ("UntriggerOnExit", "bool"),
                EVENT_TYPE,
                EVENT_FILTER,
            ],
        ],
    ),
    (
        "gCStateGraphActionTriggerState",
        &[&[
            ("TimeOffset", "float"),
            ("TriggerStateTargetIndex", "long"),
            ("TriggerStateName", "bCString"),
            EVENT_TYPE,
            EVENT_FILTER,
        ]],
    ),
    (
        "gCStateGraphActionWait",
        &[
            &[
                ("WaitTime", "float"),
                ("WaitWhileTouching", "bool"),
                ("WaitWhileTriggered", "bool"),
                EVENT_TYPE,
                EVENT_FILTER,
            ],
            &[("WaitTime", "float"), EVENT_TYPE, EVENT_FILTER],
        ],
    ),
];

/// Reviewed event filter classes (corpus). CollisionShape/IsEntity/Template exist natively
/// but not in the corpus: unreviewed.
const FILTERS: &[(&str, Layout)] = &[
    (
        "gCStateGraphEventFilterDamageAmount",
        &[("DamageAmount", "int")],
    ),
    ("gCStateGraphEventFilterIsNPC", &[]),
    ("gCStateGraphEventFilterIsPlayer", &[]),
    ("gCStateGraphEventFilterScript", &[("Script", SCRIPT)]),
];

/// gCStateGraph_PS layouts: current (734 sets) and two older ones without the event filter
/// arrays (and without the scripts) — 1 set each.
const GRAPH_LAYOUTS: &[Layout] = &[
    &[
        ("States", "bTRefPtrArray<class gCStateGraphState *>"),
        ("DefaultState", "bCString"),
        ("TriggerTargets", "bTObjArray<class eCEntityProxy>"),
        ("OnEnterState", SCRIPT),
        ("OnExitState", SCRIPT),
        ("TriggerEventFilter", FILTER_ARRAY),
        ("TouchEventFilter", FILTER_ARRAY),
    ],
    &[
        ("States", "bTRefPtrArray<class gCStateGraphState *>"),
        ("DefaultState", "bCString"),
        ("TriggerTargets", "bTObjArray<class eCEntityProxy>"),
        ("OnEnterState", SCRIPT),
        ("OnExitState", SCRIPT),
    ],
    &[
        ("States", "bTRefPtrArray<class gCStateGraphState *>"),
        ("DefaultState", "bCString"),
        ("TriggerTargets", "bTObjArray<class eCEntityProxy>"),
    ],
];

/// Highest gEStateGraphEventType (None, Trigger, Untrigger, Touch, Untouch, Damage in Game.dll).
const EVENT_TYPE_MAX: u32 = 5;

#[derive(Debug, Clone)]
pub struct Action {
    pub class: String,
    /// TriggerTargetIndex / TriggerStateTargetIndex; negative = every trigger target.
    pub target_index: Option<i64>,
    /// FollowStateName (own graph) or TriggerStateName (graph of the trigger targets).
    pub state_name: Option<String>,
    pub filters: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct State {
    pub name: String,
    pub actions: Vec<Action>,
    /// Target state names; each names a state of this graph.
    pub transitions: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct StateGraphData {
    pub states: Vec<State>,
    pub default_state: String,
    /// TriggerTargets entries; `None` = null proxy.
    pub trigger_targets: Vec<Option<[u8; 16]>>,
    pub touch_filters: Vec<String>,
    pub trigger_filters: Vec<String>,
}

impl StateGraphData {
    /// DefaultState names a state (otherwise the graph stays without a current state until a
    /// GoToState: OnProcess 0x983870 skips an unknown name).
    pub fn default_resolves(&self) -> bool {
        self.states.iter().any(|s| s.name == self.default_state)
    }
    /// Actions whose non-negative target index is outside TriggerTargets (the native
    /// TriggerState/Trigger readers bounds-check it, so these do nothing).
    pub fn out_of_range_indices(&self) -> usize {
        self.actions()
            .filter_map(|a| a.target_index)
            .filter(|&i| i >= 0 && i as usize >= self.trigger_targets.len())
            .count()
    }
    pub fn actions(&self) -> impl Iterator<Item = &Action> {
        self.states.iter().flat_map(|s| &s.actions)
    }
}

fn layout<'a>(props: &Properties, strings: &'a [String]) -> Vec<(&'a str, &'a str, u16)> {
    props
        .list
        .iter()
        .map(|p| {
            (
                strings.get(p.name.0 as usize).map_or("", String::as_str),
                strings.get(p.ty.0 as usize).map_or("", String::as_str),
                p.version,
            )
        })
        .collect()
}

fn same(actual: &[(&str, &str, u16)], expected: &[(&str, &str)]) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(&(n, t, v), &(en, et))| n == en && t == et && v == 30)
}

/// Object headers every nested corpus object has (PropertyObject::read fields).
fn header(object: &PropertyObject, strings: &[String], class: &str) -> Result<()> {
    let body = object
        .body
        .as_ref()
        .ok_or_else(|| format!("{class}: empty object"))?;
    if object.version != 1
        || (
            body.unknown1,
            body.unknown2,
            body.unknown3,
            body.unknown4,
            body.unknown5,
        ) != (1, 1, 1, 0, 201)
        || body.class_version != 1
        || body.props.version != 201
    {
        return Err(format!(
            "{}: unreviewed object header",
            object.class(strings)
        ));
    }
    Ok(())
}

fn typed(object: &PropertyObject, strings: &[String], name: &str) -> Result<Value> {
    let body = object.body.as_ref().unwrap();
    let p = body
        .props
        .get(strings, name)
        .ok_or_else(|| format!("{}: no {name}", object.class(strings)))?;
    p.typed(strings)
        .map_err(|e| format!("{}.{name}: {e}", object.class(strings)))
}

fn raw(object: &PropertyObject, strings: &[String]) -> Result<Vec<u8>> {
    match &object.body.as_ref().unwrap().data {
        ClassData::Raw(raw) => Ok(raw.clone()),
        _ => Err(format!("{}: class data must be raw", object.class(strings))),
    }
}

/// u32 count + nested objects; a count beyond the payload refuses before allocation.
fn objects(r: &mut Reader, strings: &[String], what: &str) -> Result<Vec<PropertyObject>> {
    let e = |e: crate::bin_io::ParseError| e.to_string();
    let count = r.u32().map_err(e)? as usize;
    // u16 version + u8 valid at least.
    if count > r.remaining() / 3 {
        return Err(format!("{what}: object count exceeds payload"));
    }
    (0..count)
        .map(|_| PropertyObject::read(r, strings).map_err(e))
        .collect()
}

fn finite(object: &PropertyObject, strings: &[String], name: &str) -> Result<()> {
    let ok = match typed(object, strings, name)? {
        Value::Float(f) => f.is_finite(),
        Value::Vector3(v) => v.iter().all(|f| f.is_finite()),
        _ => false,
    };
    if !ok {
        return Err(format!(
            "{}.{name}: expected a finite value",
            object.class(strings)
        ));
    }
    Ok(())
}

fn string(object: &PropertyObject, strings: &[String], name: &str) -> Result<String> {
    match typed(object, strings, name)? {
        Value::String(text) => Ok(text),
        _ => Err(format!("{}.{name}: expected string", object.class(strings))),
    }
}

/// Every non-enum, non-array field must decode to its declared kind.
fn decodes(object: &PropertyObject, strings: &[String]) -> Result<()> {
    let body = object.body.as_ref().unwrap();
    for p in &body.props.list {
        let name = strings.get(p.name.0 as usize).map_or("", String::as_str);
        if name == "EventFilter" {
            continue;
        }
        let value = p
            .typed(strings)
            .map_err(|e| format!("{}.{name}: {e}", object.class(strings)))?;
        if matches!(value, Value::Opaque { .. }) {
            return Err(format!("{}.{name}: undecoded value", object.class(strings)));
        }
    }
    Ok(())
}

/// Filter in class-data form (actions; Action OnRead 0x9782d0 casts to gCStateGraphEventFilter
/// and keeps null on a mismatch). Class data is `01 00` everywhere.
fn filter(object: &PropertyObject, strings: &[String]) -> Result<String> {
    let class = object.class(strings).to_string();
    let expected = FILTERS
        .iter()
        .find(|(c, _)| *c == class)
        .ok_or_else(|| format!("{class}: unreviewed event filter class"))?
        .1;
    header(object, strings, &class)?;
    if !same(
        &layout(&object.body.as_ref().unwrap().props, strings),
        expected,
    ) {
        return Err(format!("{class}: unreviewed field layout"));
    }
    decodes(object, strings)?;
    if raw(object, strings)? != [1, 0] {
        return Err(format!("{class}: unreviewed class data"));
    }
    Ok(class)
}

/// Filter in accessor form (gCStateGraph_PS Trigger/TouchEventFilter arrays).
fn filter_value(object: &ObjectValue) -> Result<String> {
    let class = object.type_name().to_string();
    let expected = FILTERS
        .iter()
        .find(|(c, _)| *c == class)
        .ok_or_else(|| format!("{class}: unreviewed event filter class"))?
        .1;
    let fields = object.fields();
    if object.version() != 1
        || object.properties_version() != 201
        || object.class_data() != [1, 0]
        || fields.len() != expected.len()
        || !fields
            .iter()
            .zip(expected)
            .all(|(f, &(n, t))| f.name() == n && f.type_name() == t && f.version() == 30)
        || fields
            .iter()
            .any(|f| matches!(f.value(), Value::Opaque { .. }))
    {
        return Err(format!("{class}: unreviewed accessor layout"));
    }
    Ok(class)
}

fn action(object: &PropertyObject, strings: &[String]) -> Result<Action> {
    let class = object.class(strings).to_string();
    // State OnRead 0x985680 casts to gCStateGraphAction and dereferences the result unchecked.
    let layouts = ACTIONS
        .iter()
        .find(|(c, _)| *c == class)
        .ok_or_else(|| format!("{class}: unreviewed state graph action class"))?
        .1;
    header(object, strings, &class)?;
    let body = object.body.as_ref().unwrap();
    let fields = layout(&body.props, strings);
    if !layouts.iter().any(|l| same(&fields, l)) {
        return Err(format!("{class}: unreviewed field layout"));
    }
    decodes(object, strings)?;
    // Filters live in the class data; the property itself is always empty.
    if !body
        .props
        .get(strings, "EventFilter")
        .unwrap()
        .value
        .is_empty()
    {
        return Err(format!("{class}: EventFilter property is not empty"));
    }
    match typed(object, strings, "EventType")? {
        Value::Enum { name, value }
            if name == "gEStateGraphEventType" && value <= EVENT_TYPE_MAX => {}
        _ => {
            return Err(format!(
                "{class}.EventType: expected gEStateGraphEventType 0..=5"
            ));
        }
    }
    for (name, _) in fields
        .iter()
        .map(|&(n, t, _)| (n, t))
        .filter(|&(_, t)| t == "float" || t == "bCVector")
    {
        finite(object, strings, name)?;
    }
    let target_index = match fields.iter().find(|f| f.0.ends_with("TargetIndex")) {
        Some(&(name, _, _)) => match typed(object, strings, name)? {
            Value::Integer(n) if n >= -1 => Some(n),
            _ => return Err(format!("{class}.{name}: expected an index >= -1")),
        },
        None => None,
    };
    let state_name = match class.as_str() {
        "gCStateGraphActionFollowState" => Some(string(object, strings, "FollowStateName")?),
        "gCStateGraphActionTriggerState" => Some(string(object, strings, "TriggerStateName")?),
        _ => None,
    };
    let raw = raw(object, strings)?;
    let mut r = Reader::new(&raw);
    if r.u16().map_err(|e| e.to_string())? != 1 {
        return Err(format!("{class}: unreviewed class-data version"));
    }
    let filters = objects(&mut r, strings, &class)?
        .iter()
        .map(|f| filter(f, strings))
        .collect::<Result<Vec<_>>>()?;
    if r.remaining() != 0 {
        return Err(format!("{class}: trailing class data"));
    }
    Ok(Action {
        class,
        target_index,
        state_name,
        filters,
    })
}

fn state(object: &PropertyObject, strings: &[String]) -> Result<State> {
    let e = |e: crate::bin_io::ParseError| e.to_string();
    // PS OnRead 0x981d20 casts to gCStateGraphState and dereferences the result unchecked.
    if object.class(strings) != "gCStateGraphState" {
        return Err(format!(
            "gCStateGraph_PS: {} is not a gCStateGraphState",
            object.class(strings)
        ));
    }
    header(object, strings, "gCStateGraphState")?;
    let body = object.body.as_ref().unwrap();
    if !same(&layout(&body.props, strings), &[("Name", "bCString")]) {
        return Err("gCStateGraphState: unreviewed field layout".into());
    }
    let name = string(object, strings, "Name")?;
    if name.is_empty() {
        return Err("gCStateGraphState: empty Name".into());
    }
    let raw = raw(object, strings)?;
    let mut r = Reader::new(&raw);
    if r.u16().map_err(e)? != 1 {
        return Err("gCStateGraphState: unreviewed class-data version".into());
    }
    r.bytes(16).map_err(e)?; // bCRect editor layout
    let actions = objects(&mut r, strings, "gCStateGraphState")?
        .iter()
        .map(|a| action(a, strings))
        .collect::<Result<Vec<_>>>()?;
    let count = r.u32().map_err(e)? as usize;
    if count > r.remaining() / 4 {
        return Err("gCStateGraphState: transition count exceeds payload".into());
    }
    let mut transitions = Vec::with_capacity(count);
    for _ in 0..count {
        // Inline transition record: u16 1, bCString target name (OnRead 0x9858a2).
        if r.u16().map_err(e)? != 1 {
            return Err("gCStateGraphTransition: unreviewed version".into());
        }
        let index = r.u16().map_err(e)? as usize;
        let target = strings
            .get(index)
            .ok_or("gCStateGraphTransition: string index outside the table")?;
        transitions.push(target.clone());
    }
    if r.remaining() != 0 {
        return Err("gCStateGraphState: trailing class data".into());
    }
    Ok(State {
        name,
        actions,
        transitions,
    })
}

fn filter_array(object: &PropertyObject, strings: &[String], name: &str) -> Result<Vec<String>> {
    if object
        .body
        .as_ref()
        .unwrap()
        .props
        .get(strings, name)
        .is_none()
    {
        return Ok(Vec::new());
    }
    match typed(object, strings, name)? {
        Value::ReferenceArray(items) => items
            .iter()
            .map(|item| {
                item.body()
                    .ok_or_else(|| format!("gCStateGraph_PS.{name}: empty accessor"))
                    .and_then(filter_value)
            })
            .collect(),
        _ => Err(format!(
            "gCStateGraph_PS.{name}: expected a reference array"
        )),
    }
}

/// Strict read-only gCStateGraph_PS schema (notes/gameplay-stategraph-review.md). Refuses
/// what the native reader would crash on or drop: a non-State object in the PS class data or a
/// non-Action object in a state (unchecked casts), and transitions whose target names no
/// state of the graph (FindPath 0x983000 dereferences GetTargetState unchecked). Duplicate or
/// empty state names are refused (GetStateIndex 0x9835f0 returns the first exact match).
/// Accepts the stock DefaultState values that name no state and out-of-range target indices
/// (both checked natively); `StateGraphData` reports them. Does not authorize edits.
pub fn check_state_graph_schema(
    object: &PropertyObject,
    strings: &[String],
) -> Result<StateGraphData> {
    let body = object.body.as_ref().ok_or("empty property set")?;
    if body.class_version != 1 {
        return Err("gCStateGraph_PS: unreviewed class version".into());
    }
    let fields = layout(&body.props, strings);
    if !GRAPH_LAYOUTS.iter().any(|l| same(&fields, l)) {
        return Err("gCStateGraph_PS: unreviewed property list".into());
    }
    // States are serialized in the class data; the property is always zero bytes.
    if !body.props.get(strings, "States").unwrap().value.is_empty() {
        return Err("gCStateGraph_PS: States property is not empty".into());
    }
    let default_state = string(object, strings, "DefaultState")?;
    for script in ["OnEnterState", "OnExitState"] {
        if body.props.get(strings, script).is_some()
            && !matches!(typed(object, strings, script)?, Value::StringProxy(_))
        {
            return Err(format!("gCStateGraph_PS.{script}: expected a script proxy"));
        }
    }
    let trigger_targets = match typed(object, strings, "TriggerTargets")? {
        Value::Array(items) => items
            .iter()
            .map(|item| match &item.value {
                Value::EntityProxy(id) => Ok(id.as_ref().map(|id| id.guid)),
                _ => Err("gCStateGraph_PS.TriggerTargets: expected entity proxies".to_string()),
            })
            .collect::<Result<Vec<_>>>()?,
        _ => return Err("gCStateGraph_PS.TriggerTargets: expected an array".into()),
    };
    let trigger_filters = filter_array(object, strings, "TriggerEventFilter")?;
    let touch_filters = filter_array(object, strings, "TouchEventFilter")?;
    let ClassData::Raw(raw) = &body.data else {
        return Err("gCStateGraph_PS: class data must be raw".into());
    };
    let mut r = Reader::new(raw);
    if r.u16().map_err(|e| e.to_string())? != 1 {
        return Err("gCStateGraph_PS: unreviewed class-data version".into());
    }
    let states = objects(&mut r, strings, "gCStateGraph_PS")?
        .iter()
        .map(|s| state(s, strings))
        .collect::<Result<Vec<_>>>()?;
    if r.remaining() != 0 {
        return Err("gCStateGraph_PS: trailing class data".into());
    }
    for (i, s) in states.iter().enumerate() {
        if states[..i].iter().any(|o| o.name == s.name) {
            return Err(format!(
                "gCStateGraph_PS: duplicate state name {:?}",
                s.name
            ));
        }
    }
    for s in &states {
        if let Some(t) = s
            .transitions
            .iter()
            .find(|t| !states.iter().any(|o| &o.name == *t))
        {
            return Err(format!(
                "gCStateGraphState {:?}: transition to unknown state {t:?}",
                s.name
            ));
        }
    }
    Ok(StateGraphData {
        states,
        default_state,
        trigger_targets,
        touch_filters,
        trigger_filters,
    })
}

impl StateGraphData {
    pub fn state_names(&self) -> std::collections::BTreeSet<&str> {
        self.states.iter().map(|s| s.name.as_str()).collect()
    }
    /// Entities whose StateGraph a TriggerState action addresses (its index, or every entry for
    /// a negative index; TriggerState 0x97d950 looks up their gCStateGraph_PS by name).
    pub fn trigger_state_targets(&self) -> std::collections::BTreeSet<[u8; 16]> {
        let mut out = std::collections::BTreeSet::new();
        for action in self
            .actions()
            .filter(|a| a.class == "gCStateGraphActionTriggerState")
        {
            match action.target_index {
                Some(i) if i >= 0 => {
                    out.extend(self.trigger_targets.get(i as usize).copied().flatten())
                }
                _ => out.extend(self.trigger_targets.iter().copied().flatten()),
            }
        }
        out
    }
    pub fn plays_animations(&self) -> bool {
        self.actions()
            .any(|a| a.class == "gCStateGraphActionPlayAni")
    }
}

/// Edit donors (notes/gameplay-stategraph-review.md): the strict schema plus a fully resolved
/// graph — DefaultState, every FollowStateName naming a state of the graph, nonempty
/// TriggerStateName, target indices inside TriggerTargets and no null TriggerTargets entry.
/// Natively these are all skipped silently; stock sets with them may still be replaced or
/// removed, but are not copied.
pub fn validate_state_graph_donor(
    object: &PropertyObject,
    strings: &[String],
) -> Result<StateGraphData> {
    let data = check_state_graph_schema(object, strings)?;
    if !data.default_resolves() {
        return Err("gCStateGraph_PS: DefaultState names no state (not a reviewed donor)".into());
    }
    if data.out_of_range_indices() > 0 {
        return Err(
            "gCStateGraph_PS: target index outside TriggerTargets (not a reviewed donor)".into(),
        );
    }
    if data.trigger_targets.iter().any(Option::is_none) {
        return Err("gCStateGraph_PS: null TriggerTargets entry (not a reviewed donor)".into());
    }
    let names = data.state_names();
    for action in data.actions() {
        match (action.class.as_str(), action.state_name.as_deref()) {
            ("gCStateGraphActionFollowState", Some(name)) if !names.contains(name) => {
                return Err(format!(
                    "gCStateGraph_PS: FollowStateName {name:?} names no state (not a reviewed donor)"
                ));
            }
            ("gCStateGraphActionTriggerState", Some("")) => {
                return Err(
                    "gCStateGraph_PS: empty TriggerStateName (not a reviewed donor)".into(),
                );
            }
            _ => {}
        }
    }
    Ok(data)
}
