# gCStateGraph_PS review — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, StateGraph group. Step 1 (2026-10-24): native
layout and read-only strict schema `property_sets::state_graph::check_state_graph_schema`.
Step 2 (2026-10-24): native consumers, `tools/check-gameplay-stategraph.py`. Not editable yet;
next: the edit policy (step 3).

## Native (Game.dll)

- Tree: gCStateGraph_PS -> gCStateGraphState (+0x20 array, count +0x28) -> gCStateGraphAction*
  (+0x30/+0x38 of the state) -> gCStateGraphEventFilter* (+0x20/+0x28 of the action);
  transitions at state +0x20 (count +0x28, 0x20-byte records).
- PS OnWrite 0x981c80: u16 1, u32 n, n accessor objects (states). OnRead 0x981d20 ignores the
  u16 and casts each object to gCStateGraphState (RTTI 0x1811863b8) **without a null check**
  (writes owner at +0x18): any other class crashes the load.
- State OnRead 0x985680 / OnWrite 0x985910: u16 (GetVersion = 1), bCRect editor layout
  (16 bytes, +0x50), u32 n actions (cast to gCStateGraphAction, RTTI 0x181186638, **unchecked**),
  u32 n transitions, each inline u16 1 + bCString target name (+0x10; target pointer +0x18
  cleared). Transition::Read/Write 0x985eb0/0x985f10 use the same record.
- Action OnRead 0x9782d0 / OnWrite 0x978230: u16 1, u32 n filter objects; the cast to
  gCStateGraphEventFilter (RTTI 0x181186608) is null-checked (a wrong class becomes null).
  Event filters have no own OnRead; class data `01 00`.
- GetTargetState 0x985f80 resolves the name lazily through GetStateIndex 0x9835f0 (first exact
  bCString::operator== match, -1 otherwise) and clears the name once resolved; OnWrite writes
  the resolved state's name, or an empty string if it never resolved.
- FindPath 0x983000 (GoToState while a state is current) walks transitions breadth-first and
  dereferences GetTargetState **without a null check**: a transition to a missing state crashes.
- OnProcess 0x983870: without a current state, looks up DefaultState (+0x30) and sets it;
  an unknown name leaves the graph idle (no crash).
- FollowState OnEvent 0x97a660 / OnStateFinished 0x97a7a0: own graph, name null-checked.
  TriggerState OnProcess 0x97d840: TriggerStateTargetIndex < 0 = every TriggerTargets entry,
  otherwise bounds-checked; TriggerState 0x97d950 looks up the target's StateGraph (PS type
  0x50) and the name, both null-checked.
- GetVersion 0x9836c0 = 1, GetSaveGameRelevance 0x981ad0 = 1, IsReferencedByTemplate false.
  WriteSaveGame 0x981ae0 stores the current state's name (following the +0x48 chain);
  ReadSaveGame 0x981ba0 writes that name into DefaultState. Renaming a state therefore changes
  how existing saves restore.
- GetDependencies 0x981a10 asks every action; only StartEffect (0x97c030) adds its effect.
- Property names: Game.dll registers `UnTriggerOnExit` only; `UntriggerOnExit` is legacy.
  gEStateGraphEventType names: None, Trigger, Untrigger, Touch, Untouch, Damage (0..5).

## Corpus (`examples/state_graph_survey`, `build/tests/gameplay-stategraph-development/survey.json`)

736 sets (620 layer, 116 template), class version 1. Property lists: current 7 fields 734
(States, DefaultState, TriggerTargets, OnEnterState, OnExitState, TriggerEventFilter,
TouchEventFilter), 1 without the filter arrays, 1 without scripts and filters. `States` is
always zero bytes (states live in the class data). All nested objects have header
v1/class v1/(1,1,1,0,201)/props v201.

- 3309 states (1..8+ per set), name `Name:bCString`, all non-empty and unique per graph.
  0..14 actions per state; 0..2 transitions; all 3351 transitions name a state of the graph.
- Actions: PlayAni 2303, FollowState 1411, StartEffect 1296, CallScript 1103, Wait 668,
  TriggerState 642, Trigger 94, EventDispatcher 37. Native PauseAni/Stop/UnTrigger/
  Visibility are absent. Legacy layouts: 11 Trigger with `UntriggerOnExit`, 1 Wait without
  WaitWhileTouching/WaitWhileTriggered. `EventFilter` property always zero bytes.
- Filters: in actions IsPlayer 117, DamageAmount 54, IsNPC 45, Script 14
  (`EventFilterIsNotDownOrDead`); TouchEventFilter accessors IsPlayer 37 / DamageAmount 6
  (43 sets); TriggerEventFilter always empty. Native CollisionShape/IsEntity/Template absent.
- Names: FollowStateName 1405 own states, 6 empty; TriggerStateName (other graph) 640 + 2
  empty. DefaultState: 704 own state, 31 no such state ("Wait"/"Off"/"On"/...), 1 empty.
- TriggerTargets: 413 empty, up to 8 entries; 375 external entity refs, 8 missing (stock),
  50 null. Target indices: Trigger/EventDispatcher always -1; TriggerState -1 498, in range
  68, out of range 76 (8 sets).
- Owners: 169 Billboard-only event entities, 124 NavHelper/RigidBody/Door doors, chests/
  levers with Interaction/Mover/Animation, 35 Lock doors, 21 Lock+Inventory chests.
  Layer SaveGameRelevant 1: 606, 0: 14; template flags [1,1,0,1,1,(0|1),0,0].

## Schema guard (step 1)

`check_state_graph_schema`: class 1, one of the three property lists, empty `States`,
script proxies, TriggerTargets entity proxies, filter arrays of reviewed accessors; class
data u16 1 + only gCStateGraphState objects; state: Name only, non-empty, unique, u16 1,
rect, only the 8 reviewed action classes with exact layouts (two legacy), empty EventFilter
property, EventType 0..5, finite floats/vectors, target index >= -1, class data u16 1 + the
4 reviewed filter classes (class data `01 00`); transitions u16 1 with a valid string index
naming a state of the graph; no trailing bytes anywhere. Tolerated and reported by
`StateGraphData`: DefaultState naming no state (32 sets), out-of-range target indices
(8 sets), null TriggerTargets entries (50). Corpus: 736/736 valid. 4 unit tests; 395
workspace tests.

## Native consumers (step 2, `tools/check-gameplay-stategraph.py`, `consumers.json`)

- GetPropertySet(0x50): Game.dll has exactly one site, `gCStateGraphActionTriggerState::
  TriggerState` 0x97d976 on the TriggerTargets entity (null-checked; an unknown
  TriggerStateName is skipped). Engine.dll none. The graph otherwise works on itself
  (FollowState, OnProcess, save game). No other property set reads it.
- Unknown names fail closed: `IsInState` compares with the current state (none -> false);
  `CanGoToState`, `GoToState(name)` and `GetStateByName` return false/null when GetStateIndex
  finds no state. No crash, the request is simply ignored.
- Script.dll: 11 lookups in the 5 PSStateGraph accessors (IsValid, IsInState, CanGoToState,
  GoToState, ClearPath), each null-checked: a missing StateGraph reads as "not in the state" and
  refuses every transition.
- Script_Game.dll: 59 functions import PSStateGraph; every name argument is a literal (14
  names: Opened 19, Closed 12, Up 9, Destroyed 7, Released 7, Spun 6, Down 5, Off 3, On 2,
  Fire/Wait/Locked/Unlocked/Step4 1). 28 are interaction/telekinesis scripts (levers, swing
  doors, winches, barriers, keyholes, destructible doors, sarcophagus trap, pirate treasure);
  the rest are quest/trigger callbacks that address other entities by name.
- Consequence for edits: removing a StateGraph, removing or renaming a state a script names,
  or changing transitions so a scripted target is unreachable silently breaks that interaction
  or quest step (a lever that never moves, a gate that never opens). It is a gameplay break, not
  a native crash. Renamed states also change save restore (step 1: the save stores the current
  state's name) and break other graphs' TriggerState actions naming them.
- The 2026-10-24 recheck also found that the Inventory step 2 pattern missed sites with register
  saves between the argument and the call; Inventory is now 45 Game.dll / 99 Script.dll sites,
  all extra ones null-checked (`notes/gameplay-inventory-review.md`). Lock (0x38) had no misses.
