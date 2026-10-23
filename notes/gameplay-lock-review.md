# gCLock_PS review — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, Lock group. **Lock is not an editable profile yet**:
only a read-only strict schema exists (`property_sets::check_lock_schema`).

## Native (Game.dll)

- OnRead 0x8d13d0 / OnWrite 0x8d1380: u16 version (writes 2); for version > 1, 32 bytes at
  +0x50 = eight u32 `gELockCombi` steps. GetVersion 0x8d1430 = 2. Invalidate 0x8d16c0 zeroes them.
- GetLockCombinationCount 0x8d1f40: clamp(2 * Difficulty(+0x38) + 2, 0, 8); Difficulty -1 -> 0
  (no pick combination), 1 -> 4, 2 -> 6, 3/4 -> 8. GetLockCombination 0x8d1f30 reads step i.
- OnNotifyPropertyValueChangedExitEx 0x8d1450: changing Difficulty regenerates the first `count`
  steps with bCMersenneTwister, exactly count/2 of each value; later steps keep stale values.
  Changing Status calls the OnLockStatusChanged script only while the game runs (logged
  "call denied cause game is not running" otherwise). Offline Difficulty edits must therefore
  regenerate the combination themselves; a raw property write would desynchronize it.
- GetDependencies 0x8d12c0 adds Key (+0x30) as a template dependency. IsReferencedByTemplate
  false. GetSaveGameRelevance 0x8d1330 = 1. Read/WriteSaveGame forward to the object at +0x20.
- Create 0x8d1660 / PostInitializeProperties 0x8d1630: no Lock-specific state.

## Corpus (`examples/lock_survey`, `build/tests/gameplay-lock-development/survey.json`)

354 sets (343 layer, 11 template), all class version 2, raw 34 bytes, exactly the four fields
Difficulty:int, Key:eCTemplateEntityProxy, OnLockStatusChanged:eCScriptProxyScript,
Status:gELockStatus. Status 0 (Locked) 208 / 1 (Unlocked) 146. Difficulty -1/1/2/3/4 =
89/129/88/37/11. Scripts: 338 null, OnLockStatusChanged_Lock 10,
OnQuestSuccess_UnlockGregsTreasureChests 5, OnQuestSuccess_OpenHarborTunnelDoor 1.
Key: 307 null, 46 Item templates, 1 stock missing template {C674330D-...}.
All steps are 0/1. 351 combinations match the native generator; the 3 exceptions are the
Poor/Medium/Rich `Object_Interact_Animated_Chest_*.tple` templates (all layer locks match).

Owner profiles (4): every owner has CollisionShape, Illuminated, Interaction. 287 chests:
CollisionCircle, Inventory, NavOffset, Animation; 21 chests also StateGraph, Mover, Decal;
35 doors: Mesh, NavHelper, RigidBody, Door, StateGraph, Mover; 11: Mesh, NavOffset, StateGraph.

## Schema guard (done)

`gameplay::validate_lock`: class 2, raw `02 00` + 8 u32 in 0..1, exact four fields,
Status 0..1; stale tail kept verbatim. `validate_lock_combination` checks the generator
balance for new donors. Corpus: 354/354 schema-valid, 351 consistent. 2 unit tests.

## Remaining before enabling Lock edits

1. Key target policy: null or a template with gCItem_PS (reuse `require_classes`); refuse
   missing targets in donors (the stock missing key stays untouched unless edited).
2. Peer review: which of Door/Mover/StateGraph/Animation/Inventory/CollisionCircle read the
   Lock (GetPropertySet(56) callers, door/chest scripts such as CanOpenLock) to decide
   whether removing/adding Lock next to them is safe or must be refused.
3. Owner rule: Lock requires Interaction (all owners). Then enable the profile and run
   real-owner cycles as for Item/Interaction.
