# Tasks

## 1. Enums

- [ ] 1.1 Confirm definitions of the 15 enum types without reference schemas from native code
      (list in `notes/enum-catalog.md`). Check: generator tests, corpus values all labelled or kept raw.

## 2. Set classes

- [ ] 2.1 Inventory gameplay/physics/navigation set classes in the corpus: class IDs, peers, layouts,
      external refs; pick the order with the user.
- [ ] 2.2 Gameplay classes: donor add/remove/replace with guards. Check: real-owner add/remove cycles, corpus round trip.
- [ ] 2.3 Physics classes (collider/rigid body sets; native scale limits from `notes/geometry-placement.md`).
- [ ] 2.4 Navigation classes (navigation zones/paths and their refs).

## 3. Bounds

- [ ] 3.1 Rule for removing the last bounds source of an entity (now refused).
- [ ] 3.2 Exact narrowing of authored aggregate extents (now conservative, reported as a warning).
