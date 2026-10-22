# Proposal

## Why

Work-order item 2 (inventory step G). Many checked core operations have no command yet, so agents
and the user can reach them only through example runners. The old `delete` still bypasses the
checked API. Starts after the editor core changes are done.

## What Changes

- Commands for: register/unregister/rename/transfer of layers and sectors; checked entity
  delete/rename/reparent/transfer (old `delete` moves to the checked API); `create_world`,
  `create_world_with_persistence`; `sector_persistence`/`set_sector_persistence`,
  `register_sector_with_persistence`; `delete_file`/`revert_override`; compatibility report and an
  explicit `save_with_policy` choice; `savegame_impact` diagnostics.
- `--json` results for changing commands: created/changed GUIDs, old/new values, written files, backup id.
- Rotation and scale in `move` (native limits) and a generic typed `set <guid> <property> <value>`.
- `backups`/history: world, document and asset backups with time, scope, files and restore order.
- Commands for operations added by the core changes (property sets, templates, resources).

Out of scope: rewriting existing read-only commands; live bridge (it does not replace offline commands).
Details: `notes/editor-core-inventory.md`, `notes/world-editing.md`.

## Capabilities

### New Capabilities
- `editor-cli`: command-line access to every checked core operation with machine-readable results.

### Modified Capabilities

## Impact

`rust/risen-cli` only; logic stays in `risen-formats`. Skill `risen-world-edit` needs the new commands.
