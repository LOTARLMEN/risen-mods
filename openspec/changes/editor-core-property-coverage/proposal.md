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

Tasks 1.1 and 2.1 are complete under the accepted legacy-enum policy. Task 2.2 now supports
Book/Letter/Recipe/CastInfo edits with strict retained-peer policies, project references and exact
layout/owner checks. All 471 real owners and 32 cross-document cycles passed; 371 workspace tests.
Four manual-test TPLEs are staged, not installed or user-confirmed. Continue 2.2 with editing
Item/Interaction themselves, then Lock/Inventory/StateGraph and remaining gameplay groups;
physics/navigation/bounds tasks remain open. See `notes/gameplay-property-sets.md` and
`notes/property-set-inventory.md`; the full objective is unchanged.

User requested a break after this checkpoint. Item/Interaction investigation and dependency
groundwork are saved in `notes/gameplay-base-review.md`; these two edit profiles remain disabled.
Resume their schema/owner/final-transaction dependency guards before enabling add/remove/replace.
