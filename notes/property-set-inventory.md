# Property-set inventory — Rev.2045, 2026-10-23

OpenSpec `editor-core-property-coverage` 2.1. This is an inventory and implementation order,
not an expansion of the editable class allowlist. User accepted gameplay classes next after
the legacy-enum review; physics and navigation remain the subsequent groups in tasks 2.3/2.4.

## Mounted snapshot and checks

`examples/property_set_inventory GAME` reads effective LRENT/TPLE files through GameVfs,
including loose overrides. It records native type IDs, set counts by document kind, class
versions, raw payload lengths, every serialized property type (including legacy alternatives),
co-occurring classes, copy-layout gaps, Donor construction refusals and reference resolution
by namespace. Every input round-trips byte-for-byte and is read again to detect changed inputs.

Snapshot: 3092 documents, 56254 entity records, 188762 property sets, 70 classes. Native IDs
are known for 69 classes; the sole exception is legacy `gCFocus_PS` (35 sets). The native
catalogue reproduces exactly: 88 reviewed getters/aliases, no unreadable getters.
Boundary review (2026-11-08): RTTI shows that ten of those getter entries are DummyCollector
helpers, not eCEntityPropertySet subclasses; their +0x240 slots are not PS boundary methods.
None occurs in the 70 serialized corpus classes. See `notes/property-set-bounds-review.md`.

Donor construction accepts 188359 sets and refuses 403. This checks serialization eligibility,
not add/remove/replace dependency safety. In particular it accepts legacy `gCFocus_PS` data
without granting it a native ID or an edit profile. Structural set editing still supports only
the existing five visual classes and their explicitly permitted peers.

The reference index accounts for 73698 GUID refs: 24059 inside sets, 49639 creator/template
refs outside sets; 7917 set refs resolve to another document. All 12 name refs are inside
`gCMap_PS`, with ambiguous `PC_Hero` targets. There are zero reference-layout gaps. Missing
targets remain explicit diagnostics, including stock navigation placeholders; no repair is made.

## Gameplay groups and order

The order below keeps the user-approved gameplay -> physics -> navigation sequence. Within
gameplay, native peer/dependency review must precede enabling real edits. Having a two-byte
class-data version or zero serialized refs does not establish independence from another set.

| First gameplay candidates | Native ID | Sets | Important existing dependencies |
|---|---:|---:|---|
| gCInteraction_PS | 40 | 8748 | 41 peer classes; nested interaction/event data |
| gCItem_PS | 39 | 3165 | Interaction on every owner; 2956 collider/rigid-body peers; 37 external template refs |
| gCBook_PS | 67 | 38 | Interaction on every owner; 32 Dialog/NavOffset/collision-circle peers, 6 Item/RigidBody peers |
| gCLetter_PS | 66 | 69 | Item/Interaction/RigidBody on every owner; 44 Recipe peers |
| gCRecipe_PS | 90 | 221 | Item/Interaction/RigidBody on every owner; 578 external + 49 same-document template refs |
| gCCastInfo_PS | 85 | 143 | Item/Interaction/RigidBody on every owner; 122 external template refs; rune CastInfo is a script-name dependency |
| gCLock_PS | 56 | 354 | 308 Inventory/animation/collision-circle peers, 67 StateGraph, 56 Mover; 46 external + 1 missing template refs |
| gCInventory_PS | 31 | 3097 | Nested stack/slot data; 5671 external + 54 missing template refs; 2696 NPC peers |
| gCStateGraph_PS | 80 | 736 | Nested actions/events; 374 local + 1 external + 8 missing entity refs |
| gCNPC_PS | 30 | 2699 | 18 peer classes; 9 external + 1 missing entity refs; legacy enum alternatives remain raw |

Start task 2.2 by reviewing the Item/Interaction peer contract and the first Book/Letter/
Recipe/CastInfo donor operations. Removing Item or Interaction while dependent peers remain
needs a concrete refusal rule; retaining a RigidBody peer while editing a non-geometric set
needs a separate native justification from adding/removing that body. Existing resource,
GUID/name, native-ID uniqueness and final-transaction guards must continue to apply.

Then review Lock/Inventory/StateGraph, followed by the remaining gameplay classes, character
movement, combat, skills, party and routines. Clock/GameScript/SectorPersistence also require
system-owner policies; existing world-creation persistence APIs do not grant arbitrary set edits.
No group is declared editable by this inventory.

## Physics and navigation inventory

| Class | Native ID | Sets | Class versions | Raw class bytes |
|---|---:|---:|---|---|
| eCCollisionShape_PS | 14 | 20228 | 63 | 264..1812 |
| eCRigidBody_PS | 13 | 5917 | 65 | 86 |
| eCPhysicsScene_PS | 63 | 4 | 211 | 2 |
| gCCollisionCircle_PS | 7 | 15337 | 1 | 10 |
| gCDynamicCollisionCircle_PS | 6 | 2548 | 1 | 2 |
| gCNavigation_PS | 5 | 2696 | 1,38,39,40 | 2 |
| gCNavZone_PS | 8 | 1117 | 1 | 10 |
| gCNegZone_PS | 9 | 116 | 1 | 10 |
| gCNavPath_PS | 10 | 1209 | 1 | 10 |
| gCPrefPath_PS | 11 | 81 | 1 | 10 |
| gCNavHelper_PS | 12 | 178 | 1 | 2 |
| gCNavOffset_PS | 49 | 1359 | 1 | 2 |
| gCAnchor_PS | 65 | 238 | 2 | 2 |
| gCAIHelper_FreePoint_PS | 27 | 1198 | 1 | 2 |
| gCAIHelper_Label_PS | 26 | 218 | 1 | 2 |
| gCAIZone_PS | 74 | 1211 | 1 | 2 |
| gCArena_PS | 50 | 3 | 1 | 2 |

Grouping is a planning aid, not a claim of native subsystem ownership. Collision circles and
NavOffset already occur among gameplay peers, so unchanged-peer review may be needed in 2.2.
gCNavigation has 9703 missing, 1341 external and 68 local entity refs. NavPath has 9 missing,
68 external and 2340 local refs; NegZone/PrefPath have 104/65 missing refs; NavHelper has
1 missing, 3 external and 109 local refs. Preserve the field-specific stock-missing policy
from `notes/project-references.md`; do not broadly allow missing links in new donors.

Physics guards must account for shape adaptation, entity/baked-mesh bounds, native scale limits,
and resource/cooked data. Navigation edits additionally require project graph and collision-circle
updates; read-only geometry support does not prove those edits safe in runtime.

Collider wire/schema review (2026-11-02): [physics-collider-review.md](physics-collider-review.md).
The full mounted PS/nested-shape census is strict-schema checked with exact typed no-ops.
The accepted existing IsClimbable-only layer replacement now has creator/geometry/resource and
final-save guards, with isolated installed/staged fixtures. Step 3d is complete (2026-11-04):
all 20228 owners assessed, 15545 exact layer no-ops/toggles, 101140 forbidden-operation refusals,
two real-layer staged save/restore cycles per run and byte-identical report repeats. All 3391
read-only layer reasons are reviewed, including 2683 conservative outer-AABB refusals; 1292
template owners remain read-only. Geometry/presence/template edits and runtime claims remain outside this profile.

RigidBody wire/schema review (2026-11-04): [physics-rigidbody-review.md](physics-rigidbody-review.md).
Type 13/v65, 13 own properties plus inherited PhysicsEnabled; 86-byte class payload and inherited
save relevance 0. All 5917 sets validate, 82838 typed no-ops, 3092 exact documents; reports repeat.
Step 2: 66 pinned sites / 76 lookup candidates / ten lifecycle-template slots; 30 owner signatures,
4866 exact creator mass matches, 53 missing layer creators; repeated reports. Raw state remains
distinct from authored properties. The user accepted TotalMass-only ordinary Item edits; 3a value
rules and replacement/final-save guards are complete. Thirteen ordinary Item peer signatures;
2393 eligible layer and 503 template no-ops/mass replacements, 35502 forbidden-operation
refusals, exact repeated reports and real staged save/restore on unchanged inputs. All 392
relevant tests pass (one ignored), including 144 atomic late refusals and eight positive composed
saves; same 29 Clippy warnings. 2.3b is complete offline; PhysicsScene 2.3c is next.

PhysicsScene review (2026-11-06): [physics-scene-review.md](physics-scene-review.md).
Strict type63/v211 inspection accepts four layer sets, ten fields and u16-only class data;
40 exact typed no-ops and 3092 exact documents. Native missing-set construction and singleton/INI
application reviewed; five World_MCP owners have unique selected SysDyn registrations, one
without an authored scene. Reports repeat, 401 relevant tests pass (one ignored), Clippy same 29.
Accepted R1–R7 vertical-gravity-only layer replacements are now implemented: four real owners,
98 operation refusals, 95 atomic late refusals, repeated staged restores and 410 passing
relevant tests (one ignored). Broader physics presence remains open as 2.3d.

Navigation 2.4a (2026-11-06): [navigation-review.md](navigation-review.md). Eighteen exact
read-only schemas across all fourteen inventoried classes; 27509 valid sets, 197802 typed
no-ops and 3092 exact documents. Reports repeat, 316 malformed frames refuse; no edit profile.
Next: native consumers and owner/project/cache dependencies (2.4b).

## Explicit remaining layout limits

The seven refused donor classes, 403 sets in total:

| Class | Sets refused | Copy limitation |
|---|---:|---|
| eCPortalRoom_PS | 341 | Reference layout exists for identity-preserving transfer; copy/new owner refused |
| eCOccluder_PS | 39 | Same distinction as portal rooms |
| eCVegetation_PS | 15 | Same distinction as portal rooms |
| gCSectorPersistence_PS | 5 | World/system context needs its existing dedicated policy |
| eCParticle_PS | 1 | Truncated legacy payload: need 45 bytes, 38 left |
| eCSpeedTreeBBMesh_PS | 1 | World_MCP-specific layout not approved for copies |
| eCLightStreaks_PS | 1 | Unreviewed class-data layout |

The full 70-class census, peer counts, property types and refusals are in the generated JSON;
the first sample for each class supplies a reproducible real owner. Zero reference gaps and
nonzero copy gaps are compatible: the reference reader covers additional read-only layouts.

## Reproduce

From `rust/`:

```powershell
cargo run --release -p risen-formats --example property_set_inventory -- ../.. > ../build/tests/property-set-inventory-development/inventory.json
```

From the repo, native ID verification:

```powershell
python -I tools/generate-property-set-types.py --game .. --exports notes/exports --out rust/risen-formats/data/property-set-types-rev2045.json --check
```

Evidence: `build/tests/property-set-inventory-development/`. Six enum-catalog and 45 property-set
tests pass, as do 3 property-set generator and 6 enum generator tests. Inventory and all operations
in this checkpoint are read-only with respect to the game installation; no in-game test is claimed.
Clippy for the inventory example completed with 25 existing library warnings and no example warnings.
