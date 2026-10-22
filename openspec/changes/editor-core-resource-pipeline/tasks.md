# Tasks

## 1. Lossless model

- [ ] 1.1 Full XMSH model (all vertex streams, submeshes, materials). Check: every corpus XMSH round-trips byte-identical.
- [ ] 1.2 XMSH writer for edited meshes; parse/readback of written files.

## 2. Collision and caches

- [ ] 2.1 XCOM writer. Check: `tools/test-xcom.ps1 -PhysXDirectory <path>` agrees with native PhysX 2.x.
- [ ] 2.2 Cooker for mesh and collision caches in the library; both catalogs match the resources.

## 3. Import and install

- [ ] 3.1 Staged import from an interchange format (pick with the user, e.g. OBJ/glTF).
- [ ] 3.2 Transactional install/restore through `asset_bundle`; replace the procedural probe workflow.
- [ ] 3.3 In-game: an imported static model is visible and collides. Check: user-confirmed.
