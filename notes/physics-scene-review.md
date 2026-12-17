# PhysicsScene review — Rev.2045

Checkpoint 2026-11-06: steps 1–3 complete for the user-accepted R1–R7 vertical-gravity-only
offline profile. Value rules, planners/final-save guards, atomic refusals and repeated mounted
operation/save/restore evidence pass. Broader physics presence/construction remains open.

## Explicit and synthesized scene initialization — 2026-12-01

`gCWorld::Activate` enables the startup sectors before `CreateWorldMCP`
looks for the scene. The dynamic-layer context reader invokes
`OnPostRead` on the sets already in each entity at Engine `0x69b63b`.
For `PhysicsScene` this callback reads the physics configuration and
applies collision groups and simulation parameters when the active scene
passes its enablement check.

If the set is absent, `CreateWorldMCP` constructs a scene, binds its
property type and attaches it. The final `UpdateAll(false)` invokes
`OnUpdateInternals`. PhysicsScene inherits the empty implementation of
that callback. The native factory produces the ten stock values and
initializes 21 collision rows and 20 notification rows.

`tools/check-physics-scene-consumers.py --presence-schema <schema.json>`
pins both dispatch sites and runs the native factory and entity methods
in a private process. The fixture records one post-read call for a scene
present during reading and zero for one attached afterwards. The fixture
intercepts the callback before it accesses the active scene or reads a
configuration file. Repeated dispatch reports match byte for byte.

Two owner censuses match the baseline on 3,092 exact documents.
`Testlevel_Physics` is the only one of five reviewed worlds without an
authored scene. The live comparison below checks the effect on active state.

## Active configuration after stock world load — 2026-12-01

Read `G3_Startup` before each fresh world load through `physics-scene`
in bridge 0.9.57. Read 441 ordered shape-group pairs, 400 ordered actor-pair
notification flags, active gravity, engine and PhysX timing, and ten SDK
parameters. The probe checks the world name, native build and getter tables
and holds the physics scene lock while reading. It identifies the scene set
on `World_MCP` by its class table.

All three startup captures agree. Both `Testlevel_Physics` captures identify
the Game.dll scene set synthesized by `CreateWorldMCP`. Both match startup.
`Testlevel_Plane` contains the authored Engine.dll set. Its measured gravity
is also -9.81 m/s², with the same 60 Hz step and maximum of six iterations.
Its SDK sleep parameters change from 2.25 to 0.0225 (linear) and from 1.96
to 0.0196 (angular). The eight other measured parameters agree.

The authored scene changes 214 shape-group pairs and 140 actor-pair
notification flags from startup. All 400 named shape pairs and 361 named
actor-pair flags match the checked `Physics.ini` values. Native scene-set
getters verify the file section order against the group indices. Named
`full` pairs report flag 14. `disabled` and `coll_no_notify` both report flag
0 in this readback. The other 39 changed flags involve group index 0.

The two worlds demonstrate a difference in initialization despite equal
serialized defaults. These are stock-world comparisons. Keep PhysicsScene
presence edits refused. A future operation that changes initialization needs
its own world policy and same-world save and runtime verification.

`tools/check-physics-scene-live.py` matches both comparison reports. Evidence,
including the logs and dumps for the repeated SharedBase shutdown fault, is in
`build/tests/physics-scene-development/presence-20261201`. The first automated
`Testlevel_Physics` wait expected a hero. The command captured the scene
before that wait timed out. The repeat waits for the world and succeeds.

## Wire and schema

`tools/check-physics-scene.py` pins the installed Engine SHA256, 33 native sites and seven
vtable slots. Type 63 (`GetPropertySetType` +0x65fd90), class version 211 (+0x65fda0).
`OnWrite` +0x65fc30 writes only u16 211. `OnRead` +0x65fc50 consumes obsolete temporary
arrays for versions <=51, member arrays for 52..210 and no arrays for >=211. Those historical
branches do not establish an accepted historical project layout; strict inspection accepts
only the observed v211 two-byte payload. Inherited save relevance is 0; project class data
and active PhysX state are distinct.

Ten registered fields, in order (accessor offsets relative to the property set):

| Field | Type | Offset | Native/stock initial value |
|---|---|---|---|
| IsPhysicsEnabled | bool | 0x20 | true |
| GravityVector | bCVector | 0x24 | (0, -981, 0), cm/s² |
| DefaultSkinWidth | float | 0x30 | 0.001 |
| DefaultSleepLinVeloSquared | float | 0x34 | 0.0225 |
| DefaultSleepAngVeloSquared | float | 0x38 | 0.0196 |
| BounceTreshold | float | 0x3c | -2 |
| DynFrictionScaling | float | 0x40 | 1 |
| StatFrictionScaling | float | 0x44 | 1 |
| MaximumAngularVelocity | float | 0x48 | 7 |
| SimulationFPS | float | 0x4c | 60 |

`PostInitializeProperties` +0x660ef0 pins their default bits. Preserve the native spelling
BounceTreshold and its negative value; schema validation is not a positive-value policy.
`property_sets::physics_scene::check_physics_scene_schema` checks all object/list/property
headers, exact names/types/order, canonical bool and finite typed floats/vector. It returns
authored values without modifying data. Unknown versions, missing/extra/reordered fields,
bad indices/types/encodings and nonfinite values refuse without rewriting original bytes.

Two tests cover exact round trip (including signed zero), disabled donor profile/type ID and
24 malformed variants. The mounted survey accepts all four layer sets, no template sets,
40 exact typed no-ops and 3092 byte-identical document round trips. All four authored tuples
equal the native defaults. Repeated native/survey reports match byte-for-byte.

## Consumers, world owner and configuration

`tools/check-physics-scene-consumers.py` pins four installed module hashes, 26 Engine sites,
seven cross-module sites, eight Engine lifecycle slots and four Game World_MCP scene slots.
The type63 scan agrees at gaps 128/256. Its only actual candidate is Game +0x998432 in
`gCWorld::CreateWorldMCP`: checks the existing result, constructs the default scene at
+0x998476 and attaches it at +0x9984bb when missing. World_MCP is discovered by name
(+0x998017), then cached in the world at +0x48 (+0x99803f).

The Script +0x22f8e6 candidate is **not** type63: EDI=1 at +0x22f8cc, then
`lea edx,[rdi+3fh]` requests Party type64. Keep this false candidate and its proof visible.
PhysicsScene_PS IAT calls occur only in Game: 15 imports/15 sites under three nearest-export
labels, including 13 forwarding tail jumps; those labels can belong to unrelated exported
methods preceding unexported wrappers. Do not describe them as 15 gameplay consumers.

`OnPostRead` +0x65f750 first gates on singleton scene +0x18. When enabled, it extends short
notification/collision matrices to 20/21 groups, loads the physics configuration via
`eCConfigFile::ReadFile` (+0x65fa23), creates a default INI if loading fails (+0x65fa2f),
or parses collision configuration (+0x65fa43). ReadConfigFromINI includes fatal-error paths
for inconsistent group-pair entries; this work neither edits nor claims to validate that INI.
The loaded matrices are applied to the singleton scene; authored IsPhysicsEnabled, FPS,
sleep thresholds, friction scales, maximum angular velocity and gravity are then applied.
Gravity uses scale 0.01 (+0x9f156c), converting the authored cm vector to NxScene units.
DefaultSkinWidth and BounceTreshold are registered/preserved but are not directly applied
in this reviewed OnPostRead sequence; this is not proof that they are unused everywhere.

The gravity notification +0x65f670 has incoming-flag, state-bit and attached-owner gates,
compares the exact GravityVector name and applies the scaled vector to the active NxScene.
Other notifications here delegate to the base; this is not proof that changing other
fields takes effect immediately. `SetSimulationFPS` +0x5e7590 checks an existing NxScene
and a positive value, calculates the step and timer-dependent iteration count. That guard
does not establish an editor-safe FPS range. `OnProcess` is a no-op; save methods,
IsReferencedByTemplate and listener/physics relevance come from eCEntityPropertySet.

The mounted owner report checks all 3092 documents and the project registry (zero gaps).
Five World_MCP owners each bind to exactly one selected SysDyn sector of their respective
world, with startup and save flags true; all have no creator, no children and enabled/saved
owner flags. Four contain PhysicsScene. Testlevel_Physics has no authored scene, consistent
with the native missing-set construction path, but this session did not run that world.
Each world has exactly one registered World_MCP. Reports reproduce exactly, and registry
baselines are verified against the VFS at the end.

Existing `registry::persistence::ENVIRONMENT_SETS` already permits explicit scene copying
when creating a fresh world from a reviewed World_MCP donor. That whole-world construction
path preserves donor scene bytes; it is separate from general property-set donor operations.
This review changes neither its behavior nor its validation/compatibility guarantees.

Scan limits: bounded constant/LEA lookup and IAT census, not complete register dataflow,
control-flow, implicit name discovery, runtime initialization order or save migration.
No game writes, launch or runtime result; no general actor/physics construction claim.

## Accepted step 3 policy — 2026-11-06

The user accepted vertical initial gravity only. These are explicit
editor limits, not native safety bounds inferred from four identical stock tuples.

- R1: replace exactly one existing scene in an LRENT World_MCP; no template, add/remove,
  mixed-set or unrelated-owner operations. Missing-set construction remains native behavior.
- R2: keep GravityVector X/Z exact at zero; only Y may change, finite in -981..0 cm/s²,
  with both old and new values inside that interval. Preserve all other vector bits.
- R3: retain the other nine fields at their exact stock/native-default encodings, and all
  raw data, property/wrapper metadata, peer frames and string meanings byte-for-byte.
- R4: require a unique World_MCP with one selected SysDyn world binding and the reviewed
  owner/peer envelope. Freeze creator/hierarchy/poses/bounds/save flags and timestamps.
- R5: require a mounted snapshot and recheck source, owner/ancestor, peers, registry/world
  selection, duplicates and VFS binding before any final backup/write, including composed
  installed and standalone saves. Do not silently propagate changes to other worlds.
- R6: malformed inputs and late merged/dependency/owner edits refuse atomically; unchanged
  checked dependencies and appended unused strings may compose where bindings stay exact.
- R7: only enable after value/refusal fixtures, late atomic failures, four-owner repeated
  operations and real staged save/readback/restore; runtime/old saves remain a separate test.

Task 2.3c closes for this accepted offline profile. General physics add/remove/construction
remains open as 2.3d; runtime initialization and old-save compatibility remain unverified.

## Implemented profile and checks

`check_physics_scene_values` freezes exact defaults/metadata and horizontal bits. The planner
requires one existing layer replacement and a mounted snapshot. It checks two independently
pinned stock peer signatures, full set frames and string bindings. The owner is the reviewed
two-entity system layer: direct World_MCP child, current geometry/entity headers, null creator,
enabled/saved flags, zero ID extra and identity pose with consistent finite boxes/spheres.
Owner/ancestor/context/hierarchy envelopes remain exact; they are never repaired.

The existing Clock registry snapshot supplies the same class-neutral World_MCP/SysDyn
binding checks: unique world owner/selected system sector, source spelling and registration
guards, fresh VFS/mount inputs and final composed registry assessment before backup/write.
PhysicsScene has its own value/peer/frame policy; later Clock peer-profile changes do not
implicitly widen the accepted scene signatures. Test-only Clock fixtures are shared without
changing the Clock edit policy or its production behavior.

Value census: four no-ops, twelve allowed probes, 76 forbidden probes, exact repeat on 3092
documents. Five save tests plus four schema/value tests cover four initial and six positive
composed restores, 68 atomic owner/frame/string refusals and 27 registry/VFS refusals.
The full mounted operation census accepts all four stock owners, four plan no-ops and twelve
gravity probes with exact byte restoration; 98 forbidden operations refuse, including the
missing-scene add and template probes. All four real staged outputs restore on each run;
3092 mounted inputs are unchanged. Repeated and final-source reports match exactly (407 bytes,
SHA256 585d2ffbc4126758d562b8bd06d25a2d51cbb6ca22c1ae6c91b24506095ce5d1).
410 relevant tests pass (one existing ignored), Clippy retains 29 library warnings and no
new example warnings. `tools/check-physics-scene-evidence.py` verifies step3/verification.json.

## Reproduce

From repo root, evidence under `build/tests/physics-scene-development/`:

```powershell
python -I tools/check-physics-scene.py --game .. --out build/tests/physics-scene-development/step1/native.json
python -I tools/check-physics-scene-consumers.py --game .. --out build/tests/physics-scene-development/step2/native.json
.\rust\target\debug\examples\gameplay_set_survey.exe .. eCPhysicsScene_PS > build/tests/physics-scene-development/step1/survey.json
.\rust\target\debug\examples\physics_scene_owner_survey.exe .. > build/tests/physics-scene-development/step2/owners.json
```

Build both examples from `rust/` first. Relevant lib/property_sets/document/registry suites:
Historical steps 1–2: 401 passed, one existing ignored. Current profile/repeats/counts:
step3/verification.json; the original root verification.json describes the read-only checkpoint.
