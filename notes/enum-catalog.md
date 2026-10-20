# Enum catalogue — 2026-10-19

`risen-formats::enums` supplies default domains for 66 enum types found by exact identifier in
both the shipped LRENT/TPLE/SEC/WRL corpus and the RisenEditor reference. Fifteen observed identifiers
have no matching definition in that source and deliberately get no default domain.

The checked-in `rust/risen-formats/data/enum-catalog-rev2045.json` contains named reference values,
explicit mask/sentinel policies, observed numeric values/counts and source provenance. Cargo embeds
it; using the library does not require the external editor source, Python or access to game files.
Observed numbers are diagnostic evidence and never enlarge the set of allowed targets.

## API and validation

```rust
use risen_formats::{enums, value::Value};

let gender = enums::schema("gEGender").unwrap();
assert_eq!(gender.value_by_name("gEGender_Female"), Some(1));

// For an existing property of that declared enum type, None uses its catalogue domain:
let edit = property.set_typed(strings, &Value::Enum { name: "gEGender".into(), value: 1 }, None)?;
```

`catalog`, `schema`, `unresolved` and `provenance` expose immutable catalogue data.
`EnumSchema::members/observed/mask/domain/permits/status` support future editor/CLI controls.
Lookup is exact and case sensitive; labels remain fully qualified. Similar enum names are not aliases.

- Ordinary lists accept only declared selectable values. A sparse numeric list stays a list.
- `eERigidbody_Flag` is the only audited mask in this snapshot: `0xff` combines gravity,
  six frozen axes and kinematic bits. Changes retain bits outside that mask. Named composite
  `FROZEN=0x7e` is retained; the catalogue does not infer flags from a type's name or numeric pattern.
- Five terminal `Count` declarations are inspectable but not selectable: gEComment, gECrime,
  gEItemCategory, gEReason and gESpecies. Existing count values can remain unchanged.
- `gESkill_None=0xffffffff` is an explicitly reviewed selectable "no skill" value, not a terminal
  count. The generator checks its exact enum/name/number; no other all-bits-set member is accepted
  automatically. All 35 gESkill members and four gESkillModifier members retain reference labels.
- `EnumStatus` distinguishes known values, count sentinels, unknown numbers and unknown mask bits.
  Unknown existing values survive read/no-op writes with exact bytes. An unknown number cannot be
  selected as a new target just because some shipped file contains it.
- An explicit `EnumDomain` supplied to `set_typed` takes precedence, including rejection on a
  mismatched identifier. This retains the extension point for verified definitions outside the catalogue.
  Without any matching domain, changing the number refuses without changing bytes or strings.

As with other typed values, enum container/property versions, headers, unrelated data and exact
before/after byte snapshots are preserved. A domain validates representation/membership; dependent
physics/navigation/resource fields still belong to document operations. No CLI setter is added yet.

## Evidence and unresolved definitions

Reference: local `D:/RisenModding/ed_src/RisenEditor-master/Code/Risen FileSystem/REnums.cs`.
Its 183 enum declarations contain 1274 literal-valued members. Only the 66 definitions whose type
identifiers also occur in the current corpus are selected. Their full member lists come from the
reference, including members not used in shipped instances; corpus agreement is not a claim that
every unused member was tested in the native runtime. The exact source SHA256 is embedded in provenance.

Observed types without a matching definition:

| Engine-related names | Game-related names |
|---|---|
| eEAmbientEnvironment | gEAction, gEAttackReason, gEBearing |
| eECollisionSound | gEClass, gEFocus, gEFocusLookAt |
| eEDirectionalShadowType | gEFocusLookAtKeysFOR, gELastFightAgainstPlayer |
| eESpawningSound | gEPlayerCrime, gEPoliticalAlignment, gETradeCategory |

The 17 shipped occurrences of `eEPhysicRangeType=466268392` lie outside its reference list (0,1,2).
They are retained as unknown values, not repaired or added to selectable members. There is no claim
about why those bytes occur. Also, `eEShapeGroup` and `eECollisionGroup` are distinct types: a known
numeric label in one does not establish a domain/label in the other. The first is not among the
77 top-level enum types of this census (shape data is still a separate parsing path).

Read-only export/ASCII searches in Rev.2045 Game/Engine/SharedBase/Script_Game DLLs did not recover
a complete native enum-registration table for the missing identifiers. The catalogue therefore
retains the explicit unresolved list. No native hook, patch, DLL deployment or game launch was needed.
Reference schemas are labelled as reference plus corpus evidence, not as a complete native registry.

## Regeneration and checks

From `rust/`, generate a fresh census (read-only):

```powershell
New-Item -ItemType Directory -Force ../build/tests/structured-values-development | Out-Null
cargo run --release -p risen-formats --example typed_values_check -- ../../data/common/projects.pak ../../data/common/templates.pak > ../build/tests/structured-values-development/corpus.json
```

Then from the repo:

```powershell
python -I tools/generate-enum-catalog.py --reference 'D:/RisenModding/ed_src/RisenEditor-master/Code/Risen FileSystem/REnums.cs' --census build/tests/structured-values-development/corpus.json --out rust/risen-formats/data/enum-catalog-rev2045.json --check
```

`--check` compares without writing. Omit it only after reviewing the new inputs and intended snapshot.
The generator accepts literal values, rejects expressions/aliases, duplicates, overflow and invalid
observation counts, and requires explicit review of new sentinel policies. Masks are an explicit
audited table. New observations alone do not supply missing enum definitions.

`tests/enum_catalog.rs` checks integrity, labels, sentinels, masks/unknown bits, fallback/explicit
domain precedence, exact headers, unknown-number preservation and unresolved-type refusal.
`python -I tools/test-enum-generator.py` uses independent synthetic references/censuses to check
strict import and the separation between observed and selectable values. The corpus runner also
exercises enum changes in memory and restores exact original bytes before whole-file comparison.

2026-10-19: 130 Rust tests and 5 generator tests passed; debug/release built, CLI release 10:25:42.
The snapshot reproduced exactly from the fresh census. All 3446 files and 2492652 property values
passed the corpus check with 280 class/type mutation probes in memory (previously 212). The census
reported exactly the documented 17 unknown numbers and 719 values in 15 unresolved types; those
bytes were retained and unresolved edits refused. There were no installed data changes or game launches.

Evidence: `build/tests/enum-catalog-development/result.json`, `corpus.json`, cargo/corpus logs;
`census.json` preserves the initial observation pass and `reference.json` the research extraction.
The production JSON and the strict generator are self-contained in the repository.

The subsequent array step visits enum members inside typed arrays as well. It adds `gEDirection`
from 1679 elements (values 1..4) and its full five-member reference list (0..4): now 63 schemas /
491 named entries. The reference labels really start with `eEVelocityDirectionFrom_`; no
`gEDirection_` aliases are invented. The 15 unresolved types and 17 unknown numbers are unchanged.

Object-base census, 2026-10-19: nested fields additionally expose gESkill and gESkillModifier.
Their exact reference definitions add 39 labels, giving 65 schemas / 530 labels. The reviewed
gESkill_None policy permits its 0xffffffff value without treating it as a count or accepting other
unreviewed sentinel-like values. The new six-test generator suite and all 147 Rust tests passed;
3446 corpus files matched byte-for-byte, and the new census regenerates the snapshot exactly.
The original 15 unresolved types (719 occurrences) and 17 unknown eEPhysicRangeType occurrences
are unchanged. Evidence: `build/tests/nested-values-development/`.

Structured-value census, 2026-10-19: opening the known eCMover_PS accessor prefix exposes
eEMoverPlayBackMode. The exact reference and Engine exports agree on the identifier; its three
reference members (Forward=0, Backward=1, PingPong=2) give 66 schemas / 533 labels. There is no
new sentinel/mask policy. The original 15 unresolved identifiers and 17 unknown eEPhysicRangeType
occurrences remain unchanged. All 160 Rust + 6 generator tests and exact regeneration passed.
Evidence: `build/tests/structured-values-development/`.

Regenerate/check the current snapshot using `build/tests/structured-values-development/corpus.json`.
The nested-values, complex-values and original top-level-only censuses reproduce the historical
65-, 63- and 62-schema snapshots respectively.
