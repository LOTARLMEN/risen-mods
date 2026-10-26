# CharacterMovement property-set review

Task 2.2 of `editor-core-property-coverage`: schema/native-wire, bounded consumer/lifecycle
and correlated tuning/owner plus selected numeric/animation review complete. Step 3c
enables constrained current/fresh donor replacements and mounted final-save guards.
Steps 3d/3e add exact missing-field upgrades; step 3f refuses add/remove by policy.
Arbitrary/scaled tuning remains refused. The earlier
owner census and self-derived probes are separate evidence, not replacement operations.
No game installation or runtime test is claimed.

## Reproduce

Build the release example from `rust/` with the configured GNU toolchain, then run from
the repository root:

```powershell
python -I tools/check-gameplay-character-movement.py --game .. --out build/tests/gameplay-character-movement-development/native.json
python -I tools/check-gameplay-character-movement-consumers.py --game .. --out build/tests/gameplay-character-movement-development/consumers.json
.\rust\target\release\examples\character_movement_survey.exe .. > build/tests/gameplay-character-movement-development/survey.json
python -I tools/check-gameplay-character-movement-tuning.py --game .. --out build/tests/gameplay-character-movement-development/tuning-native.json
.\rust\target\release\examples\character_movement_owner_survey.exe .. > build/tests/gameplay-character-movement-development/owner-survey.json
python -I tools/check-gameplay-character-movement-animation.py --game .. --out build/tests/gameplay-character-movement-development/animation-native.json
.\rust\target\release\examples\character_movement_donor_probe.exe .. > build/tests/gameplay-character-movement-development/donor-probe.json
python -I tools/generate-character-movement-profiles.py --survey build/tests/gameplay-character-movement-development/owner-survey.json --out build/tests/gameplay-character-movement-development/profiles-repeat.json
.\rust\target\release\examples\gameplay_character_movement_check.exe .. build/tests/gameplay-character-movement-development/staged-replacements > build/tests/gameplay-character-movement-development/replacement-check.json
```

Native reports pin Game/Engine/SharedBase SHA256s. Local disassembly/probe files and
validation logs are under `build/tests/gameplay-character-movement-development/`.

## Wire, native registration and runtime state

- `gCCharacterMovement_PS` is native type **21 (0x15)**, current version **79 (0x4f)**.
  `OnWrite` Game+0x8db150 writes only u16 79; `OnRead` +0x8db170 consumes a u16 without
  interpreting its value or reading any further class payload. Properties are separate.
- Native `StaticConstructor` +0x8f0390 registers 58 fields: eight bools and 50 floats.
  The checker binds every name to its field offset/type: 39 inline registrations and
  19 through the float/bool helpers +0x6b5750/+0x6b4e40. Both helpers store their input
  offset at property metadata +0x38 and call RegisterPropertyTemplate.
- All 58 serialized field accessors are checked against their native LEA/return bytes.
  Two further simple accessors expose unregistered runtime fields: ApplyGravity (+0x21)
  and LastClimbTestReport (+0x308). SensorPosition is a nontrivial runtime accessor and
  is excluded from pure-offset claims. None is invented as an authored property.
- ReadSaveGame/WriteSaveGame and GetSaveGameRelevance are inherited from Engine's base
  property set; relevance is 0. The reviewed save-set catalog contains no separate
  CharacterMovement payload profile. This is not an owner-removal/savegame policy.
- HandleDeprecatedProperty is inherited from SharedBase's base method, returning false.
  `AniVelocityInertia` is absent from the reviewed native modules and registration list;
  its historical float stays preserved without a new alias or default.
- OnPostRead (+0x8e6270) calls the base and jumps to GameReset (+0x8db4f0). OnEnterProcessingRange
  and OnUpdatedWorldMatrix are concrete CharacterMovement overrides, unlike NPC's inherited
  callbacks. Their behavior must be reviewed before enabling structural/geometry changes.
- CreateDependantPSets (+0x8e9cc0) caches RigidBody type13 at +0x1e0, CollisionShape type14
  at +0x1e8 and NPC type30 at +0x1f0. These are runtime pointers, not serialized class data;
  caching alone establishes neither checked-null use nor safe removal/creation rules.

The checker verifies ten concrete vtable slots, 58 registrations, 60 simple accessors,
base wire/save/deprecated contracts, PostRead's reset transfer and cached-peer store sites.

## Observed property lists

All 2695 mounted sets have class version 79 and exactly `[4f,00]` class data. Complete
object headers are v1/1/1/1/0/79/201 with property version 201 and scalar property version 30.

| Layout | Fields | Sets | Differences from current |
|---|---:|---:|---|
| Current | 58 | 2565 | None |
| LegacyAnimationInertia | 56 | 105 | Has AniVelocityInertia after GroundSlopeTransInertia; lacks LevitationModifier and the fall-damping pair |
| WithoutFallDampingAndLevitation | 55 | 15 | Lacks LevitationModifier, FallXZDecceleration and FallXZDeccelerationWarmUpTime |
| WithoutLevitationModifier | 57 | 10 | Lacks only LevitationModifier |

The schema accepts exactly these four lists in their observed order, not arbitrary
combinations of optional fields. Missing properties stay absent. Bool encodings must be
canonical one-byte values; floats must have four bytes and pass existing finite-value
typed validation. Schema refusal does not rewrite, repair or normalize the input object.
Finite signs/magnitudes are readable without becoming selectable edit domains.

Useful observations, not universal numeric limits: FallVelocity and LastFallVelocity are
zero throughout; DisableTranslation/Rotation are false and DoHeightCorrection true.
Current FallXZDecceleration is **-2000** with warm-up 0.2. Legacy AniVelocityInertia is 5;
LevitationModifier is 0.75 where present. ForwardSpeedMax observations span 180..800,
including 666. Names alone do not establish units, physical bounds or runtime-safe edits.

All owners have Animation, CollisionShape, RigidBody, NPC, Interaction, Inventory,
Navigation, Party, ScriptRoutine, Skills, CombatSystem, Damage, Effect and Illuminated.
DynamicCollisionCircle is present on 2545 owners, Dialog on 1208. There are 2253 layer
sets (37 with SaveGameRelevant absent, 2216 explicitly true) and 442 template sets.
Peer co-occurrence is evidence for reviewing dependencies, not permission to construct
an actor or transfer movement settings between arbitrary character shapes.

## Correction to the NPC consumer note

The old NPC review mislabeled `IsDown`/`IsDead`'s type0x24 lookup as CharacterMovement.
Native GetPropertySetType confirms **ScriptRoutine=0x24**, **CharacterMovement=0x15**;
the two NPC calls at +0x94ac75/+0x94f845 pass 0x24 and check null. The labels in the NPC
note/checker comments are corrected. Existing NPC structural guards remain unchanged.

## Bounded native consumer review — 2026-10-26

`check-gameplay-character-movement-consumers.py` pins Game/Engine/Script/Script_Game hashes
and scans constant type21 loads into EDX (including zero-based LEA), followed by either
virtual GetPropertySet at +0x198 or the imported Engine GetPropertySet API. Windows 128/256
give identical results. The old 16-byte window misses two genuine calls: Game+0x7cb04d..
0x7cb070 and Script+0x206a37..0x206a97 save registers between the argument and call. The
larger Script window finds an earlier presence check before a repeated lookup which
otherwise looked locally unchecked. The helper's original 16/64 defaults are unchanged;
the previous Damage/Door report reproduces byte-identically after parameterization.

| Module | Type21 call lookups | Relevant imported APIs | IAT call sites / export labels |
|---|---:|---:|---:|
| Game | 50 | 0 (local methods) | 0 |
| Engine | 0 | 0 | 0 |
| Script | 210 | 67 native Movement methods | 150 / 83 (includes 73 tail jumps) |
| Script_Game | 1 | 47 Movement APIs | 217 / 79 |

Computed IDs, arbitrary cached/inlined accesses and complete control flow remain outside
the scan. Exception-table ranges can be fragments and nearest exported names can label
private code; neither is a C++ function-boundary or safety proof. The nullable Script
operator-> at +0x1e7360 tail-jumps to GetPropertySet; it is checked separately, not counted
as another call. LEA argument instruction addresses retain REX.B correctly; four zeroed
base registers and three null-cache fallthroughs establish their constant IDs.

### Guarded, delayed, discarded and locally unchecked results

- Game has 21 local RAX tests within sixteen result bytes and 29 explicitly annotated
  nonlocal cases. Camera helpers save R14/RDI and test later (+0x7b2bfc/+0x7b3196). LOS
  checks both results after looking up the second actor (+0x7cb095/+0x7cb0a8). SPU Goto
  and navigation back-trail paths check cached results after their stores. The nullable
  Navigation getter at +0x934f60 stores/returns without dereferencing the result.
- Thirteen combat sites lack a local result test. Concrete unchecked writes include
  CombatMoveFinishing::Start +0x7d3cbb, Shoot::Finish +0x7e733f, Shoot::Start +0x7e7b13
  and Stumble::Update +0x7e9c85. Other combat pointer uses retain their caller/actor
  assumptions; this review does not claim all earlier branches were exhaustively proved.
- CharacterSensor's flag-dependent path reads SensorInertia at result+0x84 (+0x807bf3)
  without a local null test; the ShowDebug lookup is discarded by the next call instead.
  A free-navigation jump reads StepHeight at result+0x30 (+0x92d972). Navigation goto
  paths pass lookup results to SetGoalPose/SetMovementMode, and session NPC-control
  paths call Start/StopControlNPC without local result checks. These are concrete reasons
  not to authorize removal from an active actor based on schema readability alone.
- Script's 210 lookups form 95 exported-code groups: the first lookup has a local result
  test in 93, while Entity::IsSneaking and PSCharacterMovement::IsSneaking discard it and
  return false. There are 99 local tests total; many later lookups reuse an earlier check.
  Segmented exception-table fragments must not turn these into false unchecked-entry
  claims, nor does grouping prove all arbitrary caller paths safe. For example the
  shape/spawn-related +0x206ab8 GetMovementMode use follows the +0x206a97 check.
- Common wrapper absence behavior is an ignored setter or neutral getter: CanJump returns
  false, GetMovementMode returns raw 0. These checked fallbacks do not imply native combat
  or navigation callers tolerate removal. The direct Script_Game lookup is the guarded
  debug-toggle handler. Its IAT consumers include jump/climb/fall/water/levitation state
  routines, movement-mode callbacks and combat finishers, not just player input.

### Lifecycle and collision side effects

- OnProcess (+0x8eda30, vtable +0x248) obtains dependent pointers and checks cached
  RigidBody +0x1e0 before body processing (+0x8edae9). This particular guard does not
  establish that every callback is safe without a body.
- OnUpdatedWorldMatrix (+0x8e6070, +0x278) skips native entity placement and static mode,
  stops movement, then branches through IsFloorFixed. Its fixed-floor rotation path
  dereferences cached RigidBody at +0x8e61a0..+0x8e61af without a separate null test.
  IsFloorFixed checks NPC and ScriptRoutine and tests routine state12, so the hazard is
  conditional on actor state; do not report that every matrix change crashes without a body.
- OnEnterProcessingRange (+0x8e61e0, +0x1f0) checks Navigation before inspecting its proxy,
  then updates collision-test/runtime flags. OnExit (+0x8e61d0, +0x1f8) resets the runtime
  marker at +0x3fc. These are concrete movement callbacks, not NPC's inherited no-ops.
- Property-change notification (+0x8dc010, +0xc8) recognizes ForceGroundAlignment and calls
  CalcQuadrupedDistances; it is not a generic inert metadata field. Earlier PostRead/reset
  and runtime cached-peer evidence remains applicable.
- CreateDependantShapes (+0x8e2ba0) reads CollisionShape type14, checks the result, selects
  shape groups6/12, changes existing shape materials, constructs capsules and sets their
  groups/materials. The checker pins the lookup/guards and GetShapes/SetMaterial/SetGroup/
  capsule-constructor imports. The function is not a read-only query or sufficient proof
  of safe actor construction. Full collider geometry, body scale and all generated-shape
  invariants remain outside this bounded review.

All seven concrete lifecycle vtable slots, selected result guards/direct uses, cached
lookup conditions and collision setup APIs are pinned by the consumer checker. Discovery
and checks are offline; no native API is invoked in the running game.

## Next review

Establish current/legacy donor and owner policy, fresh-state/numeric limits and final
composed-save guards. Preserve body/collider/animation/navigation peers, bindings and
geometry around any constrained replacement; do not turn the above observations into
unreviewed presence transitions or numeric domains. Physics, climbing, body-scale changes
and runtime/savegame compatibility need their own evidence before broader transitions.
The first owner/tuning pass below does not establish that a speed-only stock donor profile
can exercise an actual compatible replacement. Continue from step 3b below with a
constrained donor/value policy, then final-save guards and operation cycles; do not
enable a no-op-only profile or count incompatible scalar matches as successful edits.
Step 3b below establishes selected animation arithmetic and in-memory construction from
the owner's own set. It does not approve its experimental factors or close donor policy.

## Schema verification — 2026-10-26

- All 2695 sets pass the strict schema: 2565 current, 105 historical-inertia, 15 without
  fall damping/levitation and ten without the levitation modifier. Current field names,
  types and order agree with all 58 native registrations.
- All 156045 typed scalar no-ops retain field bytes and string tables. The eight bool
  fields use only canonical 00/01 encodings throughout. All 3092 mounted LRENT/TPLE
  documents round-trip byte-identically and the survey re-reads each input unchanged.
- Four new tests exercise every observed list, exact no-ops/absent fields, missing,
  duplicate, reordered, unknown/mistyped fields, unsupported list combinations,
  headers/versions/class data/scalar lengths, negative finite values and nonfinite
  refusal without rewriting. Workspace: 433 passed, one existing ignored.
- Workspace Clippy and the release survey pass with no additional warnings against
  the preceding Damage/Door baseline. Existing library/CLI warnings remain. Native
  report repeat is byte-identical; the corrected NPC consumer report is also unchanged.
- OpenSpec strict validation and whitespace checks pass. No donor edit profile, game
  installation or runtime/manual success is introduced by this schema review.

## Consumer verification — 2026-10-26

The new checker passes twice with byte-identical reports. The existing wire/schema
native report and the Damage/Door consumer report also reproduce exactly; the scanner's
optional window parameters preserve its default behavior. Native shapes, callback slots,
selected guards/uses and missing-set fallbacks are rechecked against the pinned modules.
OpenSpec strict validation and whitespace checks pass. Rust code was unchanged in this
step, so Cargo was not rerun; the preceding schema checkpoint remains 433 tests passed
with one existing ignored. No game installation or runtime test was performed.

## Correlated tuning and owner evidence — 2026-10-26 (step 3a)

`check-gameplay-character-movement-tuning.py` pins Game.dll and verifies the complete
dispatch and all branch bodies of GetSpeedByMode (+0x8e1a70) and SetSpeedByMode (+0x8e1b00),
including both sixteen-entry jump tables. Despite its name, GetSpeedByMode returns a
**modifier**, not ForwardSpeedMax or a final speed:

| Raw mode | GetSpeedByMode | SetSpeedByMode's runtime modifier (+0x1d8) |
|---|---|---|
| 2, 11 | SneakModifier | SneakModifier |
| 3 | SlowModifier | SlowModifier |
| 5 | FastModifier | FastModifier |
| 6 | 1 | JumpFrontSpeedFactor |
| 13 | LevitationModifier | LevitationModifier |
| 15 | 1 | FallSteerScaleFactor |
| 16 | 0 | 0 |
| Other modes, including out of range | 1 | 1 |

Raw numbers are not assigned unverified enum aliases. GetCurrentMaxSpeedOfDir
(+0x8f41b0) reads the geometry/world matrix and blends forward/strafe/backward maxima
with direction weights and modifiers; its mode5 branch treats FastModifier separately.
Selected arithmetic at +0x8f44b4..+0x8f450f, the extra JumpFrontSpeedFactor multiplication
at +0x8f4594 and runtime multiplier +0x4f8 at +0x8f45ab are checked. This is bounded
arithmetic evidence, not a complete safe interval, animation or physics proof. Neither
the read accessor nor a field's individual corpus range justifies independent edits.

`character_movement_owner_survey` reads effective mounted inputs, checks exact document
reconstruction and re-reads every input after inspection. It reports:

- 3092 exact LRENT/TPLE files, 2695 movement owners, all named and all carrying the
  thirteen surveyed actor systems. All 2253 layer owners have a creator/template binding.
  No duplicate classes or inconsistent outer class/version headers were found.
- All 2695 have the observed fresh-state discriminator: +0 FallVelocity/LastFallVelocity,
  DoHeightCorrection=true and DisableTranslation/Rotation=false. This does not make
  arbitrary finite values or other fresh-state definitions selectable.
- 2656 owners have indexed incoming GUID references, four have indexed incoming names.
  Sources include creators, Party's raw proxy and three Navigation routine-point names.
  These are indexed data dependencies, not complete script/Info/savegame coverage.
- All 2565 current/fresh owners form **20 families / 22 full scalar profiles** when the
  other 55 fields must match exactly and only the three speed maxima may differ. There
  are two families with two speed tuples each: 65 owners at 400/280/280 vs 400/400/400,
  and 232 at 400/200/200 vs 400/400/400. Thus 297 owners have a scalar-only candidate,
  representing four ordered *profile* pairs, not four successful owner operations.
- None of those candidates shares the full seven-field NPC appearance key with the
  alternative speed tuple. Separately, none shares joint species/gender/bearing and
  identical Animation/RigidBody/CollisionShape object payloads with an alternative tuple.
  The latter comparison found 2249 body signatures with zero layout/string refusals.

Body comparison walks string indices in **copies**, records each actual string meaning,
zeros only the copied string sites, and compares all remaining object bytes. It preserves
opaque state, headers and signed float bits; it does not reduce bodies to a resource name
or a few dimensions. Those exact comparisons are deliberately conservative diagnostics:
voice/appearance equality and every opaque body byte have **not** been proven necessary
movement invariants. Object wrappers, entity pose/scale/hierarchy and complete final-save
state are also not a donor authorization. In particular, zero exact candidates does not
prove all other movement tuning is unsafe; it means this strict stock-donor strategy has
not demonstrated a changed compatible operation. No ranges, legacy migrations, metadata
presence transitions or exceptions to task 2.2 have been accepted or enabled.

Verification: release example builds; its three comparator tests pass (different string
tables with identical meanings, changed resource/scalar bits/headers, missing/unknown/
invalid data and unchanged original bytes). Clippy reports no warnings in the example;
existing library diagnostics remain. The owner report and new tuning report reproduce
byte-identically; preceding wire and consumer reports are byte-identical. No library
edit profile changed, so the earlier 433 workspace-test result is not presented as a
new full-suite run. OpenSpec strict/whitespace checks pass. Game files were not changed
and the game was not launched.

## Numeric/animation coupling and self-derived candidates — 2026-10-26 (step 3b)

`check-gameplay-character-movement-animation.py` pins Game/SharedBase hashes, 34 selected
arithmetic/guard sites, 18 direct call edges and eight imported APIs. It establishes:

- ProcessMovements (+0x8ed9d0) selects animation, controlled or physics translation and
  then calls ProcessMovementAnimation (+0x8ef4f0). Animation translation reads the retained
  Animation repositioning vector, transforms it by the entity matrix and uses cached
  RigidBody. Replacing movement must not imply replacing bodies or animation resources.
- ProcessMovementAnimation normalizes measured velocity (+0x1b8), calls
  GetCurrentMaxSpeedOfDir at +0x8ef5ea, scales a desired vector by the result and passes
  measured/desired vectors into the internal blend helper +0x8d7720. StrafeSpeedMax=0
  has an explicit alternate branch at +0x8ef692; a blanket positive-field rule would
  not describe all native semantics.
- The resource-selection helper +0x8d7310 looks up NPC, ScriptRoutine and CombatSystem,
  including current combat style and fallback paths. Nominal motion speed is read from
  the selected resource's **filename**, not directly from the movement maxima.
  Helper +0x8d7280 finds `%`, then three underscores and tail-calls
  `bCString::GetFloat(index)`; its no-`%` fallback is zero. SharedBase+0xae330 checks the
  index against length and forwards the suffix to its conversion thunk. No stricter
  native grammar or complete style/species/motion resolver has been established here.
- Selected animation branches divide requested speed by this filename-derived nominal
  speed (+0x8d6e24/+0x8d6e39/+0x8d6e4e, also +0x8d6f10/+0x8d6ff1).
  The later helper +0x8d5ca0 combines motion weights/durations and uses SetPlaySpeed;
  its measured-vector magnitude division at +0x8d6208 has a local zero guard. Positive
  authored maxima alone do not establish that all selected denominators are nonzero.
- Controlled translation accelerates towards the directional maximum using
  MoveAcceleration and frame time (+0x8ecdf6); stopping distance includes a division
  by **-2 * MoveDecceleration** (+0x8ed764). There is no local zero clamp at that division.
  The ForwardSpeedMax setter stores raw bits between property notifications, without
  its own numeric clamp. Thus finite encoding alone is not an authoring policy.
- CalcAniVelocity (+0x8ef280) skips exact zero current/previous frame times and derives
  measured velocity from position delta / previous frame time. Its smoothing coefficient
  uses constants 0.025, 100000, 4 and 1: `s = |measured-previous|²/100000`,
  coefficient `a = (1+4*s)/(1+s) * dt/0.025`, followed by `(previous+a*measured)/(1+a)`.
  These selected sites do not read an authored AniVelocityInertia or justify aliasing it.

The checker invokes the release CLI's mounted VFS listing twice, comparing names,
sources and sizes. Of 2446 animation entries, 2333 are `._xmot`; 2328 have the observed
`%_<token1>_<token2>_<number>` suffix and five item motions are untagged. The diagnostic
grammar accepts all tagged names, with 1934 zero and 394 positive numbers (22 numbers
total). Of 210 zero names containing `_Move_`, 140 are Turn90, 68 Stand and two Speech;
these counts do **not** prove a reachable divide-by-zero bug. Two Thundertail Walk names
carry NX and 150. This is a name census, not motion payload decoding, runtime selection
or a complete mapping from owners to reachable animation resources.

`character_movement_donor_probe` explores construction without copying another actor's
body or requiring a stock owner with identical opaque body bytes. For each current/fresh
owner it clones that owner's own movement object and scales all three maxima together
by experimental 0.5 and 0.75. Those factors are **not approved domains**; neither this
probe nor the native review enables a public replacement operation.

All 3092 mounted documents reconstruct and re-read exactly. All 2695 owners are checked:
130 historical lists remain skipped, 2565 current/fresh owners yield 5130 actually changed
candidate sets / 15390 changed float fields in 854 document variants. Each object matches
the source exactly after restoring only those three values. Each changed document is
serialized/reparsed and then restores only its movement objects; the result is the entire
original file byte-for-byte. This proves retained peer frames, poses, geometry/flags,
creator bindings, hierarchy and strings stayed unchanged in these experiments. It is not
a planner/final-save cycle, legacy migration, presence transition or runtime success.

Verification: release example builds; four targeted movement schema tests pass, example
Clippy has no warnings (29 existing library warnings). Native report repeats exactly;
preceding schema, consumer and tuning reports remain byte-identical. The probe report
also reproduces exactly. OpenSpec strict/whitespace checks pass. Library edit profiles
and game files were not changed; no game process or manual test was started.

This construction checkpoint led to the constrained replacement policy below. Experimental
scaling remains outside that policy; it is not a numeric-domain or runtime safety proof.

## Constrained replacements and final-save guards — 2026-10-26 (step 3c)

The enabled offline profile admits **complete current/fresh stock tuples** only. The
reproducible `generate-character-movement-profiles.py` freezes all 22 observed complete
58-field profiles in `data/character-movement-profiles-rev2045.json`, with owner counts and
sample paths. Schema, headers, scalar encodings and every raw value must match. This is
not a Cartesian product of field ranges: experimental 0.5/0.75 factors, negative zero in
fresh fall state, new mixtures, historical lists and migrations remain refused.

A changed operation must replace Movement alone. It retains all **55 non-speed fields**,
the forward maximum's exact bits and the complete movement wrapper/header; the donor's
positive side/back maxima may not exceed that existing forward cap. The only distinct
stock alternatives under these conditions are the two earlier families, with forward
400 and side/back 280/280 vs 400/400, or 200/200 vs 400/400. Whole tuples transfer;
source NPC, voice, mesh, body and animation objects do not. Exact opaque body equality
between two different donors is not used as an invented numeric invariant.

This scope follows the reviewed arithmetic: maxima are desired-speed inputs to the
native directional/blend path, while motion lookup uses the recipient's retained
NPC/routine/combat bindings and selected resource names. It deliberately preserves
acceleration/deceleration, jump/climb/water/slope settings and all geometry inputs;
does not introduce a zero-speed maximum or increase the existing forward cap. This
supports bounded **offline authoring**, not a complete proof about every animation,
physics/script path, balance or savegame. Runtime/manual movement tests remain pending.

Owners must retain the thirteen surveyed actor peers and only the nineteen observed
peer classes (including Movement itself). A plan retains every peer frame, bounds and
pose; no bounds/geometry flag is recalculated. Missing required peers or a mixture with
other set edits refuses. Presence changes are still unreviewed: no neutral metadata
construction or stripping an active actor is enabled to manufacture add/remove cycles.

Changed LRENT and TPLE plans require the mounted project snapshot. Their final guard
rebuilds the composed graph, including standalone staged sources, and compares:

- Every planned property-set frame, including the Movement frame and outer wrappers,
  plus the entire retained string-pool prefix and its meanings.
- The owner's serialized envelope, every ancestor envelope and the document hierarchy /
  context metadata. Flags, identity, names, pose, creator/proxy metadata and template
  indirection must remain unchanged. Hierarchy checks detect duplicate/bad links and
  ancestry cycles independently of GUID references.
- Existing creator/template indirection chains: each target must resolve uniquely, keep
  its full peer frames, strings, envelope and hierarchy, and remain acyclic. A missing
  creator blocks a changed operation instead of treating its numeric match as sufficient.

`references/movement.rs` isolates the envelope logic; `SaveGuard` binds it to the final
transaction before directories, backups or writes. Other property-set profiles are
unchanged. A staged output is checked as its opened virtual source; its installed input
is preserved.

Verification: all 3092 mounted files round-trip and re-read exactly. All 2695 owners are
attempted: 2565 exact current no-ops, 130 historical no-op refusals, **255 changed replaces**
(241 layer / 14 template). Of the earlier 297 scalar candidates, 42 layer operations
refuse because their template creators are missing. All 2695 removals refuse. Both a
real layer and a real template pass staged guarded save/readback/restore to absence;
these are replacement saves, not presence cycles or game installs. The full census
reproduces exactly after the final build.

Six new tests cover all 22 accepted tuples and forbidden marginal/scaled/fresh-state
values, layer/template save/restore and mandatory snapshots, movement-wrapper retention,
missing peers, legacy/presence/mixed refusals, standalone output, ten late owner/ancestor/
frame/string changes, and atomic rejection of six merged creator changes. The suite
passes with 439 tests and one existing ignored test. Offline Clippy retains 29 existing
library warnings and adds none. The profile catalogue reproduces exactly; old native
evidence is identical except the three checker summaries now say donor policy is checked
separately. The offline workspace run required escalation after the sandbox denied a
generated example depfile; the rerun passed. Game files were not modified or launched.

Next: review Movement presence changes and historical policy without accepting unreviewed
actor construction/removal, then continue the remaining gameplay classes. Task 2.2 stays
open; physics/navigation/bounds and runtime/manual validation are still pending.

## Native initialization and missing-field upgrades — 2026-10-26 (step 3d)

`check-gameplay-character-movement-transitions.py` pins module hashes, factory/binding
dispatch and the three missing-field defaults. `ReadNewObject` (SharedBase+0xa714c)
invokes the registered factory before the object's Read slot. Movement's factory
(Game+0x8f3340) constructs the object and invokes slot0x98, which resolves to
`bCObjectBase::BindPOType`. That calls concrete slot0xa0, Movement's
`PostInitializeProperties` (+0x8db220). The exact authored defaults are:

| Omitted field | Native store | Float value | Little-endian bytes |
| --- | --- | --- | --- |
| LevitationModifier | Game+0x8db28e, field+0x68 | 0.75 | 0000403f |
| FallXZDecceleration | Game+0x8db30f, field+0x94 | -2000 | 0000fac4 |
| FallXZDeccelerationWarmUpTime | Game+0x8db319, field+0x98 | 0.2 (f32) | cdcc4c3e |

These are native initialization bits, not marginal numeric edit ranges. The wire reader
does not migrate properties itself; the base property loader is distinct. The old
AniVelocityInertia name remains unregistered with no established alias; the inherited
deprecated-property handler returns false. No migration drops or relabels that field.

The entire `CreateDependantPSets` routine (+0x8e9cc0..+0x8e9d58) is byte-pinned. Despite
its name, it only obtains the owner and resolves/caches three existing property sets
through virtual GetPropertySet: RigidBody/type13, CollisionShape/type14, NPC/type30.
It does not construct the missing peers. The earlier local unchecked actor consumers,
fixed-floor body use and collider material/group mutations still prevent treating a
Movement set as neutral metadata.

`character_movement_transition_survey GAME NATIVE_JSON` reconstructs, reparses and re-reads
all 3092 mounted documents without writing them. It compares every raw common property
against the 22 complete profiles, then separately requires exact native defaults for
missing properties. Results: 2565 current profiles match uniquely; 105 historical sets
with AniVelocityInertia=5 also project uniquely but retain that unmapped property; of 15
WithoutFallDampingAndLevitation sets, 14 match and one does not; all ten
WithoutLevitationModifier sets match. The outlier is
`data/common/projects/Testlevel_Plane/Testlevel_Plane_Philipp_01.lrent#1`; it does not
justify extending the catalogue. Projection alone is not an authoring operation.

Among 50378 ordinary non-root owners without Movement, four contain NPC. One has all
thirteen surveyed actor peers:
`data/common/templates/NPC/Test/Armor_Alchemist/Inq_Novize_V01(2).tple#1`.
The other three are the old Monstertest layer owner, Inferno and Tideworm templates.
The all-peer template is a **construction-review candidate**, not an approved addition
or a successful actor cycle; co-occurrence does not establish lifecycle sufficiency.
Movement add/remove stays refused. Presence review/construction and runtime tests remain
open rather than being closed from replacement/upgrade evidence.

The public planner now accepts only the two missing-only historical lists as upgrade
recipients. A current/fresh approved donor must preserve **every existing property**,
including all three speed maxima, and the entire retained wrapper/header. Only absent
fields may be introduced, with the exact native defaults above; the complete result
must match the same 22-profile catalogue. This is distinct from a speed replacement:
an upgrade may not tune another existing field simultaneously. Historical lists still
cannot donate, AniVelocityInertia migrations refuse, and no new numeric domain exists.
All original actor peers and mounted final-save guards remain mandatory, including exact
planned frames/string meanings, owner/ancestor envelopes and resolved creator chains.

Evidence is in `build/tests/gameplay-character-movement-development/`:
`transitions-native.json`, `transitions-survey.json`, `upgrade-check.json` and
`upgrade-workspace-tests.log`. Actual public plans attempt every historical owner: **24
template upgrades pass**, 105 AniVelocityInertia inputs refuse (36 layer / 69 template),
and the one unmatched missing-only layer refuses without changing its existing fields.
Current operations remain 2565 exact no-ops and 255 changed replacements (241 layer /
14 template); all removals and historical donors still refuse. A real template upgrade
passes staged guarded save/readback/restore to absence, as do both current replacement
formats. There is no eligible stock layer upgrade: both missing-only layouts instead
have layer **fixture** save/restore coverage, separately from the stock template result.
For every successful upgrade, removing only the newly supplied fields and unused appended
strings recovers the entire original document exactly.

Two added library/integration tests cover exact defaults, retained old fields/wrappers,
malformed defaults and AniVelocityInertia refusals, simultaneous tuning refusal, and both
missing-only layouts through layer/template saves and restores. The workspace passes 441
tests with one existing ignored test. The separate projection test passes; release examples
build and Clippy retains only the existing 29 library warnings. Native transition and
survey reports reproduce byte-identically; prior native wire/consumer/tuning/animation
reports match their step3c policy baselines exactly. An initial corpus run used the old
executable and blocked Windows replacement during linking; after rebuilding, the new run
also exposed an overstrict harness expectation of a successful stock upgrade in both
formats. The corrected check requires a staged save for every format/operation that
actually succeeded in the complete census, without manufacturing a layer candidate.
The final census, including all three staged saves/restores, repeats byte-identically.
Neither incomplete run is counted as a pass. No game data installation or runtime
success is claimed. Task 2.2 stays open, including Movement presence/construction review,
unmapped historical policy and the remaining combat/skills/party/routine/system groups.

## Native skip of AniVelocityInertia and inertia upgrades — 2026-10-26 (step 3e)

`check-gameplay-character-movement-transitions.py` now also pins the unregistered-name path.
`bCObjectBase::ReadData` (SharedBase+0x7bc80) first tries the next registered name; after a
miss it resolves by name through `bCAccessorProperty::ResolveProperty` (+0x7bfab). A null
result (+0x7bfeb -> +0x7c078) logs "Invalid property" and calls
`bCPropertyTypeBase::PropertyReadSkip` (+0x7c0d8 -> +0xa8000). Later properties keep
resolving by name, so the skip shifts no other field. PropertyReadSkip reads the u16
version and u32 size (+0xa801d/+0xa8039), calls the class slot 0xa8 when it differs from
the base address (+0xa8058) — Movement's slot is the Game.dll import thunk to the base
handler, which returns false — and then reads exactly `size` payload bytes into a
temporary buffer and frees it (+0xa80cc, +0xa813d -> +0xa8072).

Therefore a LegacyAnimationInertia set loads as: PostInitializeProperties defaults
(step 3d), then its 56 registered fields; AniVelocityInertia is discarded. That state
equals the current 58-field list with the same values plus the three native defaults.
The upgrade may now drop **only** AniVelocityInertia; its value is not transferred or
aliased, every other registered field and wrapper stays exact, the result must be one of
the 22 profiles, and all owner/peer/final-save guards are unchanged. Dropping any
registered field still refuses. `document-restore` backups keep the original bytes.

Census `inertia-upgrade-check.json` (67 s; repeat identical, see `-repeat`): 3092 exact
inputs; 2565 no-ops and 255 changed replacements unchanged; legacy upgrades 128 (35 layer /
93 template) instead of 24: 104 of 105 inertia sets now pass. One inertia layer refuses on
its missing creator template (the same creator guard as the 42 replacement refusals), the
unmatched `Testlevel_Plane_Philipp_01.lrent#1` still refuses, every removal refuses. The
census restores each upgrade by removing added fields and reinserting the dropped field at
its position, recovering the original document exactly. A stock layer upgrade
(`Testlevel_Stefan.lrent#1`) now also passes staged guarded save/readback/restore, next to
the template upgrade. Tests: the library upgrade test covers all three historical lists
and a dropped registered field; the integration test saves/restores the inertia variant in
both formats. No game installation or runtime test. Next: Movement presence/construction
review, then the remaining combat/skills/party/routine/system groups; 2.2 stays open.

## Presence policy: add/remove refused — 2026-10-26 (step 3f)

User decision 2026-10-26: Movement add/remove is **refused by policy**, mirroring the NPC rule
that metadata edits never assemble or dismantle an actor. Reasons, all already pinned by the
native checkers: `CreateDependantPSets` (+0x8e9cc0) only caches existing RigidBody/
CollisionShape/NPC peers and constructs none (step 3d); thirteen combat sites, the
CharacterSensor inertia read, free-navigation StepHeight, navigation goto and NPC-control
paths use the type21 lookup without a local null test (consumer review); OnUpdatedWorldMatrix
and CreateDependantShapes mutate body/collider state. New actors come from the existing
whole-entity/template copy APIs, not from adding this set. The construction candidate
`Inq_Novize_V01(2).tple#1` is therefore not pursued; no runtime test is planned for it.

`SavePolicy::new` now reports the decision instead of "not reviewed": "adding movement is
refused; copy a whole actor entity/template instead" and "removing movement is refused;
native actor consumers require it". The final-save guard keeps refusing a removed set.
`gameplay_character_movement_check` additionally attempts an addition from an approved
current donor on every owner with NPC but without Movement and asserts refusal.

Census `presence-check.json` (74 s, repeat `presence-check-repeat.json`): 3092 inputs;
operations unchanged from step 3e (2565 no-ops, 255 changed replacements, 128 legacy
upgrades, four staged save/restores); all 2695 removals and all four additions (one layer,
three templates, including the candidate) refuse with the policy messages; other refusals
are identical. The integration test now requires the addition refusal for an all-peer
fixture owner. Workspace 441 tests pass (one existing ignored); Clippy (lib/bin, as before)
keeps the 29 library + 3 CLI warnings, the example has none. `--all-targets` Clippy fails
on the pre-existing `approx_constant` deny in `tests/curved_ground.rs:44`, unrelated.
CharacterMovement edits in 2.2 are thus constrained replacements and missing-field
upgrades only; actor add/remove cycles are out of scope for this class. No game change.
Next: remaining combat/skills/party/routine/system groups.
