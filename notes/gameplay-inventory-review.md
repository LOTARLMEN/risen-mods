# gCInventory_PS review — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2, Inventory group. Step 1 (2026-10-24): native
layout and read-only strict schema `property_sets::inventory::check_inventory_schema`.
No edit profile is enabled; Inventory stays a retained-unchanged Lock peer only.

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

## Next (edit policy, not done)

Native/script consumers of the inventory (Script.dll PSInventory accessors, trade/plunder
generation, NPC equipment from slots 10..12), owner rules (NPC and container profiles,
Lock/Interaction scripts that read it), Item-template requirement for stack and slot
targets at plan time and in the final merged save, save envelope (relevance 2), and
whether legacy layouts may be donors. Only after that enable the profile and run real-owner
no-op/replace/add/remove cycles.
