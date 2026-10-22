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
