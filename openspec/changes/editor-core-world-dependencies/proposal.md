# Proposal

## Why

Editor core item 1.2 (world and dependencies) is mostly done: registry/GUID/name graphs, checked
entity delete/rename/reparent/transfer, file removal, SectorPersistence refs, standalone worlds,
compatibility report with `save_with_policy`, and a read-only savegame reader with impact
diagnostics. What is left are the links the core cannot yet prove: saved payloads vs. the edit
plan, runtime target resolution, scripts, and whether a new world actually starts in the game.
Until these are closed the core cannot say if an edit is safe for existing savegames.

Resume point (2026-10-22): the saved payload envelope and the first class-data profile are done
(`notes/savegame-payloads.md`, `build/tests/savegame-payload-development/result.json`).
Start with task 1.1. Check `git status` and `notes/project-registry.md` first.

## What Changes

- Link decoded saved property sets and saved SectorPersistence to `EditPlan` before/after state.
- Decode the remaining saved class data/values that carry references; keep the rest opaque.
- Resolve saved parent/creator and saved-only/removed targets the way the runtime does.
- Prove (in game) that a world from `create_world`/`create_world_with_persistence` starts.
- Widen donor/transfer profiles only where native evidence exists.
- Decide the runtime/script/savegame policy, including whether a savegame migration is in scope.
- Cover non-entity GUID schemas and navigation refs that are still refused as "not reviewed".

Out of scope: CLI commands for these APIs (change `editor-cli-full-coverage`), property-set
classes beyond references (change `editor-core-property-coverage`).
Details: `notes/project-registry.md`, `notes/project-compatibility.md`, `notes/reference-coverage.md`,
`notes/savegames.md`, `notes/savegame-impacts.md`, `notes/savegame-payloads.md`,
`notes/world-creation.md`, `notes/sector-activation.md`.

## Capabilities

### New Capabilities
- `editor-savegame-compatibility`: how an edit plan is judged against existing savegames.
- `editor-world-dependencies`: runtime, script and non-entity GUID dependencies of world edits.

### Modified Capabilities
<!-- Baseline specs are written in migration session 2; none exist yet. -->

## Impact

`rust/risen-formats` (`savegame`, `references`, `registry`, `script_refs`, `EditPlan`), example
runners in `risen-formats/examples`, notes listed above. In-game checks need a test world install.
