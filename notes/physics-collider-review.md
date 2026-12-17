# Collider property sets — Rev.2045

OpenSpec `editor-core-property-coverage` 2.3a, step 1 complete (2026-11-02). This review adds strict read-only schemas;
it grants no generic collider add/remove/replace profile. Existing `climbable`, body-motion and
geometry commands retain their separate policies.

## Native wire and registrations

`tools/check-physics-collider.py --game .. --out REPORT` checks Engine.dll and SharedBase.dll
SHA256, the two class vtables, inherited type 14, PS version 63 and shape version 74, 23 property
registrations/accessor offsets and 76 concrete code/import sites. Native PS save relevance is 1
(Native). Project wire and saved state are distinct:

- Project PS OnWrite (`0x64f5f0`) writes u16 63, a u32 object count and shape property objects.
  Lazy-generated shapes are excluded from the count and output. OnRead (`0x64f6b0`) obtains native
  shape objects without a checked class cast and filters old/lazy/group-7 cases. A strict schema
  therefore checks every nested class rather than treating any property object as a shape.
- For PS versions 41..62, OnRead consumes and discards a second object array; v62 also consumes
  a bool. The mounted PS data is v63 throughout and contains neither tail. The new schema is
  restricted to this reviewed current wire and does not normalize historical payloads.
- Shape OnWrite (`0x5ee7c0`) writes u16 74 and the shape-specific payload: mesh string/u16 resource
  index for triangle/convex, 60-byte oriented box, 56-byte capsule or 16-byte sphere. Next are
  bCObjectRefBase (u16 1), 24-byte outer AABB and 12-byte last-position vector. These give observed
  raw sizes 44, 100, 96 and 56 bytes respectively. Shape types None/Plane/Point are native branches
  but are not covered by the new observed-wire schema.
- Read branches below v28/v32/v35/v39/v33/v34/v61/v74 differ. In particular old box reading can
  consume an AABB and later orthonormalize an in-memory matrix; that call does not read an extra
  matrix from the stream. Existing broad legacy-reader branches must not be used as evidence
  of a complete old-format decoder. No older shape wire version occurs in this mounted corpus.
- Native save (`0x64fa20`/`0x64fa90`) is u16 63, u16 Group and three bools:
  DisableCollision, DisableResponse, IgnoredByTraceRay. Group is truncated from its native u32
  container to u16. Shape geometry is not written by that save method. Existing saves may thus
  override these authored flags; no save migration or runtime equivalence is claimed.

The PS registers eight properties. Shape registers 15 properties. `AdaptToAABB` and `AdaptScale`
have exported accessors at offsets +0x60/+0x64 but are absent from that registration list; they
must not be invented as serialized fields or defaulted because an accessor exists.

`EnabledAsClimbTarget` is an extra historical bool on 70 nested shapes, not a current registration.
Both class deprecated-property slots resolve to the SharedBase bCObjectBase handler, which returns
false. It is preserved under its exact historical name, without an alias to PS IsClimbable or any
new field.

## Observed schemas and read-only boundary

`property_sets::collider::check_collider_schema` validates all object/property header fields,
exact class/version pairs and property order/type/version. Root lists are the eight-field current
list (19859 sets), the seven-field list without HitByProjectile (334) and the six-field list
without IsClimbable/HitByProjectile (35). Nested shapes use the 15-field current list (21317)
or its historical EnabledAsClimbTarget variant (70). Every property version is 30.

The native u16-63/u32-count/object framing is consumed exactly; nested class eCCollisionShape,
u16-74 wire, mesh string indices, ObjectRefBase version and complete payload/tail lengths are
checked. Unknown enum bits remain readable where they do not alter the decoded wire layout.
The five accepted ShapeType payload kinds are the observed triangle, box, capsule, sphere and
convex branches. Empty/malformed/wrong-class objects and unreviewed layouts refuse.

Typed properties use the existing strict reader (canonical bools, finite property floats and
complete container encodings). Raw geometry/cache float bits are preserved separately. The
corpus contains three nonfinite raw components; inspection reports their source/region/offset/
bits and does not repair or normalize them. This diagnostic does not approve geometry edits.
No positive-dimension, resource-resolution, scale, adaptation, bounds or actor-presence policy
is inferred by read-only schema acceptance.

## Evidence and remaining work

Evidence: `build/tests/physics-collider-development/step1/`. The survey reads every mounted
LRENT/TPLE, checks full document byte identity, validates schemas, performs typed no-ops on root
and nested fields, counts exact primary arrays and raw components, then reopens and compares all
mounted documents. Unit fixtures cover all three root lists, both shape lists and all five payload
kinds, exact raw NaN preservation, invalid nested classes, metadata, counts, indices and tails.

Step 2's consumer/lifecycle and owner/resource/bounds/scale/adaptation results are recorded below.
Edit/presence policy is step 3 after that review. These offline checks do not replace in-game tests.

Final counts: 20228 PS (18936 layer / 1292 template), 21387 nested shapes in arrays of 1..7,
482295 typed no-ops and 3092 exact documents. Shape kinds: triangle 4588, box 10571,
capsule 6097, sphere 128 and convex 3. Every ObjectRefBase wire version is 1. The raw anomaly
is `Testlevel_Plane/Testlevel_Plane_Stefan.lrent#441/shape0`: all three box extent components
at raw offsets 14/18/22 have bits `ff800000` (-Infinity). The strict reader retains them;
the fixture explicitly checks the same case as well as exact NaN payload bits.

Final native and corpus reports repeat byte-identically. The 9001-byte corpus report SHA256 is
`2d5ac7a7aa5deba54d049bb99f531bb079bcf2b735abf1634778a61e5f5524cc`; `verification.json`
records both hashes and compares the strict-schema report with the initial wire survey. All 121
library and 105 property_sets tests pass (one existing ignored); the final extra raw-anomaly
assertions also pass in the three targeted tests. Clippy retains 29 library warnings and no
new example diagnostics. No installed-game data/DLL changes or runtime result.

## Step 2: consumers, lifecycle and owner/resource dependencies (2026-11-02)

`check-physics-collider-consumers.py` pins four module hashes, 33 selected native sites and seven
lifecycle vtable slots. The constant-type lookup scan is stable at gap128/256: Engine 32, Game 11,
Script 25, Script_Game 0. These 68 candidates and imported calls are bounded evidence, not an
exhaustive call graph or a proof of caller preconditions. The unexported callback at Engine
0x1c45a0 genuinely looks up type14 and marks it dirty; its nearest ColorSrcBlend export is only a
misleading label, not grounds for excluding it. Script_Game has four calls through three imports
in one caller. Game/Script imported-call totals are 128/14 in 24/9 callers respectively.

- CharacterMovement caches the collider at +0x1e8 (`0x8e9d1d`); CreateDependantShapes/SetShapeByMode
  and inventory attachment also consume it. A generic presence change is not actor construction
  and cannot assume those runtime caches or generated shapes will rebind safely.
- PS IsPhysicRelevant is true. OnEnterProcessingRange and OnProcess are inherited no-ops; concrete
  OnPostRead, OnExitProcessingRange, OnUpdatedWorldMatrix and GetBoundary remain active.
  World-range zero can create a native physics object on post-read. ExitProcessingRange uses the
  attached owner's name before dispatching contact teardown; detached-owner invocation is unsafe.
- Property notifications are behavioral: DisableCollision updates skeleton collision and buffered
  collision detection, then clears touching shapes. Group updates the state buffer. Range can
  create a physics object. Shape creation also creates the owner's missing native physics object.
  Raw runtime member writes are not equivalent to the native property notification route.
- With a rigid body, post-read examines an additional owner flag before repairing selected static
  shape groups to Dynamic, defaulting None material to Wood and clearing runtime AdaptToAABB.
  Its explicit warning rejects the idea that rigid-body triangle shapes are a supported authored
  combination. The corpus has zero such combinations; this is correlation plus native warning,
  not a general permission to add/remove either set.
- GetBoundary merges all shape outer AABBs for a nonvisual owner; when the visual path applies,
  only OverrideEntityAABB shapes contribute. SetProprietaryShapes derives a scalar from the world
  X basis, and rejects the triangle branch when abs(scale-1)>0.0001. Positive uniform/no-shear
  pose checks in the existing CLI are conservative query policy; the selected native path alone
  does not establish a universal nonuniform-scale contract.
- Native IsReferencedByTemplate returns !IsUnique. Native IsClimbable normally reads +0x44, but
  when an owner exists and its GetCreator returns null it returns true instead. DynamicEntity's
  +0x170 vtable slot is GetCreator, not GetParent. Climb probes in CharacterMovement call this
  effective method after obtaining the source PS. Authored flag and effective runtime result
  therefore differ; creator/uniqueness transitions cannot be treated as cosmetic metadata.
  Script Entity::GetCollisionGroup/SetCollisionGroup first test HasPropertySet; the getter's
  missing case returns zero. This does not establish safety of every other consumer.

`physics_collider_owner_survey` reuses the strict schema, checks all 3092 exact mounted documents,
70 peer signatures and 20228 owners, including 5917 rigid-body peers. Layer creator
bindings: 18264 unique templates containing a collider, 614 no creator and 58 missing template
targets. Of the unique bindings, 35 lack the old IsClimbable field; no inferred default is inserted.

Layer bases: 17549 unit rigid, 1386 positive uniform scaled and one nonuniform. Among 4533 layer
triangle shapes, one has scaled X basis: `World/Outdoor/Vulcan_Dungeon/Vulcan_Dungeon_Dyn.lrent#481`.
The nonuniform sample is `Testlevel/_Testkram/Testlevel_Marko_01.lrent#2`. All 4591 mesh-shape
requests span 633 names; 4590 resolve with the expected cooked kind/index. One template resource,
`obj_dec_crate_01._xcom`, is missing for `Objects/Events/EVT_Dummy_Touch_Crate_01.tple#1`.
No missing kind/index occurs on an otherwise resolved resource. Serialized AdaptToAABB fields
number zero; runtime accessors must not be substituted for absent properties.

Final owner and consumer reports repeat exactly (77946 / 73033 bytes). Hashes and assertions:
`build/tests/physics-collider-development/step2/verification.json`. No core runtime/edit policy
changed during this consumer review. The owner example builds in release; Clippy retains 29
library warnings and no example warnings. Step 1's 226 targeted tests remain applicable.

## Bounded copy/adaptation checkpoint (2026-11-09)

Bounds task3.1a2n adds static nested-clone/backpointer/cache-reset and live tree-boundary/buffer
dependencies plus pure setter-argument previews; details are in `notes/property-set-bounds-review.md`
(Collider copying and live AABB adaptation). All 38 isolated SharedBase/reference arithmetic probes
match Rust. Every one of the 21387 stock shapes has mode0 and no serialized AdaptToAABB field;
capsule height requires an explicit live getter value. No authored geometry, missing runtime
field, resource/cooking result or accepted structural policy is inferred from that preview.

## CM00 resource checkpoint (2026-11-09)

Bounds task3.1a2o adds strict inline/catalogue headers and raw indexed-box diagnostics; see
`notes/property-set-bounds-review.md` (Collision resource loading and CM00 headers). All 641
mounted resources match extensionless catalogue headers; indexed boxes remain separate from
1093 cooked meshes. Existing 4590 resolved cooked kind/index requests and one missing crate
resource are retained. Native CacheIn/factory/generation/SaveAs paths were reviewed statically,
not executed. Header matching does not relax geometry/creator/resource/save policies.

## Accepted step 3 policy (2026-11-02)

The user chose "Только IsClimbable". The accepted profile is an existing IsClimbable bool
replacement on a reviewed layer instance:

- Keep the exact v63 list; a missing IsClimbable stays absent. No generic add/remove, template or
  mixed-set edits. Only the existing canonical IsClimbable value may change.
- Freeze all other PS properties, nested shapes/raw data, wrappers/string bindings, resource
  names/indices, owner/peer/ancestor frames, creator, identity, flags, poses and bounds.
- Require a unique mounted creator template with the collider role. No-creator/missing/ambiguous
  creator cases remain read-only; the same creator/role must survive final composed saving.
- Keep abnormal raw geometry, missing/invalid resources and unsupported geometry/pose cases
  read-only. The final guard rechecks the reviewed dependencies before backup/write.
- This authors a flag, with no general actor construction, live-physics update or old-save claim.
  Existing CLI climbable tower tests were user-confirmed in 2026-10-15; they do not prove this
  not-yet-implemented generic donor/save profile.

This authorizes implementation and verification of the narrow profile. Value rules, eligibility,
final-save/atomic fixtures and mounted operations are tracked separately; no operation is enabled
merely by recording the accepted policy.

### Step 3a: values and frozen wire

`check_collider_values` accepts only an existing canonical IsClimbable bool, byte-exact property
metadata and all frozen values/raw nested data. A missing flag stays absent and refuses even a
generic exact replacement; nonfinite raw shape data also remains read-only. These value rules
alone do not check creator/resource/pose eligibility and do not establish a usable edit profile.

Two added unit tests cover both flag-bearing lists, both toggle directions, all frozen fields,
empty-shape substitution, aliased metadata indices, missing flags and malformed bool/nonfinite
geometry. All 123 library tests pass (one ignored), Clippy retains 29 warnings. The value-only
mounted census checks 3092 exact documents and all 20228 PS: 20192 value no-ops/toggles, 35
missing-field and one nonfinite refusals; 141010 frozen-field, 20192 noncanonical-bool and 20192
shape-change refusals. Reports repeat byte-identically (416 bytes, SHA256
`1b61ed50fcd5957de64c5b6c371d1ce2dcd59d308a84dad800ece1dc379a80b6`). Evidence:
`build/tests/physics-collider-development/step3/3a/`. The `value_checks_only:true` marker is deliberate.

### Steps 3b/3c: replacement and final saving

The generic planner now permits the accepted existing IsClimbable replacement on layer instances.
The 70 reviewed peer signatures come from the pinned step 2 report through
`tools/generate-collider-profiles.py`. Peers remain opaque and byte-exact; this does not enable
their donor transfer. A mounted full project snapshot and a unique direct creator template with
exactly one collider role are required. The source and creator geometry must pass the finite
primitive/cooked-resource checks, positive uniform pose without shear, no AABB adaptation and
unit triangle scale. These conservative query restrictions do not define all native physics.

Planning freezes every other value, complete nested wire, wrappers, peers and order. Final saving
checks the planned frames/string prefix, owner and ancestor envelopes/hierarchy, creator binding,
complete creator frames/string prefix/envelope and fresh resource resolution/bytes/mountlist.
Existing save-relevance flags are preserved; eligibility does not require them to be enabled.
Unused appended strings are permitted; referenced string indices and their original meanings
remain frozen. Unrelated documents can participate in a composed save.

Five integration tests exercise the two flag-bearing lists, refusals, resource kind/index,
installed/staged save/readback/restore and stale cooked bytes. Five private save tests cover
102 atomic installed/staged refusals (28 owner, 16 creator and seven disk/VFS mutations), plus
three resource-edit refusals at the document API boundary. These refusals compare the complete
temporary filesystem before/after, including the absence of new backup files. Four positive
composed save/restore cycles retain creator data or add an unrelated template. The document API
does not admit XCOM writes/removals; this work does not broaden that API or claim transactional
asset edits. The asset guard additionally checks any matching effective composed resource bytes.

All 128 library, 110 property-set and 142 registry tests pass (one previous ignored test).
Clippy retains the same 29 library warnings and none in `gameplay_collider_check`.
Evidence: `build/tests/physics-collider-development/step3/3b/` and `3c/`.
The mounted operation census remains step 3d; no installed-game/runtime/save compatibility claim.

### Step 3d complete: mounted operations (2026-11-04)

The accepted existing-IsClimbable offline profile is complete. All 20228 owners are assessed
on 3092 byte-identical mounted documents: 18936 layer instances and 1292 template owners.
15545 instances accept exact no-ops and actual flag toggles; changing only the flag back
restores the complete original document bytes. Every remove/add/mixed/frozen/no-context attempt
refuses (101140 attempts). Templates stay read-only, as do 3391 layer instances:

| First refusal reason | Layer owners |
|---|---|
| Serialized outer AABB rejected by conservative geometry checks | 2683 |
| No creator | 614 |
| Missing creator template | 57 |
| Missing IsClimbable | 35 |
| Nonfinite raw shape | 1 |
| Unsupported nonuniform/sheared pose | 1 |

These are first-failure categories: the earlier owner census counted 58 missing templates,
including one owner refused by an earlier condition. No unexpected planner failures remain.
The separate `physics_collider_bounds_audit` confirms all 2683 bounds cases: 2654 have rejected
outer AABBs in both instance and creator, 28 only in the creator, one only in the instance.
This does not label the game assets broken or authorize normalizing native cached bounds.
The accepted conservative policy remains unchanged.

Each run saves, reparses and restores two real layers in staging:
`Testlevel/_Dyn/Testlevel_Events.lrent#1` (primitive) and
`Testlevel/_Dyn/Testlevel_MainRoom_Interacts.lrent#85` (mesh). Outputs are removed by restore;
fresh mounted reads at the end match every original input. Both operation reports repeat
exactly (11724 bytes, SHA256
`807a00aaf2f33e2f0494f2a4b64c55138c065c4cec856c555e36352e9f7bbd97`). Native/consumer/owner
reports match their prior baselines exactly. Evidence, counts, binary hash and assertions:
`build/tests/physics-collider-development/step3/3d/verification.json` and
`build/check_collider_mounted_evidence.py`. All 382 relevant tests pass (one ignored), with the
same 29 library Clippy warnings; these include the two new read-only RigidBody tests.

`references::Document` now lazily retains shared decoded Lrent/Tple values from its immutable
baseline bytes, avoiding repeated parsing in binding/matrix/envelope queries. New scanned
documents have empty caches; composed/fresh snapshots retain their own baselines. Mounted file,
resource, frame/string/envelope and final-composition checks still run. No game process was
launched, no installed game files were written, and runtime/old-save compatibility remains open.

Earlier interrupted runs are not evidence. In this session PowerShell buffered progress and
two runs were stopped after apparently empty stderr (9000/8000 owners had actually completed).
They remain as `decode-uncached*-incomplete*`. Final successful runs use direct process stream
redirection, two threads and BelowNormal priority, with fresh `stage-cache-final` and
`stage-cache-repeat` directories. Do not rerun completed phases solely to resume work.

Next: RigidBody (2.3b) consumers/lifecycle and owner/state dependencies; its strict read-only
schema step is already complete. PhysicsScene/navigation/bounds and the broader gameplay
presence/construction objective remain open. No commit/archive is authorized.
