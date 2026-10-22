# Tasks

## 1. Common output

- [ ] 1.1 Shared `--json` result type for changing commands (GUIDs, old/new values, files, backup id).

## 2. Structure and entities

- [ ] 2.1 Layer/sector registry commands: register, unregister, rename, transfer.
- [ ] 2.2 Checked entity delete/rename/reparent/transfer; old `delete` uses the checked API.
- [ ] 2.3 `create-world` (with and without persistence); SectorPersistence get/set and register-with-persistence.
- [ ] 2.4 `delete-file` / `revert-override`.

## 3. Policy and diagnostics

- [ ] 3.1 Compatibility report output and explicit `--policy offline|preserve` on save.
- [ ] 3.2 `savegame-impact` command (replaces the example runner mode).

## 4. Values and transforms

- [ ] 4.1 `move` with rotation/scale (`--yaw/--pitch/--roll`, `--scale`, native limits).
- [ ] 4.2 Typed `set <guid> <property> <value>`; property-set commands.

## 5. History

- [ ] 5.1 `backups` listing with scope, files and restore order across world/document/asset backups.
- [ ] 5.2 Update skill `risen-world-edit` and `notes/world-editing.md`.
