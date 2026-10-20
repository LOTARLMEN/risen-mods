# Typed property values — 2026-10-19

`risen-formats::value` adds a checked value codec for `Property`, `Properties` and `PropertyObject`.
Existing format readers/writers retain raw values and unknown class data. Decoding a typed value
does not replace that storage or change document serialization.

## API

```rust
use risen_formats::value::{EnumDomain, Value};

// object: &mut PropertyObject, strings: &mut Vec<String>, selected by the document operation.
let before = object.typed(strings, "IsClimbable")?;
let edit = object.set_typed(strings, "IsClimbable", &Value::Bool(true), None)?;
// edit: name/type, before/after Value, exact before_bytes/after_bytes, changed.
```

The API requires exactly one property with the selected name. Missing/duplicate properties,
bad name/type indices, malformed source representations, incompatible new types and range errors
refuse without changing the property object or string table. It only edits an existing value:
property names/types/versions, object headers and class data remain intact.

`Kind::of(type_name)` identifies supported layouts. `Property::typed` returns `Value::Opaque`
for an unsupported type, with its type name and exact raw bytes. Opaque values are read-only in
this API. A malformed *supported* value produces `ValueError`, rather than becoming editable raw data.

## Supported representations

| Wire type | Value | Checks / preserved metadata |
|---|---|---|
| `bool` | Bool | Exactly one byte, canonical 0/1 |
| `bTPropertyContainer<bool>` | Bool | Exactly three bytes, retained u16 header and canonical 0/1 byte |
| `char`, `short`, `int`, `long` | Integer(i64) | char u8, short i16, int/Windows long i32; exact width and checked range |
| `float` | Float(f32) | Exactly four bytes, finite; signed zero and f32 bits preserved |
| `bCVector2`, `bCVector`, `bCVector4` | Vector2/3/4 | 2/3/4 finite f32 components |
| `bCQuaternion`, `bCBox`, `bCMatrix`, `bCMotion` | Quaternion, Box, Matrix, Motion | 4/6/16/7 finite f32 components; motion is position + quaternion, no automatic normalization |
| `bCEulerAngles`, `bCRange1/2/3/4` | EulerAngles, Range1/2/3/4 | yaw/pitch/roll; range min components followed by max components; exact width, finite f32, no sorting |
| `bCFloatColor`, `bCFloatAlphaColor` | FloatColor, FloatAlphaColor | RGB/RGBA finite f32, source four-byte prefix retained; no clamping to 0..1 |
| `bCByteColor`, `bCByteAlphaColor` | ByteColor, ByteAlphaColor | Exactly 3/4 bytes, RGB/RGBA |
| String/resource/localisation types recognised by `StrWalk` | String | Two-byte string index, bounds checked; append/reuse without string remapping |
| `eCScriptProxyScript`, `gCScriptProxyAIState`, `gCScriptProxyAIFunction`, `eCEntityStringProxy` | StringProxy(Option<String>) | u16 header retained; presence must be 0/1; absent differs from present empty text |
| `bCGuid` | Guid { guid, valid } | Exactly 20 bytes, canonical valid flag; three alignment bytes retained |
| `eCEntityProxy`, `eCTemplateEntityProxy` | EntityProxy(Option<PropertyId>) | Header retained, canonical presence; full 16-byte GUID + trailing u32 preserved/exposed |
| `bTPropertyContainer<enum X>` | Enum { name, value } | Six bytes, u16 container header retained; changing numeric value uses an explicit domain or the checked-in catalogue |
| `bTObjArray<T>`, `bTValArray<T>` for the supported types above | Array(Vec<ArrayElement>) | Exact element widths, canonical presence, bounded u32 count, no trailing bytes; enums are raw u32 per element |
| Known `bCObjectBase` values and their object/value arrays | Object(ObjectValue) | Sized property list, checked nested fields, retained versions, string indices, unknown fields and class data; donor required for array insertion |
| `gSRoutine`, `gSVisitedNavCluster`, `gSTrailElement` and exact `gCNavigation_PS::` names | Routine, VisitedNavCluster, TrailElement | Version/proxy metadata, full PropertyId, fixed integer widths, finite pose components; supported in object/value arrays |
| `gCWaterSubZone_PS` and its object/value arrays | WaterSubZone(Option<WaterFields>) | Retained version, finite vectors/points/scalar, exact point-array count and presence; donor required for array insertion |
| Four exact mover vector/quaternion Linear/Bezier interpolator types | LinearVector/Quaternion, BezierVector/Quaternion | Exact key stride/count, finite floats, native order and signed zeros; linear trailing bytes retained with cloned keys |
| Four exact state-graph/layer reference-array types | ReferenceArray(Vec<AccessorValue>) | u32 count without ordinary-array presence byte; full accessor headers, checked fields, raw class data and donor table prefix retained |

GENOMFLE strings are Latin-1, unlike UTF-16 TAB localisation. New text must be representable in
Latin-1 without NUL, at most 65535 encoded bytes. The string table can have at most 65536 entries:
index 65535 is valid; appending entry 65537 refuses. An existing entry can be reused in a full table.
No-op string writes retain the original index even when equal strings occupy multiple table entries.
Unknown raw payloads containing string indices are safe because existing entries are never reordered.

Existing malformed/noncanonical values remain untouched by ordinary raw document read/write.
The typed API refuses editing them. It does not silently repair them or normalize float/quaternion data.

## Arrays

```rust
use risen_formats::value::{ArrayElement, Value};

let Value::Array(mut elements) = object.typed(strings, "Points")? else { unreachable!() };
elements.reverse();
elements.push(ArrayElement::new(Value::Vector3([0., 10., 0.])));
let edit = object.set_typed(strings, "Points", &Value::Array(elements), None)?;
```

`class`/`struct` prefixes are recognised only for an exactly supported element type; namespace
suffixes are not guessed. The known object-base names below are supported; nested array element
types stay opaque as a whole. The four reference-array types below use a separate checked layout.
The existing representations of an empty array (zero bytes, one zero byte, or `1 + u32(0)`) survive
unchanged writes. Resizing uses `1 + u32 count + elements`; deleting the last element writes a
present empty array. Noncanonical flags, excessive counts, truncation and trailing bytes refuse.

Each decoded `ArrayElement` retains private source bytes/type/value. Edit its public `value`,
remove it, reorder it, or clone it as a donor. Its own proxy/colour headers, GUID alignment and
duplicate string indices move with the element. Equality compares logical values; exact wire
differences, including metadata, remain available through `PropertyEdit` snapshots.

`ArrayElement::new` supports values without hidden metadata (scalars, strings, vectors, motion,
ranges, Euler angles, byte colours) and raw enum members validated against a matching domain.
New proxy/GUID/float-colour/object-base/routine/water entries require cloning a decoded donor; no header/alignment values
are invented. Donors must have the exact element type and wire layout. A donor whose stored string
indices resolve to different text in the target table refuses; use a newly constructed String
element for cross-table copying. This API does not remap entire documents or reference graphs.

All new strings are validated, deduplicated and staged together. If any later element, string or
table-capacity check fails, neither property bytes nor the table changes. Existing entries retain
their order. Enum arrays store each member as four bytes, and use the same explicit/default-domain
and unknown-bit policy as scalar enums; constructing a new member requires validation even for 0.

## Object-base values

```rust
let mut value = object.typed(strings, "RequiredSkills")?;
let Value::Array(items) = &mut value else { unreachable!() };
let Value::Object(skill) = &mut items[0].value else { unreachable!() };
*skill.get_mut("Amount")? = Value::Integer(20);
let edit = object.set_typed(strings, "RequiredSkills", &value, None)?;
```

Exact supported names: `gCInteractionSlot`, `gCSkillValue`, `gCModifySkill`, `gCSkillRange`,
`gCCraftIngredient`, `gCMapEntry`, `gCFlightPathSeeking`, `gCFlightPathBallistic`,
and the same sized layout for `gCInventoryStack` / `gCInventorySlot` (these last two are internal
class-data names in the string walker, not observed property types). Namespaces are not stripped.
The layout is `u16 object version + u32 payload size + Properties + raw class data`.
References: the existing `strs.rs` object-base walker and local `GENOME_Base.cs::bCObjectBase`;
the corpus check below verifies the actual serialized data instead of using editor defaults.

`ObjectValue::fields()` exposes field names, declared types, versions and decoded values.
`get` / `get_mut` require exactly one matching field; missing or duplicate names refuse.
The containing setter validates every change together, including nested strings and enum domains.
It preserves field order, versions, original name/type indices, and raw class data of any length.
Unknown field values may remain unchanged beside editable fields; changing opaque bytes refuses.
Malformed supported fields refuse the complete typed value. Ordinary raw read/write is unchanged.

No field/schema creation, removal, reordering, object-header editing or class-data replacement is
exposed. Array reorder/clone/removal moves each donor's own complete representation. Source tables
are retained once per decoded property and shared with nested donors. The target must retain the
entire source table as an identical prefix, including unused/duplicate entries, because opaque
fields and class data may hide additional indices. Appending strings is allowed; a donor from a
different table refuses even when its known fields happen to resolve identically. Cross-document
remapping remains the job of the document/string walker operations.

Object/array recursion is limited to 32 levels and counts are bounded by available bytes before
allocation. A nested object may contain a supported array, which may contain further known objects;
direct arrays of arrays still have no checked layout. This remains a serialized-value codec:
editing navigation/resource/physics-related fields does not update their dependent game data.

## Navigation and water records

`Routine` exposes `name`, `working_point`, `relaxing_point` and `sleeping_point`. The name is an
archive string; each point is an optional complete PropertyId. The u16 routine version, all three
proxy headers and duplicate name-string index are source metadata. Array reorder/clone preserves
each entry's metadata; new names use the same atomic StringPool as ordinary/nested properties.
Bare names and exact `gCNavigation_PS::gSRoutine` aliases are accepted, without stripping arbitrary
namespaces. The same rule applies to the other two navigation record names.

`VisitedNavCluster` is `tag: i32 + position: [f32; 3]`; `TrailElement` is position/quaternion,
`tag: i32`, `marker: u8` (33 bytes total). These records have no hidden bytes, so
`ArrayElement::new` can create them. The tag/marker semantics are deliberately unspecified;
the codec does not interpret them as an enum or boolean and does not normalize quaternions.

`WaterSubZone(None)` represents an original version below 2, carrying only its u16 header.
For versions >=2, `Some(WaterFields)` exposes `vector0`, `points`, `scalar`, `vector1`, `vector2`
in wire order; names with unconfirmed semantics remain neutral. Version and empty point-array
representations are preserved; adding/removing the field block for an existing version refuses.
All f32 components must be finite. Point-array counts are bounded by the payload; resizing updates
their count without sorting points or recomputing any dependent world/bounds/resource data.
Native Game.dll `gCWaterSubZone_PS::OnRead` +0x947b00 / OnWrite +0x947ba0 confirms the version
boundary and field order. Evidence disassembly is in `build/tests/structured-values-development/`.

## Interpolators

Only these exact combinations are promoted: `bTInterpolatorLinear<class bCVector,struct
bSKeyFrameLinearEx<class bCVector> >`, its bCQuaternion counterpart, and the two analogous
`bTInterpolatorBezier<...,struct bSKeyFrameBezier<...> >` combinations. Mismatched names remain opaque.
Wire layout is `u8(1) + u32 count + keys`: linear vector/quaternion stride 18/22 bytes,
Bezier stride 64/84 bytes. Truncation, trailing bytes, noncanonical headers and nonfinite floats refuse.

`LinearKey<N>` exposes time/value and read-only `flags()` containing the final two bytes.
Clone a decoded key to add another; flags move with that donor and their meaning is not guessed.
`BezierKey<N>` exposes time and five wire values in source order; no tangent/control-point semantics
are assigned. New Bezier keys may be built from these fields. Edits retain caller-supplied order,
duplicate times, float bits and non-unit quaternions; they do not sort or normalize keyframes.
The existing strs walker supplies the stride layout, confirmed against nonempty mover data in the
corpus. The old editor leaves these buffers unparsed and is not treated as an implemented key codec.

## Reference arrays

Supported exact types are `bTRefPropertyArray<class gCStateGraphEventFilter *>` and
`bTRefPtrArray<class gCStateGraphState *>`, `bTRefPtrArray<class gCDynamicLayer *>`,
`bTRefPtrArray<class gCGeometryLayer *>`. Their wire format is u32 count followed by accessor
objects; zero bytes and u32(0) are distinct retained empty representations. There is no leading
ordinary-array u8 presence byte. Counts and each accessor payload are checked before allocation.

Each `AccessorValue` must be decoded from a donor of the exact declared array type. `body()` /
`body_mut()` expose its optional ObjectValue, with the actual concrete class name and class version.
An absent object remains absent; headers, class name/version, field layout and raw class data cannot
be replaced. Clone/reorder/remove entries to resize; field changes use ObjectValue::get_mut and
commit through the containing property's setter. Both the unmodified donor and new body must retain
the entire source table prefix, protecting string indices hidden in opaque values/class data.
Unknown classes may expose their checked property lists while retaining all class data as raw.
This does not validate graph dependencies or remap nested entity GUIDs when cloning a layer object.

## Enum schemas

Read/unchanged writes retain any stored u32 value, including unknown future enum members.
Changing a numeric value needs a matching domain. `None` now uses the [enum catalogue](enum-catalog.md)
for 66 types; an explicit `EnumDomain` supplied by the operation takes precedence:

```rust
let gender = EnumDomain::Values { name: "gEGender", values: &[0, 1] };
let flags = EnumDomain::Flags { name: "eERigidbody_Flag", mask: 0xff };
```

`Values` accepts only an explicitly listed value. `Flags` permits changes only within its mask;
bits outside that mask must equal the source, so unknown bits survive. Both check the enum name
against the declared property type. These two examples match the local reference's definitions;
there is no guessed default range. Fifteen observed types remain without a default schema.

Layout references: `strs.rs`'s existing size/string walkers, `lrent.rs` PropertyId/proxy representation,
and local RisenEditor `GENOME_Base.cs` (primitive widths, GUID alignment, proxy and enum headers),
`REnums.cs` (example domains). Unlike that editor's enum writer, this API retains the source header
instead of always writing 201. Corpus validation is recorded below.

## Operation boundary and remaining work

This codec validates serialized values, not all game semantics. A changed mesh name may require
new bounds/cache entries; navigation/physics properties may have other dependent fields. Document
operations must account for those dependencies and use the common `document::Plan` save transaction.
Use existing specialised physics/climbable operations for their intended behaviour.

The fifteen unresolved enum definitions and property-set creation/removal remain open in TODO C.
Generic nested arrays, unparsed class data and unobserved type names retain their explicit limits.
The catalogue is available; details and
verification limits are in `enum-catalog.md`. No new CLI `set` command is introduced at this stage.
The raw archive APIs remain available; the new guarantees apply to the typed editing path.

`PropertyEdit` includes exact byte snapshots because replaying only a decoded String cannot select
which equal original string-table index was used. Complete document rollback remains available through
document before/after backups. Removing unused newly appended strings is not implicit in a value edit.

## Checks

`rust/risen-formats/tests/typed_values.rs` covers range/type/width failures, exact float bits,
metadata/proxy/GUID preservation, enum domains and unknown bits, Latin-1 versus Unicode, duplicate
strings, string/table limits, opaque values and atomic refusals.

Read-only corpus runner (from `rust/`):

```powershell
cargo run --release -p risen-formats --example typed_values_check -- ../../data/common/projects.pak ../../data/common/templates.pak
```

It visits property objects in all LRENT/TPLE/SEC/WRL files, requires typed no-op writes to retain bytes,
refuses opaque/malformed edits, and exercises one mutation per class/type in memory. Exact snapshots
restore those test edits and original string-table lengths, then the complete file must match its source.
Per-type counts and refused examples are returned as JSON, with separate nested object/field counts
and first-seen field mutation probes. Nested properties inside unparsed class data and unsupported
structured array elements are not claimed as typed coverage. No installed game file is written.
The checker now also opens accessor objects in the known eCMover_PS class-data prefix to test
their interpolator properties; it leaves the matrix/entity-set tail unchanged and verifies exact
reassembly. This testing traversal does not add a general class-data editing operation to the core.

2026-10-19 results: 124 workspace tests passed (one service process helper ignored), debug/release
built; release CLI 10:09:27. The corpus covered 3446 files and 2492652 top-level property values:
2295041 decoded typed values, 197611 opaque values, zero malformed supported values. All no-op
writes retained bytes; 212 class/type mutation checks passed in memory, and complete files matched
their originals after restoring those probe edits. `strings-check` also passed 3089 reversed-table
remaps (6550962 string refs, none out of range); its seven historical unparsed class-data kinds remain
unsupported. The typed checker does not claim support for those raw class-data layouts.

Evidence: `build/tests/typed-values-development/corpus.json`, `corpus.log`, `cargo-test.log`,
`cargo-build.log`, `cargo-release.log`, `value-boundaries.log` and `strings-check.log`. The game
was not launched and no installation data was written. All typed editing guarantees here concern
serialized representations; this is not an in-game behaviour test of arbitrary property changes.

Array/range/colour step, 2026-10-19: 137 workspace tests and 5 enum generator tests passed;
debug/release built. All 3446 corpus files matched byte-for-byte after probes: 2464995 typed values,
27657 opaque, no malformed supported values; 309 class/type value mutations and 12 array
reverse/clone/resize probes in memory. The 53347 supported arrays contained 63740 elements.
The remaining opaque types are explicitly listed above. Range2/4 and byte colours are covered
by reference layouts and synthetic tests; they were not observed in this corpus. Array enum
enumeration found 1679 `gEDirection` elements and added its five reference members to the catalogue.
The original 15 unresolved definitions and 17 unknown eEPhysicRangeType numbers remain unchanged.
Evidence: `build/tests/complex-values-development/` (corpus JSON, cargo and generator logs).

Object-base step, 2026-10-19: 147 workspace tests (10 nested-value tests) and 6 enum-generator
tests passed; debug/release built, CLI 15:05:32. All 3446 corpus files matched byte-for-byte:
2482092 typed / 10560 opaque top-level values, zero malformed supported values, 318 class/type
mutations, 19 array reorder/clone/resize probes and 18 first-seen nested-field mutations.
The census visited 3424 nested objects with 9055 fields; no opaque nested fields were observed,
so unknown nested values/class-data preservation also has dedicated synthetic fixtures.
The 70364 supported top-level arrays held 67084 elements; nested counts are reported separately.
Nested gESkill/gESkillModifier expanded the reference catalogue to 65 schemas / 530 labels;
the 15 unresolved definitions and 17 unknown eEPhysicRangeType numbers remain unchanged.
Snapshot regeneration matched. Evidence: `build/tests/nested-values-development/result.json`,
`corpus.json` and cargo/generator logs. All mutations were in memory; no installed files were
written and the game was not launched. Navigation/water/interpolator, pointer-array and
bool-container codecs remain the next step.

Structured-value step, 2026-10-19: 160 workspace tests (13 new structured-value tests) and 6
generator tests passed; debug/release built, CLI 15:26:01. All 3446 corpus files matched bytes
after no-op writes and in-memory probes. All 2499706 visited properties decoded without opaque
or malformed values; this count includes properties in 815 embedded mover accessor objects.
Unparsed class data and property-set dependencies remain outside this typed-coverage statement.

Coverage: 3008 routine entries, 77 water subzones, 928 interpolators / 1207 keys, 2608 reference
arrays / 43 event-filter objects; 346 class/type mutations, 21 ordinary-array structure probes,
1 reference-array structure probe, 4 interpolator structure probes and 19 nested-field probes.
All 2576 visited-cluster and 2634 trail arrays were empty. The three state/layer RefPtrArray types
were also empty; their nonempty layouts, legacy water versions, unknown class data and malformed
boundaries have synthetic fixtures. Native water disassembly is retained alongside the logs.
The catalogue now has 66 schemas / 533 labels, adding the reference eEMoverPlayBackMode definition;
15 unresolved types remain. Evidence: `build/tests/structured-values-development/result.json`,
`corpus.json`, cargo/generator logs and `water-native-{read,write}.log`. No installed files were
written and the game was not launched. Next: safe property-set operations and document dependencies.

The first structural property-set profile is now implemented separately in `property_sets.rs`;
see [property-sets.md](property-sets.md). It adds donor add/remove/replace, native type/version
distinction, resources/bounds validation and baseline-bound document plans for five visual classes.
Project-wide incoming/external refs and gameplay/physics/navigation dependency policies remain open;
the typed codec alone does not make those mutations safe.
