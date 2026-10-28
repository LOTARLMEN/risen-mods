# gCScriptRoutine_PS review (OpenSpec 2.2d)

Rev.2045 Game.dll, read-only evidence. Nothing here enables an edit profile.

## Step 1: native wire and strict schema (2026-10-28)

Pinned by `tools/check-gameplay-routine.py --game .. --out build/tests/gameplay-routine-development/native.json`
(10 byte/IAT sites).

- Type 36, `GetVersion` 1, save relevance 1 (savegame catalogue encoding `Native`),
  `IsReferencedByTemplate` false. Vtable `0xf4ed10`: OnRead +0x48, OnWrite +0x50.
- OnWrite (`0x966140`): u16 1 and nothing else. OnRead (`0x966160`): reads one u16 into a stack
  temporary and discards it, for any version. Class data therefore carries no state; the string
  walker already treats the class as version-only (`strs.rs` `VERSION_ONLY`).
- StaticConstructor (`0x966d30`) registers 23 properties in this order: `Routine` (description
  "The start routine script"), CurrentTask, TaskTime, TaskPosition, StateTime, StatePosition,
  CommandTime, LockAIInterrupt, LockAIResult, AIDelay, LastTask, CurrentState, CurrentBreakBlock,
  AniState, FallbackAniState, ActionString, ActionTarget, AmbientAction, AIMode, LastAIMode,
  EndAttackTimestamp, HitDirection, RoutineChanged. Enums: gEAniState 30, gEAmbientAction 3,
  gEAIMode 13, gEHitDirection 2 members. Everything except `Routine` is runtime AI state.
- `Action` and `LockDamageInterrupt` are not registered, and `gEAction` is not in the Rev.2045 enum
  catalogue: legacy layouts carry properties the game no longer knows.

## Corpus (`gameplay_set_survey gCScriptRoutine_PS`)

3092 mounted documents, 2708 sets (2261 layer / 447 template), one header, class data `01 00` in all.
Owners: 2699 NPC, 9 other (system/sky owners with Clock/GameScript/SectorPersistence).

| layout | sets | difference from the current list |
| --- | --- | --- |
| Current | 1869 | — (23 fields, native order) |
| WithoutEndAttack | 709 | no EndAttackTimestamp |
| WithoutRoutineChanged | 59 | no EndAttackTimestamp, RoutineChanged |
| RoutineChangedContainer | 8 | no EndAttackTimestamp; RoutineChanged as `bTPropertyContainer<bool>` |
| LegacyAction | 61 | no Lock*/AIDelay/LastAIMode/EndAttackTimestamp/RoutineChanged; `Action` (gEAction) |
| LegacyActionDelay | 1 | as LegacyAction plus AIDelay |
| LegacyLockDamage | 1 | LockAIInterrupt + LockDamageInterrupt, AIDelay, Action, no LastAIMode |

- Values are stock everywhere (strings `""`, ints/floats 0, AniState/FallbackAniState 2, other enums 0,
  ActionTarget none, Action 24) except: `Routine` = ContinueRoutine 2607, 12 `Rtn_*` names 101
  (Rtn_Dead 44, Rtn_LieDead 18, Rtn_Test 8, Rtn_SitDead 6, Rtn_Titan_01 6, ...), absent 2;
  ActionString "None" 4; LockAIResult true 20.

## Library

- `property_sets::script_routine::check_script_routine_schema` accepts exactly the seven layouts
  above (exact headers, class version 1, class data `01 00`, property versions 30, typed values) and
  returns the layout and the `Routine` name. Runtime values are not judged. Accepts 2708/2708 corpus
  sets (`gameplay_set_survey` schema hook). `profile("gCScriptRoutine_PS")` stays `None`.

## Step 2: native consumers and owners (2026-10-28)

`tools/check-gameplay-routine-consumers.py --game .. --out build/tests/gameplay-routine-development/step2/consumers.json`
(37 sites in Game/Engine, registration census, repeat byte-identical).

- `Routine` is the eCScriptProxyScript at +0x20; PostInitializeProperties defaults it to
  `ContinueRoutine` (ActionString "None", RoutineChanged false). SetRoutine only copies the proxy.
- OnPostRead and OnSaveGameEntityPostRead call GameReset: StatePosition/StateTime/CommandTime/
  CurrentBreakBlock/RoutineChanged are zeroed and the SPU task is rebuilt from CurrentTask;
  `Routine` is kept as read.
- AIContinueRoutine -> gCScriptProcessingUnit::DetectDailyRoutineTask: copies the owner's Routine,
  calls it with the owner entity only if `IsScriptValid`; **an unregistered name does nothing,
  silently** (no fallback, no log).
- Lookup (Engine eCScriptProxyScript::QueryScript): trim left/right, then the Script table of
  eCScriptFunctionMap (+0x60) with case-sensitive `bCString::operator==`.
- Registration: gCScriptAdmin::LoadScriptDLL calls each `bin\scripts\*script_*.dll` ScriptInit; the
  descriptor's 4 arrays go to AIState / AIFunction / AICallback / Script (first name wins).
  Script_Game registers 246 / 304 / 79 / **1238** (one per static initializer, names unique across
  tables, all scripts with the SPU signature); 30 of the scripts are `Rtn_*`. Script_RisenMods adds
  only `RM_*` names.
- Corpus values: ContinueRoutine and 11 `Rtn_*` names are registered; **`Rtn_Titan` (1 set) is not**
  (only Rtn_Titan_01/02/03 exist), so that stock Titan has no start routine.
- Daily routines are gCNavigation_PS `Routines` (gSRoutine array, index CurrentRoutine), not
  ScriptRoutine. Dialog gCInfoCommandSetRoutine changes the navigation routine, sets RoutineChanged
  when the name differs, then AIContinueRoutine.
- Consumers: type-36 lookups Game.dll 56, Script.dll 105 (PSRoutine wrappers), Script_Game 0.
  Script.dll imports 35 ScriptRoutine methods (50 sites, 12 tail jumps); `Routine` is written only
  by PSRoutine::SetRoutine (1 call) and never read through an import.

`examples/routine_owner_survey` (offline, inputs unchanged, repeat identical):
`build/tests/gameplay-routine-development/step2/owner-survey.json`.

- 2708 owners: 2699 NPC (2254 layer / 445 template), 9 other; 14 peer signatures; every NPC has
  ScriptRoutine.
- Non-NPC: World_MCP system owners (3 ContinueRoutine, 2 none), TitanPlate x3 (Rtn_TitanPlate_01),
  It_Cast_Light (Rtn_Light); none of them has gCNavigation_PS.
- PC_Hero (template + 3 intern layers) uses Rtn_Player. All 95 NPCs with a non-default Routine have
  navigation routines `[Start]` (Rtn_CombatTest +Attack, one Sara with 4 named routines).
