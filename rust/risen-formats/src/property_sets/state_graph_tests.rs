use super::*;
use crate::{
    archive::StrRef,
    bin_io::Writer,
    props::{ObjectBody, Property},
};

fn intern(strings: &mut Vec<String>, text: &str) -> StrRef {
    if let Some(i) = strings.iter().position(|s| s == text) {
        return StrRef(i as u16);
    }
    strings.push(text.into());
    StrRef((strings.len() - 1) as u16)
}

type Field = (&'static str, &'static str, Vec<u8>);

fn object(
    strings: &mut Vec<String>,
    class: &str,
    fields: &[Field],
    data: Vec<u8>,
) -> PropertyObject {
    let list = fields
        .iter()
        .map(|(name, ty, value)| Property {
            name: intern(strings, name),
            ty: intern(strings, ty),
            version: 30,
            value: value.clone(),
        })
        .collect();
    PropertyObject {
        version: 1,
        body: Some(ObjectBody {
            unknown1: 1,
            unknown2: 1,
            class: intern(strings, class),
            unknown3: 1,
            unknown4: 0,
            class_version: 1,
            unknown5: 201,
            props: Properties { version: 201, list },
            data: ClassData::Raw(data),
        }),
    }
}

fn objects(items: &[PropertyObject]) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(items.len() as u32);
    for item in items {
        item.write(&mut w);
    }
    w.buf
}

fn text(strings: &mut Vec<String>, value: &str) -> Vec<u8> {
    intern(strings, value).0.to_le_bytes().to_vec()
}

fn script() -> Vec<u8> {
    vec![1, 0, 0]
}

fn event(value: u32) -> Vec<u8> {
    [vec![1, 0], value.to_le_bytes().to_vec()].concat()
}

fn is_player(strings: &mut Vec<String>) -> PropertyObject {
    object(strings, "gCStateGraphEventFilterIsPlayer", &[], vec![1, 0])
}

fn action_data(filters: &[PropertyObject]) -> Vec<u8> {
    [vec![1, 0], objects(filters)].concat()
}

fn follow(strings: &mut Vec<String>, target: &str, filters: &[PropertyObject]) -> PropertyObject {
    let name = text(strings, target);
    object(
        strings,
        "gCStateGraphActionFollowState",
        &[
            ("InteruptCurrentState", "bool", vec![0]),
            ("FollowStateName", "bCString", name),
            ("EventType", EVENT_TYPE.1, event(1)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(filters),
    )
}

fn trigger_state(strings: &mut Vec<String>, index: i32, target: &str) -> PropertyObject {
    let name = text(strings, target);
    object(
        strings,
        "gCStateGraphActionTriggerState",
        &[
            ("TimeOffset", "float", 0f32.to_le_bytes().to_vec()),
            (
                "TriggerStateTargetIndex",
                "long",
                index.to_le_bytes().to_vec(),
            ),
            ("TriggerStateName", "bCString", name),
            ("EventType", EVENT_TYPE.1, event(0)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(&[]),
    )
}

fn state(
    strings: &mut Vec<String>,
    name: &str,
    actions: &[PropertyObject],
    transitions: &[&str],
) -> PropertyObject {
    let label = text(strings, name);
    let mut data = vec![1, 0];
    data.extend_from_slice(&[0; 16]);
    data.extend(objects(actions));
    data.extend_from_slice(&(transitions.len() as u32).to_le_bytes());
    for target in transitions {
        data.extend_from_slice(&[1, 0]);
        data.extend(text(strings, target));
    }
    object(
        strings,
        "gCStateGraphState",
        &[("Name", "bCString", label)],
        data,
    )
}

fn targets(guids: &[u8]) -> Vec<u8> {
    let mut out = vec![1];
    out.extend_from_slice(&(guids.len() as u32).to_le_bytes());
    for &g in guids {
        out.extend_from_slice(&[1, 0, 1]);
        out.extend_from_slice(&[g; 16]);
        out.extend_from_slice(&[0; 4]);
    }
    out
}

fn graph(
    strings: &mut Vec<String>,
    default: &str,
    states: &[PropertyObject],
    touch: &[PropertyObject],
) -> PropertyObject {
    let default = text(strings, default);
    object(
        strings,
        "gCStateGraph_PS",
        &[
            ("States", "bTRefPtrArray<class gCStateGraphState *>", vec![]),
            ("DefaultState", "bCString", default),
            (
                "TriggerTargets",
                "bTObjArray<class eCEntityProxy>",
                targets(&[7]),
            ),
            ("OnEnterState", SCRIPT, script()),
            ("OnExitState", SCRIPT, script()),
            ("TriggerEventFilter", FILTER_ARRAY, objects(&[])),
            ("TouchEventFilter", FILTER_ARRAY, objects(touch)),
        ],
        [vec![1, 0], objects(states)].concat(),
    )
}

/// Door-like graph: Closed <-> Opened, a FollowState with an IsPlayer filter, a TriggerState
/// on trigger target 0 and an out-of-range one.
fn door(strings: &mut Vec<String>) -> PropertyObject {
    let filter = is_player(strings);
    let open = follow(strings, "Opened", &[filter]);
    let remote = trigger_state(strings, 0, "Up");
    let stale = trigger_state(strings, 3, "Up");
    let closed = state(strings, "Closed", &[open, remote, stale], &["Opened"]);
    let back = follow(strings, "Closed", &[]);
    let opened = state(strings, "Opened", &[back], &["Closed"]);
    let touch = is_player(strings);
    graph(strings, "Wait", &[closed, opened], &[touch])
}

#[test]
fn reviewed_graph_reports_targets_names_and_stock_tolerances() {
    let mut strings = Vec::new();
    let o = door(&mut strings);
    let data = check_state_graph_schema(&o, &strings).unwrap();
    let names: Vec<_> = data.states.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Closed", "Opened"]);
    assert_eq!(data.states[0].transitions, ["Opened"]);
    assert_eq!(
        data.states[0].actions[0].filters,
        ["gCStateGraphEventFilterIsPlayer"]
    );
    assert_eq!(data.states[0].actions[1].target_index, Some(0));
    assert_eq!(data.states[0].actions[1].state_name.as_deref(), Some("Up"));
    assert_eq!(data.trigger_targets, [Some([7; 16])]);
    assert_eq!(data.touch_filters, ["gCStateGraphEventFilterIsPlayer"]);
    // Stock tolerances: DefaultState naming no state, out-of-range trigger index.
    assert!(!data.default_resolves());
    assert_eq!(data.out_of_range_indices(), 1);
}

#[test]
fn native_crash_and_shadowing_shapes_refuse() {
    let mut strings = Vec::new();
    // A transition to a missing state: FindPath dereferences the null target.
    let a = state(&mut strings, "A", &[], &["B"]);
    let o = graph(&mut strings, "A", &[a], &[]);
    let error = check_state_graph_schema(&o, &strings).unwrap_err();
    assert!(error.contains("transition to unknown state"), "{error}");
    // Duplicate names: GetStateIndex returns the first.
    let a = state(&mut strings, "A", &[], &[]);
    let o = graph(&mut strings, "A", &[a.clone(), a], &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("duplicate")
    );
    // A non-State object in the PS class data and a non-Action object in a state.
    let filter = is_player(&mut strings);
    let o = graph(&mut strings, "A", std::slice::from_ref(&filter), &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("is not a gCStateGraphState")
    );
    let a = state(&mut strings, "A", &[filter], &[]);
    let o = graph(&mut strings, "A", &[a], &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("unreviewed state graph action")
    );
    // A native action class absent from the corpus.
    let stop = object(
        &mut strings,
        "gCStateGraphActionStop",
        &[],
        action_data(&[]),
    );
    let a = state(&mut strings, "A", &[stop], &[]);
    let o = graph(&mut strings, "A", &[a], &[]);
    assert!(check_state_graph_schema(&o, &strings).is_err());
    // Empty state name.
    let a = state(&mut strings, "", &[], &[]);
    let o = graph(&mut strings, "", &[a], &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("empty Name")
    );
}

#[test]
fn layout_values_and_trailing_data_refuse() {
    let mut strings = Vec::new();
    let base = door(&mut strings);
    let mutate = |f: &dyn Fn(&mut PropertyObject, &mut Vec<String>)| {
        let mut strings = strings.clone();
        let mut o = base.clone();
        f(&mut o, &mut strings);
        check_state_graph_schema(&o, &strings).unwrap_err()
    };
    // Trailing PS class data.
    let error = mutate(&|o, _| {
        let ClassData::Raw(raw) = &mut o.body.as_mut().unwrap().data else {
            unreachable!()
        };
        raw.push(0);
    });
    assert!(error.contains("trailing"), "{error}");
    // Class-data version.
    let error = mutate(&|o, _| {
        let ClassData::Raw(raw) = &mut o.body.as_mut().unwrap().data else {
            unreachable!()
        };
        raw[0] = 2;
    });
    assert!(error.contains("class-data version"), "{error}");
    // Non-empty States property.
    let error = mutate(&|o, s| {
        let p = o
            .body
            .as_mut()
            .unwrap()
            .props
            .list
            .iter_mut()
            .find(|p| s[p.name.0 as usize] == "States")
            .unwrap();
        p.value = vec![0, 0, 0, 0];
    });
    assert!(error.contains("States property"), "{error}");
    // Unknown PS property layout.
    let error = mutate(&|o, s| {
        o.body.as_mut().unwrap().props.list.pop();
        let _ = s;
    });
    assert!(error.contains("property list"), "{error}");

    // Action-level refusals.
    let action =
        |strings: &mut Vec<String>, event_type: u32, filter_bytes: Vec<u8>, offset: f32| {
            let name = text(strings, "B");
            let a = object(
                strings,
                "gCStateGraphActionTriggerState",
                &[
                    ("TimeOffset", "float", offset.to_le_bytes().to_vec()),
                    (
                        "TriggerStateTargetIndex",
                        "long",
                        (-1i32).to_le_bytes().to_vec(),
                    ),
                    ("TriggerStateName", "bCString", name),
                    ("EventType", EVENT_TYPE.1, event(event_type)),
                    ("EventFilter", EVENT_FILTER.1, filter_bytes),
                ],
                action_data(&[]),
            );
            let s = state(strings, "A", &[a], &[]);
            let o = graph(strings, "A", &[s], &[]);
            check_state_graph_schema(&o, strings)
        };
    let mut strings = Vec::new();
    action(&mut strings, 5, vec![], 0.5).unwrap();
    assert!(
        action(&mut strings, 6, vec![], 0.0)
            .unwrap_err()
            .contains("EventType")
    );
    assert!(
        action(&mut strings, 0, vec![0; 4], 0.0)
            .unwrap_err()
            .contains("EventFilter property")
    );
    assert!(
        action(&mut strings, 0, vec![], f32::NAN)
            .unwrap_err()
            .contains("finite")
    );
    // Index below -1.
    let name = text(&mut strings, "B");
    let a = object(
        &mut strings,
        "gCStateGraphActionTriggerState",
        &[
            ("TimeOffset", "float", 0f32.to_le_bytes().to_vec()),
            (
                "TriggerStateTargetIndex",
                "long",
                (-2i32).to_le_bytes().to_vec(),
            ),
            ("TriggerStateName", "bCString", name),
            ("EventType", EVENT_TYPE.1, event(0)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(&[]),
    );
    let s = state(&mut strings, "A", &[a], &[]);
    let o = graph(&mut strings, "A", &[s], &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains(">= -1")
    );
    // Unreviewed filter class data and filter class in the touch array.
    let mut bad = is_player(&mut strings);
    bad.body.as_mut().unwrap().data = ClassData::Raw(vec![2, 0]);
    let f = follow(&mut strings, "A", &[bad.clone()]);
    let s = state(&mut strings, "A", &[f], &[]);
    let o = graph(&mut strings, "A", &[s], &[]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("class data")
    );
    let s = state(&mut strings, "A", &[], &[]);
    let o = graph(&mut strings, "A", &[s], &[bad]);
    assert!(
        check_state_graph_schema(&o, &strings)
            .unwrap_err()
            .contains("accessor layout")
    );
}

#[test]
fn legacy_layouts_read() {
    let mut strings = Vec::new();
    let a = object(
        &mut strings,
        "gCStateGraphActionTrigger",
        &[
            ("TimeOffset", "float", 0f32.to_le_bytes().to_vec()),
            ("TriggerTargetIndex", "long", (-1i32).to_le_bytes().to_vec()),
            ("UntriggerOnExit", "bool", vec![1]),
            ("EventType", EVENT_TYPE.1, event(0)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(&[]),
    );
    let w = object(
        &mut strings,
        "gCStateGraphActionWait",
        &[
            ("WaitTime", "float", 1f32.to_le_bytes().to_vec()),
            ("EventType", EVENT_TYPE.1, event(0)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(&[]),
    );
    let s = state(&mut strings, "A", &[a, w], &["A"]);
    let default = text(&mut strings, "A");
    let o = object(
        &mut strings,
        "gCStateGraph_PS",
        &[
            ("States", "bTRefPtrArray<class gCStateGraphState *>", vec![]),
            ("DefaultState", "bCString", default),
            (
                "TriggerTargets",
                "bTObjArray<class eCEntityProxy>",
                targets(&[]),
            ),
        ],
        [vec![1, 0], objects(&[s])].concat(),
    );
    let data = check_state_graph_schema(&o, &strings).unwrap();
    assert!(data.default_resolves());
    assert_eq!(data.actions().count(), 2);
}

fn play_ani(strings: &mut Vec<String>) -> PropertyObject {
    let name = text(strings, "Open");
    object(
        strings,
        "gCStateGraphActionPlayAni",
        &[
            ("TimeOffset", "float", 0f32.to_le_bytes().to_vec()),
            ("Animation", "bCString", name),
            ("Wait", "bool", vec![1]),
            ("PauseAnimation", "bool", vec![0]),
            ("StopAnimation", "bool", vec![0]),
            ("EventType", EVENT_TYPE.1, event(0)),
            ("EventFilter", EVENT_FILTER.1, vec![]),
        ],
        action_data(&[]),
    )
}

/// Fully resolved graph over `names` (each state follows the next, cyclically, and the first
/// one switches trigger target 0 to "Up"), optionally playing an animation in the first state.
pub(in crate::property_sets) fn resolved_graph(
    strings: &mut Vec<String>,
    names: &[&str],
    animated: bool,
) -> PropertyObject {
    let states: Vec<_> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let next = names[(i + 1) % names.len()];
            let mut actions = vec![follow(strings, next, &[])];
            if i == 0 {
                actions.push(trigger_state(strings, 0, "Up"));
                if animated {
                    actions.push(play_ani(strings));
                }
            }
            state(strings, name, &actions, &[next])
        })
        .collect();
    graph(strings, names[0], &states, &[])
}

#[test]
fn donor_policy_refuses_unresolved_stock_shapes() {
    let mut strings = Vec::new();
    let o = resolved_graph(&mut strings, &["Closed", "Opened"], true);
    let data = validate_state_graph_donor(&o, &strings).unwrap();
    assert_eq!(
        data.trigger_state_targets().into_iter().collect::<Vec<_>>(),
        [[7; 16]]
    );
    assert!(data.plays_animations());
    assert_eq!(
        data.state_names().into_iter().collect::<Vec<_>>(),
        ["Closed", "Opened"]
    );
    // The stock-tolerated door: DefaultState "Wait" and an out-of-range index.
    let o = door(&mut strings);
    let error = validate_state_graph_donor(&o, &strings).unwrap_err();
    assert!(error.contains("DefaultState"), "{error}");
    let open = follow(&mut strings, "Opened", &[]);
    let stale = trigger_state(&mut strings, 3, "Up");
    let closed = state(&mut strings, "Closed", &[open, stale], &[]);
    let back = follow(&mut strings, "Closed", &[]);
    let opened = state(&mut strings, "Opened", &[back], &[]);
    let o = graph(&mut strings, "Closed", &[closed, opened.clone()], &[]);
    let error = validate_state_graph_donor(&o, &strings).unwrap_err();
    assert!(error.contains("target index outside"), "{error}");
    // FollowStateName naming no state, empty TriggerStateName.
    let lost = follow(&mut strings, "", &[]);
    let closed = state(&mut strings, "Closed", &[lost], &[]);
    let o = graph(&mut strings, "Closed", &[closed, opened.clone()], &[]);
    let error = validate_state_graph_donor(&o, &strings).unwrap_err();
    assert!(error.contains("FollowStateName"), "{error}");
    let unnamed = trigger_state(&mut strings, -1, "");
    let closed = state(&mut strings, "Closed", &[unnamed], &[]);
    let o = graph(&mut strings, "Closed", &[closed, opened], &[]);
    let error = validate_state_graph_donor(&o, &strings).unwrap_err();
    assert!(error.contains("empty TriggerStateName"), "{error}");
    // A null TriggerTargets entry (valid flag 0).
    let mut o = resolved_graph(&mut strings, &["A"], false);
    let p = o
        .body
        .as_mut()
        .unwrap()
        .props
        .list
        .iter_mut()
        .find(|p| strings[p.name.0 as usize] == "TriggerTargets")
        .unwrap();
    p.value = [
        vec![1],
        2u32.to_le_bytes().to_vec(),
        vec![1, 0, 1],
        vec![7; 16],
        vec![0; 4],
        vec![1, 0, 0],
    ]
    .concat();
    let data = check_state_graph_schema(&o, &strings).unwrap();
    assert_eq!(data.trigger_targets, [Some([7; 16]), None]);
    let error = validate_state_graph_donor(&o, &strings).unwrap_err();
    assert!(error.contains("null TriggerTargets"), "{error}");
}
