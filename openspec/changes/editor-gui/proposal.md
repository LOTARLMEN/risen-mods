# Proposal

## Why

Work-order item 3. After the core and CLI are complete, a visual editor is needed: scene view, camera,
selection, properties, placement/transforms and saving. The old Risen Editor is a reference/viewer
only and has known serialization bugs. Starts after `editor-cli-full-coverage`.

## What Changes

- New GUI application on top of `risen-formats` (viewer first: meshes/textures from XMSH/XIMG).
- Then editing: selection, property panel, placement/transforms, save through the same core operations.
- Optional: talk to the live bridge (edit in the editor, see it in the game).

Out of scope: any second implementation of format logic in the GUI.

## Capabilities

### New Capabilities
- `editor-gui`: visual world viewer and editor over the shared core.

### Modified Capabilities

## Impact

New crate under `rust/`; toolkit chosen in `design.md` at the start of this change.
