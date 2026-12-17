# RigidBody review (OpenSpec 2.3b)

Scope: Steam Risen x64 Rev.2045; strict inspection and the accepted offline TotalMass-only
replacement profile for ordinary Item owners. General donor construction/removal and
in-game/savegame compatibility are not established.

The user deferred broader physics construction to the long-term backlog on
2026-12-01. See `TODO.md` under Maybe later for the eventual follow-up.

## Stock crate navigation dependencies (2026-12-01)

`rigid_body_cold_load --inspect-stock-crates GAME` finds 93 placements
across 13 layers by name and creator reference. All use the direct stock
`Obj_Dec_Crate_01` creator at its current date. The 63 placements in
active startup sectors match the creator's class order and collider
payload with string indices resolved. They each have one Static box and
no incoming references in the mounted document graph. The other 30
placements belong to the local RisenMods test layer.

Among the 63 stock placements, 31 have an enabled `gCCollisionCircle_PS`
and an entry in the compiled World navigation cache. Of these, 22 have
cached area bindings. All 32 disabled circles are absent from both mounted
caches. Of the 32, 27 have a finite rigid world matrix with unit scale.
Two are in `Game_Start_Dyn.lrent` at records 792 and 832. The enabled crate
at record 917 has one cached area and provides a comparison case.

The geometry owner's matrix update dispatches property-set slot
`+0x278`. The collision circle inherits the empty Engine callback.
The map area query uses the world offsets stored in the separate circle
object. The compiled reader supplies those offsets from the cache. An
enabled crate therefore needs a navigation update path before a moving
profile can be approved.

The stock creator enables its circle. For an existing destination set,
the ordinary template patch selects `CopyFrom(source,true)` because
`IsReferencedByTemplate` returns false. The `EnabledAsObstacle` descriptor
has flags zero, so the patch-only filter skips it. The circle inherits the
empty patch-only callback. This establishes the existing-set path. A new
template can also be cloned in full. Retain a disabled circle on both sides
when testing a dedicated creator for either of the Game_Start placements.
The current editor profile still covers the diagnostic Testlevel_Plane
placement.

Two corpus reports match across 3,092 exact documents and two exact
navigation caches. Run `tools/check-stock-crate-navigation.py` with both
reports to verify 23 native sites and five virtual method slots in the
three matching modules. Evidence:
`build/tests/physics-rigidbody-development/stock-crate-scope-20261201/`.

## Mounted crate conversion (2026-12-01)

`property_sets::crate_physics::plan_conversion` accepts the exact reviewed
loose `Testlevel_Plane_Intern_01` fixture and converts its first crate. Use
`files()` to inspect the proposed pair before applying it. The new creator
has independent identifiers. The placement retains its identity, hierarchy
and geometry. Both sides receive the 25 kg body, Dynamic collider group
and the Static and Dynamic boxes.

`plan_reversal` takes the original layer bytes from `0.before` in the
forward document backup. It reconstructs the expected converted pair using
the current dedicated identifiers. The mounted pair must match before the
reverse replaces the layer and removes the dedicated creator. The final
document graph checks both creator identifiers and incoming references.

Both plans bind the active Testlevel_Plane sector, stock creator, donor
and mesh. Apply reopens the mountlist, confirms both destinations and
checks the effective project registry and reference documents before the
document transaction. A packed template under the loose creator blocks
reversal even when the effective template bytes match. This profile covers
one diagnostic placement. Existing saves and other placement profiles
still need separate evidence.

Run `rigid_body_cold_load --verify-mounted-conversion SCRATCH` with copies
of the projects, templates and meshes archives and the prior
`stock-crates.lrent` fixture at its mounted layer path. Four stock archive
runs produce identical reports on 3,089 layer and template documents
and 772 registry documents. Each run checks four late and four planning
refusals, both document transactions and two backup restores.
Run 7 repeats those results on 3,092 layer and template documents
and 776 registry documents with the local files copied in. The three
archive hashes match the installation. Run 6 stopped on a memory
allocation failure. Its forward backup restored the original layer.
See `build/tests/physics-rigidbody-development/actor-mounted-conversion-20261201/`.

## Structural checkpoint — paired conversion and reverse (2026-12-01)

`rigid_body_cold_load --verify-conversion GAME STAGE NEW_SCRATCH_ROOT`
creates a scratch installation from the previous test fixture and mounted
stock dependencies. It converts one existing placement under its original
GUID. A separate creator and the placement both carry a 25 kg body, a
Dynamic collider and the Static and Dynamic box pair. Exact reconstruction
checks the placement pose, retained property sets, hierarchy, string prefix
and every other layer record. Readback resolves the one new creator link.

The forward document transaction writes the placement and creates the
creator. The reverse transaction restores the original layer and removes
the dedicated creator. The final reference graph must allow removal of both
template GUIDs. An extra layer borrower and an alias template each block
the reverse. Restoring the reverse backup reinstates both converted files.
Restoring the forward backup then recovers the complete original data tree.

Both reports match byte for byte. Each run checks 22 refusals before any
file or backup changes. These cover a stale layer, mount, stock creator,
donor, mesh or dedicated creator, plus new references. The full-directory
comparison is confined to the scratch installation. The mounted profile
above uses the same placement and creator rules.
See `build/tests/physics-rigidbody-development/actor-pair-conversion-20261201/`.

## Structural checkpoint — dedicated creator refresh (2026-12-01)

A loose copy of the stock crate has a separate name and identifier. The
copy has a 25 kg body, a Dynamic collider and two identical boxes in the
Static and Dynamic shape groups. The layer stages the matching and stale
creator dates. Both files install in one document transaction. The bridge
reads the resolved creator identifier, set count, body and shape groups.

| Creator | Date | Authored placement | Loaded placement |
| --- | --- | --- | --- |
| Stock | Stale | 35 kg and two boxes | No body and one Static box |
| Dedicated | Match | No body and one Static box | No body and one Static box |
| Dedicated | Stale | No body and one Static box | 25 kg and two boxes |
| Dedicated | Match | 35 kg and two boxes | 35 kg and two boxes |
| Dedicated | Stale | 35 kg and two boxes | 25 kg and two boxes |

In two complete launches all three two-box crates land at Y = −2.1 cm after release. Each supports
the hero at Y = 68.66 cm with the corresponding crate as the engine's
current and target ground. The result covers this cold-load path from a
direct creator. Matching dates can leave an incomplete placement intact.
A conversion therefore needs a complete authored placement as well as a
dedicated matching creator. Preserve the stock creator and peer frames.

All four launches reproduce the known 31-frame SharedBase exit fault. Two
early attempts stopped at a startup request timeout and a processing-range
assertion on the stock control. The successful launches use a bounded retry
for an abandoned request and check the stock control's authored state.

Use `rigid_body_cold_load --creator seed.tple` to stage the pair and
`tools/check-body-actor-rebuild.py --creator-refresh-run` to verify a run.
Captures, document restore IDs and exit evidence are under
`build/tests/physics-rigidbody-development/actor-creator-refresh-20261201/`.

## Structural checkpoint — ground contact and hero support (2026-12-01)

Two fresh Testlevel_Plane loads compare three authored crate colliders on a
Dynamic collision set with a 25 kg body. `rigid_body_cold_load --shape-filters`
changes only the shape group on the cloned box. The two-box option retains the
original Static box byte for byte. All three loaded bodies start with frozen
axes. Each run releases them, reads two height samples and drops the hero from
220 cm above the resting position of each crate that landed.

| Shape groups | Crate after release | Hero support |
| --- | --- | --- |
| Static | Falls through the plane | — |
| Dynamic | Stops at Y = −2.1 cm | Plane at Y = −0.97 cm |
| Static and Dynamic | Stops at Y = −2.1 cm | Crate at Y = 68.66 cm |

The engine's current and target ground GUIDs agree in the hero samples. The
stock control and the stale-date control stay at their authored positions.
The stale-date load loses the body and Dynamic shape and restores the one-box
Static collider. The equal-date loaded pair establishes support on this
stationary crate. Separate projects and existing saves still require their
own checks.

Two document restores reveal the original packed layer. Both tests reproduce
the known 31-frame SharedBase exit fault. Verification, backups and dumps are
under `build/tests/physics-rigidbody-development/actor-shape-filters-20261201/`.
Pass each run directory to `tools/check-body-actor-rebuild.py --shape-filter-run`.

## Structural checkpoint — cold load of staged crates (2026-12-01)

Two fresh Testlevel_Plane loads used the same staged layer and the unmodified
`Obj_Dec_Crate_01` creator. `rigid_body_cold_load` builds the five diagnostic
placements from CLI spawn output. It reuses the body frame from `It_1H_Club`,
remaps its strings and sets TotalMass to 25 and BodyFlag to 126. Each placement
keeps the original Static box shape. The bridge reads the authored body properties
and native actor state after the placement enters processing range.

| Layer body | Collider group | Creator date | Loaded body | Loaded collider | Actor |
| --- | --- | --- | --- | --- | --- |
| Absent | Static | Match | Absent | Static | Static |
| 25 kg | Static | Match | 25 kg | Static | Static, bound to body set |
| 25 kg | Dynamic | Match | 25 kg | Dynamic | Dynamic, 25 kg, bound to body set |
| 25 kg | Dynamic | Different | Absent | Static | Static |
| Absent | Dynamic | Match | Absent | Dynamic | Static |

All 20 samples match the five expected states. Even when a body set is bound,
the actor can be static. The stale date makes the creator's class list and
collider group decisive on load. These fixtures have one primitive box and a
direct creator. A broader construction profile needs a creator policy and
evidence for the intended shape filters and gameplay owners.

The diagnostic layer round-trips exactly. Two document transactions reveal the
original packed layer again after restore. The two launches reproduce the known
31-frame SharedBase exit fault, with a dump and Windows event 1000 per launch.
Run `tools/check-body-actor-rebuild.py --cold-load-capture` for each captured
state file. See `build/tests/physics-rigidbody-development/actor-cold-load-20261201/`.

## Structural checkpoint: actor rebuild on a temporary crate (2026-12-01)

Bridge 0.9.61 runs `body-actor-rebuild` on a crate created by `collider-adapt
spawn` in `Testlevel_Plane`. It reads the property set, physics object and
PhysX actor in one game-thread command. It checks the actor's current shape
array and mass directly. It keeps the original box and restores the pose,
collider group and body-less static actor. Two cycles match all ten stages.

| Operation | Measured actor state |
|---|---|
| Request creation with the original actor present | Same static actor. |
| Attach a body while the cached crate is in processing range | Existing actor is destroyed. The crate leaves processing range. |
| Request creation with the Static collider group and the new body | Static actor. The property set points to it. |
| Destroy it, set the collider's group to Dynamic, and create again | Dynamic actor, 25 kg, bound to the same body property set. The one box still has Static shape group. |
| Remove the body while the crate is outside processing range | Same live dynamic actor, still 25 kg. The probe's retained detached set still points to it. |
| Clear the detached reference and request creation again | Same dynamic actor. |
| Destroy the actor, restore the Static group and create again | Static actor with the original box dimensions and local center. |

`AddPropertySet` and `RemovePropertySetAt` dispatch owner cache-out when the
cache bit is set. PrefetchAdmin dispatches processing exit when the owner
meets its registration and processing flag gates. The geometry exit clears
the processing bit and destroys the actor for the crate's ProcessingRange
collider. Geometry entry requests creation for physics-relevant owners.
`CreatePhysicObject` itself returns immediately when the owner already has
a physics object. Its creation path checks the Static collider group and
the application mode before deciding whether to supply the body descriptor.

The probe exercises live attachment and removal on this one fixture. Its
second cycle starts with processing restored. Persisting a presence change
still requires a cold-load check of an authored owner and its creator. See
`tools/check-body-actor-rebuild.py` for 24 byte checks, six virtual method
slots and the exact state replay. Both captures and the known SharedBase
exit fault evidence are under
`build/tests/physics-rigidbody-development/actor-rebuild-20261201/`.

## Structural checkpoint: body restored from the door template (2026-12-01)

The dynamic-layer reader dispatches existing sets' `OnPostRead` before it
checks the resolved creator. The `TemplateLoading` scene option gates the
resolved-creator call. The native fallback and shipped `ConfigDefault.xml`
use 1. This call passes false for the timestamp bypass. Equal timestamps
take the creator-only path. A different timestamp permits the full patch,
which clones referenced sets and removes destination types absent from the
source. `RigidBody` inherits the referenced-set policy. This makes the
placement and the creator joint inputs to any persistent presence edit.

`template_boundary_survey --body-presence` identifies all five body-less
collider owners with a direct creator containing both sets. All are
`Obj_EVT_DestructableDoor_Temple_01` instances in `Testlevel_Events.lrent`
at records 53, 55, 70, 71 and 88. Every timestamp differs from the same
template's timestamp. The other class lists match and include Animation,
Mover, Door, Interaction, navigation helpers and StateGraph. The inspected
collider metadata agree: ProcessingRange, Mover group and one Door-group
box. These cases are door/mover fixtures.

A fresh quiet `Testlevel` load with bridge 0.9.57 finds the body at every
one of the five GUIDs. Every live property read matches the template's
TotalMass of 10 kg and BodyFlag 128. Each live collider retains the observed
group and first shape group. This verifies restoration on stock world load.
The bridge reads the property set. Actor allocation and old-save behavior
remain separate checks. The editor continues to refuse these presence edits.

The World-range collider calls `CreatePhysicObject` before its post-read
body lookup. The presence check also identifies `gCItem_PS` as type 39 in
the shape-repair gate. VisibilityRange cache-in can request creation. The
reviewed cache-out branch skips destruction when a physics object is already
present. `CreatePhysicObject` returns early for an existing object. A set's
presence after a template patch therefore does not establish a fresh native
actor. Check actor creation and owner/resource dependencies on any future
structural fixture.

Reproduce the two offline reports with `tools/check-physics-rigidbody-consumers.py
--presence` and `template_boundary_survey GAME --body-presence`. The two
native reports match across 26 presence sites and four virtual method slots.
Two surveys match on 3,092 exact documents and ten explicit planner refusals.
Twenty-four RigidBody and collider tests pass. Report and live captures are
under `build/tests/physics-rigidbody-development/presence-20261201/`.

## Step 1: native wire and strict schema (2026-11-04)

`tools/check-physics-rigidbody.py` checks the Engine image SHA256 against the reviewed type
catalogue, concrete vtable `0x9c3f40`, type 13 inherited from `eCRigidBodyBase_PS`, class version
65 and inherited save relevance 0. The concrete OnRead/OnWrite slots are `0x657fc0/0x657ec0`.
ReadSaveGame/WriteSaveGame remain the `eCEntityPropertySet` implementations; this class has no
separate native saved-body payload. That does not establish how entity geometry or live physics
state survives loading.

The StaticConstructor has 13 own registrations, in this order: TotalMass, MassSpaceInertia,
StartVelocity, StartAngularVelocity, StartForce, StartTorque, WakeUpCounter, LinearDamping,
AngularDamping, MaxAngularVelocity, CenterOfMass, CCDMotionTreshold, BodyFlag. The base registers
PhysicsEnabled, bringing the observed project list to 14 properties. The spelling
CCDMotionTreshold is native. Existing enum inspection is reused; observations do not define an
edit domain or authorize setting a body flag.

Project class data is exactly 86 bytes:

| Wire offset | Native source | Encoding |
|---|---|---|
| 0 | class version | u16 65 |
| 2, 3, 4 | +0x98, +0x9a, +0x9b | three bools |
| 5, 17 | +0x9c, +0xa8 | two bCVector values |
| 29, 57 | +0xd0, +0xb4 | two raw 28-byte blocks |
| 85 | +0x99 | bool |

The vector stream operators and bool overloads are pinned. OnRead's historical cutoffs are
40 (first two bools), 41 (third bool), 51 (vectors), 55 (raw blocks), 65 (final bool). Those
unobserved historical formats remain unsupported by the strict current schema. +0x98 is
IsMovementControledByAI and +0x99 is UpdateEntityIfControlledByAI; remaining raw semantics,
transforms and lifecycle effects need step 2. The 28-byte blocks remain opaque at this stage.

`property_sets::rigid_body::check_rigid_body_schema` checks the complete object/header/list,
14 exact name/type/version registrations, outer and raw version 65, exact payload size and
canonical bools. Ordinary properties use typed validation, without numeric edit ranges. Raw
vector bits (including NaN payloads/infinities) and the opaque blocks stay exact and separate
from ordinary authored StartVelocity/StartAngularVelocity. Inspection never changes the object
or opts the class into generic donor operations.

Two unit tests cover exact read/write with signed authored values, unknown enum bits and raw
nonfinite state, and 19 malformed header/list/type/value/payload cases without mutation.
Native evidence pins 50 sites. All 5917 mounted sets pass (4919 layer / 998 template), with
82838 exact typed no-ops on 3092 byte-identical inputs. There is one observed header/property
layout and every class payload is exactly 86 bytes. Native and corpus reports repeat exactly
(7034 / 3605 bytes); assertions and hashes are in
`build/tests/physics-rigidbody-development/step1/verification.json`. All 382 relevant library,
property-set and registry tests pass (one existing ignored); Clippy retains 29 prior warnings.

## Step 2: consumers/lifecycle and owners (2026-11-04)

`tools/check-physics-rigidbody-consumers.py` pins 66 byte/import sites and ten concrete
lifecycle/template slots against four image hashes. The stable gap128/256 type13 scan has
76 candidates (11 Engine / 18 Game / 47 Script / zero Script_Game). Direct imports use the
complete eCRigidBody_PS/eCRigidBodyBase_PS names; the earlier exploratory script's abbreviated
name omitted those imports. Final import counts (symbols / export groups / sites) are
Game 4/7/8, Script 5/7/8 and Script_Game 15/21/41. Nearest exports are labels; this is bounded
evidence, not a complete CFG, reflection/script discovery or native PhysX validation.

### Native paths

- Default actor creation checks a saved optional body before reading TotalMass, inertia and
  flags; ordinary physical-object creation checks its saved body before constructing the
  mass/damping/velocity/inertia/center/flag descriptor. Optional-body handling on those paths
  does not establish that other actor systems tolerate body removal.
- OnActorChanged checks its saved body before SetActor; destruction checks before clearing
  its native actor pointer. OnEnterProcessingRange checks the actor, adds a dynamic entity and
  reapplies raw AI control flags. Exit removes the dynamic entity. IsPhysicRelevant and
  IsEntityListener return true; inherited OnProcess and OnPostRead are no-ops.
- TotalMass notification clamps negative input to zero and invokes state-buffer SetMass.
  BodyFlag notification removes/reapplies native flags. Default actor construction ORs body
  flags with 0x17e; normal construction and AI control use their own extra masks. Authored and
  effective flags therefore are not interchangeable. None of these observations defines a
  general numeric domain or proves that changing a raw value runs the notification callback.
- CharacterMovement caches type13 at +0x1e0 and type14 at +0x1e8. Its OnProcess checks the body
  on the reviewed path, but the conditional fixed-floor world-matrix path dereferences it
  without a separate test. Existing movement review describes the IsFloorFixed actor-state
  gate; do not claim every matrix update crashes without a body.
- Inventory attachment/drop explicitly change body flags. Script Entity velocity wrappers
  check HasPropertySet before their unchecked second lookup. PSRigidBody methods typically
  test the first lookup and repeat it; segmented pdata is not whole-method proof. Missing
  velocity getters yield zero, BodyFlag yields zero and HasHoverGoalReached yields true.
  A nullable cast or a fallback is not proof of safe body construction/removal.
- Script_Game imports cover arrows, shooting, inventory dropping, telekinesis/hovering,
  ragdoll/frozen/water states, hero reset/transformation and Titan positioning. These systems
  motivate keeping actor/projectile/mover state outside the initial editing profile.

### Template binding and raw interpolation state

The body inherits IsReferencedByTemplate=true (vtable +0x110); +0x188 is the base Clone method.
eCTemplateEntity::PatchEntity tests that policy and clones/installs a set on the referenced
branch. eCEntity::OnPatchWithTemplate has a creator timestamp fast path and otherwise invokes
the full template patch. Thus an authored instance value is not established as a persistent
override under arbitrary later template patching. Retaining creator identity, source bytes and
timestamps in a save guard cannot prove every runtime load/patch/savegame path. Template and
layer authoring must stay explicit; no automatic timestamp update or synchronization is approved.

The 28-byte blocks are current (+0xd0/+0xdc) and prior (+0xb4/+0xc0) translation/quaternion
interpolation steps. GetStepTranslation blends their vectors; GetStepRotation SLERPs and
normalizes the quaternions. SaveStep shifts current to prior. World-matrix and event-3 listener
paths refresh the caches from the owner pose, under their native gates; fixed translation/Y
updates both positions. +0x9c/+0xa8 are consumed by movement/mover paths and remain distinct
from ordinary StartVelocity/StartAngularVelocity properties. The +0x9b bool remains unnamed;
its four stock true cases do not gain a setter or alias. All raw bytes remain opaque to editing.

### Mounted owner census

`physics_rigidbody_owner_survey` checks all 5917 sets on 3092 exact input round trips:
4919 layers / 998 templates, 30 complete peer signatures; 2956 Item, 2696 NPC and 265 other
owners. Every owner has a collider. There are 4866 unique direct creators containing body and
collider (2430 Item / 2207 NPC / 229 other), with exact matching TotalMass payloads; 53 layer
creators are missing (7 Item / 46 NPC). All enabled/collision/geometry and save/children
combinations are retained in the report rather than normalized into an eligibility rule.

All four raw flags are false except four non-Item/non-NPC layer owners with the third wire
flag true. PhysicsEnabled is true for all owners; BodyFlag observations are 0/126/128, not a
new enum domain. Both raw vectors are zero in every set. Each block has 4918 distinct byte
patterns; some contain long text fragments. Every raw word is finite when viewed as f32,
which does not make it a valid pose or justify rewriting it. These are cache bytes, not
newly approved authoring parameters. Reports preserve the complete patterns and envelopes.

Native and owner reports repeat byte-identically; hashes/assertions are in
`build/tests/physics-rigidbody-development/step2/verification.json`. The example builds and
Clippy retains the prior 29 library warnings with none in the example. No production editing
logic changed, no game data was written, and no runtime or old-save compatibility result exists.

## Accepted step 3 policy (2026-11-04; implemented and verified)

The user selected "Только массу предметов (рекомендуется)". Accepted first profile:
existing TotalMass only on ordinary Item owners, with the same
offline-only evidence standard as prior profiles:

- R1: replace one existing v65 body set in LRENT or TPLE. Require Item and Collider; reject
  NPC/CharacterMovement/Navigation, Animation, Projectile2, Mover/StateGraph and unreviewed
  retained-peer combinations. Add/remove, mixed-set and actor construction remain refused.
- R2: only TotalMass's float payload may differ; old/new mass must be finite within 0.2..300,
  the conservative observed authoring envelope. This is an editor policy, not a proven
  PhysX limit or a promise of gameplay balance. No negative/zero/infinite mass or normalization.
- R3: retain the remaining 13 properties, all 86 raw bytes and every wrapper/string binding.
  Require the observed ordinary-item state: PhysicsEnabled=true, BodyFlag 0 or 126, all four
  raw state flags false; no state repair. Unknown/special cases remain readable and read-only.
- R4: keep owner/ancestor poses, bounds, identity, flags, hierarchy and retained peer frames.
  No geometry changes or bounds recomputation. Require reviewed finite supported collider
  geometry, source resources and scale; unsupported/missing cases remain read-only.
- R5: require the mounted source/reference snapshot and unique owner identity. Layer instances
  require a unique direct creator with Item/Body/Collider; retain its exact frames/envelope,
  identity/timestamp and bindings. Template authoring is explicit; no automatic propagation to
  layers or timestamp bump. Unreviewed creator chains and ambiguous/missing bindings refuse.
- R6: before backup/write, final composed saving rechecks planned body/peer frames, values,
  string meanings, owner/ancestor/hierarchy, checked creators and freshly resolved resources.
  Retain the existing save envelope rather than manufacturing save relevance for this class.
- R7: implement value tests, installed/staged late-refusal fixtures and actual save/readback/
  restore, then the complete mounted operation census/repeat before calling the profile done.
  Authored success does not establish live mass, template-patch persistence or old-save behavior.

### Steps 3a–3c: value rules, save guards and isolated writes

`check_rigid_body_values` freezes the schema, metadata, 13 other values and raw payload.
The value-only corpus checks all 5917 bodies on 3092 exact inputs: 5653 accepted no-ops,
22612 accepted mass values, 113060 expected refusals and 264 special-state bodies. Both
reports match exactly; this value-only gate does not replace owner/resource eligibility.

`property_sets/rigid_body/save.rs` implements R1–R7 with 13 source-pinned ordinary Item peer
signatures (`tools/generate-rigidbody-profiles.py`). The layer/template planners require the
mounted snapshot and freeze frames, string meanings, owner/ancestor envelopes and physical
bindings. Layers also freeze their checked direct creator. Collider geometry/resource checks
are shared with the Collider profile; template poses require finite position and unit rotation.
Final composed saving rechecks these dependencies, including freshly resolved physical assets,
before any backup or output. Neither timestamps nor save flags are manufactured.

Primitive/cooked layer/template fixtures perform eight installed/staged save/readback/restore
cycles. Late changes produce 144 atomic refusals (48 layer / 40 template / 28 creator / 28
disk/resource/mount); each compares the complete isolated filesystem, including output/backup
absence. Eight further positive composed saves cover unchanged creator documents, appended
unused strings and unrelated documents. All 392 relevant tests pass (one existing ignored),
including 12 RigidBody tests; Clippy retains 29 existing library warnings and none in the new
examples. Evidence: `build/tests/physics-rigidbody-development/step3/3a/` through `3c/`.

### Step 3d: complete mounted operations and repeat

`gameplay_rigidbody_check` assesses every body on 3092 exact input documents. All 2393 eligible
layer owners and 503 templates accept exact no-ops and self-derived mass replacements; reverting
only the mass payload restores each original document byte-for-byte. The six forbidden-operation
probes across all 5917 bodies yield 35502 refusals. Each run also stages, reads and restores one
real layer and one real template, and checks all mounted source bytes again after the operations.

The remaining 2526 layer / 495 template owners stay read-only. Layer first-refusal reasons are
229 special-state bodies, 2290 unreviewed peer signatures, six missing creators and one nonfinite
collider; template reasons are 35 special-state bodies and 460 unreviewed signatures. The separate
`rigidbody_binding_audit` explains the ordinary Item exclusions: 34 Animation and 19 Projectile2
owners, the nonfinite collider and six missing creators after geometry checks. It finds no
ordinary-source Item with a nonordinary creator. The seventh missing Item creator from step 2
belongs to the owner already refused for geometry; these counts use first-failure precedence.

Both operation reports are identical (4192 bytes, SHA256
`9dc060a5c1e1a512906fd3ea39081e9019e7ca744fddedccbf268cc2291e0c00`). Assertions, report/binary
hashes and refusal audit are in `build/tests/physics-rigidbody-development/step3/3d/verification.json`.
All staged outputs were restored; installed game files were untouched and the game was not run.
This closes 2.3b for the accepted offline profile. It makes no claim about live mass, persistence
through template patching or old saves. Next: PhysicsScene 2.3c; general physics construction,
navigation and bounds remain open.
