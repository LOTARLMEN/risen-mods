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
