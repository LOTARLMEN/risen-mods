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
| `char`, `short`, `int`, `long` | Integer(i64) | char u8, short i16, int/Windows long i32; exact width and checked range |
| `float` | Float(f32) | Exactly four bytes, finite; signed zero and f32 bits preserved |
| `bCVector2`, `bCVector`, `bCVector4` | Vector2/3/4 | 2/3/4 finite f32 components |
| `bCQuaternion`, `bCBox`, `bCMatrix`, `bCMotion` | Quaternion, Box, Matrix, Motion | 4/6/16/7 finite f32 components; motion is position + quaternion, no automatic normalization |
| String/resource/localisation types recognised by `StrWalk` | String | Two-byte string index, bounds checked; append/reuse without string remapping |
| `eCScriptProxyScript`, `gCScriptProxyAIState`, `gCScriptProxyAIFunction`, `eCEntityStringProxy` | StringProxy(Option<String>) | u16 header retained; presence must be 0/1; absent differs from present empty text |
| `bCGuid` | Guid { guid, valid } | Exactly 20 bytes, canonical valid flag; three alignment bytes retained |
| `eCEntityProxy`, `eCTemplateEntityProxy` | EntityProxy(Option<PropertyId>) | Header retained, canonical presence; full 16-byte GUID + trailing u32 preserved/exposed |
| `bTPropertyContainer<enum X>` | Enum { name, value } | Six bytes, u16 container header retained; changing numeric value uses an explicit domain or the checked-in catalogue |

GENOMFLE strings are Latin-1, unlike UTF-16 TAB localisation. New text must be representable in
Latin-1 without NUL, at most 65535 encoded bytes. The string table can have at most 65536 entries:
index 65535 is valid; appending entry 65537 refuses. An existing entry can be reused in a full table.
No-op string writes retain the original index even when equal strings occupy multiple table entries.
Unknown raw payloads containing string indices are safe because existing entries are never reordered.

Existing malformed/noncanonical values remain untouched by ordinary raw document read/write.
The typed API refuses editing them. It does not silently repair them or normalize float/quaternion data.

## Enum schemas

Read/unchanged writes retain any stored u32 value, including unknown future enum members.
Changing a numeric value needs a matching domain. `None` now uses the [enum catalogue](enum-catalog.md)
for 62 types; an explicit `EnumDomain` supplied by the operation takes precedence:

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

Complex arrays/structured values, colour/range layouts, the fifteen unresolved enum definitions and
property-set creation/removal remain open in TODO C. The initial catalogue is available; details and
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
Per-type counts and refused examples are returned as JSON. Nested properties inside unparsed class
data and complex array elements are not claimed as typed coverage. No installed game file is written.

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
