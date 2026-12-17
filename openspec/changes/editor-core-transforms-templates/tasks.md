# Tasks

## 1. Transforms

- [x] 1.1 Rotate API (yaw/pitch/roll, local/world) with children, bounds and embedded poses.
      Done (2026-12-01): pass 16 transform tests, 412 exact mounted layer round trips,
      both edited readbacks on Phil_Work and `tools/test-transforms.ps1` with the fresh CLI.
- [x] 1.2 Scale API with native limits (refuse non-unit triangle collider scale). Check: refusal tests + allowed cases.
      Done (2026-12-01). Pass 29 transform and bounds tests, 412 exact layer round trips,
      a scaled stock crate readback and a byte-identical stock triangle refusal.
      Native check report is in `build/tests/editor-transform-scale/`.

### Priority fixes before task 2.2 (2026-12-17)

See `build/tests/audit-20261217-1810/probe.rs` and `probe.log`. The installation plans were not applied.

- [ ] 1.3 Prevent layer-only saves when a transform invalidates compiled navigation geometry.
      Check the entire subtree. Require a consistent layer and XNAV pair or refuse before backup.
      Test translation, rotation, scaling and a parent edit. Include CLI `move` and an unaffected object.
      Don_Camp_Nav #1 differs from XNAV by 933.24 cm after a 90-degree turn.
- [ ] 1.4 Enforce the same collider limits for matrix replacement and relative scale.
      Test Vulcan_Dungeon_Dyn #481 at double scale through both APIs. Check unchanged bytes on refusal,
      a disabled descendant and a supported uniform primitive scale.
- [ ] 1.5 Verify the bounds of scaled nonvisual colliders against the engine and correct unsafe edits.
      Testlevel_Events #11 keeps its local box at double scale. The collider callback model doubles it.
      Compare stored, loaded and refreshed bounds. Test the supported result or a lossless refusal.
- [ ] 1.6 Protect unknown rigid-body layouts when updating embedded poses.
      A turn changes 14 bytes of a synthetic version 66 body in Testlevel_Events #1.
      Check byte-identical refusal for unknown or truncated layouts on an owner and a child.
      Verify pose updates on a supported version 65 body.

## 2. Templates

- [x] 2.1 Checked template edits (name, properties, sets) through `document::Plan`.
      Done (2026-12-01). Verify 364 tests, 2,680 exact mounted template reads, isolated save and restore,
      and refusal of stale inputs or name conflicts. See `build/tests/editor-template-edit/`.
- [ ] 2.2 Create a template from a donor; install with localization in one transaction.
- [ ] 2.3 Multi-template copy/spawn: research; implement or document the refusal.

## 3. Localization

- [ ] 3.1 Checked TAB cell/key edit operation; `tab-set`/`tab-delete` use it.
