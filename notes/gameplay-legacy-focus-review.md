# Legacy Focus property set — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2j, reviewed 2026-11-02. This is a strict read-only
schema for historical serialized data. It supplies no native ID, editable profile or enum domain.

## Bounded native evidence

`tools/check-gameplay-legacy-focus.py` checks the SHA256 of Game.dll, Engine.dll, SharedBase.dll,
Script.dll and scripts/Script_Game.dll. The exact identifiers gCFocus_PS, gEFocus,
gEFocusLookAt and gEFocusLookAtKeysFOR are absent from these five reviewed images; the current
native type catalogue has no gCFocus_PS entry. The earlier `check-enum-legacy.py` establishes
the same absence while reviewing deprecated-property handling.

This does not reconstruct an old native reader, prove all possible modules lack the class, or
establish runtime handling of legacy Focus. Current focus behaviour uses other native systems;
the three historical enum numbers are observations, not selectable enum definitions.

## Mounted serialized schema

All 35 sets are on the 35 `Testkram_Hoshi_*` actor owners in one layer:
`data/common/projects/Testlevel/_Testkram/Testlevel_Stefan.lrent`. No template occurrence exists.
Each has class version 44, raw class data `2c 00`, object header
`[1, 1, 1, 1, 0, 44, 201, 201]` (object version, unknown1..4, class version, unknown5,
property-list version), and 80 properties with property version 30:

- FocusLookAtMode and FocusLookAtKeysFOR: their exact historical enum container types.
- Sixty floats, in mode order Normal/Melee/Ranged/Magic, target order Item/Character/Interact,
  and suffix order ScanRange/ScanAzi/ScanElevUp/ScanElevDown/Priority.
- Eighteen tail fields, retaining their exact order and the historical `NormalModePreferedRange`
  spelling. Across the whole list: 70 floats, six bools, three enum containers and CurrentEntity
  as eCEntityProxy. `legacy_focus::fields()` records the full ordered list.

Every CurrentEntity is null. Observed CurrentMode=2, FocusLookAtMode=1 and FocusLookAtKeysFOR=0
remain raw u32 values. Existing actor peer retention stays under each class's separate policy.

`legacy_focus::check_legacy_focus_schema` validates the complete header/list/type/property
versions and exact class data, then uses the existing strict typed-value reader. Canonical bools,
finite floats and complete proxy/container encodings are required. Unknown enum u32 bits remain
readable; no enum catalogue entry or native type ID is added. Generic donor construction remains
serialization-only and does not grant add/remove/replace permission.

## Verification

The read-only census is `examples/legacy_focus_check GAME`; evidence is kept in
`build/tests/gameplay-legacy-focus-development/`. It checks exact mounted document round trips,
strict schemas and typed no-ops, plus generic edit refusals. Unit tests retain unknown enum bits
and refuse 18 unreviewed header/layout/value variants. No game installation edits or runtime
result are part of this review.

Final results: 3092 exact documents, 35 strict-schema owners, 2800 typed no-ops and 111 expected
generic edit refusals: 35 exact replacements, 35 changed replacements, 35 removals, three layer
adds and three template adds. Native and corpus reports repeat byte-identically. The 34046-byte
corpus report SHA256 is `61891de020a348cf4d9f85716e4bdc2961caf391842fe7f74071aac1ba7b9f3c`;
`verification.json` records both hashes and confirms the final schema/values/owners match the
initial survey after adding operation counts. 118 library and 105 property_sets tests pass
(one existing ignored); Clippy retains 29 library warnings and no new example diagnostics.
Task 2.2j is complete. Broader gameplay presence/construction scope remains explicitly refused.
