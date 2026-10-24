# gCLock_PS review — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, Lock group. Editable profile since 2026-10-23
(steps 2-3 below); `property_sets::check_lock_schema` stays the read-only inspection check.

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

## Native consumers (`tools/check-gameplay-lock.py`, `build/tests/gameplay-lock-development/native-check.json`)

- Vtable 0xf319e0: IsVisual, IsPhysicRelevant, OnEnterProcessingRange, GetBoundary and
  OnUpdatedWorldMatrix are inherited from eCEntityPropertySet (no bounds/geometry effect).
  GetPropertySetType 0x8d1420 = 0x38, GetSaveGameRelevance = 1.
- Game.dll has one GetPropertySet(0x38) outside gCLock_PS: the lockpick GUI (0x86e230) reads
  Difficulty of its target entity after a null check. Engine.dll has none.
- Script.dll: 10 PSLock accessors, each null-checks its first lookup; a missing Lock reads as
  0 (Status Locked, Difficulty 0, no combination). Script_Game.dll: 11 consumers
  (CanOpenLock, Unlock, LockPickLoop, UseLockPick, Keyhole/Magic_Lock, PreInteract_Player_Chest,
  OnGetMagicOpenFocusPriority, Interact_Player_SwingDoor). Interact_Player_SwingDoor 0x114b87
  takes the locked branch on Status 0, so a SwingDoor without Lock can never open.
- No native code reads Door/Mover/StateGraph/Inventory/Animation together with the Lock; scripts
  read them separately at interaction time.

## Edit policy (done)

1. Key: null or a unique project template with gCItem_PS (`item_template_targets`, plan time and
   final merged save). The stock missing key {C674330D-...} refuses as a donor, so its owner's
   no-op replacement is refused; other edits of that owner are unaffected.
2. Donors must pass `validate_lock` and `validate_lock_combination`: the 3 inconsistent chest
   templates are refused as donors but stay verbatim in place.
3. Owner rules (`validate_owner`): Lock requires Interaction; when an edit touches Lock or
   Interaction, an Interaction using one of 15 Lock-reading scripts (SwingDoor, Chest, Keyhole,
   Magic_Lock, Magic_Chest, NPC_Chest, ChestPirateTreasure) requires a Lock. Every mounted owner
   of these scripts has one (`lock_survey` `lock_scripts`), so stock Lock removal always refuses.
4. Peers: StateGraph, Mover, Door, NavHelper, Inventory and Animation are retained byte-identical
   only when every change is the Lock (`lock_peer`); editing them stays unreviewed.
5. Save envelope: adding Lock to a layer entity needs SaveGameRelevant=1 (all 343 owners), to a
   template flags[1], [3], [4] = 1 (all 11); flags and unknown_b3 are never rewritten.

## Corpus census (`examples/gameplay_lock_check`, `cycles.json`, ~30 s parallel)

All 354 owners: 350 exact no-ops (refused: 3 inconsistent templates, 1 missing key), 354 changed
replacements touching only the Lock, 80 add/remove cycles through real plans (40 layer, 40
template) restore the exact bytes. Removal refuses on all 354 owners by the Lock-script rule;
1062 inconsistent-donor attempts refuse. Other add refusals: unreviewed peers (BodyPart,
Area_StringProperty) and 2 unsaved layer entities. 387 workspace tests. Runtime behaviour of an
edited/added Lock is not tested in game yet.
