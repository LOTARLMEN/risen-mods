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
      Resume: native Item/Interaction peer policies and Book/Letter/Recipe/CastInfo first;
      then Lock/Inventory/StateGraph and remaining gameplay classes. Inventory grants no new edit profiles.
- [ ] 2.3 Physics classes (collider/rigid body sets; native scale limits from `notes/geometry-placement.md`).
- [ ] 2.4 Navigation classes (navigation zones/paths and their refs).

## 3. Bounds

- [ ] 3.1 Rule for removing the last bounds source of an entity (now refused).
- [ ] 3.2 Exact narrowing of authored aggregate extents (now conservative, reported as a warning).
