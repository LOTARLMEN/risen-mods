# Proposal

## Why

Editor core item 1.3. Typed values cover the whole corpus (2.5M values, no opaque/refused), but safe
property-set operations exist only for the first visual profile (mesh, illumination, billboard, decal,
strip). Gameplay, physics and navigation sets, 15 enum types and some bounds cases are still refused,
so an editor cannot change most real objects.

## What Changes

- Donor add/remove/replace for gameplay, physics and navigation property-set classes, each with
  native class IDs, reviewed layouts and its own dependency guards.
- Confirm the 15 enum types without reference schemas (719 corpus values); only confirmed ones get
  default domains/aliases. The 17 unknown `eEPhysicRangeType` numbers stay non-selectable.
- Allow removing the last bounds source and narrowing authored aggregate extents only with an exact rule.
- Close unverified layouts/schemas listed in `notes/typed-properties.md` and `notes/property-sets.md`.

Out of scope: non-entity GUID schemas (`editor-core-world-dependencies` 3.1), CLI `set` command
(`editor-cli-full-coverage`). Details: `notes/property-sets.md`, `notes/typed-properties.md`,
`notes/enum-catalog.md`.

## Capabilities

### New Capabilities
- `editor-property-sets`: safe add/remove/replace of entity property sets and their checks.

### Modified Capabilities

## Impact

`rust/risen-formats` (`property_sets.rs`, `value/`, `enums.rs`, enum generator), corpus round trips.
