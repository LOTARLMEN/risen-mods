# gCInventory_PS review — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, Inventory group. Step 1 (2026-10-24): native
layout and read-only strict schema `property_sets::inventory::check_inventory_schema`.
Step 2: native consumers. Step 3 (2026-10-24): edit profile enabled (policy below).

## Native (Game.dll)

- OnRead 0x8c1460: u16 must be 212 (else fail); stacks at +0x30 via 0x8cab20, slots at +0x48
  via 0x8c9640. OnWrite 0x8c14d0: u16 212; stacks u16 2, bool 1, u32 n, n stack records
  (`bCObjectBase` 0x60 bytes each); slots u16 3, u32 number of valid slots, then for each of
  the 15 slots with a valid template u32 index + gCInventorySlot record (index 0 included).
- Stack reader 0x8cab20: array v1 = accessor objects, v2 = bool + u32 + plain records.
  After reading it removes every stack whose Amount bits are 0, whose template is invalid or
  a deleted template (0x8cac96-0x8cacc6), calling the list callback at +0x10.
- Slot reader 0x8c9640: v3 = u32 n, (u32 index, record); only index 1..14 is stored
  (0x8c96c3), others are read into a temporary and dropped — so the slot 0 that OnWrite can
  emit is lost on reload. v2 = bool + u32 n + n positional records, record i copied into slot
  i when its template is valid, **without bounding n by 15** (heap overflow past slot 14).
  v1 = accessor objects.
- gCInventoryStack has no own OnRead; fields are properties. +0x58 is a packed u64:
  bits 0..20 Amount (SetAmount 0x8cece0: negative -> 0, masked to 21 bits), 21..41
  SelectLimit (0x8cee10, also clamps Selection), 42..62 Selection (0x8ceca0, clamped to the
  limit). Runtime ID +0x50 is assigned lazily (GetRuntimeID 0x8cedd0), not serialized.
- GetVersion 0x8c0330 = 212. GetSaveGameRelevance 0x8c1670 = 2 (full accessor object in
  saves, like Item). IsReferencedByTemplate 0x8c0190 = false. Create 0x8c0340 / Invalidate
  0x8c04c0 have no inventory state. GetDependencies 0x8c1680 adds every stack template and
  every valid slot template as template dependencies. OnCopyFrom 0x8c0110 copies both arrays.
- Enum names in Game.dll: gEStackType Normal/Trade/Hidden (0..2), gEEquipSlot None..Helmet
  (0..9), gESlot only `gESlot_None`.

## Corpus (`examples/inventory_survey`, `build/tests/gameplay-inventory-development/survey.json`)

3097 sets (2643 layer, 454 template), class version 212, properties exactly
GeneratedPlunder/GeneratedTrade (all false). All parse; 3097/3097 pass the strict schema.

- Stack array v2, flag 1 everywhere; 1747 sets have no stacks, max 20+. 3221 stacks:
  current layout (Amount, Selection, SelectLimit, QuickSlot, Type, EquipSlot, Template)
  3137; legacy layout with TransactionCount (no Selection/SelectLimit) 66; legacy layout
  with TransactionCount plus null Item / null CachedItem / Slot 0 — 18 (5 sets). Record
  header v201, properties v201, class data `01 00`; all field versions 30.
- Values: Amount 1..1000 (no 0), Selection/SelectLimit 0, TransactionCount 0, QuickSlot -1,
  EquipSlot 0 (no stack is equipped), Type 0/1/2 = 3204/16/1. Templates: 3203 resolve to
  Item templates, 16 stock targets are missing from the mounted corpus.
- Slots v3 in 2992 sets (0..3 records, indices 10/11/12, strictly increasing, field
  Template only, never null): 10 = head (Hero_Head, Ogre_Head, ...), 11 = armor/body
  (It_Armor, Armor_*), 12 = helmet. v2 in 105 sets (13..15 positional records, fields
  Template/Item/CachedItem/Slot, Item/CachedItem null, Slot 0, Template null in 1249).
  Slot templates are Item templates except 36 missing targets. No slot matches an
  equipped stack: slots are the character's visual parts, independent of EquipSlot.
- Owners: 2696 NPC profiles (gCNPC_PS + Navigation/Party/Skills/CombatSystem/...), 401
  container profiles (CollisionCircle/Interaction/NavOffset/Animation; 308 with Lock,
  21 also StateGraph/Mover/Decal). Layer SaveGameRelevant 1 for 2606, absent for 37;
  template flags `[1,1,0,1,1,(1,)0,0,0]`.

## Schema guard (done)

`check_inventory_schema`: class 212, exact property list, stack array v2/flag 1, the three
reviewed stack layouts, Amount 1..2^21-1, 0 <= Selection <= SelectLimit <= 2^21-1,
TransactionCount 0, QuickSlot >= -1, Type 0..2, EquipSlot 0..9, non-null stack Template;
slot v3 = Template only, index 1..14 increasing, non-null; slot v2 = n <= 15 and the legacy
4-field layout with empty Item/CachedItem/Slot. Refuses everything the native reader would
drop, truncate or overflow. 2 unit tests; 389 workspace tests.

## Native consumers (step 2, `tools/check-gameplay-inventory.py`, `native-check.json`)

- GetPropertySet(0x1f) sites (both `mov edx,1Fh` and `lea edx,[reg+1Fh]` forms): Game.dll 45,
  Engine.dll none. (Step 2 counted 40: its pattern missed 5 sites with register saves between
  the argument and the call; rechecked 2026-10-24 — UpdateInvItemList, the gCInventoryList and
  gCDialog_PS internals, gCInfoCommandGive::Execute, gCRuntimeInfo::AssureItems — all null-checked,
  two through a dynamic cast.) Game.dll null-checks the result everywhere except three functions:
  `gCInventoryList::FilterStackIndex` 0x858943 (inventory GUI list of the connected
  character, dereferences +0x38 directly) and `gCInventorySlot::DetachItemFromSkeleton`
  0x8cbe97 / `AttachItemToSekelton` 0x8cc190 (character holding items: GetStackFromSlot on the
  looked-up PS). So a character (NPC) without Inventory can crash in native code.
- Script.dll: 99 functions — the PSInventory accessors plus PSCastInfo::Consume,
  GUI2::OpenLoot and (found by the 2026-10-24 recheck) PSAnimation::GetBodyPart,
  PSCombatSystem::GetCombatMode/GetCombatPose and PSInteraction::PlayerUseStack/
  PlayerUseQuickSlot, which test the looked-up Inventory before use. A scan found a null-checked lookup in every accessor; OpenLoot checks the
  loot target's Inventory before GetStackCount (reviewed by hand). Script access to a
  missing Inventory therefore reads as empty.
- Script_Game.dll: 354 functions import PSInventory, 103 of them interaction scripts
  (chests, cupboards, sarcophagi, crafting stations, animals/monsters for plunder, ...).
  Most read the actor's (player's) inventory; whose inventory each one reads is not
  separated yet.

## Edit policy (step 3, enabled 2026-10-24)

- Donors (`inventory::validate_inventory_donor`): strict schema plus the layout the native
  OnWrite emits today (current stack fields, slot array v3) and the corpus values: QuickSlot -1,
  Selection/SelectLimit 0, EquipSlot 0, Generated flags false. 124 stock sets are outside
  (105 slot v2, 19 legacy stacks); they can still be replaced or removed, not copied.
- Every stack and slot Template must be an Item template at plan time and in the final merged
  save (`item_template_targets` -> `SaveGuard::require_classes`); class-data Template proxies are
  checked through the reviewed layout sites, donor-self targets refused. Stock owners with one
  of the 16 + 36 missing stock targets refuse a no-op replacement (unresolved reference).
- Owner rules (`gameplay::validate_owner`): Inventory requires Interaction (all 3097 owners have
  one); gCNPC_PS requires Inventory (three unchecked native sites; the only 3 stock NPCs
  without one are the Inferno and Tideworm templates and a Testlevel entity, which may only
  gain one); no Inventory next to gCItem_PS (no stock owner). When Inventory or Interaction
  changes, an owner without Inventory may not use `INVENTORY_SCRIPTS`: the Script_Game
  PSInventory interaction consumers and the 4 GUI2::OpenLoot callers
  (`script_game_open_loot` in native-check.json) that only Inventory owners use in the
  corpus (`inventory_scripts` in survey.json). Missing Inventory reads as empty there.
- Peers retained unchanged only for Inventory-only edits: NPC sets (Navigation,
  DynamicCollisionCircle, CharacterMovement, NPC, ScriptRoutine, Party, CombatSystem, Skills,
  Focus, MapInfo) and container Animation/StateGraph/Mover; the rest are already reviewed
  peers. Native readers look the Inventory up per call and null-check it.
- Additions use the Item save envelope (layer SaveGameRelevant=1; template flags 1/3/4 = 1).

## Corpus census (`examples/gameplay_inventory_check`, `cycles.json`, ~3 min parallel)

3092 files exact. Changed replacements: all 3097 owners (2643 layer + 454 template) touch only
the Inventory. No-op: 2951 exact; 146 refused (124 legacy donor layouts, 22 unresolved stock
targets). Removal: refused for every owner (2696 NPC rule, 401 container script rule:
PreInteract_Player_Chest/Cupboard/Sarcophagus, Interact_Player_PirateTreasure). Add/remove:
80 cycles exact; add refusals are unreviewed owner peers (Door, AIHelper, Projectile, ...),
missing save relevance, and 2 NPC templates whose cycle removal the NPC rule refuses. Every
policy-outside stock donor was refused on every owner (24776). Lock census unchanged after
the profile; Item/Interaction census: identical operations, refusal texts name StateGraph
instead of Lock since the Lock profile (same counts).
