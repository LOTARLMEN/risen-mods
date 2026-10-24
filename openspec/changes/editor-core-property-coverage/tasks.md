# Tasks

## 1. Enums

- [x] 1.1 Review the 15 enum types without reference schemas against native code; retain raw values
      without default domains when historical definitions cannot be established (user accepted 2026-10-23).
      Check: generator tests, corpus values all labelled or kept raw. All 719 values located in 57 test documents; 3446 packed
      documents round-trip exactly. Native review proves deprecated handling / mismatching NPC
      types, not complete old definitions. No domains/aliases added. Evidence: `notes/enum-catalog.md`,
      `build/tests/enum-native-development/` (6 Rust + 6 generator tests, 6 slots / 8 code sites).

## 2. Set classes

- [x] 2.1 Inventory gameplay/physics/navigation set classes in the corpus: class IDs, peers, layouts,
      external refs; pick the order with the user.
      User accepted gameplay next (2026-10-23), followed by physics/navigation. Mounted census:
      3092 exact round trips, 188762 sets / 70 classes, 69 known native IDs, zero reference gaps.
      Layout/peer/ref/refusal report: `examples/property_set_inventory`,
      `notes/property-set-inventory.md`, `build/tests/property-set-inventory-development/`.
- [ ] 2.2 Gameplay classes: donor add/remove/replace with guards. Check: real-owner add/remove cycles, corpus round trip.
      Partial (2026-10-23): Book/Letter/Recipe/CastInfo edits implemented with unchanged-peer,
      layout, owner and reference guards. Native: 25 lifecycle slots and absolute recipe template
      lookups. All 471 real owners pass no-op/remove/changed replace; 32 cross-document add/remove
      cycles and 3092 exact round trips. Evidence: `build/tests/gameplay-sets-development/`,
      `notes/gameplay-property-sets.md`. Manual checks prepared separately, not yet passed.
      Resume: editing Item/Interaction themselves, then Lock/Inventory/StateGraph and remaining
      gameplay classes. The whole 2.2 checkbox stays open until those groups are implemented.
      Break checkpoint (2026-10-23): raw-reference transfer groundwork, read-only Item/Interaction
      survey and GUI bitmap resource lookup saved. Item/Interaction edits remain disabled pending
      their schema/owner/final-save guards. Resume details: `notes/gameplay-base-review.md`.
      Step 1 done (2026-10-23): strict Item/Interaction root + nested schemas, all corpus sets
      pass, fixture refusals. Step 2 done: Item-template class requirements for Recipe and
      ItemInventory targets at plan time and in the final merged save; fail-closed isolation
      guard for Item removal (end-to-end test pending until the profile exists). Step 3 done:
      Item/Interaction profiles enabled with owner, flag, save-relevance and icon guards;
      census `build/tests/gameplay-base-development/base-check.json`. Step 4 done: every real
      owner (11913) passes no-op; 2677 removals, 6964 changed replacements and 160 add cycles
      match the expected bytes, all other attempts are policy refusals (`cycles.json`);
      end-to-end merged-save isolation test; 384 workspace tests. Next: Lock/Inventory/StateGraph.
      Lock step 1 (2026-10-23): native layout/combination generator reviewed, read-only strict
      schema; 354/354 corpus sets valid, 351 combinations match the generator (3 chest templates
      do not). Not editable yet; next Key policy and peer review. `notes/gameplay-lock-review.md`.
      Lock steps 2-3 done (2026-10-23): profile enabled. Native consumer proof
      `tools/check-gameplay-lock.py` (missing Lock reads as Locked; SwingDoor never opens).
      Key null or Item template; inconsistent-combination donors refused; Lock requires
      Interaction; 15 Lock-reading Interaction scripts require Lock; StateGraph/Mover/Door/
      NavHelper/Inventory/Animation retained unchanged only for Lock-only edits; add uses the
      Item save envelope. Census `gameplay_lock_check`: 350 no-ops, 354 replacements, 80 add/
      remove cycles exact; stock removals refused by the script rule; 387 workspace tests.
      Next: Inventory/StateGraph, then remaining gameplay classes.
      Inventory step 1 (2026-10-24): native OnRead/OnWrite and stack/slot readers reviewed
      (load drops Amount 0/null/deleted stack templates, v3 keeps slot indices 1..14 only,
      v2 slot array unbounded, 21-bit Amount/Selection fields); read-only strict schema
      `check_inventory_schema`, 3097/3097 corpus sets valid (3 stack layouts, slot v3/v2).
      Slots 10/11/12 are head/body/helmet visuals, unrelated to stack EquipSlot. Not editable;
      next consumers/owner/template policy. `notes/gameplay-inventory-review.md`.
      Inventory step 2 (2026-10-24): native consumers `tools/check-gameplay-inventory.py`:
      40 Game.dll lookups, unchecked only in FilterStackIndex and Attach/DetachItemFromSkeleton
      (an NPC without Inventory can crash); Script.dll accessors and OpenLoot read a missing
      Inventory as empty; 354 Script_Game consumers. Next: step 3 policy (NPC requires
      Inventory, container loot scripts, Item targets, save envelope), then enable + cycles.
      Inventory step 3 (2026-10-24): profile enabled. Donors: native OnWrite layout (stack
      fields, slot v3) and corpus values only (124 legacy stock sets replaceable, not copyable);
      stack/slot Templates must be Item templates (plan + final save). Owner rules: Inventory
      requires Interaction, NPC requires Inventory, no Inventory next to Item, 32 Inventory-
      reading scripts (PSInventory consumers + 4 OpenLoot callers) require it; NPC/container
      peers retained unchanged for Inventory-only edits; Item save envelope for additions.
      Census `gameplay_inventory_check`: 3097 replacements, 2951 no-ops, 80 add/remove cycles
      exact; every removal refused by policy; Lock census unchanged; 391 workspace tests.
      `notes/gameplay-inventory-review.md`. Next: StateGraph, then remaining gameplay classes.
      StateGraph step 1 (2026-10-24): native tree reviewed (PS -> State -> Action -> Filter,
      inline transitions). PS and State OnRead cast nested objects unchecked (a wrong class
      crashes); FindPath dereferences unresolved transition targets unchecked; DefaultState,
      FollowState/TriggerState names and target indices are checked natively. Read-only strict
      schema `state_graph::check_state_graph_schema`: 736/736 corpus sets valid (8 action and
      4 filter classes, legacy Trigger/Wait layouts); tolerated stock shapes reported (32
      unresolved DefaultState, 8 sets with out-of-range indices, 50 null targets). Not
      editable; next native consumers (Script.dll/Script_Game, other sets), then policy.
      `notes/gameplay-stategraph-review.md`.
      StateGraph step 2 (2026-10-24): native consumers `tools/check-gameplay-stategraph.py`:
      one Game.dll lookup (TriggerState on its target, null-checked); 5 Script.dll accessors
      null-checked; unknown state names fail closed (no crash). 59 Script_Game consumers with
      literal state names (14 names; 28 interaction/telekinesis scripts) - removing the set or a
      named state silently breaks those interactions/quests. Recheck fixed the Inventory count
      (45 Game.dll lookups, 5 more Script.dll wrappers, all null-checked; policy unchanged).
      Next: step 3 policy (scripted owners require the named states, renames vs saves and
      TriggerState references), then enable + cycles.
      StateGraph step 3 (2026-10-24): profile enabled. Owner survey
      `examples/state_graph_owner_survey`; tool now also lists the 100 entity names consumers
      look up (Entity::GetEntity). Donors: strict schema + fully resolved graph (641/736 stock).
      TriggerState targets must have a StateGraph (plan + final save); replacement keeps every
      state name; addition carries the names of 32 owner Interaction scripts, uses the Item save
      envelope, PlayAni needs eCMover_PS; removal refused for scripted owners, 20 script-looked-up
      names and any referenced owner (isolation guard). Census `gameplay_state_graph_check`
      (70 s): 634 no-ops, 616 changed replacements, 137 removals, 80 additions exact, the rest
      policy refusals; script tables match consumers.json; Lock/Inventory censuses identical.
      Item/Interaction census not rerun (StateGraph is now a retained peer there).
      `notes/gameplay-stategraph-review.md`. Next: remaining gameplay classes.
- [ ] 2.3 Physics classes (collider/rigid body sets; native scale limits from `notes/geometry-placement.md`).
- [ ] 2.4 Navigation classes (navigation zones/paths and their refs).

## 3. Bounds

- [ ] 3.1 Rule for removing the last bounds source of an entity (now refused).
- [ ] 3.2 Exact narrowing of authored aggregate extents (now conservative, reported as a warning).
