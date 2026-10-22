# Proposal

## Why

Editor core item 1.5 (inventory step F). `geometry.rs` keeps only positions/triangles of XMSH, which
cannot rewrite an original mesh. Custom models work only through the procedural probe
`tools/probe-mesh-assets.py`; that is not a resource editor.

## What Changes

- Lossless static XMSH model: all vertex streams, submeshes and materials, byte-identical round trip.
- XMSH writer, XCOM collision writer and a separate cooker for `compiled_meshes.bin` /
  `compiled_collision_meshes.bin` caches, moved into `risen-formats`.
- Staged import from a common interchange format and transactional install (`asset_bundle`).

Later, separate changes (not here): materials/textures, skinning/animation, terrain with seams/LOD/navigation.
Details: `notes/asset-editing.md`, `notes/editor-core-inventory.md` (rows "Visible resources", "Custom resources").

## Capabilities

### New Capabilities
- `editor-static-mesh-pipeline`: lossless static mesh/collision read, write, cook, import and install.

### Modified Capabilities

## Impact

`rust/risen-formats` (`resource.rs`, `geometry.rs`, `asset_bundle.rs`, new mesh/cooker modules),
`tools/install-mesh-assets.ps1`, `tools/test-xcom.ps1`.
