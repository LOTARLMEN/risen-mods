# Proposal

## Why

Work-order item 4, deferred by the user (2026-10-19) until editor core, CLI and GUI are done.
Physics was started (falling crate support via native SetMovementMode(4), user-confirmed drops from
1 m and 2 m) but only for one unit-scale dynamic box. Do not extend physics before this change starts.

## What Changes

- Agreed scope of object/collider types and their native interactions.
- Hero interaction with active physical objects (crates, slabs/plates): push/move, jump/climb/stand on,
  native focus/use/activation; check that adding/releasing physics does not break them.
- Hero walking along an elongated object that starts falling: continued support, relative movement,
  landing; tell walking off an edge from a support bug.
- Moving/rotating supports, other shapes, save/load of physics state, regressions.
- "Bake" a live change into world files so it survives a new game.

Details: `notes/live-moving-support.md`, `notes/geometry-placement.md`, `notes/live-bridge.md`,
`build/tests/live-support/`.

## Capabilities

### New Capabilities
- `mod-physics-interaction`: hero and world interaction with physical objects created or released by our mods.

### Modified Capabilities

## Impact

`mods/live-bridge`/live verbs, `mods/world-debug`, `risen-formats` for bake. In-game tests with prior warning.
