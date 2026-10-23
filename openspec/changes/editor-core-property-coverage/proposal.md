# Proposal

## Why

Editor core item 1.3. Typed values cover the whole corpus (2.5M values, no opaque/refused), but safe
property-set operations exist only for the first visual profile (mesh, illumination, billboard, decal,
strip). Gameplay, physics and navigation sets, 15 enum types and some bounds cases are still refused,
so an editor cannot change most real objects.

## What Changes

- Donor add/remove/replace for gameplay, physics and navigation property-set classes, each with
  native class IDs, reviewed layouts and its own dependency guards.
- Review the 15 enum types without reference schemas (719 corpus values) against native code.
  User decision 2026-10-23: their complete historical definitions are not established; preserve
  the old values exactly, add no default domains/aliases, and continue set-class work. Native
  deprecated-field handling is documented without relabelling old types as modern ones.
  The 17 unknown `eEPhysicRangeType` numbers also stay non-selectable.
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

## Resume point — 2026-10-23

Tasks 1.1 and 2.1 are complete under the accepted legacy-enum policy. Continue at 2.2:
review Item/Interaction peer dependencies for the first Book/Letter/Recipe/CastInfo operations,
then the remaining gameplay groups. `notes/property-set-inventory.md` records the mounted
70-class census and limits. No new structural edit profiles have been enabled yet.
