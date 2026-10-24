# Item / Interaction implementation checkpoint — Rev.2045

Task 2.2 Item/Interaction checkpoint. The profiles are enabled and corpus-checked (steps 1-4
below); the historical text below describes how they were reached.
The new raw-reference rebinder is gated to these two classes, so existing visual
profiles still refuse raw GUID transfer. The GUI bitmap resource resolver is available
separately; Item.IconImage is not wired into editable donor requirements yet.

## Read-only corpus evidence

`examples/gameplay_base_survey` reads the mounted VFS and verifies all 3092 LRENT/TPLE
round trips. Output: `build/tests/gameplay-base-development/survey.json`. It inventories
Item/Interaction owners, nested interaction fields, icon dependencies and template targets.

- 3165 Item sets: class version 57, seven raw bytes: u16(57), u32(0), one cached bool.
  Bool values include 61 historical payloads with 99. Preserve these bytes; do not
  silently canonicalize them or infer that the whole payload is a seven-byte zero tail.
- 8748 Interaction sets: versions 86/87/88; u16(version), u32(count), accessors.
  All 18739 nested accessors are `gCInteraction`, class version 1, raw `[1,0]`.
  Exact fields: CanInteractScript/PostInteractScript eCScriptProxyScript;
  InteractScript/PreInteractScript gCScriptProxyAIFunction; Type gEInteractionType.
- 37 non-null ItemInventory references and 627 Recipe ingredient/result references
  resolve to template records with Item. GUID existence alone does not preserve this
  class requirement when another merged edit removes Item from the same template.

Root field/type inventories remain in `notes/property-set-inventory.md` and its JSON.
Item optional fields: CombatHitRangeOffset, IsDangerousWeapon. Interaction optional:
RoomChangedScript. Required/optional donor schemas still need implementation/tests.

## Native findings to turn into guards

Game.dll Item OnRead 0x8c5850 / OnWrite 0x8c5800: u16 + u32 + bool; PostInit 0x8c5c70;
GetDependencies 0x8c56f0 does not make IconImage a standalone file dependency.
Vtable 0xf2ed20 uses inherited nonvisual/nonphysical/invalid-bound/no-op transform slots.
GetSaveGameRelevance 0x8c5c60 returns 2.

Interaction OnRead 0x8b95d0 / OnWrite 0x8b9530:

- Versions below 88 map FocusPriority through unchecked `{0,3,4}` indexing at
  0x8b9609–0x8b9625. Guard legacy donor values 0..2 before accepting them.
- Nested accessor cast result is dereferenced without a null check at 0x8b96b8.
  A readable arbitrary accessor is insufficient: require exact gCInteraction schema.
- Vtable 0xf2b5e8: IsVisual 0x8ba150 returns true, GetBoundary inherited invalid box,
  IsPhysicRelevant inherited false; OnUpdatedWorldMatrix 0x8b9fd0 clears cached proxy.
  OnListenEntityEvent 0x8ba160 interacts with native attachment/navigation registration.
  Peer/owner and add/remove policies must account for this before enabling edits.

Engine.dll eCEntity OnRead 0x6a2ee0 reads explicit SaveGameRelevant from version 216,
then rebuilds property sets. Invalidate 0x6a4340 defaults that flag true for older
entities; absence is not false. IsSaveGameRelevant 0x6a5830 reads bit 19, setter
0x6a35c0 writes it. Do not clear authored save relevance on removal. Review template
flags separately. Item presence also affects the existing offline geometry flag;
do not couple its update solely to `report.bounds`.

## GUI dependency reader

`property_sets/gui.rs` reads only actual ImageName properties, not every string-table
entry. It keeps duplicates ambiguous and requires a unique mounted compiled atlas.
Native path: eCGuiBitmapProxy2::Resolve 0x52ef80 -> QueryBitmapA 0x517720 ->
0x52c550 (PathGetFileName, lowercase key). Loader 0x52cc60 reads
compiled_imagelists.bin through eCDocArchive::ReadBinary 0x725b20:
V001, bool, count, count*(two timestamp words + string title), count accessors.
Collection OnRead 0x5313a0: count + lists + base tail; list OnRead 0x532ff0:
base u16 + count + images. Corpus: 7 collections, 67 lists, 640 Image2,
127 SplitImage2, one LayeredImage2; all class versions 1.

Layered lookup is explicitly refused until its BackgroundImage/OverlayImage dependencies
are reviewed; its presence does not prevent ordinary icon lookups. Raw XML import
also refuses instead of assuming the compiled library has precedence. Missing old icons
must remain explicit; existing unchanged-resource retention is not proof of availability.
This read-only dependency work is not an in-game rendering result.

Checkpoint verification: 377 workspace tests passed (including six GUI dependency fixtures),
3092 corpus files round-trip exactly. Of 417 distinct nonempty Item icon names, 413 resolve;
`ic_it_head_gyrger` and `ic_it_heart_ashbeast` are duplicated, `ic_it_torch_burning` and
`icon_missing` are absent. They refuse explicitly; no stock payload was repaired.
Reports and workspace log: `build/tests/gameplay-base-development/`.

## Next actions

1. Done 2026-10-23: `gameplay::validate_base` / public read-only `check_base_schema`.
   Item: class 57, exact 20 required + optional CombatHitRangeOffset/IsDangerousWeapon,
   raw `57,0,0,0,0,0,<bool kept verbatim>`. Interaction: class 86..88, raw u16 equals the
   class version, 24 required + optional RoomChangedScript, every accessor an exact
   `gCInteraction` v1 `[1,0]` with the five fields, no trailing bytes; pre-88 FocusPriority
   must be 0..2 (corpus: only 0/1 in 243 legacy sets). Corpus: all 3165 Item and 8748
   Interaction sets pass (`survey-schema.json`); fixture refusals in `gameplay_tests.rs`.
   Not yet called by `prepare`/`edit_entries`: wire it when the profiles are enabled.
2. Done 2026-10-23: `gameplay::item_template_targets` (Recipe CraftIngredients/ResultItem,
   Item.ItemInventory) must resolve to templates with gCItem_PS at plan time
   (`Report::required_item_templates`) and in the final merged graph
   (`SaveGuard::require_classes`; a merged edit stripping Item from the target refuses the
   save atomically - test `recipe_targets_must_be_item_templates_...`). Existing Recipe edits
   now carry this guard; 471 real owners unchanged (`gameplay-sets-development/corpus-item-targets.json`).
   Item removal: `Report::removed_item` -> `SaveGuard::require_isolated` (fail-closed: no
   incoming GUID refs incl. creator/self and no incoming names, before and after the
   transaction; no project snapshot = refusal). Not reachable until the Item profile is
   enabled, so it has no end-to-end test yet: add one in step 4. Item.ItemWorld/Spell
   targets have no corpus values; decide their policy with the profile (refuse non-null).
3. Done 2026-10-23, profiles enabled (`profile()`, never `peer()`): edits of Item/Interaction
   reuse the gameplay policy - every other set must be a reviewed visual peer, leaf or retained
   peer and stay byte-identical. Owner rules (`validate_owner`): without Interaction no Item,
   leaf, Dialog, NavOffset or Damage may remain. Donor/existing sets pass `validate_base`;
   donors also need null Item.ItemWorld/Spell and Interaction.Owner/Spell (no corpus values).
   IconImage is a mandatory GuiBitmap resource. Layer Item add needs `SaveGameRelevant=1`
   and sets `unknown_b3=1` (all 2452 layer Item owners); removal keeps both (flag 1 without
   offline-policy classes is common). Template Item add needs flags[1], [3], [4] = 1 (every
   Item template); flags are never rewritten. Corpus census `examples/gameplay_base_check`
   (60 attempts per operation, `base-check.json`): 240/240 no-ops exact, 58 layer Item removals,
   36 Interaction additions; template Item removals blocked by creator/incoming references;
   other refusals are unreviewed peers (lights, StateGraph, Mover, BodyPart, Animation, ...).
4. Done 2026-10-23: `examples/gameplay_base_check GAME [LIMIT]` (release, ~37 min sequential; parallel since 2026-10-24) runs every
   real owner (layer 2452 Item / 7427 Interaction, template 713 / 1321): no-op must keep the
   bytes, removal must equal the document minus that set, a changed replacement (2 layer +
   2 template donors) must differ only inside the set; 40 additions per kind/class undo exactly
   (Interaction by a real removal plan; Item by hand, because removal needs a project snapshot
   of the changed document, with only the reviewed layer geometry flag allowed to differ).
   Result `cycles.json`: all 11913 no-ops, 2677 removals, 6964 replacements, 160 add cycles
   pass; zero byte mismatches. Every refusal is a policy refusal (unreviewed peers such as
   Animation/FreePoint/BodyPart/StateGraph/Mover/Lock, Interaction under Item/NavOffset/leaves,
   leaves under Item, 351 template Items with incoming GUID refs, unsaved layer owners).
   No sampled layer Item addition needed to raise the geometry flag (fixture test covers it).
   End-to-end isolation test `item_removal_requires_an_isolated_owner_before_and_after_the_merged_save`:
   isolated template removal saves; a merged layer edit adding a creator reference refuses the
   whole transaction with both files unchanged; an existing reference refuses the plan.
   384 workspace tests pass. Next: Lock/Inventory/StateGraph, then other gameplay classes.

Leaf manual cases remain separately staged, uninstalled and unconfirmed. See
`notes/gameplay-property-sets.md`. Physics/navigation/bounds tasks remain in scope.
