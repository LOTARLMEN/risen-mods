# Proposal

## Why

Editor core item 1.4 (inventory step E). Placement can translate and set yaw, and `set_world_matrix`
has the math, but there is no public rotate/scale with native collider limits. Templates can be
read, copied and spawned, but not edited or created from a donor together with texts; multi-template
copy/spawn is refused. Localization rows are edited directly instead of through a checked operation.

## What Changes

- Public rotate (yaw/pitch/roll) and scale operations over the existing matrices, bounds and embedded
  rigid/navigation poses, refusing scales the native physics does not support (non-unit triangle collider scale).
- Checked template edits: name, properties, property sets; create a template from a donor.
- Install a template together with its localization in one transaction.
- Multi-template copy/spawn: either supported with checks or kept as an explicit, documented refusal.
- Checked TAB cell/key edits instead of direct row changes.

Out of scope: CLI flags (`editor-cli-full-coverage`). Details: `notes/geometry-placement.md`,
`notes/world-editing.md`, `notes/editor-core-inventory.md` (rows "Transforms", "Templates", "Localization").

## Capabilities

### New Capabilities
- `editor-transforms`: rotate and scale of entities with native limits.
- `editor-templates`: checked template edits, donor-based creation and install with texts.

### Modified Capabilities

## Impact

`rust/risen-formats` (`lrent.rs`, `tple.rs`, `tab.rs`, `document`), geometry test scripts `tools/test-transforms.ps1`.

## Resume point — 2026-12-17

Prioritize the audit fixes in tasks 1.3–1.6 before donor creation in 2.2.
Start with stale navigation data and unsupported scales through matrix replacement.
Then check the nonvisual collider bounds and protect unknown rigid-body layouts.
See `build/tests/audit-20261217-1810/report.md` for the local evidence.

## Completed work — 2026-12-01

Task 1.1 adds relative rotation about world or entity axes. The transform
keeps the selected origin, descendant local matrices and unexplained
layer extents. It refreshes bounds and embedded poses. Task 1.2 applies
relative factors in entity axes and checks collider world bases throughout
the subtree. Verify 29 tests and 412 mounted layer round trips.

Task 2.1 saves the registered template name and reviewed typed or set changes in one
transaction. It checks mounted baselines and name conflicts before writing. Verify 364 tests
and 2,680 mounted template round trips.
