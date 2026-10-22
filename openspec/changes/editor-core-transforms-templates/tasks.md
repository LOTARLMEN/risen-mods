# Tasks

## 1. Transforms

- [ ] 1.1 Rotate API (yaw/pitch/roll, local/world) with children, bounds and embedded poses.
      Check: `tools/test-transforms.ps1`, corpus round trip.
- [ ] 1.2 Scale API with native limits (refuse non-unit triangle collider scale). Check: refusal tests + allowed cases.

## 2. Templates

- [ ] 2.1 Checked template edits (name, properties, sets) through `document::Plan`.
- [ ] 2.2 Create a template from a donor; install with localization in one transaction.
- [ ] 2.3 Multi-template copy/spawn: research; implement or document the refusal.

## 3. Localization

- [ ] 3.1 Checked TAB cell/key edit operation; `tab-set`/`tab-delete` use it.
