# Property-set bounds review — Rev.2045

## Editor bounds completion — 2026-12-01

The editor applies these rules to property-set geometry edits.

| Input | Result |
|---|---|
| Every required contribution is known | Recalculate the local and world boxes. Narrow each stored hierarchy union whose previous extent matches its computed union. |
| A stored owner, ancestor, root or context extent differs from its union | Include the stored box in the resulting union. Report retention when it enlarges the result or coverage when the new union encloses it. |
| The edit removes the only bounds source | Use the native one-centimetre half-extent only for the reviewed unnamed, top-level mesh leaf with a remaining illumination set, a consistent layer and a complete isolation check. Refuse other empty and origin-only results. |
| A contribution needs unverified resource or owner state | Keep inspection approximate. Refuse geometry edits that require the unresolved contribution. |

The closure run checks the native catalogue, 466 tests with eight ignored,
and two matching reports on 3,092 byte-exact documents. The audit covers
412 layers and 50,406 non-root entities. It reproduces 171 stored tree boxes
that enclose more than the computed union and two that do not enclose it.
See `build/tests/property-set-bounds-development/closure-20261201` and the
aggregate provenance and covered-extent reports in `step3`.

Later runtime research includes live Animation pose production, resource
refresh and BodyPart membership, Particle master lifetime after the last
registration, and cache transitions for ordinary SpeedTree resources.
Exact narrowing of the 173 unexplained boxes requires a separate source of
the retained contributions. These investigations can extend the editor when
they establish a new supported operation.

## Animation and BodyPart boundary snapshots — 2026-12-01

`bounds::animation::preview_animation_boundary` replays the callback from
the supplied fields after any resource refresh. An absent actor, point
pose or a sentinel at any matching endpoint selects the Animation fallback.
A usable pose selects the expanded box when runtime flag `0x04` is set
or the static-pose count is nonzero. The ordinary branch merges the
Animation pose and fallback. It then merges each BodyPart pose and fallback
in attachment order. Equal endpoints keep the earlier bits, including
the sign of zero. The native empty fallback passes through unchanged.
Malformed contributing boxes and arithmetic overflow produce an error.

`animation_boundary_survey.exe --pose-snapshots` emits explicit fixtures.
Run `tools/check-animation-boundaries.py --pose-snapshots <fixtures.json>`
with the authored survey. The checker calls the verified Engine callback
with the refresh flag false on private records and invokes BodyPart's
inherited virtual target separately. Thirteen callback results match the
Rust bits, and the overflow case produces infinities that Rust refuses.
The standalone BodyPart virtual target yields the native invalid box.
Both native reports match byte for byte. Both surveys match the previous
report on 3,092 byte-exact documents. All 211 property-set tests pass. See
`build/tests/property-set-bounds-development/step1/animation-pose-callback`.

Runtime resource refresh, pose production and live attachment membership
remain open. Authored layer and template inspection still uses approximate
resource diagnostics for Animation.

## SpeedTree cached bounds and resource name changes — 2026-11-30 to 2026-12-01

`eCSpeedTree_PS::GetBoundary` resolves the assigned path only when the
resource pointer at `+0x38` is absent. `SetResourceFilePath` changes the
path and sends the usual notification. The path notification retains the
bound resource. Cache-out decrements the resource reference count at
`+0x24` until zero and retains both the pointer and the resource state.
The resource contributes its `+0x58` box whenever its state is nonzero.
A bound resource in state zero gives the invalid box without a retry.

`eCSpeedTreeBBMesh_PS::SetMeshFileName` stores the new name and attempts
resource lookup immediately. It replaces the resource pointer at `+0x30`
only after successful mesh dispatch with nonzero state. A lookup miss,
failed dispatch or state zero retains the previous pointer. The billboard
callback starts with an invalid box and merges the previous mesh box at
`+0x70` when the retained resource has nonzero state. Its boundary callback
does not perform a lookup itself.

`bounds::tree::preview_cached_boundary` accepts the explicit bound resource
and its state for either class. `preview_billboard_mesh_change` selects the
resource using the explicit setter result. Both retain signed zero, treat
absent resources, state zero and the native empty sentinel as no contribution,
and refuse other malformed selected boxes. Normal authored diagnostics still
use mounted headers with approximate status because the authored name alone
does not identify the bound resource.

`tools/check-runtime-boundaries.py --tree-survey` checks both callback flags,
states zero through three, a synthetic negative nonzero state, name changes,
binding removal and ordinary tree cache-out. It calls the native setters in
an isolated host and supplies private resource snapshots. The lookup-miss
test uses the host's uninitialized application state. The replacement branch
for a resolved billboard is checked in native code and in Rust. The mounted billboard owner is record 1 in
`SysDyn_{C3960F11-2A7F-42BA-B9F6-5D8BFA392E82}.lrent` and names
`SpeedTreeBillboardMesh_World._xmsh`. Each native report matches 124
snapshots, including 41 mounted tree headers. Two surveys match the
3,092-document baseline byte for byte. All 14 targeted Rust tests pass.
See `tree-cache-native.json` in
`build/tests/property-set-bounds-development/step1/runtime-callbacks`.

The bridge 0.9.55 command `tree-billboard-bounds` verified six states on a
detached fixture in Testlevel_Plane. An absent mesh produced a resource
object in state zero. The first attempt assumed a null lookup result and
stopped in the probe. The updated guard recognizes both native miss forms.
With a fresh fixture the absent mesh leaves the box invalid. With the
crate bound it stores the missing filename and retains the crate resource
and box. Assigning the stock billboard again restores its original box.
Both stock resources reported state one. All twelve callback boxes match
the two mounted mesh headers or the native invalid box bit for bit.

Both detached test runs restored the installed bridge, Test Start and audio settings.
The known SharedBase shutdown fault repeated and both dumps were saved.
See `tree-billboard-verification.json`, `tree-billboard-20261130-121946`
and `tree-billboard-20261130-122140` under the same evidence directory.

The bridge 0.9.56 probe prepares a temporary parent and a dynamic child
in a private context. The child carries one billboard set. It captures
the callback, child local and world boxes, and parent world boxes after
each name change and after each explicit `UpdateBoundary`. The setter's
reviewed path ends after the mesh binding. `UpdateBoundary` calls the
owner callback and then the parent-boundary path. A changed child world
node has already published its new tree box when the parent callback
compares corresponding faces. The crate lies inside the old parent tree
and shares none of its faces, so the parent retains the stock extent.
Restoring the stock mesh shares parent faces and requests a rebuild.

Two isolated passes call the native world-node and tree setters and
`UpdateParentBoundaries` on private node records with explicit resource
boxes and both test poses. The reports match bit for bit. The revised
checker verifies 98 boxes and rejects premature parent narrowing in both
poses. The fixtures cover the parent callback after a child update. See
`tree-billboard-parent-native.json` in the same evidence directory.

The isolated owner check calls the native name setter, billboard
boundary callback and full `eCEntity::UpdateBoundary` in both poses. It
supplies the two successful bindings from mounted headers and uses disabled,
unregistered node records. The native prefetch path leaves their missing
handles unchanged. It confirms that the name change alters the billboard
callback immediately, while the stored child boxes wait for an explicit
refresh. The parent retains its larger box on both crate refreshes and
rebuilds when the stock model returns. The 14 stages and 98 box comparisons
repeat bit for bit. See `tree-billboard-owner-isolated.json` in the same
evidence directory.

Two quiet launches on 2026-12-01 exercise the full attached sequence in
Testlevel_Plane. Each run compares 98 boxes across both poses and seven
stages per pose. Missing mesh lookup retains the crate binding. The child
local and world boxes change on explicit `UpdateBoundary`. The parent node
box holds through every stage. The parent tree retains the stock extent
through the crate changes and rebuilds after stock restoration. The detached
and attached captures and their verification report match between launches.
The fresh survey matches the previous report on 3,092 byte-exact documents.

Both runs reject the command at startup and reject an invalid argument in
the test world. Both exit requests reproduce the previously recorded
31-frame SharedBase stack at `0x7caa9`. Windows event 1000 confirms the fault
after the captures. The game exits and the runner verifies restoration of
the bridge, Test Start and audio settings by hash. See the verification
reports, exit records and dumps in `tree-billboard-owner-20261201-104011`
and `tree-billboard-owner-20261201-104114` under the same evidence directory.

## LightStreaks initial bounds during template cloning — 2026-11-30

`PatchEntity` selects the inherited referenced-set branch for LightStreaks.
It clones the property set before attaching it and refreshes the owner's
boundary after transfer. `eCEntityPropertySet::Clone` delegates to the
accessor clone, which calls the LightStreaks factory and then uses full
`CopyFrom`. The factory binds the native type. `PostInitializeProperties`
sets `MaxLenght` to 200 cm, and the destination box starts invalid.

The native descriptor copier stores the new `Mesh` string and sends its
notification with flag false while the destination length is still 200 cm.
A successful rebuild widens the resource box by that length. The next
descriptor stores the donor's `MaxLenght`. Its notification releases render
buffers and preserves the rebuilt box. The inherited full-copy callback
leaves the donor's serialized cache out of the transfer.

`tools/check-special-boundaries.py --light-streaks-clone` runs two private
factory and full-copy cases with donor lengths of 1,800 and 37 cm. It
observes all eight descriptor notifications in each case, forwards the
non-Mesh callbacks and suppresses the Mesh body in the private process.
SharedBase arithmetic from the observed length reproduces the initial
callback boxes bit for bit on both previously captured window instances.
The earlier live runs provide evidence for the successful resource branch.
Other resource outcomes and rebuilt polygon payloads remain separate
dependencies of general inspection. See `clone-order-native.json` in
`build/tests/property-set-bounds-development/step1/light-streaks-refresh`.

## LightStreaks closing vertex and attached owner — 2026-11-30

The polygon generator saves the address of the first vertex before it
appends a closing vertex. The native array helper can relocate the vertex
array if the new count exceeds capacity. The generator then copies the
closing vertex from the earlier address. A private check preserves every
point across 128 appends and observes five relocations.

Two bridge 0.9.53 launches measure 22 closing appends at capacity. Both
closing-vertex mismatches occur in that group. Each model's record data
and vertices before the closing vertex have a single checksum across all
its rebuilds. This identifies the stale read responsible for the observed
tail differences.

Two temporary windows with different rotations provide eight attached
snapshots. Changing `MaxLenght` retains all four boxes. Replacing `Mesh`
immediately publishes the callback and local node box, then the
transformed world node and tree boxes. The explicit refresh reproduces
those bits. The native setter dispatches the owner update and calls the
parent boundary path when a parent is present.

The initial spawned windows expose length 1,800 cm and a cache that
matches the mounted mesh box widened by 200 cm. The original serialized
template cache has different bits. Native property initialization uses
200 cm and the class registers `Mesh` before `MaxLenght`. The clone order
check above explains the captured result.

The reports on 3,092 documents match the baseline and four targeted
Rust tests pass. See `verification-owner.json` and the two
`owner-rebuild-*` captures from bridge 0.9.53 in
`build/tests/property-set-bounds-development/step1/light-streaks-refresh`.

## LightStreaks live mesh rebuilding — 2026-11-30

Bridge 0.9.50 uses a detached property set in Testlevel_Plane. It resolves
each stock model as a type 2 resource before calling the native Mesh setter.
The setter brings both resources from state 1 to state 3 on first use.
Subsequent window rebuilds start in state 3. The size and cache-state checks
cover the Rev.2045 object layout and resource dispatch.

Two launches match ten cached boxes. All eight mesh rebuilds copy the model
boundary and widen it by the assigned MaxLenght. Setting MaxLenght alone
retains the cached box and the serialized payload checksum in both launches.
The window's live rebuild outputs 16 polygons with 300 vertices, while
the serialized template has 284 polygons with 1,871 vertices. The crate
outputs 63 polygons with 415 vertices.

The six window rebuilds produce three sets of per-polygon vertex values
after sorting away vertex and polygon order. Four window rebuilds exceed
the resource box by more than 0.01 cm. The largest captured coordinate is
approximately 1.27e38 cm. Both crate rebuilds exceed their resource box
by the same comparison. The cached bounds still match the mesh arithmetic
bit for bit. The follow-up above locates the vertex variation and
verifies the attached-owner refresh. Treat the generated polygon payload
as unresolved for structural edits.

Both mounted reports match the 3,092-document baseline and four targeted
Rust tests pass. The report and raw game captures are in
`build/tests/property-set-bounds-development/step1/light-streaks-refresh`,
under `verification-live.json` and the `mesh-rebuild-*` directories.

## LightStreaks stored polygons and property notifications — 2026-11-30

`OnNotifyPropertyValueChangedExitEx` at `0x5c1ac0` uses a byte-exact name
comparison. The exact `Mesh` name selects rebuilding when the flag is
false. `MaterialResource` selects a material lookup with either flag.
The remaining branch releases the render buffers. The length setter
stores `MaxLenght` before it calls the notification. It leaves the cached
box and polygon data in place. Cache-out releases the buffers as well.

The mesh rebuild clears the previous polygons, resolves a type 2 resource
and checks its final cache state. For a resolved resource in state zero,
it returns before copying a box. The successful path copies the resource
box at `+0x70`, calls polygon generation and widens the cached box at
`+0x78` by the current `MaxLenght`. The read-only property preview
requires the caller to supply the resolved mesh outcome for this branch.
The detached runtime fixture above measures the engine resource lookup
and polygon generation.

The mounted `Obj_Streak_Window_Curch_01.tple` supplies 284 polygons and
1,871 vertices. A bit-exact match to its stored box comes from widening
the serialized vertex union by 1,800 cm. Widening the current mounted
mesh box gives a different result. Both are separate observations.
The match alone does not establish how the template was authored.

The isolated Engine reader and writer round-trip all 30,718 bytes of
the template's class payload. Nine events verify the cached box with both
callback flags and read back the same payload. The material probe uses
the uninitialized application's null lookup and observes the buffer state.
SharedBase confirms the serialized vertex union, its widening and the
mesh-box widening at both 1,800 cm and 37 cm. See
`build/tests/property-set-bounds-development/step1/light-streaks-refresh`.

## Vegetation grid reinsertion and aggregate refresh — 2026-11-30

`SetNodeDimension` at `0x704680` skips an equal dimension. For a changed
dimension it reinserts entries from the old slots in order. `InsertEntry`
at `0x7036c0` computes the target cell from X and Z by multiplying by the
reciprocal of the new dimension and truncating toward zero. `AddEntry`
uses the entry's mesh ID high word to select the mesh. It transforms the
resource box by the entry rotation, X/Z and Y scales, and position before
merging it into the new node box at `+0x44`. The grid aggregate at `+0x38`
retains the value read or calculated during `OnRead`. The property-set
reader calls `SetNodeDimension` and returns after applying the view fields.

`Grid::UpdateBounds(false)` separately merges the current node boxes.
`UpdateBounds(true)` recalculates each node from its entries before that
merge. Both use a cube of radius 1 cm about the origin when the aggregate
is invalid. The load-time preview exposes the reader's retained box and
whether it will repartition the nodes. The explicit refresh preview takes
node boxes from one state in slot order. Generic bounds inspection remains
approximate and leaves structural edit guards in force.

Two `--grid-reinsertion` runs match four isolated native fixtures and 16
property-set callback snapshots. Changing the dimension from 500 to 100
moves the three entries into slots 0 and 7, rebuilds both node boxes and
keeps each entry byte-exact. Both grid versions keep their different load
aggregates until the explicit refresh. An equal dimension keeps the old
nodes, and a full refresh recalculates them. The empty fixture retains the
native invalid box through the setter and gets the fallback cube on refresh.
Both mounted surveys check 3,092 byte-exact documents. All 15 Vegetation
owners use version 2 and have matching stored and authored dimensions of
1,000 cm. Their load aggregates match the stored owner boxes bit for bit.
See `build/tests/property-set-bounds-development/step1/vegetation-grid-reinsertion`.

## Vegetation version 1 grid read boundary — 2026-11-30

`eCVegetation_Grid::OnRead` (`0x702a60`) reads each record into the slot
returned by `GetOrCreateNodeAt` (`0x704390`). The node reader overwrites
the box at `+0x44`. The version 1 grid reader then invalidates its box and
merges occupied slots in ascending index order at `0x702b33`–`0x702b63`.
This order retains the sign of the first zero on equal endpoints. A later
record at the same index replaces the earlier box before the merge.

`bounds::special::preview_vegetation_grid_v1` checks the existing root
schema and consumes the full nested frame. It checks the rectangle's
slot count and rejects out-of-range indices and malformed contributing
boxes. An empty grid gives the native invalid box. General inspection
uses a finite result as an approximate contribution and identifies it as
the load-time node union. The serialized-cache reader still reports the
absent version 1 aggregate. The later `SetNodeDimension` call retains
this aggregate while it can change the occupied nodes.

`tools/check-special-boundaries.py --grid-v1` checks three private streams
against the actual Engine grid reader. The samples check the empty
sentinel, sparse and out-of-order slots, a duplicate and signed zero,
and a version 2 stored-box control. All entry arrays in these samples are
empty. Both native reports match byte for byte. The Rust fixtures check
invalid frames plus layer and template byte-exact readback. Both mounted
reports match the earlier survey on all 3,092 documents. See
`build/tests/property-set-bounds-development/step1/vegetation-grid-v1`.

## Noninstanced particle buffer preview — 2026-11-29

The read-only preview applies the time comparison, flag bit 0, the two
positive scalar tests and the two nonzero squared-length tests to each
record. It merges position minus and plus the extent at record offset
`0x60`. The vector at `0x6c` participates only in the test. Coordinate
mode 0 transforms the resulting box with the inverse owner matrix.
Mode 1 uses owner coordinates. An empty accepted set returns six
positive zeroes before any transform.

`tools/check-particle-bounds.py` calls the pinned Engine
`eCParticle_PS::CalcExtents` on privately allocated buffers. It verifies
48 records in six nonempty samples and two empty samples. The six rejected
records in each nonempty sample exercise each gate separately. The
accepted records include equal times and a flag bit other than bit 0.
All eight native captures repeat byte for byte. The Rust replay matches
the callback, accepted count and the native transformed boxes. Two
targeted Rust tests pass. The report rechecks 3,092 exact mounted
documents and the authored approximate policy for both fire templates.

Bridge 0.9.45 captures `VFX_EMT_AFire_Test01` and
`VFX_EMT_AFire_Test01b`. Both use a single noninstanced particle set.
The probe reads the buffer in a single request and checks that it remains
stable across the callback and explicit owner refresh. A separate request
resets the temporary emitter and checks the empty state.

One silent Testlevel_Plane launch captures 57 live records in six samples.
The engine accepts 55. Both coordinate modes match the Rust preview.
Each of the six active samples already has the calculated local box
before the explicit refresh. The native `DoProcessV2` has a conditional
call to `eCEntity::UpdateBoundary` at `0x5d546f` after `ProcessFrame`.
The explicit resets clear buffers with 15 and 10 active records. They
produce the origin callback while the stored local box still has its
earlier extent. The explicit refresh stores the origin and updates both
world boxes. All 32 box comparisons match across the eight captures.
The report checks 3,092 exact documents. The Anchor control also passes.

An independent silent launch on 2026-11-30 checks another 56 records,
53 accepted records, two resets and 32 boxes. All six active samples
already have the calculated local box. Both resets still need the explicit
refresh to store the origin. The mounted corpus again has 3,092 exact
documents. The Anchor control passes in both launches.

Both launches repeat the same 31-frame shutdown fault at
`SharedBase.dll+0x7caa9`. Both dumps are preserved. The installed DLLs and
settings are restored. Two other startup attempts stopped on the shared
GenomeMutex while Gothic 3 was running.

See `build/tests/property-set-bounds-development/step1/runtime-callbacks/verification-particle-offline.json`
and `verification-particle-live.json` and `verification-particle-live-repeat.json`
in the same directory. The live captures and the two startup records are in
`step1/template-owner-construction/particle-20261129-151849`,
`particle-20261130-101819`, `particle-20261129-151106` and `particle-20261129-152104`. Run
`build/run-particle-bounds.ps1` for the quiet live test and
`template_owner_bounds GAME CAPTURE_DIRECTORY --particle` for verification.

## Instanced particle master lookup — 2026-11-30

`CalcExtents` calls `eCParticleModule::GetMasterInstance` (`0x5d1290`)
when `Instanced` equals 1. The lookup uses the creator returned by the
owner's virtual `GetCreator` (`+0x170`) as the table key. A missing
creator or table entry returns null. `CalcExtents` then processes the
instance's own buffer. For a returned master, virtual slot `+0x258` is
`GetLocalNodeBoundary` on both dynamic and geometry entities. The
callback copies that box directly.

`RegisterInstance` creates an entry with a null cached master and
appends other instances of the same creator. The first lookup of such an
entry can create a temporary owner, clone and attach the particle set,
disable rendering and set `Instanced` to false on the clone. Removing the
last registered instance requests the master owner's deletion and deletes the entry.
The lookup can therefore change the live scene. Keep it out of a read-only
probe unless the master is already cached.

`tools/check-particle-bounds.py --master-lookup` runs six cases on
private test storage. They cover missing inputs,
an empty bucket, a different creator and a cached result behind a
different creator in the same bucket. The native calls preserve the
structures. Two `CalcExtents` calls with `Instanced` set and no creator
verify the fallback on one accepted record and an empty buffer. Both
reports and the eight noninstanced captures repeat byte for byte.
See `step1/runtime-callbacks/particle-master-lookup/master-lookup.json`.

Two runs of `runtime_boundary_survey` produce matching reports on
3,092 byte-exact mounted documents. They identify six instanced templates
and one layer owner in `Testlevel_AndreT.lrent`. Its creator ID resolves
to the mounted `VFX_EMT_Titan_Appear_02.tple` from the same survey.
See `step1/runtime-callbacks/survey-instanced-particle.json`.

### Shared master creation, bounds and removal in Testlevel_Plane

Bridge 0.9.48 spawns two temporary `VFX_EMT_Titan_Appear_02` instances
at different poses. The registry count goes from 0 to 1 to 2 to 1 to 0
in two independent launches. One launch catches a registered instance
with an empty master slot. The master appears before the next sample,
without a probe-created master. The other launch has a master at its
first registration sample. Both instances use the same master ID until
the last instance is removed.

The stock master starts with an empty buffer. The live captures after
simulation accept four and six records. The instance buffers stay empty.
The callback copies the live master box. An asymmetric marker box verifies
the same copy on both instances and gives different world boxes at their
different poses. The diagnostic restores the original master and instance
local boxes before the request returns. The Rust verifier replays each
world node box with the captured instance matrix. Each run matches seven
samples, 28 boxes and 3,092 byte-exact mounted documents.

After the last instance, the master entry disappears. The temporary
master owner stays linked to its parent with its particle set attached
and its kill flag set. Its pointer is absent from the scene kill queue
immediately and six seconds later in both launches. `eCEntity::Kill`
appends to the scene queue at `+0xa0`/`+0xa8`. The application hands the
same queue to `eCEntityAdmin::KillEntities` via the scene admin at `+0x78`.
The drain starts with the old count and zeros it after notifying those
entries. This explains how a nested kill can be lost during the drain.
The native kill flag prevents another `Kill` call from re-adding the owner.

The four test launches repeat the known 31-frame shutdown fault at
`SharedBase.dll+0x7caa9` and preserve their dumps. Settings and both
installed DLLs are restored. The final paired captures are in
`step1/template-owner-construction/particle-master-20261130-103950`
and `particle-master-20261130-104019`. Run `build/run-particle-master-bounds.ps1`
for the quiet test. Replay with `template_owner_bounds GAME CAPTURE_DIRECTORY --particle-master`.

## Anchor membership and explicit boundary preview — 2026-11-29

`preview_runtime_boundary` validates the reviewed Anchor frame and merges
an explicit list of Interaction world positions into the origin seed. It
rejects nonfinite input. The caller supplies all members from the same
runtime state. The authored preview still reports only the partial seed.
Four Rust tests pass. Two offline fixtures using native SharedBase
`SetBox` and point `Merge` verify the callback and exercise the report
reader across 3,092 exact documents. The nested prefab report on the
same corpus matches the earlier report byte for byte.

Bridge 0.9.44 prepares temporary `Anchor_Event` and `FP_Pace` owners in
Testlevel_Plane. The probe verifies their creator IDs, temporary flags,
common parent and property-set classes. It moves the point under the
Anchor with native `AttachChild`, records both membership directions,
and reads the local, world node and world tree boxes before and after
explicit refresh. It moves the point back to its original parent and
checks the cleared link before the final refresh.

Two silent launches verify one positive-side point with an unrotated
Anchor and one negative-side point with an Anchor rotated 37 degrees.
Each fixture runs twice per launch. Membership follows the sequence
0, 1, 1, 0, 0 through initial, attached, refreshed, detached and restored
states. The callback updates immediately on attach and detach, using the
point's world position. All three stored boxes keep their earlier bits
until `UpdateBoundary`. In both fixtures the attached point's tree box
extends outside the earlier Anchor tree, which stays at its previous
extent until the refresh. The final refresh returns all captured fields
to their initial values.

The Rust verifier matches 80 boxes across the distinct cases and launches.
All repeat captures match their first captures byte for byte. Both reports
match on 3,092 exact documents. The stone prefab control also passes with
18 comparisons in the second launch. Its root height differs by roughly
0.005 cm between launches because its placement follows the hero's height.
Both launches restore settings and DLLs. The same 31-frame SharedBase
shutdown fault repeats, and both dumps are preserved.

The test uses ordinary template name lookup. The earlier virtual-path
lookup rejected both single-owner IDs. A retry during Gothic 3 stopped
on the shared GenomeMutex before the menu.

Evidence is in `build/tests/property-set-bounds-development/step1/template-owner-construction/`.
See `verification-anchor-live.json`, `verification-anchor-live-repeat.json`,
`verification-anchor-stone-control.json`, and the `anchor-20261129-144024`
and `anchor-20261129-144115` captures. The offline reports are
`verification-anchor-offline.json` and `verification-nested-regression-anchor.json`.
The native reports are `anchor-native.json` and `anchor-membership-native.json`.
Run `build/run-anchor-bounds.ps1` for the silent launches and
`template_owner_bounds GAME CAPTURE_DIRECTORY --anchor` for the comparison.

## Constructed nested prefabs in Testlevel_Plane — 2026-11-29

Bridge 0.9.43 adds two stock fixtures to the path-based construction probe.
`Obj_Dec_Temple_Urn_01(2).tple` has five owners and includes a collider
and collision circle on the intermediate parent. `Obj_Nat_Bone_Pile_01(2).tple`
has seven owners and repeats several creator IDs. The mounted `_MultiTemplates`
directory has four one-level prefabs and ten two-level prefabs below the root.
Both fixtures reach the maximum depth found in that directory.

The verifier reads hierarchy pairs from the template, checks captured parent
links and siblings in native order, and checks each referenced creator and
authored child translation. It calculates each world node from the captured
matrix and folds the calculated child tree boxes into each parent from the
leaves to the root. The descendant union extends the node box at both the
intermediate parent and the root of each fixture. In two runs all 72 local,
world node and world tree box comparisons match bit for bit. Both reports
match across 3,092 exact document round trips.

The earlier stone report is reproduced from its original capture. In the
new launches the stone control also passes at a root height of 1,300 cm.
The original spawn used approximately 899.024 cm because it took its height
from the hero's live position. The new capture preserves the local boxes and
the X and Z endpoints. An unknown fixture and a request at the main menu
are rejected. Both launches restore settings and installed DLLs and preserve
dumps of the repeated 31-frame SharedBase shutdown fault.

See `build/tests/property-set-bounds-development/step1/template-owner-construction/verification-nested.json`
and the `testlevel-20261129-141721` and `testlevel-20261129-141829` captures.
Recheck a capture with `template_owner_bounds GAME CAPTURE_DIRECTORY --nested`.
Class-specific construction and runtime refresh states remain open.

## Constructed compound stone fixture in Testlevel_Plane — 2026-11-29

Bridge 0.9.42 passes the exact mounted path of `MT_Nature_Stone_01.tple`
to `eCTemplateEntity::Load` with mode 1. It checks the returned template
class and ID before setting the native template proxy. `Entity::Spawn`
creates a temporary dynamic root with five children in authored sibling
order. Each child reports the referenced creator ID and retains its
authored local translation bit for bit. Ordinary scripted name lookup
still rejects this prefab.

Two silent runs compare 36 boxes across the six dynamic owners. The
empty root's local box is the one-centimeter fallback at its authored
origin. Its world tree is the union of its transformed node and the five
child trees. Three children's authored mesh bounds and both SpeedTree
headers match their local boxes bit for bit. The SpeedTree previews retain
their approximate status for other runtime load states. Each world node
matches the preview with the captured matrix, and each tree matches the
native-order union. Both reports match across 3,092 byte-exact document
round trips. The direct-template report also repeats with the updated
verifier.

See `build/tests/property-set-bounds-development/step1/template-owner-construction/verification-compound.json`
and the `testlevel-20261129-140247` and `testlevel-20261129-140359` captures.
Recheck a capture with `template_owner_bounds GAME CAPTURE_DIRECTORY --compound`.
Both runs restored settings and installed DLLs and preserved dumps of the
same 31-frame SharedBase exit fault. The stone fixture covers one child level.

## Constructed direct-template owners in Testlevel_Plane — 2026-11-29

Bridge 0.9.41 reads the creator ID, attached set count, local and world
matrices, and local, world node and world tree boxes. The probe follows
native sibling order within one game-thread request. It accepts exact dynamic
owners and bounds the traversal to 16 nodes.

Two silent runs constructed six stock single-owner templates and sampled each
owner twice. The crate, decal, billboard, point light and collision circle
match the Rust authored local bounds bit for bit. For `Anchor_Event`, the
live local box matches the existing 300 cm seed in this isolated fixture.
The anchor preview retains its approximate status because the runtime
interaction list can extend the box. All six world node and world tree boxes
match the Rust previews in both runs. The reports match byte for byte and
recheck 3,092 mounted documents for byte-exact readback.

`MT_Nature_Stone_01` has five referenced children beneath its file root.
The script's normal name lookup rejected that stock prefab in these runs.
See `build/tests/property-set-bounds-development/step1/template-owner-construction/verification.json`
and the `testlevel-*` capture directories. Both completed runs restored the
settings and DLLs and preserved the repeated SharedBase shutdown fault dumps.

## Resource-backed collider adaptation in Testlevel_Plane — 2026-11-29

`SetByLocalAABB` calls the SDK's local-position setter before requesting the
sphere, box and capsule casts. When all three casts fail, it returns without
dispatching a dimension setter. The SDK triangle and convex tables at
`0x854878` and `0x854328` expose local position at slot `0x58` and the cooked
mesh reference at `0x140`. The Rust preview exposes this branch as
`PositionOnly` for an explicitly supplied matching live shape.

Bridge 0.9.40 spawns the stock `Obj_Dec_Ship_01` and
`Obj_EVT_Story_Oldmine_01` templates. Each has one attached shape with
cooked resource index 0. Four immediate callbacks and 14 queued requests
match the native owner-box arithmetic. The first request determines the
final center in both pair orders. The maximum center deviation is
`4.18e-7` m. The shape and cooked mesh references remain identical within
each probe, the authored outer box stays exact and six mode-0 controls hold.

Both templates' render mesh headers match the constructed owners' local
boxes bit for bit. Transforming those headers by the captured matrices
matches the stored tree boxes. All 36 box comparisons pass. This covers
the two stock fixtures. Other class-specific construction and boundary
refresh paths remain open.

The combined report covers 41 native sites and repeats byte for byte.
Both corpus passes over 3,092 documents match the previous report, and 22
Rust collider tests pass. Both quiet runs restored the DLLs and settings
byte for byte. The previous 31-frame SharedBase shutdown fault repeated
in both runs and both Windows dumps are saved.
Evidence is in
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/verification-resource-complete.json`.

## Sphere radius and attachment guards in Testlevel_Plane — 2026-11-29

The native primitive `AddShape` overload creates a sphere with a 12 cm
radius on the temporary crate. `SetSourceShapePS` supplies the owner link
before the crate's physics object is rebuilt. The original box stays at
mode 0. The sphere SDK table at `0x853070` exposes the local center and
radius at slots `0x58` and `0x140`.

Two quiet runs match all 14 requests and eight live radii bit for bit using
`GetMaxExtend * 0.25 * 0.01`. Geometry stays exact through fetch, and the
first request wins in both pair orders. Four mode-0 calls preserve the
sphere. The maximum local center difference is `3.12e-7` m.

On the one-box crate, five controls preserve the live geometry, stored
outer box and both queue counts. The callback skips a disabled shape and a
shape with a temporarily cleared live link. Clearing either the physics
flag or the physics object link selects the default buffer. The missing
actor prevents dispatch. The attached setter skips a box initialized by
native `bCBox::Invalidate`. `IsValid` accepts merely reversed finite
coordinates. The test restores each temporary field before readback.

The combined verifier covers 35 native sites, one direct queue replay and
eight contention runs. Both reports match byte for byte. Four Rust
adaptation tests pass. The three successful new runs restore both installed
DLLs and settings. All three repeat the same 31-frame shutdown fault and
preserve dumps. Attached resource-driven shapes and exact geometry after
class-specific template construction remain open. See
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/verification-sphere-attachments.json`.

## Capsule radius and cylinder height through the native queue — 2026-11-29

The capsule vtable at `0x8535d8` returns the local center, radius and
cylinder height through `0x40a840`, `0x40f250` and `0x410470`. The
native setter writes radius before reading it back to compute the height.
Its other height branch reads the radius a second time.

Three quiet Testlevel_Plane runs on Chicken and Sara match 21 requests
submitted by the callback under SDK lock contention. The live dimensions
hold through fetch. All 12 final radii and heights match the independent
reference bit for bit. Every callback sample reaches the 0.001 m cylinder
height floor. The first request wins in both pair orders. An explicit tall
local box with a 1.5 scale enters the same buffer through the native append
functions and produces a 0.45 m cylinder height. Seven mode-0 controls hold.

The binary check locates the disabled flag at shape `+0x53`. The callback
skips each shape with mode 0, disabled collision or an absent live shape.
The owner lookup falls back to the default buffer when its physics
flag or object is absent. The buffer requires an attached actor and a valid
box before dispatch. Live checks of the remaining attachment cases and
the sphere branch are open.

The 0.9.37 crate regression matches seven requests and four half-extent
reads. Both combined reports match. The four new runs restored the
installed DLLs and settings byte for byte. The familiar 31-frame
SharedBase fault repeated during shutdown and each dump is preserved.

See `tools/check-collider-queue.py` and the combined
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/verification-capsule-complete.json`.

## Native callback submission under SDK lock contention — 2026-11-29

Test Start 0.2 holds the native PhysX scene lock on one helper thread after
the fixed-step simulate and flush. Bridge 0.9.34 runs the unmodified collider
callback on the game thread. Both lock checks around each callback group
confirm contention. The helper releases the lock and joins before native
fetch. The probe then verifies the queue and invokes `Execute` explicitly.

One single request and three paired samples added seven exact boxes and
seven commands `0x22`. The four callbacks used the same game thread, each
with a distinct lock owner. The live shape kept the same bits through fetch
and changed during buffer execution. Four final half-extents matched the
independent reference bit for bit, and both mode-0 controls held. The two pair
orders again left the first request's box. The maximum center difference was
`3.12e-7` m. This fixture establishes submission and execution for an attached
box. Capsule readback and the remaining attachment cases are still open.

Two launches ended before menu startup while another game was running. A
subsequent quiet launch reached Testlevel_Plane after the other game exited.
Both test DLLs and settings were restored byte for byte. The known 31-frame
shutdown stack repeated and the Windows dump was preserved. See
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/verification-contention.json`.

## Buffered box adaptation in a live fixture — 2026-11-29

`SetShapeByLocalAABB` appends a box request and command `0x22` while the
physics step is pending and the SDK scene is unavailable. With an attached SDK
scene, its slot `0x460` tries the scene lock at `0x2ded40` and releases it on
success. The try-lock also accepts its current owning thread. With the game
thread running the original fixed-step probe, fetch completed and the scene
never reported a locked interval.

`Execute` dispatches command `0x22` to `0x5f4e85`. It takes the last box
record, calls `SetByLocalAABB`, removes the record and repeats until the list
is empty. When two requests address the same shape, the first request supplies
the final box. The second command sees an empty box list.

The 0.9.33 replay used the engine append functions on one temporary attached
crate in Testlevel_Plane. A single request and three two-request samples kept
the live shape identical until `Execute`. The two orders produced distinct
final boxes. All seven queued boxes and four live half-extent reads match
the independent arithmetic. The maximum center error is `3.12e-7` m. Both
mode-0 controls preserved the shape. Every command emptied both arrays and
preserved the authored outer box. The run closed the game and restored the
installed bridge and settings. The known 31-frame shutdown fault repeated
and the dump was saved. See `tools/check-collider-queue.py` and
`build/tests/property-set-bounds-development/step1/collider-queued-adaptation/verification.json`.

## Live box adaptation from owner bounds — 2026-11-27

The `collider-adapt` probe spawns one rotated crate in Testlevel_Plane and
waits for its attached physics actor and single instance-owned box. It invokes
the collider boundary callback with mode 0, mode 1 at scale 1.5, and mode 2 at
scale 0.5. It restores the original mode and scale after each callback. The
outer box remains byte-exact. The mode-0 calls retain the live center and
half-extents. Both active modes change the live box before the readback.
The state buffer's adaptation queue stays empty in these calls.

The native box vtable at `0x853a30` exposes the local-position getter at
`0x40a840` and the half-extent getter at `0x411ab0`. The static actor paths in
the position setter and getter use separate coordinate transforms. The eight
live half-extent reads match the reference bit for bit. The largest center
readback difference is `3.12e-7` m. The two runs complete six callbacks each.
`preview_owner_box` uses the supplied local box or transforms the world tree
box with the supplied inverse matrix, then applies the scale. Its local box
and existing primitive setter arguments match isolated SharedBase arithmetic
bit for bit. The live test establishes the immediate box branch. Queued
execution, capsule readback and other attachment states remain open.

The earlier Testlevel run reached an attached shape, then repeated the
existing `IsFreeLOS` fault before active readback. Both Testlevel_Plane runs
completed their probes and repeated the known 31-frame shutdown fault.
Both dumps are preserved. The game is closed and both runs restored the
installed bridge and settings. Evidence is in
`build/tests/property-set-bounds-development/step1/collider-live-adaptation`.
The vector return and half-extent conventions follow the original SDK
headers. [NxShape](https://github.com/sigmaco/physx-v2.8.1/blob/687e1e9cb20dca848b636bcf30313e921348ae14/SDKs/Physics/include/NxShape.h) · [NxBoxShape](https://github.com/sigmaco/physx-v2.8.1/blob/687e1e9cb20dca848b636bcf30313e921348ae14/SDKs/Physics/include/NxBoxShape.h)

## Dynamic tree writes through the ancestor chain — 2026-11-27

`eCDynamicEntity::UpdateParentBoundaries` (`0x69e350`) calls the owner tree
setter before the recursive parent call when the old boxes share a face.
The parent visits its world node and ordered child trees. It sees the updated
child at its original position. Direct widening calls the parent tree setter
first, then the owner setter, and stops. At a reached context root, the root
setter runs before the `ContextBox` write.

`bounds::hierarchy::preview_parent_boundary_chain` reports the ordered tree
box and sphere writes and the optional context box. Supply the computed owner
tree and its stored tree at entry to the parent callback. For an attached
refresh these are `parent.world_tree` and `tree_before_parent_update` from the
attached preview. Supply exact dynamic ancestors and stable callback inputs.
Geometry saving continues to use its existing guards for stored extents.

The tree setter notifies property sets in reverse array order. The `+0x288`
slot of 74 of the 77 catalogued property-set vtables resolves to the empty
base handler. The editor handler and the DummyVisual forwarding entry also
return immediately. The third override is the collider's runtime adaptation
callback. Its live prerequisites remain separate from the box preview.

Both offline passes reproduce 3,092 documents byte for byte. Across 50,818
starting objects in 412 layers, the isolated SharedBase reference matches
52,835 tree and sphere writes. The sequence reaches `ContextBox` in 2,101
cases, including 412 direct root calls. One archived case widens its parent
and stops. Three new regressions pass. Evidence and the offline harness are
in `build/tests/property-set-bounds-development/step1/parent-boundary-chain`.

## Attached owner refresh after a mesh load — 2026-11-26

Call `eCEntity::UpdateBoundary` (`0x6a5e80`) on the attached Testlevel
church owner. It dispatches the dynamic local calculation and then the
parent update. The fixture has a mesh set, an illumination set and six
children. Its parent is the layer root. The illumination callback supplies
the native empty box. The probe bounds the walk to this reviewed hierarchy.

With the wide mesh in state 3, the slot and mesh callback already report
X from -2,400 to 2,400 cm. The owner still holds the fallback until the
refresh. The call writes the mesh local box, transforms it to the world
node, and merges the six child trees. The root's X extent also reaches
-2,400 to 2,400 cm. The second call preserves every reported box bit.

With an absent slot or a failed slot, the local and world node boxes retain
the one-centimeter fallback. Both tree boxes narrow at maximum X from
1711.66064453125 to 1711.6605224609375 cm. The child tree union supplies
the new endpoint. The parent callback can thus rebuild a tree on a refresh
that keeps the world node box. The two cases have identical resulting boxes.

The Rust previews reproduce the mesh, local, world, tree and parent boxes
bit for bit in all three runs. Ten hierarchy tests pass. Both temporary
asset installs are restored. All three exits match the known 31-frame
SharedBase stack and preserve Windows dumps. Evidence:
`build/tests/property-set-bounds-development/step1/mesh-owner-refresh/verification.json`.

## Testlevel mesh load outcomes — 2026-11-26

Read all four resource slots and call the native mesh boundary callback
through `mesh-bounds`. Read the dynamic owner's stored local, world and
tree boxes in the same game-thread request. The probe keeps the loaded
owner and mesh pointers inside that request. The optional Testlevel load
uses the engine's synchronous prefetch path for header and pending slots.

The stock `Monastery_Church_In_01` has no resource slot. Load the same
owner with a staged cache entry and matching triangle mesh, then with that
same entry and missing file. The ready slot in state 3 contributes the
cached box. The failed slot in state 0 retains the exact resource box but
the native mesh callback returns the empty box. The failure has already
occurred at the first read. The stored owner boxes agree in all three runs.
Three pending stock slots also move from state 2 to 3 in a single request
and retain their callback and owner box bits.

Independent SharedBase box arithmetic matches 28 snapshots. The cache and
triangle fixture are restored from asset backups. The game is closed and
the original bridge and audio settings are restored. Four completed runs
repeat the prior shutdown stack. Two interrupted runs reproduce the same
line-of-sight stack with the staged cache and with the original cache.
See `notes/crash-diagnostics.md` and
`build/tests/property-set-bounds-development/step1/mesh-runtime/verification.json`.

## Static mesh registration and file ranges — 2026-11-26

On a cache miss, `eCResourceCache2::LoadResource` (`0x685700`) calls
`eCResource2::Load(false)` (`0x683540`). The latter reads a 40-byte prefix,
checks `GR01`, seeks to the embedded object at the offset in byte 8, and
reads the object through SharedBase. File results 0 and 4 map to resource
state 1. Other results map to state 0. A cache hit skips this load.

The later `LoadData` path (`0x6828f0`) takes the payload offset and size from
bytes 16 and 20. `GetBuffer` uses the offset within the mapped file. The
writer computes the embedded object's byte length and requires nonempty
compiled data. State 1 can therefore supply a box before the visual payload
is decoded. The cached data-load outcome determines the later slot state.

Require bounded, disjoint object and payload ranges before using a mounted
static mesh box. Read the property list inside the declared object, check its
body size, and require the observed two-byte class trailer. All 1,670 mounted
MS02 files use this layout. Keep the payload contents opaque. The same check
serves ordinary meshes, L01 chains and spatial boundary diagnostics.

Seven malformed file layouts refuse in both planners for ordinary and L01
meshes. The 1,670 accepted file boxes match the previous reader bit for bit.
The ordinary and L01 reports match their baselines after 3,092 exact document
round trips per run. All 450 targeted tests pass, with eight ignored.
Evidence: `build/tests/property-set-bounds-development/step1/mesh-file-frame/verification.json`.

## Static mesh header validation — 2026-11-26

Use the complete MS02 property-list check for ordinary meshes and L01
levels. Match the static mesh resource class and require one valid `bCBox`
`Boundary`. The spatial diagnostics use the same check. A matching cache
entry cannot override a malformed inline header. Report the mounted resource
path when ordinary bounds inspection or layer or template planning refuses.

The earlier reader could return the first `Boundary` before parsing later
properties. Fixtures cover a truncated following property, a duplicate
`Boundary` and a wrong resource revision. Header validation supplies an
offline boundary. Native resource readiness still depends on the loaded slot.

All 440 targeted tests pass, with eight ignored. Two ordinary surveys and
one L01 survey round-trip 3,092 mounted documents each. The 661 inline headers
used by ordinary owners match the previous results. The L01 and native
arithmetic reports match their respective baselines. Evidence:
`build/tests/property-set-bounds-development/step1/strict-inline-mesh/verification.json`.

## Ordinary mesh cache and inline boundary agreement — 2026-11-26

The ordinary branch of `eCMesh_PS::SetMeshFileName` calls
`eCResource2::GetResource` at `0x5c5e58`. The wrapper dispatches to
`eCResourceModule2::GetResource` at `0x6840e8` when the resource module
is available. The module returns a cache hit before inline loading.
The mesh setter accepts the cast resource when its state is nonzero.
This establishes lookup order. Actual slot state remains a runtime input.

Use the inline header for the geometry calculation when a unique mounted
file resolves. Require bit-identical boundaries if its extensionless name
has a cache record. Record cache presence and boundary bits in the save
guard. Recheck that record on a fresh mounted view. Changes limited to an
unrelated cache record permit the save. Keep the existing L01 chain checks.

The mounted survey covers 25,757 ordinary mesh owners. It finds 661 mesh
names with matching header bits, used by 25,756 owners. The missing name
`monastery_church_in_01._xmsh` occurs once in
`Testlevel_Phillip_01.lrent#1` and has neither header. Of 12,526 simple
layer owners, 12,524 stored local boxes match both headers. The two
exceptions are the missing mesh and `Work_Import_Meshes_Lowpoly.lrent#1`,
whose explicit L03 file and cache agree with each other. The survey keeps
the stored local boxes as observations.

Three runs agree across 3,092 byte-exact documents. The previous L01
resource-state report is reproduced byte for byte. The native check pins
four calls and three branch sites. The targeted suites pass 436 tests,
with eight ignored. Evidence:
`build/tests/property-set-bounds-development/step1/inline-mesh-cache/verification.json`.

## Inline mesh dependencies before geometry saves — 2026-11-26

A geometry edit can use a compiled mesh header directly when the name does
not resolve through an L01 chain. Preserve the mounted virtual path and the
bytes of every inline mesh consumed by the bounds calculation. Reopen the
mount configuration and resolve each name again before writing a layer or
template. Refuse a changed, absent or ambiguous resource before creating a
backup or output. Use the same document transaction checks for staged and
installed destinations. This checks the input used by the editor's calculation.
Native resource readiness and cache state still require their own evidence.

The isolated fixtures cover all four combinations of layer/template and
staged/installed writes. They verify refusal for a changed boundary, changed
payload with the same boundary, removed file and second basename match.
An unrelated additional mesh permits the save and exact restore in each mode.
The ordinary mesh fixture works with no mesh cache mounted.
The three targeted suites pass 434 tests with eight ignored. Both reports
on 3,092 byte-exact documents match the previous survey. Evidence:
`build/tests/property-set-bounds-development/step1/inline-mesh-save/verification.json`.

## Covered stored extents across saves — 2026-11-23

The layer property-set report sets `covered_aggregate_bounds` when an
owner, ancestor, root or context box previously differed from its computed
union and equals the new union after the edit. The stored extent still fits
in the result. The existing conservative flag describes whether any
retained extent enlarges a resulting union. Both conditions can occur on
separate boxes in the same edit. An incomplete layer union cannot establish
coverage for the root or context report.

The staged fixture gives two layers the same identities, poses and sets.
Only one source has extra owner, root and context extents. The same growth
edit yields identical layer bytes for both sources. The next edit, after
reopening the staged file, can shrink past those historical extents. The
fixture reads back and restores both saves. Thus the original distinction
can be reported at the growth edit. Recovering it from a subsequent read
requires a separate source. See
`build/tests/property-set-bounds-development/step3/covered-aggregate`.

## Tree sphere serialization and narrowing — 2026-11-23

`eCGeometryEntity::OnRead` (`0x6a89b0`) reads the tree box into `+0xa0`
and the tree sphere into `+0xb8`. `OnWrite` (`0x6a8bc0`) writes both
fields directly. `eCDynamicEntity::SetWorldTreeBoundary` (`0x69eaf0`)
stores the box, then uses the same sphere arithmetic as the world node
setter. It halves the length of the full diagonal and halves the sum of
the endpoints for each center component. The two setters share the
invalid-box sphere value as well.

Use this arithmetic for every changed world or tree box in a layer
property-set edit. Keep serialized sphere bytes for equal boxes. An
asymmetric shrinking case verifies the center bits for the changed owner,
its parent and the layer root. SharedBase also reproduces the fixture's
center bits. The targeted suites pass 416 tests with one ignored.

Across the 173 exceptional owners, 136 archived spheres exactly match
the native calculation from the stored tree box. The other 37 differ.
None of the 173 exactly matches a sphere from the immediate hierarchy
union. These fields provide no separate retained contribution. Two
reports match on 3,092 byte-exact mounted documents. See
`build/tests/property-set-bounds-development/step3/aggregate-sphere`.

## Packed layer comparison and unchanged spheres — 2026-11-23

The mounted view has three loose layers with a packed counterpart. All
three packed copies round-trip exactly. The 173 unusual stored tree boxes
occur in layers with no second copy in that view. The packed comparison
therefore supplies no independent contribution for those owners. The two
reports match across 412 mounted layers and 3,092 byte-exact documents.

An unchanged world box now keeps its serialized sphere. The tree rebuild
starts from the stored tree state, so an unchanged tree box keeps its
sphere even when the world box changes. Fixtures cover an edited owner,
its parent, and the layer root. They also cover a changed world box under
an unchanged authored tree. The targeted suites pass 415 tests, with one
ignored. See `build/tests/property-set-bounds-development/step3/aggregate-packed`.

## Archived owner and creator replay — 2026-11-23

Replay the 173 exceptional layer owners with the currently mounted resources.
For 137 owners, the complete property-set calculation reproduces the stored
local box bit for bit. The remaining 36 have partial callback coverage. Neither
result reproduces an exceptional stored tree box. Recompose the parent and
local poses separately. The matrix agrees in 170 cases. None of the 173
replays reproduces the stored tree box.

There are 154 unique direct creators. Their template callbacks give 121
complete and 33 partial results. Projecting those results at their associated
instance poses reproduces none of the stored exceptional tree boxes. Six
owners have no creator and 13 lack a unique direct binding. The two reports
match on 3,092 byte-exact documents. See `step3/aggregate-resources` under
`build/tests/property-set-bounds-development`.

The edit report now warns only if a preserved extent changes the final
union. If the recalculated geometry encloses the prior extent, including it
has no effect. Check the owner and its ancestors, then the root and context.
This determines the exact resulting union for the containment case. Shrinking
an unexplained extent still needs an independent source. The targeted suites
pass 405 tests, with one ignored.

## Layer aggregate provenance — 2026-11-23

During a property-set geometry edit, compare the prior layer root and context
boxes separately with the prior union of the entity tree boxes. A matching
box can narrow to the new union. A differing box is included in the result
for that field. The root sphere is preserved when its box stays equal.

Both stored boxes match the prior union in all 412 mounted layers. The 173
unusual non-root tree boxes remain unexplained by the union of all descendant
tree boxes, the union of all descendant world boxes, or the native world-node
preview from the stored local geometry. The reports match on 3,092 exact
documents, including a run with the updated library. Both staged fixture
variants save, read back, and restore. The targeted suites pass 558 tests
with one ignored. See `build/tests/property-set-bounds-development/step3/aggregate-provenance`.

The record of an enclosing box does not identify the portion supplied by an
independent contribution. For example, a known interval [0, 10] and a stored
union [-2, 10] are compatible with a retained interval of [-2, -1] or [-2, 10].
If the known interval shrinks to [0, 5], the two possible results differ.
An exact rule for those exceptional nodes needs an independent source for the
retained contribution.

## Offline removal from an independent mesh leaf — 2026-11-23

The layer planner accepts a single mesh removal when illumination is the only
retained set. The owner must be an unnamed top-level leaf with explicit zero
save relevance, the reviewed mesh geometry flag, and an empty v1 creator
proxy. A complete mounted project snapshot must have no coverage gaps or
incoming references to the owner. The planner checks that the owner has a
valid node and that the stored layer and context bounds match the union of the
entity tree boxes before rebuilding it. It retains identity, matrices, and
illumination bytes.

The operation explicitly writes the dynamic local-translation fallback and
uses the native world-node arithmetic. The existing document editor rebuilds
the layer bounds and context box from stored tree boxes. The transaction
binds the result to the original mounted path or an explicit staging output.
It checks the current snapshot and the final combined reference graph before
writing or taking a backup. Templates, named owners, creator-bound owners and
fixed-origin-only results remain refused.

Tests cover a layer that widens after removal, native affine rounding,
staged and installed save/readback/restore in an isolated test tree, and a
composed save with an unrelated edit. They also cover both merge orders for
an incoming reference and refusal of an alternate installed destination.
See `build/tests/property-set-bounds-development/step2/last-source-write`.

## Last-source planner review — 2026-11-23

The planner now distinguishes an empty union, a union of fixed origin callbacks
and an incomplete result. It derives the distinction from the callbacks. A
resource provider's display label cannot change how the planner treats its box.
An empty result requires an applicable owner-specific write rule. The read-only box
inspector retains the diagnostic one-metre cube for results without a valid box.

The exact mounted corpus has 12,528 layer owners with only a mesh and
illumination. Of these, 12,443 have a creator reference. All 85 owners without
a creator are named top-level leaves. The project index found no incoming
authored entity or name references for those 85. Of them, 54 carry explicit
save relevance and 31 carry explicit zero. The index does not inspect scripts
or user saves. The modeled explicit refresh would write all 85 world boxes.
It would widen the parent in 78 cases and retain its bounds in seven. The
checked project planner refused all 85 before changing any input bytes.

Of 126 ordinary direct templates with only those two sets, 115 have a known
incoming template reference. Treat a template edit and a layer edit as separate
cases when defining a write rule. The archive review found no unnamed stock
layer owner without a creator for the independent-leaf rule above.
Evidence is under `build/tests/property-set-bounds-development/step2/last-source-review`.

## Scaled empty collider through the parent boundary decision, 2026-11-23

The collider callback can scale its native empty union to positive infinity at
all lower endpoints and negative infinity at all upper endpoints. SharedBase
`bCBox::Merge` compares each endpoint strictly and changes none of a finite
aggregate's endpoints. An aggregate initialized to the finite empty sentinel
therefore retains that sentinel. The dynamic owner's validity check takes the
ordinary local-translation fallback with a 1 cm half-extent. The infinity bits
exist only in the callback output, including any later callback that retains
the scratch box.

`preview_physical_local_boundary` accepts this exact generated scratch result.
The preview requires an ordered box or the complete finite empty sentinel for
each consumed shape. Other reversed, malformed or nonfinite
outputs retain their diagnostic refusals. The local box sent to the next stage
is checked independently from the scratch output.

For an attached dynamic owner, `OnUpdateBoundary` stores the local box and
dispatches `UpdateChildBoundaries` (`0x69e1a0`). On the node-setter path the
engine transforms the local box, stores the world node and sphere, sends the
prefetch notification, and writes the union of the node and child boxes into
the owner's tree field. Then `UpdateBoundary` or the template-patch tail
dispatches `UpdateParentBoundaries` (`0x69e350`). It compares the parent faces
against the tree stored at that point. If the node-setter gate was skipped,
the original tree is still the comparison input. The composed preview uses
stable child and parent snapshots, through the immediate parent action.

The three archived overflow cases all use the ordinary fallback, write a finite
world node and sphere, and store a new owner tree. Read each case independently
from its original archive state. `Game_Start_Dyn.lrent#54` widens the layer root
along minimum Z. `Game_Start_Dyn.lrent#161` widens it along minimum Y and Z.
`Harbour_Outdoor_Dyn.lrent#158` stays within the existing root bounds. Direct
widening calls the root tree setter. The separate root context update is reached
through a root parent callback. The independent arithmetic matches all three
node and three parent decisions and repeats with the same 3,092 exact documents.
See `step1/scaled-empty-collider-boundary/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/scaled-empty-collider-boundary'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\physical_boundary_refresh_survey.exe .. > "$report/survey.json"
python -I tools/check-physical-boundary-refresh.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Retained physical bounds after mesh removal, 2026-11-23

An explicit refresh of a dynamic instance uses the property sets and matrices
available after the removal or template transfer. `HasVisual` checks the final
set array. For a nonvisual instance, the collider first invalidates the shared
output box, then merges every primary shape in array order. It scales the result
by the magnitude of the first world-basis row, subject to the SharedBase epsilon.
For a visual instance or a collider attached directly to a template, the callback
merges only shapes whose `OverrideEntityAABB` byte is one. This branch retains
the incoming output box and applies no world scale.

Both owner loops reuse one output box as they visit property sets in reverse
order. The illumination callback invalidates it. The ordinary rigid-body
callback leaves it intact when a collider is present or when the dynamic owner
still has a visual. An unsuppressed body writes a point at the origin. The
dynamic owner uses its local-translation fallback for an empty union. The
direct template returns the native empty box.

`preview_physical_local_boundary` exposes the effective output after each
supplied callback and the final local box. The strict v74 collider reader now
retains the six raw `OuterAABBLocal` coordinates and the override flag. This
allows the preview to recognize the complete native empty box independently of
the geometry reader's finite ordered box filter. A malformed consumed box or
an unsupported result of scaling an empty union refuses the preview.

The mounted replay is limited to mesh owners with only ordinary collider,
rigid-body and illumination sets left after removal. Creator comparisons use
unique direct templates with matching class lists. They compare the direct
template calculation and its source shapes supplied to a dynamic refresh at the
instance's archived pose. The post-transfer sets, shape state and world matrix
are explicit inputs to the preview. Template patch execution, live shape
adaptation and save eligibility require further evidence.

The two reports agree on 3,092 exact documents. The replay covers 1,339
instance snapshots and 1,214 pairs for 36 direct creators. It finds the
complete empty shape box on 289 instances and in 165 creator comparisons.
It calculates 1,336 instance boxes. Three sole-shape empty boxes overflow to
reversed infinities when scaled by a world axis with magnitude slightly above
one. The isolated `bCBox::IsValid` check accepts these infinities because they
differ from the empty-box sentinel. The initial preview refused those results. Among the
successful instance boxes, 1,140
differ from the stored local box. The 1,211 complete pairs all give an empty
direct template and a nonempty dynamic result. For these pairs, the retained
instance shapes and the source shapes give identical local boxes at the same
pose. Isolated SharedBase arithmetic agrees on all 3,767 comparisons, including
the checked refusals. See `step1/physical-boundary-refresh/verification.json`
under `build/tests/property-set-bounds-development`.

## Empty-name mesh removal and notifications (3.1a2ao), 2026-11-23

`eCDynamicEntity::SetMeshVisual` checks for an empty name at `0x69fd46`.
It uses the runtime class name for `eCMesh_PS`, calls the inherited remove
by class method (`0x6a5160`) and returns result code 3. The return code is
constant for any update byte and removal result. The inherited
method scans the array backwards and compares exact class names. The pointer
overload (`0x6a26d0`) then uses the matched set's native type (2 for mesh) to
read its registered index. The `0xff` sentinel takes the invalid-index path.
The pointer overload returns true even when `RemovePropertySetAt` rejects the
index. Both return values require the caller to inspect the resulting array
to establish whether removal happened.

For a valid index, `RemovePropertySetAt` (`0x6a2500`) takes these steps.

1. Dispatch owner `OnCacheOut` if the cached bit `0x20` was set.
2. Send event 4 with the removed set as its subject to all old entries in
   array order, including the removed set. Call each listener predicate and
   then dispatch the event. The predicate result does not gate dispatch.
3. Set the subject's owner to null, compact the array, rebuild its type-index
   map and release the set reference.
4. Dispatch owner `OnCacheIn` if the entry cached bit was set. The pointer
   overload then clears the listener bit `0x40` and sets it if any retained
   entry's predicate returns true.

`AddPropertySet` sends event 3 after attaching, sorting and
rebuilding the index. Dynamic geometry cache-out visits the old list in reverse
order and cache-in visits the retained list in reverse order. The base template
cache callbacks are stubs. The mesh event callback and both mesh cache callbacks
are stubs. `eCIlluminated_PS` remains when only the mesh is removed. Its event 4
cleanup requires that the subject be the illumination set itself and that it be
attached to a geometry owner. RigidBody and Collider apply their reviewed event
3 behavior on their own attachment. Cache callbacks can have independent effects.

The bare detach path contains no call to `UpdateAll` or to the owner boundary
callback. A template patch is a separate path. Its reverse pass removes types
absent from the source through the same pointer overload. The patch subsequently
copies private owner data, applies its creator or overlay path, dispatches the
owner boundary callback and propagates parent bounds if a parent exists.
Retention of earlier extents through direct dispatch and recomputation through
an explicit follow-up are distinct modeled stages. The local fallback applies
when the resulting contribution list is empty. If a retained collider or other
source wakes up after `HasVisual` changes, its own callback output is required.

`preview_mesh_removal` models the direct dispatch on a stable supplied array.
It reports a missing class or index and refuses an index pointing at a different
class. The owner cache state and effective listener predicate values are supplied
inputs. Resolve runtime callback effects separately. This preview preserves the
serialized bytes and grants read-only inspection of the immediate dispatch.

The repeated archive replay covers 94 ordered class signatures across 27,576
mesh owners. The sources are 26,075 layer instances with a uniquely resolved
direct creator, 572 with no creator, 32 with a missing creator and 897 direct
template owners. Each signature is replayed with both cache flag values. All
mounted lists retain an illumination listener. Ten fixtures cover missing and
inconsistent indices, class spelling, empty retained arrays and unknown listeners.
For the 12,528 layer owners with only mesh and illumination sets, the
separate local refresh matches isolated SharedBase arithmetic. The resulting
fallback box differs from the archive on 12,527 owners. The matching case is
`Testlevel_Phillip_01.lrent#1`. Both reports repeat on 3,092 byte-exact documents.
Verification uses archive-derived inputs and isolated arithmetic.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/mesh-removal'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\mesh_removal_survey.exe .. > "$report/survey.json"
python -I tools/check-mesh-removal.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Mesh assignment and local refresh (3.1a2an), 2026-11-23

`eCMesh_PS::SetMeshFileName` (`0x5c5c20`) copies the name and clears the
four resource slots. The L01 path binds the first four successful consecutive
lookups. A missing resource, failed cast or zero state ends the chain. The
single-resource path stores count 1 even if slot zero stays empty. The setter
returns after updating the mesh property set's resource state. The owner
refresh comes from the caller.

`eCDynamicEntity::SetMeshVisual` (`0x69fd20`) takes the mesh removal branch
for an empty name. For a nonempty name, it first finds or constructs the mesh
set (type 2), then finds or constructs the illumination set (type 61). Each
new set is attached before mesh assignment. `AddPropertySet` attaches and
inserts the set, sorts by type ID and sends property-set notifications.
`SetMeshVisual` then assigns the mesh, probes the separate archive file and
calls `UpdateAll(false)` when that file is absent and the supplied update byte
equals 1. `eCEditorEntityPropertySet::Setup` (`0x6af7d0`) supplies a separate
path that calls `UpdateAll(false)` after the optional mesh assignment.

`eCEntity::UpdateAll(false)` visits the current set array in ascending order
with `OnUpdateInternals` (`+0x270`), then invokes the owner callback (`+0x1c0`),
updates child dependencies (`+0x138`) and updates parent boundaries (`+0x130`)
when a parent exists. Mesh `OnUpdateInternals` calls `GetBoundary(true)` with
a temporary result. The dynamic owner then visits the set array in reverse
order with `GetBoundary(false)`. It reuses the per-set output box and merges
each result with SharedBase. For the exact dynamic class, the callback stores
the local box, updates the local validity flag and dispatches child bounds.
An empty aggregate uses the owner's local translation at `+0x170` and a
half-extent of 1 cm. Geometry and template owners have stub owner callbacks
at `+0x1c0`. The template's separate `CalculateLocalNode` calls
`GetBoundary(true)` and can return the empty box.

`preview_mesh_assignment` takes the results after resource casts.
`preview_dynamic_local_boundary` takes the effective outputs from the set
callbacks, so their order and any retained temporary output are caller inputs.
These diagnostics preserve serialized extents. World and parent callbacks
retain their own inputs, including the parentless direct path reviewed below.

Two runs produced identical reports on 3,092 byte-exact documents. The native
check pinned 16 code spans and matched all 5,457 assignment probes on 1,819
mounted L01 owners, plus seven slot fixtures. The owner replay covered all
three outcomes for the two mounted layer owners whose peers had fully known outputs
in this replay (mesh and illumination only). Both full boxes match the
archive. Losing the first resource changes both boxes. Losing the last
resource changes one box. Four additional owner fixtures check equal endpoint
bits and the empty callback result using isolated SharedBase arithmetic.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/mesh-assignment'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\mesh_resource_state_survey.exe .. --mesh-assignment > "$report/survey.json"
python -I tools/check-mesh-assignment.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Mesh cache transitions (3.1a2am), 2026-11-23

`eCResourceCache2::PrefetchData` at `0x6879d0` requests data for states 1
and 2. State 3 refreshes the cache order and last-use tick through
`CacheResource`. The wrapper reads the state again after either call.
States 1 and 2 append a deferred request. State 3 runs the resource's
prefetch callback. State 0 retains the failed resource without a callback.
Mesh property sets supply mode 1 and an empty external callback.

In `QueueData` at `0x6852d0`, effective mode 1 attempts an asynchronous
open only for state 1. The hard limit keeps state 1. An admitted open
writes pending state 2 and reserves the estimated bytes. An unsuccessful
file lookup or open writes state 0. A resource module flag can make mode 1
use the synchronous mode 0 path, including a resource already in state 2.

The asynchronous callback adds a completion under the cache lock. Cache
`Process` handles completed loads before replaying the deferred prefetch list.
When the soft limit still prevents a load after the flush attempt, a pending
completion stays in state 2 and the cache retains its file and reserved bytes
for another pass. A successful decode writes state 3. A missing stream or
failed decode writes state 0. Deferred prefetch replay uses a snapshot of the
list and may schedule a request for the next pass. A loaded mesh callback
requests its two optional lightmap slots and the material resources of its
submeshes.

The reviewed MS02 cache load calls the data reader with header validation
disabled and creates the visual from the payload. Its local mesh box comes
from the retained header. `FlushResource` releases the visual through
`OnUnloadData`, resets the state to 1 and retains the box. Mesh property-set
cache-in and cache-out callbacks are empty. The preview describes the box at
the next boundary query. The timing of owner updates and the results of
resource I/O are separate runtime inputs.

`bounds::mesh_lod::preview_mesh_cache_event` composes with
`preview_mesh_boundary` using the returned slot. A ten-event sequence is
replayed on the last slot of 1,819 owners in 389 checked chains. All 18,190
state, dispatch and box comparisons agree with the reviewed branches and
SharedBase box arithmetic. Failure changes the box of all 47 single-slot
owners and 149 of 1,772 multi-slot owners. Pending loads, successful loads
and eviction retain the original box. Both reports repeat on 3,092 exact
documents. Evidence is under
`build/tests/property-set-bounds-development/step1/mesh-cache-transitions`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/mesh-cache-transitions'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\mesh_resource_state_survey.exe .. --cache-transitions > "$report/survey.json"
python -I tools/check-mesh-cache-transitions.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Direct boundary calls on a parentless dynamic entity (3.1a2al), 2026-11-23

`eCEntity::UpdateBoundary` at `0x6a5e80` dispatches `OnUpdateBoundary` before
checking the owner parent. The dynamic implementation at `0x69e070` collects
the local box and dispatches slot `+0x2e0`. An owner with a different vtable
can enter through the local setter at slot `+0x2c0`. The public dynamic
`SetLocalNodeBoundary` at `0x69e980` writes the local box and its validity
flag, then tail-calls `+0x2e0`. Both entries can dispatch with a null parent.

In `UpdateChildBoundaries`, the null parent jumps from `0x69e1b2` to
`0x69e2c7`. The prologue reserves the stack frame without writing the
24-byte box at `rsp+0x20`. The first call in the branch copies those six
words into the merge destination. It then merges existing child tree boxes
in sibling order and calls the world tree setter at `+0x248`. This branch
skips the world node setter and prefetch update. The tree setter updates
tree validity and sphere and dispatches the tree-boundary notification.
The initial box and resulting native tree are indeterminate. The separate
`UpdateChildDependencies` root branch explicitly initializes an empty box.

The dynamic context loader allocates dynamic entities, reads the frames,
attaches edges and binds entry zero as the graph root. It calls
`UpdateAll(root, true)` below context version 210. `UpdateAll` puts its
receiver first even when it has no property sets, dispatches slot `+0x1c0`
for every selected entity, then calls the matrix dependency callback on
the receiver. This makes the direct root callback reachable through the
legacy load path, before the later matrix update. The direct callback's
intermediate tree remains indeterminate.

The mounted census finds five context frames at version 211 and 407 at
version 212. Each root has an empty world node box and has neither property
sets nor a creator. Of these roots, 52 have no children and eight have an
empty local node box. All 412 stored tree boxes match the context box
and the separate empty-seed matrix preview bit for bit. These are archive
observations. The repeat check verifies the loader gate, 13 code spans,
eight dynamic virtual slots and exact round trips for 3,092 documents.
The matrix arithmetic cross-check also reproduces its full earlier report.

Evidence is under `build/tests/property-set-bounds-development/step1/root-boundary`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/root-boundary'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\root_boundary_survey.exe .. > "$report/survey.json"
python -I tools/check-root-boundary.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Mesh level selection and resource state (3.1a2ak), 2026-11-22

`eCMesh_PS::OnPrefetch` at `0x5c58a0` returns early if flag `0x10` is set or
the property set has no owner. The callback subtracts the query position
from the owner sphere center through `bCVector::GetInvTranslated`. It squares
each component and sums X then Y then Z using single precision. Counts zero
and one both select slot zero. With two to four slots, it scans backward from
the last counted slot. The last threshold is `g_fPosInfinity` (`FLT_MAX`),
which squares to positive infinity. Each lower threshold comes from the
matching `LevelOfDetailRange` field. Equality passes the gate. The first
threshold below the squared distance leaves the previously selected slot.
A selected null resource or missing cache pointer ends submission at that slot.

The selected pointer and its cache receive a mode 1 prefetch request regardless
of the selected resource's state. The cache then evaluates the state. At
`0x5c5b80`, `eCMesh_PS::GetBoundary` invalidates the output box and visits all
four slots in ascending order. It merges each present box with a nonzero
resource state. The cache pointer and prefetch level count are independent
of this gate. `LoadResources` registers cache headers in state 1, so their
stored boundary already contributes at that point. `SetMeshFileName` accepts
the same nonzero condition when filling the slots and stops the L01 chain at
the first missing or zero-state resource during registration.

`bounds::mesh_lod::{preview_mesh_prefetch, preview_mesh_boundary}` accepts
explicit slot snapshots, with the owner sphere center and thresholds for
selection. The mounted survey uses verified inline/cache headers in state 1,
an origin-centered query fixture and serialized thresholds where required.
It also replays each multi-slot chain with the last slot set to state zero.
The altered snapshot changes 149 of 1,772 multi-slot owner boxes. The full
state 1 union reproduces the checked authoring box for all 1,819 owners in
389 chains. Two passes preserve the bytes of all 3,092 mounted documents.

The independent check compares 3,595 boundaries and 7,293 queries against
native SharedBase arithmetic and the recorded Engine branches. Fixtures cover
exact thresholds, a nonmonotonic range sequence, signed zero endpoints, no
owner, missing cache, missing slots, and rejected input. This is a replay of
the supplied state. The live cache lifecycle and parentless direct boundary
callback remain separate dependencies for structural editing.

Evidence is under `build/tests/property-set-bounds-development/step1/mesh-resource-state`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/mesh-resource-state'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\mesh_resource_state_survey.exe .. > "$report/survey.json"
python -I tools/check-mesh-resource-state.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Prefetch sphere updates and mesh dispatch (3.1a2aj), 2026-11-22

Both attached world node write paths call `eCPrefetchAdmin::UpdateEntity`
after the node setter, at `0x69e2c2` and `0x69e756`. The update at `0x695e10`
reads the prefetch handle at owner `+0x118`. A missing handle delegates to
`AddEntity`. For an existing handle, `GetPrefetchSphere` determines whether
to refresh the prefetch entry or remove it and clear the handle. An eligible
entry with an existing scene handle also refreshes that entry using the
original world node sphere.

`GetPrefetchSphere` at `0x6967e0` gates the calculation on owner bits `0x8000`
and `0x4`, which represent world node validity and enabled state. The sphere
center is copied from the dynamic world node sphere at `+0x198`. A positive
cache-in range at `+0xd0` supplies the radius directly and warns if it is
below the view range at `+0xcc`. For zero or negative cache-in range, the
callback adds the positive view range to the node radius. When neither range
is positive it adds the admin default. The admin initializes that default to
10,000 cm and has a separate setter that can update it at runtime.

`bounds::hierarchy::preview_prefetch_update` takes those inputs and the two
registration states explicitly. The mounted replay uses the serialized flags,
node sphere and range fields, the constructor default, and three supplied
registration cases per object. It covers 50,818 objects and reports 412 invalid
nodes, 7,226 uses of the default, 43,179 positive view ranges, and one explicit
positive cache-in range on `Levelmesh_Landscape.lrent#1`. The independent
arithmetic replay checks 1,611 actions, including the disabled and nonfinite
fixtures. Two reports repeat on 3,092 byte-exact documents.

Resource submission follows from a later range query. `OnTestPrefetchRange`
tests sphere intersection, and the admin's callback enters `eCEntity::Prefetch`
with child recursion off. The entity visits property sets in reverse order.
`eCMesh_PS::OnPrefetch` at `0x5c58a0` checks its flags and owner, measures squared
distance from the world node sphere center and selects a registered mesh level.
It submits mode 1 only when the selected resource and its cache pointer exist.
`eCResourceCache2::PrefetchData` queues states 1 and 2, calls `CacheResource`
for state 3, and uses the re-read state to dispatch the resource callback or
record a deferred request. `eCMesh_PS::GetBoundary` separately merges the
box of each of its four resource slots with a present pointer and nonzero
state. Loaded and registered resource state remains an explicit dependency
for any preview of the resulting local mesh bounds.

Evidence is under `build/tests/property-set-bounds-development/step1/prefetch-boundary`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/prefetch-boundary'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\prefetch_survey.exe .. > "$report/survey.json"
python -I tools/check-prefetch-boundary.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Dynamic matrix dependency updates (3.1a2ai), 2026-11-22

`eCDynamicEntity::SetLocalMatrix` at `0x69eee0` compares the incoming matrix
before copying it to `+0x140`. A change dispatches the local notification,
child dependency update and, only with a parent, the parent bounds update.
The local notification visits property sets in reverse order through slot
`+0x280`. The separate geometry `SetWorldMatrix` copies the old matrix and
dispatches the world notification after storing the new one, regardless of
equality.

The dynamic world notification sets bit 2 at `+0x1e0` and requests a portal
room update before forwarding to the geometry implementation. The geometry
path updates an available physics object if the physics module's byte at
`+0xc8` is clear. It then visits property sets in reverse order through slot
`+0x278` with the new and previous world matrices.

`UpdateChildDependencies` at `0x69e530` copies the root's local matrix to
its world matrix and requests a world notification. It invalidates the box
seed before recursively updating each child. It merges each returned child
tree in sibling order, then writes the root's tree. The distinct parentless
branch of `UpdateChildBoundaries` jumps to the tree merge through `0x69e2c7`.
On that path the function reads its stack box without a preceding write in
the reviewed body. Its root result remains unresolved.

For attached nodes, the world product is local times parent in row-vector
notation. SharedBase starts each sum at positive zero. A changed matrix is
stored before the world notification. The callback then reads the local
box and transforms it by the candidate matrix. A matrix change forces the
world node setter and prefetch update even when the world box compares equal.
The validity and box comparisons can also force those calls. When all gates
retain the node, the callback returns before the descendant loop. On the
write path it updates children in sibling order before replacing its tree.

`bounds::hierarchy::preview_matrix_dependencies` covers the immediate
result of this dependency callback. Its root input supplies child tree
boxes after their updates. Its attached input supplies the local box after
any world notification. The archive survey uses stored snapshots at those
positions. Resource readiness, other callback side effects and structural
edits retain their existing evidence requirements.

All 412 archived root tree boxes match the child union bit for bit. Across
50,406 attached inputs, 402 matrix products differ from the archived world
matrices. Of those, 298 still yield the same box bits. The preview requests
another 2,605 writes for the bounds comparison alone and retains 47,399 nodes.
SharedBase agrees on 942 checks, including all archived roots and seven
fixtures. Reports repeat on 3,092 byte-exact documents. See
`step1/matrix-dependencies/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/matrix-dependencies'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\property_set_bounds_audit.exe .. --matrix-dependencies > "$report/survey.json"
python -I tools/check-matrix-dependencies.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Attached dynamic world node update (3.1a2ah), 2026-11-22

The attached branch of `eCDynamicEntity::UpdateChildBoundaries` at `0x69e1a0`
copies the local node box at `+0x1a8`. It transforms valid input by the owner's
world matrix at `+0x60` through SharedBase `bCBox::operator*=` and `Transform`.
The affine path transforms the midpoint and multiplies the half-extents by
the absolute linear coefficients. It uses single-precision arithmetic in
native instruction order. The projective path visits the eight corners in
jump-table order and merges with strict comparisons. Point transformation
uses the same small-divisor rule as the portal geometry previews.

The update compares the result to the previous world node box at `+0x180`
with `bCBox::IsEqual`. Equal endpoints can have different zero signs. It also
compares tree-validity flag `0x10000` with local-validity flag `0x4000`.
Either difference dispatches the world-node setter at slot `+0x2c8`, then
the prefetch update. The setter writes world-validity flag `0x8000`. For a
valid box it calculates `(max + min) × 0.5` and half the full diagonal length.
For the complete empty box it writes the native invalid sphere.

`bounds::hierarchy::preview_world_node_update` reports the candidate and any
replacement sphere from explicit inputs. It covers the branch for a dynamic
node with a parent. Root branch state, prefetch and other callbacks require
separate evidence. The existing editor corner calculation and stored archive
geometry remain available for comparison.

The mounted census covers 50,406 attached nodes on 3,092 byte-exact
documents. The affine branch handles 45,470 matrices and the projective
branch handles 4,936. The world box matches 47,788 stored boxes bit for bit, compared
with 15,960 for the existing editor corner calculation. In the other 2,618
cases the preview requests a sphere update. Of those spheres, 435 match the
archive and 2,183 differ. The periodic and representative archive samples
and 11 fixtures agree bit for bit with the isolated SharedBase check, for
533 cases total. See `step1/world-node/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/world-node'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\property_set_bounds_audit.exe .. --world-node > "$report/survey.json"
python -I tools/check-world-node-boundary.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Dynamic parent boundary propagation (3.1a2ag), 2026-11-22

`eCEntity::UpdateBoundary` at `0x6a5e80` first dispatches the owner's
boundary callback at slot `+0x1c0`. If the owner has a parent, it dispatches
`UpdateParentBoundaries` at slot `+0x130` on the owner. The dynamic method
at `0x69e350` starts with the owner's world node box and merges child tree
boxes in sibling order. The SharedBase merge uses strict comparisons and
retains the first endpoint bits when two values compare equal.

Before writing the new tree box, the method compares the old tree's six
endpoints against the corresponding parent endpoints. Any match selects
the parent rebuild path. The method writes the owner's tree box before
dispatching that rebuild. Otherwise it checks containment. If the parent
does not contain the result, it sends the merged box directly to the
parent's setter before setting the owner's tree box. With no parent, an
attached context receives the new `ContextBox` between property callbacks.
The dynamic tree setter also dispatches world tree boundary notifications
to the owner's property sets in reverse order.

`bounds::hierarchy::preview_parent_boundary_update` models one invocation
with an explicit world node box, previous tree box, ordered child boxes
and parent state. It supports finite ordered boxes and the complete empty
sentinel. A change to the node box or setter side effects needs separate
inputs. The preview preserves all serialized extents.

The survey uses serialized boxes as entry inputs. It supplies attached
context state for each archival root with a stored context box. Across
50,818 objects, 1,945 request a parent rebuild, 48,460 retain the parent,
one requests direct widening and 412 request context updates. The 173
differences between recomputed and stored tree boxes remain archival
observations. Independent SharedBase arithmetic matches 185 samples,
including all 173 differences and eight fixtures. Both reports repeat
byte for byte. All 3,092 mounted documents round-trip exactly. See
`step1/parent-boundary/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/parent-boundary'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\property_set_bounds_audit.exe .. --parent-boundary > "$report/survey.json"
python -I tools/check-parent-boundary.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Mixed portal marker dispatch (3.1a2af), 2026-11-22

`PortalCellOrder::preview_marker` accepts the compiled marker streams, an
explicit scene matrix, and the geometry and owner state for each registered
cell. Repeated registrations retain their positions in the combined array.
An absent registered input fails the preview. A room with no tree and a
disabled or detached occluder are explicit cell inputs. A marker without a
second normal skips the scan.

Room `Intersects` at `0x679f60` tests the number of clipped fragments after
the call to `0x674100`. It does not apply the face-alignment test from the
opening builder. The preview scans both classes before evaluating any
request. For a room source, `AddPortalTo` at `0x679fe0` takes the opening
from that room's tree and calculates area in its original corner order.
An occluder source uses the target room's tree, reverses its corners and
negates its normal. Its area uses the room's corner order. Each request
can yield no geometry, including an outdoor request from an occluder.

The survey uses nine stored room trees whose source meshes are mounted and
the 39 stored occluder arrays with archived owner boxes. The 332 Room4
records with missing source meshes are included in the document round trip.
The sorted cell order, its reverse and all marker transforms are explicit
test inputs. The original source scene poses and runtime registration
history remain unresolved.

The independent check covers 117 mounted marker runs and nine fixtures.
The mounted runs make 5,616 cell queries and produce 60 room openings.
The fixtures check a room hit without an opening, both orders of a mixed
pair, two occluders and a repeated registration that produces a diagnostic.
Both mixed pairs give matching reciprocal geometry. Evidence is under
`step1/portal-marker-dispatch/verification.json`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-marker-dispatch'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\spatial_mesh_survey.exe .. --portal-marker-dispatch > "$report/survey.json"
python -I tools/check-portal-marker-dispatch.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Portal cell registration and importer dispatch (3.1a2ae), 2026-11-22

The portal administrator stores separate room and occluder pointer arrays
at `+0x18` and `+0x30`. `GetPortalCells` at `0x672330` returns the combined
array at `+0x48`. Its pointer and count are at administrator offsets
`+0x50` and `+0x58`. `AddPortalCell` appends directly.
`AddPortalRoom` at `0x671d20` and `AddOccluder` at `0x671b60` append to the
combined and class-specific arrays. The add paths keep repeated entries.
The room path also calls `UpdatePortalEntities`.

Both default constructors and both copy constructors register their cells.
Each factory calls the default constructor before its initialization
callback. The two destructors call the class-specific removal methods.
`RemovePortalCell` at `0x671f10` visits the room array first and the occluder
array second to remove links to the cell. Each cleanup walks the link list
backwards and compares resolved target pointers. The combined array then
searches backwards for the last matching pointer and shifts the following
entries down. The class-specific arrays use the same stable removal order.
This replay models the combined pointer order. It treats identities as
caller-supplied keys.

The importer's hull branch constructs a room at `0x6327e` before its
property lookup, portal clearing, and mesh assignment. The post-pass
uses the combined array from the administrator. It scans every entry
in array order before issuing any requests for that marker. One hit
issues an outdoor request. Two issue reciprocal requests in observed
order. Three or more produce diagnostics in the same order.
Each request still goes through the source cell's opening builder.

The archive has 341 rooms and 39 occluders. The survey uses archive
record order and its reverse as explicit test inputs, with each pair or
outdoor cell supplied as a synthetic selection. The 256 pairs reverse
their requests. The 134 outdoor requests have the same source in both
orders. Nine registration events and six dispatch fixtures cover stable
removal, repeated entries, and all hit counts. Historical construction
order and source scene placement remain unresolved. See
`step1/portal-registration/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-registration'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\portal_link_survey.exe .. --registration-order > "$report/survey.json"
python -I tools/check-portal-registration.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Occluder selection and reciprocal openings (3.1a2ad), 2026-11-22

`eCOccluder_PS::Intersects` at `0x6763c0` checks the flag at `+0x18`
with mask `0x10`, the owner pointer, and the world node box from virtual
slot `+0x260`. After the SharedBase box validity and frustum tests pass,
it checks triangles in stored array order and returns at the first hit.
The box test uses its center and half extents. The triangle test excludes
a triangle only when one of the six faces excludes all three points.
Both tests visit faces in reverse order and include contact. A triangle
can pass every face test while missing the volume at an edge.

`eCOccluder_PS::AddPortalTo` at `0x676530` uses a runtime cast from
`eCPortalCell_PS` to `eCPortalRoom_PS` on the supplied target. A null
target, another occluder, or a room without a tree yields no record.
The function calls the target tree's existing opening builder at
`0x6728c0`. It stores the four corners in reverse order and inverts the
normal, including signed zero. The area helper at `0x674a50` receives the
target room's original corner order.

All nine archived occluder links target rooms with reciprocal records.
The reversed corners and negated normals match bit for bit. Six records
share the stored area of a matching room link. The native calculation in
room corner order differs from the stored occluder area in all nine
records. These values remain archive observations. The source scene
placements and native cell registration remain open.

The survey uses the stored world node boxes and triangle arrays with the
selection flag clear. All 390 queries on 39 cells match isolated SharedBase
calls. There are 39 box rejections, one triangle miss and 350 triangle hits.
All 90 room queries match the reviewed traversal and opening arithmetic.
The 73 reciprocal openings agree bit for bit. Calculating area after
reversing the corners changes three results. See
`step1/occluder-frustum/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$root = 'build/tests/property-set-bounds-development/step1'
$report = "$root/occluder-frustum"
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --occluder-frustum > "$report/survey.json"
.\rust\target\release\examples\portal_link_survey.exe .. > "$report/links.json"
python -I tools/check-occluder-frustum.py --game .. --survey "$report/survey.json" --links "$report/links.json" --out "$report/native.json"
```

## Explicit portal marker preview (3.1a2ac), 2026-11-22

`PortalMarkerMesh::read_xmsh` reads the declared primary float3 position and
normal streams from the compiled MS02 payload. The preview selects the
same two source indices as the importer. It builds the frame with native
`LookAt` arithmetic, copies the scene translation, and transforms positions
by the supplied scene matrix followed by the inverse frame. It accumulates
the local box in vertex order and applies the transposed inverse to its six
inward planes. The generated world planes also work with the existing room
opening preview. A missing second normal yields a skipped volume. Invalid
stream framing and undefined geometry yield errors.

The mounted survey runs three explicit poses on 13 Testlevel markers and
nine stored room trees. SharedBase agrees bit for bit on all 39 volumes
and 351 room queries, including 60 clipped fragments and 30 openings.
Six additional volumes exercise oblique nonunit normals and the default up
axis. Three parallel-normal cases are skipped. The supplied poses are test
inputs. Stored links remain the archive's geometry and target data.
Source scene placement and the engine's registered-cell list remain open.
See `step1/portal-marker-preview/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$root = 'build/tests/property-set-bounds-development/step1'
$report = "$root/portal-marker-preview"
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --portal-markers > "$report/survey.json"
.\rust\target\release\examples\portal_link_survey.exe .. > "$report/links.json"
python -I tools/check-portal-importer.py --game .. --cli rust/target/release/risen.exe --rooms "$report/survey.json" --links "$report/links.json" --preview --out "$report/native.json"
```

## Portal importer markers and frusta (3.1a2ab), 2026-11-22

The construction path lives in `Importer.dll`.
`iCMasterWriter::RunGeomEntityPass` lowercases the source name and handles
`_portalhull` before the broader `portal` marker branch. The latter loads
the compiled mesh and copies the position and normal buffers in their
native order. The ASE reader at `0x73182` reads `*TM_ROW0` through
`*TM_ROW3`, applies the importer scale to the translation and converts the
basis into the matrix at `0x1251c0`. The marker branch consumes that matrix.

The first normal is the first entry after index zero with absolute Y below
`0.001f32`, with index zero as the fallback. The second is the first entry
with an absolute dot product below the same threshold. The importer skips
the marker if the second normal is missing. Native `LookAt` builds a frame
from the two local normals and the importer copies in the source translation.
Each position goes through the source transform and then the inverse frame.
The importer merges the transformed positions into a box, converts the box
to six clipping planes, and transforms the planes back through the frame.

`iCMasterWriter::PostGeomEntityPasses` at `0x5e8d0` visits the stored frusta
in order and calls the intersection virtual method at slot `+0x2b0` on
each registered cell. A room uses the clipped polygons of its tree. An
occluder uses the attached owner's valid world box and its triangles.
One intersecting cell receives `AddPortalTo(frustum, nullptr)` at slot
`+0x2b8`. Two receive reciprocal calls in registration order. Zero produce
no calls and more than two take the diagnostic branch. Each concrete
`AddPortalTo` still requires an eligible opening before appending a record.

The mounted mesh basename search finds 13 Testlevel markers and nine
separate hull meshes. The associated marker layer contains only its root
and the mounted layer name search returns no `Testlevel_Portal_` entities.
The saved links contain result geometry and proxies. The original ASE marker
transforms are separate input. With an explicit identity pose, the 13
volumes give nine single-room selections and four empty selections across
the stored trees. None reproduce the 21 saved Testlevel links. Identity and
rotated/translated fixture volumes match the expected corners with isolated
SharedBase arithmetic. A parallel-normal fixture produces no volume.
The mounted name search finds zero ASE paths. All three repeated reports
match on 3092 exact documents, including all 1019 stored links. The room
and link reports also match the previous checkpoints. See
`step1/portal-importer/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$root = 'build/tests/property-set-bounds-development/step1'
$report = "$root/portal-importer"
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --room-tree > "$report/rooms.json"
.\rust\target\release\examples\portal_link_survey.exe .. > "$report/links.json"
python -I tools/check-portal-importer.py --game .. --cli rust/target/release/risen.exe --rooms "$report/rooms.json" --links "$report/links.json" --out "$report/review.json"
```

## Occluder sorted shape arrays (3.1a2aa), 2026-11-22

`BuildShapeList` calls the legacy sort at `0x4a4aa0`.
`SortTriangles` at `0x677d60` compares only shape IDs in descending order.
The short branch repeatedly swaps the first maximum to the end for spans
of up to eight records. Larger spans use a median-of-three partition.
Equal keys follow the native swaps. The Rust sort uses the same partition
and tie rules. A Windows regression compares all permutations from 1552
deterministic inputs with the legacy runtime's sort.

The 32-byte shape record starts with an ordered sphere of four floats
(radius and center), followed by the first triangle and count, then the
first edge and count. Shapes stay in ID order while those ranges refer to
arrays ordered by descending ID. The sphere starts at the native
`0xff7fffff` radius sentinel. It merges each triangle's three world points
in sorted triangle and side order. The preview reuses the verified room
sphere arithmetic. The second edge pass keys by shape ID and rewrites
triangle edge indices for the sorted array.

All 39 mounted occluders match the legacy sort order for 172 triangles.
The second pairing pass reproduces 258 stored edges and 516 triangle edge
indices. All triangle and edge ranges match. The 39 spheres match isolated
SharedBase arithmetic across 516 point merges. Sixteen spheres also match
the stored sphere bits. The largest stored component difference is
0.001953125 cm. Both reports repeat on 3092 exact documents.
See `step1/occluder-geometry/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/occluder-geometry'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --occluder-geometry > "$report/survey.json"
python -I tools/check-occluder-geometry.py --game .. --survey "$report/survey.json" --out "$report/survey-native.json"
```

## Occluder shape groups (3.1a2z), 2026-11-22

`BuildShapeList` at `0x677700` clears the group word of each triangle. It
starts a new group at the first unassigned triangle, then follows both
incident triangles of each paired edge through `BuildConvexShapeGroup`
at `0x677d70`. This gives one group per connected component, even when
several components share a submesh. The Rust preview visits the same graph
with a stack and reports member indices in source order.

The native check builds a plane from the triangle's transformed normal and
first world position. The offset uses `-(nx*x) - ny*y - nz*z`. Classification
adds the three products in `y, x, z` order, then adds the plane offset. The
engine checks all three positions of each other triangle in the same group.
Distances below `-0.01f32` or above `0.01f32` count for their respective
sides. Those side counts persist across planes and reset at each new group.
If both sides occur, the engine clears the occluder's geometry. The Rust
preview also refuses nonfinite arithmetic.

All 39 mounted occluders contain one previewed group. All 172 triangle
memberships agree with the stored shape IDs. The preview extrema match
the isolated SharedBase calculation over 2028 distances. The stored
triangles pass the same gate. Seven groups have different extrema when
calculated with the stored triangle data. Both reports repeat on 3092
exact documents, and both earlier edge reports match byte for byte.
See `step1/occluder-groups/verification.json` under
`build/tests/property-set-bounds-development`.

The group preview stops before sorting triangles for the baked array.
`SortTriangles` at `0x677d60` compares only the shape IDs in descending
order. Equal-ID order therefore depends on the sort routine. That order
also feeds the sphere merge and the second edge pass.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/occluder-groups'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --occluder-groups > "$report/survey.json"
python -I tools/check-occluder-groups.py --game .. --survey "$report/survey.json" --out "$report/survey-native.json"
```

## Occluder directed edge pairing (3.1a2y), 2026-11-22

`BuildEdgeList` at `0x677320` visits `a→b`, `b→c` and `c→a` in triangle
order. Each new 20-byte record holds both endpoints, the first triangle,
the second triangle (initially `0xffffffff`) and the current group word.
The reverse scan requires equal group words and an unset second triangle.
It chooses the first such record in insertion order and writes its index
into the triangle's corresponding edge slot. After the full scan, the first
unpaired record triggers the open-mesh log and clears the position, triangle,
edge and shape arrays.

`bounds::spatial::occluder_edges` previews this first pass with the submesh
ordinals from `occluder_mesh_input`. It returns the ordered edge records and
the three edge indices per triangle, or identifies the first unpaired side.
Multiple occurrences consume reversed sides in the same order as the linear
scan. This closure check covers reversed-side pairing, including paired
repeated edges. Convexity is a later check.

`BuildShapeList` sorts triangles by shape and reruns `BuildEdgeList` at
`0x677b7e`. The writer copies those triangles and their 20-byte edge records
in array order. The survey preserves both passes as separate observations.
The verifier replays the native linear scan first with mesh triangles and
submesh ordinals, then with the serialized triangle order and shape IDs.

All 39 mounted meshes pass. The preview matches 258 ordered edge records
and 516 triangle edge indices from the linear scan. The replay from stored
triangles matches all serialized edge records and indices. All 39 meshes
retain the same endpoint pairs as the preview. One stored array preserves
the exact preview order. Both reports repeat on 3092 byte-identical
documents and the earlier triangle-input check report matches. See
`step1/occluder-edges/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/occluder-edges'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --occluder-edges > "$report/survey.json"
python -I tools/check-occluder-edges.py --game .. --survey "$report/survey.json" --out "$report/survey-native.json"
```

## Occluder mesh triangle inputs (3.1a2x), 2026-11-22

`CreateFromMesh` at `0x676720` iterates the mesh's declared submeshes. It reads
`FirstIndex` and `IndexCount` at eCSubMesh `+0x28` and `+0x2c`. The first
triangle word is the submesh ordinal, including skipped empty submeshes.
For source vertices A, B, C, the engine computes the local cross product
of B−C and A−C. It normalizes that result, then applies the linear part of
the owner's world matrix without renormalizing. It computes the area from
three local edge lengths with Heron's formula in single precision.

The point stream goes through C, B, A for each triangle. `IsEqual` compares
all three local components using floating-point equality. The first match
provides the index, including when a later zero has the opposite sign.
After merging local points, the engine transforms the retained positions as
points, including translation. This feeds `BuildEdgeList` (`0x677320`) and
`BuildShapeList` (`0x677700`), which also write fields in the baked triangle
and shape arrays. Edge pairing scans for reversed endpoints in the same
group and clears geometry if a pair is missing. Edge pairing and convex
group construction are separate from the mesh-input preview.

`Mesh::read_xmsh_submeshes` reads the explicit `FirstIndex`/`IndexCount`
ranges in declared order from the 32-bit index buffer. It retains empty
ordinals and rejects out-of-buffer ranges. `bounds::spatial::occluder_mesh_input`
uses those sections and an explicit owner matrix. The earlier flat mesh
reader remains available to its existing callers.

All 39 mounted occluders have one submesh each. The 164 world positions and
the 172 triangle inputs match the reconstruction that calls isolated
SharedBase arithmetic. Every stored position matches bit for bit in order.
The stored triangle index triples all match. One array preserves the same
order and the other 38 move the first triangle to the end. With triangles
matched by index triple, 112 stored normals and 83 stored areas match the
preview bit for bit. The other values remain separate observations. A
fixture covers multiple submeshes, a skipped empty ordinal and out-of-buffer
indices. Both reports repeat on 3092 exact documents, and the room-frustum
report repeats byte for byte. See `step1/occluder-inputs/verification.json`
under `build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/occluder-inputs'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --occluder-inputs > "$report/survey.json"
python -I tools/check-occluder-inputs.py --game .. --survey "$report/survey.json" --out "$report/survey-native.json"
```

## Room frustum opening preview (3.1a2w), 2026-11-22

The room query at `0x674100` visits each node's stored polygons in order and
clips them against all six frustum planes. The single-plane helper at
`0x673bd0` keeps distances at or above zero. It emits each inside point before
any outgoing-edge intersection, even when that intersection duplicates an
on-plane point. It drops fragments with fewer than three points after each
plane. The query visits the negative child and then the positive child when
any of the eight frustum corners falls on that side. An on-plane corner
selects the positive side. The query does not test the node's stored sphere.

The opening builder at `0x6728c0` scans the clipped fragments and the six face
normals in their respective orders. It selects the first greatest dot product
strictly above native float `0x3f34fdf4` (0.707). It uses the selected polygon's
normal and intersects its original plane with consecutive pairs from the
selected face's four-edge table. It uses the clipped fragment to select the
plane, then calculates the entire quadrilateral. `0x672d40` uses the shared
matrix inverse and vector transform. The preview refuses singular matrices
and results that exceed the native nine-point polygon capacity.

`bounds::spatial::portal_room_frustum` accepts an explicit six-plane frustum
and the preview tree and source planes from the same mesh. The survey uses
constructed frusta with mounted meshes. Recovering the original frusta and
building the game-wide link graph require additional evidence.

The 90 queries on nine mounted rooms include 73 openings across all six
faces and 17 empty intersections. All 337 clipped fragments, 1223 fragment
vertices and 292 opening corners match the isolated SharedBase computations
bit for bit. The oracle uses static Engine traversal and ranking with
SharedBase corner, classification, intersection and matrix routines.
The 3092 documents retain their bytes and the earlier room tree report
repeats. See `step1/portal-frustum/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-frustum'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --room-frustum > "$report/survey.json"
python -I tools/check-portal-frustum.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Stored portal links and target binding (3.1a2v), 2026-11-22

`eCPortalCell_PS::OnRead` at `0x679170` reads the cell version and its ordered
portal array. Each `eCPortal::Read` at `0x671600` reads the record version,
four points, a normal, and an entity proxy. Version 1 calculates the box from
the points. Versions 1 and 2 calculate the area. The version 3 writer at
`0x6716d0` recalculates the box and writes the existing area. The area helper
at `0x674a50` evaluates Heron's formula for two triangles sharing diagonal
0–2 with native single-precision operations. The box merge retains the bits
of the first coordinate in case of equality, including signed zero.

`GetCell` at `0x6718e0` returns the cached cell pointer if available. Otherwise
it resolves the entity proxy, tries PortalRoom type `0x62` first and then
Occluder type `0x23`. It clears the proxy if the entity resolves and has neither
set. `SetCell` at `0x671840` caches the supplied cell and stores its owner's
entity proxy. `AddPortalTo` on a room appends the result of `0x6728c0` to the
room's list and sets the target. On an occluder it requires a room target and
uses the target's tree for `0x6728c0`. It reverses the output point order and
inverts the normal before appending. Its stored area comes from the original
point order, which uses the other diagonal after reversal.

`bounds::spatial::stored_portal_cell` reads the complete shared room or
occluder frame. It exposes the original bytes and metadata for every record.
The separate point-box and point-area helpers return a result only for finite
calculations. `portal_link_survey` checks record order and mounted target
candidates. Live proxy resolution and frustum-to-portal reconstruction remain
separate from these observations.

The mounted corpus has 1019 portal records in 380 cells. All 620 populated
proxies resolve uniquely to mounted room or occluder owners and have a
reverse link. Twenty link records point into another layer. The remaining
399 proxies are empty. All 1019 stored boxes match the point calculation
bit for bit. Of 998 records with a stored area, 405 differ from the value
recomputed in the native construction order by at most 0.75 square cm.
The report preserves these values and the 21 records with absent area.
Both runs match on 3092 exact documents, and the earlier tree report repeats
byte for byte. See `step1/portal-links/verification.json` under
`build/tests/property-set-bounds-development`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-links'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\portal_link_survey.exe .. > "$report/survey.json"
python -I tools/check-portal-links.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Recursive PortalRoom nodes and spheres (3.1a2u), 2026-11-22

Engine `0x672f80` keeps the selected polygon in each split node. It builds
nonempty child lists in negative-then-positive order. Each leaf starts with
the invalid radius `0xff7fffff` and merges every point in polygon and vertex
order. A split node combines the negative child sphere and then the positive
child sphere. It skips the splitter polygon when calculating that sphere.
The node writer streams the radius followed by the three center components.

`bounds::spatial::portal_room_tree` previews that sequence. Child fragments
retain their original plane through the source triangle index. The preview
refuses polygons with over nine points, nonfinite arithmetic, depth above
128, or work above four million candidate and routing comparisons. These
last two limits bound the offline diagnostic. The serialized room remains
the source for cached box inspection. Portal links are built separately by
`AddPortalTo` at `0x679fe0`, which requests a frustum intersection with the
room tree before appending a portal record and binding its target cell.

`spatial_mesh_survey --room-tree` compares nine rooms from mounted meshes.
All 11 preview nodes match the reconstruction that uses isolated SharedBase
point classification, vector arithmetic and sphere merges. One stored sphere matches
bit for bit. The other ten differ in 22 components, by at most 0.0009765625
cm. Stored node types and polygon point counts match. A fixture covers two
successive splits, including missing positive children. Separate fixtures
cover clipping an existing quadrilateral and refusing over-capacity or
nonfinite results. The previous root survey and its verifier still reproduce
the preceding checkpoint. See
`build/tests/property-set-bounds-development/step1/portal-bsp-tree/verification.json`.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-bsp-tree'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --room-tree > "$report/tree-survey.json"
python -I tools/check-portal-bsp-split.py --game .. --survey "$report/tree-survey.json" --out "$report/tree-native.json"
```

## PortalRoom root splitter and clipping (3.1a2t), 2026-11-21

The node builder at `0x672f80` asks `0x673e00` to select a plane from the
pending polygon list. It scores each candidate by partitioning every other
polygon. A polygon that yields both fragments counts toward both sides and
adds one split to the score. A candidate needs a negative-side fragment.
The balance score is the smaller side count divided by the larger count.
The first pass requires 0.8. If no candidate qualifies, the threshold halves
until a candidate qualifies or the threshold reaches zero. A candidate
with fewer splits replaces the current choice. The branch that accepts
greater balance with a nonzero current cost writes a cost of one, including
when the new candidate itself split more polygons.

The partition helper at `0x673550` tests signed point distances against ±1.
It routes an entire polygon inside that band by the normal dot product.
A value at or below `g_fEpsilon - 1` goes to the negative side. Mixed
polygons use strict edge crossings between opposite sides of the band.
The helper clips against the actual plane, appends each intersection to
both outputs, and keeps points inside the band in both outputs. It drops
outputs with fewer than three points and copies each surviving polygon's
original plane. When building a node, the engine retains the selected
polygon and visits the other polygons in reverse order to form the child
lists. The negative child is stored first.

`bounds::spatial::portal_room_root_split` previews the root choice and the
ordered fragments sent to each child. It uses the existing mesh-input
preview, refuses mismatched indices or nonfinite arithmetic, and returns a
leaf when no splitter qualifies. The example compares against the stored
tree only after complete room frame validation. The preview leaves recursive
construction, bounding spheres and portal cells for separate work.

`tools/check-portal-bsp-split.py` pins five Engine and SharedBase code spans
and checks split results against isolated SharedBase point classification and
intersection arithmetic. The selector and partition control flow are checked
statically. The nine available mesh inputs give eight leaf roots and one
split root. The selected plane of the split root matches its stored bits.
The room produces 10 negative and 13 positive fragments. Both stored children
are leaves. Every compared polygon list has matching polygon and point counts
in order. Seven leaf lists match bit for bit. Across the other leaf and the
two child lists, four stored plane components and four stored vertex
components differ. The largest vertex difference is 0.0001220703125 cm.
These differences stay as observations. The two runs produce identical
reports and match the previous input survey on 3092 byte-identical documents.
All 361 targeted Rust tests pass with one existing ignored test. Clippy
retains 27 existing library warnings. See
`build/tests/property-set-bounds-development/step1/portal-bsp-split/verification.json`.

Reproduce from the repository root after building `spatial_mesh_survey` in release mode.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-bsp-split'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --room-split > "$report/survey.json"
python -I tools/check-portal-bsp-split.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## PortalRoom mesh inputs (3.1a2s), 2026-11-21

PortalRoom CreateFromMesh copies the mesh header Boundary to its local callback
box before rebuilding room geometry. The separate geometry path copies
positions and 32-bit indices from the mesh buffers. It transforms each position
through the attached owner's world matrix at +0x60. For each consecutive
index triple [i0, i1, i2], it constructs a triangle plane from [i2, i1, i0],
normalizes the plane, and passes the pending polygons to the BSP helper
at `0x672f80`. BSP is the binary space partition that the engine uses to
organize room geometry. The static checker pins the dispatch and arithmetic
spans across Engine and SharedBase.

`bounds::spatial::portal_room_mesh_input` previews world positions and the
four coefficients of each input plane from an explicit decoded mesh and
matrix. The transform follows the native affine and homogeneous-coordinate
paths, including the strict absolute divisor threshold at float bits
`0x3727c5ac`. The plane constructor normalizes two consecutive edges
before the cross product. Plane normalization then uses the computed normal
length. The preview preserves native winding and rounding, including signed
zero. An invalid mesh index, nonfinite position or undefined plane refuses
the full preview. The existing local callback box remains a separate stored
observation. BSP splitting, generated cells and live resource readiness
remain open.

`spatial_mesh_survey GAME --room-inputs` uses the existing mesh reader and
serialized layer world matrices. All nine available Room3 meshes give 232
world positions and 116 triangle planes. Isolated SharedBase functions agree
bit for bit with the preview. The 332 Room4 records without mounted source
meshes retain their stored observations. All 3092 documents round-trip exactly.
All 48 mounted spatial mesh files and the catalogue are reread unchanged.
The optional report repeats and its existing fields match the earlier spatial
survey. See `build/tests/property-set-bounds-development/step1/portal-room-inputs/verification.json`.
The 206 targeted Rust tests include three new winding, projection and refusal
regressions. Clippy retains the same 27 library warnings.

Reproduce from the repository root after building `spatial_mesh_survey` in release mode.

```powershell
$report = 'build/tests/property-set-bounds-development/step1/portal-room-inputs'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\release\examples\spatial_mesh_survey.exe .. --room-inputs > "$report/survey.json"
python -I tools/check-portal-room-inputs.py --game .. --survey "$report/survey.json" --out "$report/native.json"
```

## Deferred template loading and owner bounds (3.1a2r), 2026-11-21

`eCTemplateEntity::Load` (`0x6abc20`) splits the requested virtual path to form
the name-cache key. It returns the first registered object for a matching name
when that entry is usable. A cache miss opens the original path through the
archive manager. The initial one-record path calls ReadHeader. The multi-record
path calls ReadSkipData, which reads each header and skips the direct set payloads
while checking their end markers. The initial read then dispatches hierarchy
attachment from pairs of parent and child indices. The pair (-1, -1) terminates
the list. Out-of-range indices take the warning-and-continue branches. Load
dispatches ReadAll on either the cache or file path when the caller requests mode 1.

ReadHeader registers IDs on the initial read and preserves the registered ID
when rereading. It stores an authored ref_template ID separately from the tree
parent. ReadAll returns early if the content-loaded bit is set. Otherwise a
child delegates to its parent. The root reopens its archive file and recursively
flattens the already attached hierarchy in preorder. It rereads the header and
content of each existing object in that order. The loop uses the existing node
count and ignores the individual return values. The native magic check enters
the content path if either word matches. If neither matches, that branch
skips content while retaining result 1. ReadContent sets the loaded bit before
examining ref_template. A referenced record skips local set removal, decoding
and installation. A direct record replaces its local set list.

The ID lookup at `0x697b80` probes a single shared scene registry. Both overloads
use that implementation, which does not consume the supplied type code. The
template reference getter and both patch paths pass code 2 and then cast the
single returned pointer from eCNode to eCTemplateEntity. The creation overload
that takes an ID passes code 2 and forwards any nonnull lookup result without
a local cast. RegisterEntity saves a class code, but on an occupied ID it
generates another ID and retries registration. SharedBase equality compares
the 16 GUID bytes. The hash also reads the word at +0x10, which the native
stream reader clears after reading it. The offline snapshot continues to preserve
the raw word and select candidates in its explicit template namespace. It does
not substitute native registration order or a generated ID.

PatchEntity requests content through template OnReadContent, which forwards to
ReadAll. The patch then tests the local set count. The early empty-alias branch
rejects a missing or immediately self-referential target. After recursion it
copies the alias's private owner data and returns the recursive result without
its own final boundary dispatch. The late overlay ignores the recursive result
and continues to owner and parent boundary dispatch. It takes the local creator
assignment branch if the lookup or cast fails. CreateFromTemplate forces the
initial patch, enumerates the original template's children, and creates and
attaches each child before its recursive patch. A null child allocation fails
the outer call. The outer call does not test the initial patch, attachment or
recursive child return values.

On direct load, SetPropertySets sorts the native list by type, builds the type
index and then binds the owner with the template attachment bit. Template
CalculateLocalNode and dynamic OnUpdateBoundary both visit the native list in
reverse and reuse one scratch box while merging contributions. The template
routine passes boundary mode 1 and leaves an empty aggregate invalid. The
dynamic routine passes mode 0 and applies the local-translation ±1 fallback
when the aggregate is invalid. Exact boxes still require callback state, loaded
resources, shape adaptation and subsequent owner updates.

`tools/check-template-loading.py` verifies 112 native sites, 21 virtual table
slots, 20 code spans and four runtime type descriptors across Engine and
SharedBase. Both runs produce the same report. Fresh template patch and
attachment reports match their earlier evidence byte for byte. See
`build/tests/property-set-bounds-development/step1/template-loading/verification.json`.

## Concrete physical copying child 3.1a2q, 2026-11-09

The registered descriptor map is now pinned through field offsets, final member-vtable
installation, flag-constructor arguments, owner-type getters and bind/copy slots. It covers
eight collider fields, fifteen nested-shape fields, thirteen RigidBody fields and inherited
PhysicsEnabled. ColliderBase and EntityPropertySet register no additional fields. Only
collider Group/Range have patchable bit1. All remaining collider fields, every nested-shape
field and every body field lack that bit. ShapeType/IsLazyGenerated/FileVersion retain bit0
instead; full copying still visits them. Read-only labels and patchability are distinct.

Each of the fourteen concrete generated Copy implementations calls a member getter and a
notifying setter. The getter addresses the serialized/native member offset; enum containers
copy the value word at member+8 without replacing their vtable. Scalar/vector/short/bool
setters copy the corresponding raw words/bytes. Setters unconditionally bracket their write
with NotifyPropertyValueChangedEnterEx `+0xb0` and ExitEx `+0xb8`, passing false. SharedBase
forwards that flag to class callbacks, rather than suppressing notifications. A false enter
result does not veto the following store. These are executable native-byte findings; the
Engine getter/setter bodies were not called in this checkpoint.

Thus an existing unreferenced collider's CopyFrom(true) selects just Group/Range and the
inherited no-op patch-only class callback, but it is still not a pure two-word copy. Its exit
notification (`0x652500`) skips true notification flags, direct-template attachment and null
owners. With an attached ordinary owner, Group can submit SetCollisionGroup when the native
physics object exists. Range instead examines its absence and may request CreatePhysicObject
for range0, or range2 under the owner's processing-state predicate. Identical old/new values
do not skip the generated setter. Full collider field copying can additionally submit ray,
collision-detection/response flags, toggle skeleton collision and clear touching shapes.
These effects are distinct from the full class callback that appends cloned nested shapes.

Ordinary RigidBody exit notification (`0x658980`) has the same early attachment/flag gates.
TotalMass clamps an attached negative value to zero and submits mass to the state buffer;
BodyFlag removes/reapplies native flags. This does not define an offline edit domain or a
guarantee of live update completion. Nested shapes inherit the no-op notification callbacks;
their generated setters still go through the notification wrappers. An abstract statement
that all descriptor copying is notification-free would therefore be wrong.

The three concrete CreateObject factories are linked to the runtime type initializers,
ordinary constructors and inherited BindPOType `+0x98`. BindPOType (`SharedBase 0x7d1a0`)
initializes every local/inherited descriptor through `+0x20`, then calls Create `+0x58` and
PostInitializeProperties `+0xa0`. It does not filter on patchability or type flag bit0, and
does not propagate Create/PostInitializeProperties return values. The exact base postinit
stub can skip a call. Factories do not guard null allocation before their BindPOType
dereference; this failure path was reviewed statically, never executed. Native allocator,
real class factory/lifecycle and proprietary SDK results remain unexecuted dependencies.

Collider construction starts with no attached owner and empty primary/secondary shape
arrays. Postinit sets Group1/Range1 and clears the six authored bools. Shape construction
clears native shape/resource/backpointer state and invalidates OuterAABBLocal; descriptor
binding zeroes the registered fields before postinit assigns its explicit defaults. Runtime
AdaptScale starts at1 in this postinit, but the reviewed path does not assign the unregistered
AdaptToAABB at+0x60. No value is invented for that field or for allocator/later runtime state.

Body construction also starts unattached. Its reviewed constructor/postinit stores cover
the entire 86-byte authored raw payload projection: v65, false flags, zero vectors and two
28-byte blocks whose final float is1. Generic full copy transfers registered values, while
its inherited full class callback does not copy this raw payload from the source. Fresh
unattached body notifications take their early return. The projection remains static evidence,
not a native allocation/readback, proof of later live state or permission to replace a
serialized owner's preserved raw bytes with defaults. Other unregistered fields stay outside
this projection; no full-object memory equivalence is claimed.

Evidence: `tools/data/physical-copy-rev2045.json` records reviewed metadata/code footprints;
`tools/check-physical-copy.py` checks both module hashes, 152 unique sites, 70 vtable slots,
83 code spans, fourteen setters and three factories. The report retains tool/manifest hashes.
`tools/probe-physical-copy.py` exercises 22 isolated SharedBase binding/notification cases
with Python-owned objects, descriptors, counters and callbacks; Engine is checked absent.
Synthetic physical-field traces retain all unrelated bytes, including enum-container pointers,
and preserve the distinct full/patch field lists. They do not execute the Engine setters,
real construction, notification side effects or state buffers. Reports repeat exactly;
generic-copy and collider/body wire cross-checks pass. No new Rust/corpus result is claimed.

Reproduce from the repository root:

```powershell
python -I tools/check-physical-copy.py --game .. --out build/tests/property-set-bounds-development/step1/physical-copy/native.json
python -I tools/check-physical-copy.py --game .. --out build/tests/property-set-bounds-development/step1/physical-copy/native-repeat.json
python -I tools/check-physical-copy-evidence.py --evidence build/tests/property-set-bounds-development/step1/physical-copy
```

The verification summary is in that directory's `verification.json`. Structural rules,
Rust schemas/writers and game inputs remain unchanged. Continue with native recursive template
loading, constructed-owner attachment/resource timing and remaining derived boundary rebuilding.

## Prior checkpoint — generic property copying child 3.1a2p, 2026-11-09

`bCAccessorPropertyObject::CopyFrom` (SharedBase `0x393c0`) is reference reassignment:
retain the source object, release the previous object, then replace object/type pointers.
It does not invoke the object's copy callbacks. This must remain distinct from both accessor
Clone and `bCObjectBase::CopyFrom`. Self-reassignment retains before releasing.

Accessor Clone (`0x394c0`) requires both descriptor and object. Missing either returns an
empty accessor. Otherwise it calls descriptor factory `+0x40`, then the new object's virtual
CopyFrom `+0x68` with false, and wraps the result using native reference ownership. Unlike
`bCObjectBase::Clone` (`0x7c2a0`), this path does not first reject descriptor flag bit0 and
does not guard a missing factory/null factory result before dereferencing the result. These
failure paths are static observations only, never executed. Object Clone checks bit0, the
factory pointer and its result; it also uses CopyFrom(false) after successful allocation.

`bCObjectBase::CopyFrom` (`0x7cf80`) first copies registered descriptors unless destination
type flag bit0 disables that loop. Iteration visits local fields and then parent descriptors
via `+0x18`. Full mode copies all visited fields; true selects only descriptors whose flag
byte `+0x24` has bit1 set (`IsPatchable`, `0xa7fe0`). The descriptor's virtual `+0x58` receives
destination and source. After that loop, false selects OnCopyFrom `+0x70`, while true selects
OnCopyPatchableOnly `+0x78`. This callback selection still occurs with type bit0 set. Exact
base-stub targets may skip a call; Engine import thunks can differ in address while reaching
the same stub. Callback return values are ignored and the wrapper returns enum1. That value
alone is not proof of resource, construction or class-copy success.

Engine PatchEntity's existing-unreferenced-set branch (`0x6af310`) passes true. Collider PS
and nested shape both inherit the base true-return patch-only callback through `0x2a8b3a`.
Consequently this branch does not invoke the full collider callback that appends cloned
shapes; the generic wrapper itself does not clear destination arrays before full copying.
Individual property-descriptor side effects remain a separate dependency, so this is not a
complete claim that live shapes stay unchanged through every patch. No bulk-shape reset or
full clone may be inferred from the shared method name. Mover differs: its patch-only callback
(`0x5d0270`) delegates to its full callback. Ordinary RigidBody inherits the empty full callback
from EntityPropertySet, with no source raw-state copy in that callback; newly constructed raw
state still depends on its real factory and later lifecycle, not a serialized-byte clone.

EntityPropertySet Clone (`0x6b06d0`, inherited by collider/body) invokes accessor Clone, checks
the returned accessor's presence and retains the object before destroying temporary accessors.
This evidence joins the prior nested-shape/backpointer findings without proving actual class
factories, resource loading/cooking, registered setters or final constructed owner bounds.

`tools/check-property-copy.py` pins both module hashes, 37 sites, 18 vtable slots and seven
complete wrapper/callback spans. `tools/probe-property-copy.py` runs 22 isolated SharedBase
cases with Python-owned synthetic types, descriptors, objects, factories and callbacks;
reference callbacks count only, and the real Engine module is checked absent before/after.
Fixtures exercise inherited field order, patch flags, descriptor/type flag differences,
false callback results, no generic reset, clone/ref ownership, missing accessor components,
guarded Object Clone factory failures and accessor reassignment/self-reassignment. Synthetic
property writes/factories are not game class behavior or a runtime collider test. Both reports
repeat exactly and `tools/check-property-copy-evidence.py` verifies the traces. Evidence:
`build/tests/property-set-bounds-development/step1/property-copy/verification.json`.

No Rust schemas, format writers or structural/save rules changed; no new corpus round-trip
or Rust suite result is claimed. Reproduce from the repository root:

```powershell
python -I tools/check-property-copy.py --game .. --out build/tests/property-set-bounds-development/step1/property-copy/native.json
python -I tools/check-property-copy.py --game .. --out build/tests/property-set-bounds-development/step1/property-copy/native-repeat.json
python -I tools/check-property-copy-evidence.py --evidence build/tests/property-set-bounds-development/step1/property-copy
```

## Prior checkpoint — spatial mesh dependencies child 3.1a2k, 2026-11-08

`bounds/spatial.rs::mesh_dependency` checks three complete authored frame lists: Occluder
outer/raw3 with MeshFileName, Room outer/raw3 retaining EnableRelightingGrid/GridSpacing/
ReverbPreset, and Room outer/raw4 with MeshFileName/ReverbPreset. Canonical envelopes,
ordered fields, typed encodings, matching raw/outer versions and complete array/BSP/cell
framing are required before exposing the compiled mesh dependency and stored box. Historical
properties remain exact, without upgrading v3 to v4 or granting donor permissions.

`mesh_header_boundary` checks the complete MS02 property list for one finite ordered
Boundary with bCBox type and 24 bytes. It does not decode or validate the geometry payload
or native loaded state. In particular, a valid early Boundary cannot mask a truncated later
property or duplicate Boundary. The existing GH04/MS02 reader is exposed as
`mesh_lod::cache_boundaries` for read-only comparisons; LOD resolution/save guards are unchanged.
The common bounds inspector continues using the stored spatial diagnostic and remains
approximate. A file/cache box is never silently substituted or unioned as a rebuilt result.

Native refresh is trigger-specific. Both matrix-update callbacks (Occluder `0x677e20`,
Room `0x679930`) require an attached owner; Occluder also skips an empty mesh name.
Mesh setters have corresponding refresh paths. Room `OnPostRead` (`0x67a270`) calls
CreateFromMesh only when SharedBase IsValid rejects its stored box; a valid box skips that
particular refresh trigger. This does not exclude a later matrix/setter refresh.

CreateFromMesh resolves resource type2 and its virtual resource accessor. State0 takes an
error path; states1/2 may QueueData and state3 may CacheResource. Nonzero state is not an
offline proof of loaded geometry. Both classes copy the resource Boundary at +0x70 into
their callback box (Occluder +0x38, Room +0x40). They also consume position/index geometry:
Occluder derives transformed shape data and builds edges/shapes, while Room transforms
positions with owner matrix +0x60, creates planes and passes them to a BSP construction
helper. Merely matching the copied box does not recreate those outputs or portal cells.
The reviewed straight-line Occluder entry clears arrays before resolving the mesh; its
previous callback box is not invalidated by that entry. No failure-state repair is inferred.

Repeated mounted inspection: all 380 frames pass (39 Occluder3, nine Room3, 332 Room4),
with 739 exact typed no-ops and 3092 byte-identical source documents. All 48 available
inline mesh headers match both the corresponding catalogue and stored spatial boxes bit
for bit. The other 332 Room4 dependency names have neither an inline file nor a matching
catalogue key in the mounted mesh scope. No normalization or repair is attempted; missing
offline resources are not proof of a native loading failure. The full 1670-entry mesh
catalogue and all 48 used resource files are reread unchanged.

40 native sites, seven contiguous code footprints and two vtables are pinned. The long
CreateFromMesh spans include split-pdata blocks; this is not an exhaustive indirect CFG,
callee or unwind review. Independent isolated SharedBase IsValid accepts all 380 stored
boxes, including the 332 Room4 boxes without mounted mesh dependencies. No Engine callback,
native BSP reconstruction or in-game behavior was executed.

Four new fixtures cover old/current authored lists, malformed frame/name/raw data, whole
mesh property-list validation, separate candidate boxes, LRENT/TPLE byte preservation and
unchanged retained-peer structural refusals. 337 relevant tests pass (eight geometry, one
existing ignored); Clippy retains 27 library warnings and none for the survey. Evidence:
`build/tests/property-set-bounds-development/step1/spatial-mesh/verification.json`, checked
by `tools/check-spatial-mesh-evidence.py`. Reproduce with built `spatial_mesh_survey.exe ..`
into survey.json and `tools/check-spatial-mesh.py --game .. --survey <evidence>/survey.json
--out <evidence>/native.json`; repeat both, capture the four relevant Cargo suites and
Clippy into tests.txt/clippy.txt, then run the evidence checker. No game files changed.

## Prior checkpoint — non-corpus editor callbacks child 3.1a2j, 2026-11-08

The six reviewed editor/brush/dummy classes are absent from all 188762 property sets on
53073 non-root owners in 3092 mounted documents. This establishes absence only; no complete
schema or authoring policy follows. Earlier contribution profiles remain unchanged.

`eCEditorEntityPropertySet::GetBoundary` (Engine.dll `0x6af670`) invalidates a temporary
box, not its caller's output. The exact base-vtable path reads the attachment pointer at
`+0x10`; derived classes use virtual `GetEntity` at `+0xf8`. The temporary may copy owner
`+0xa0`, subject to the checked attachment/state branch. This address matches the
GeometryEntity local-node getter; DynamicEntity's local-node getter instead returns `+0x1a8`.
No generic mapping to a serialized DynamicEntity box is established here.

The callback initializes a static **+/-100 cm** fallback and caches its volume. It writes
that fallback to the output when the temporary is invalid, has ordered zero volume, or
has ordered volume equal to the fallback. This is volume equality, not box equality.
For unequal or unordered volume the callback returns **without writing its output**;
it never copies the nondefault owner temporary into the output. Consequently a caller's
output initialization is a required dependency. The inspector's unresolved +/-50 cm
diagnostic cube is separate and is not evidence of this native fallback or a complete result.

Six native vtables are checked: Engine Editor/VegetationBrush and Game Editor/DummyVisualBase/
EntityDummyVisual/PropertyDummyVisual. The four Game classes share forwarding thunks to
the Engine editor callback and base owner getter. All six inherit the base false IsVisual
callback. This static dispatch finding does not extend the authored schema catalogue.

`eCVegetationBrush_PS::GetBoundary` (`0x70b2c0`) reads Mode data at `+0x28`: numeric1
selects RubberRadius at `+0x108`, every other value selects Size at `+0x50`. The full value
is used as the radius on all three axes, without halving or testing Shape. Negation uses
sign-bit xor. There are no finite/nonnegative checks in this callback; no numeric authoring
domain is inferred. Editor's writer emits own version1 plus base version2/enable flag,
while Brush writes only version1; readers consume those version words without establishing
full property schemas or native construction from a synthetic frame.

`tools/check-editor-boundaries.py` pins 40 sites, six complete function ranges and six
vtables. The native report and mounted absence census repeat exactly. Three regressions
retain incomplete diagnostics beside a valid Effect and across LRENT/TPLE readback,
distinguish diagnostic/native fallback cubes, and refuse structural mesh changes with
every retained editor peer without mutation. Fixture field lists are explicitly synthetic,
not accepted schemas. Clippy retains the same 27 library warnings and none for the new
survey. No contribution decoder or structural class was enabled.

Evidence: `build/tests/property-set-bounds-development/step1/editor-callbacks/verification.json`;
validated by `tools/check-editor-boundary-evidence.py`. Reproduce native reports with
`tools/check-editor-boundaries.py --game .. --out <evidence>/native.json`, run the built
`editor_boundary_survey.exe ..` into `survey.json`, and repeat both. Capture targeted
`cargo test -j 2 -p risen-formats --test property_sets editor_bounds` and
`cargo clippy -j 2 -p risen-formats --example editor_boundary_survey` into tests.txt/clippy.txt.
No Engine callback execution, game write, launch or runtime result.

## Prior checkpoint — navigation callbacks child 3.1a2e, 2026-11-08

`bounds/navigation.rs` models five native callbacks on the existing strict authored schemas:
NavOffset, NavZone, NegZone, NavPath and PrefPath. It does not reconstruct loaded XNAV state,
prove polygon/path validity or enable structural navigation/retained-peer edits.

All five callbacks Clear the output to the origin first, even for empty arrays. NavOffset
also explicitly merges origin, then the first three position floats of each 28-byte OffsetPose
motion. Rotation, OffsetCircle and AniDirection are not read by GetBoundary; strict frame
inspection still validates their encodings, without deriving a new construction policy from them.
NavZone and NegZone merge Point xyz values with stride12. Their scalar Radius, RadiusOffset,
costs and height/link tolerances do not expand this callback's contribution.

NavPath uses Point +0x28 and Radius +0x40; PrefPath uses Point +0x28 and PointRadius +0x40.
Each point becomes a full three-dimensional SetBox(center,radius) before merging. There is
no flattened Y, UnlimitedHeight or scalar PrefPath Radius branch in these callbacks. Native
indexes radii by point count without a local cardinality test; this inspection profile requires
exact count pairing, finite nonnegative radii and valid finite computed boxes. Short or extra
arrays, malformed schemas/typed values, negative radii and overflowing extents stay incomplete.
The existing NavPath42/43 frames share this contribution; raw date bytes are not interpreted.

SharedBase Merge(point/box) replaces only on a strict endpoint comparison. Equal values keep
the earlier bits, so the model uses explicit comparisons rather than generic min/max tie choices.
In particular an initial positive zero survives merging negative-zero points or zero-radius boxes.
Every contribution still includes origin, including off-center points and all-negative paths.

The native checker pins 27 sites and five boundary vtables: origin initialization, array
pointers/counts/strides, three-dimensional SetBox dispatch and strict Merge comparisons.
Twelve explicit probe inputs are shared with the Rust example; the independent native results
come from isolated SharedBase Clear/SetBox/Merge calls and match all output float bits.
No native Game callback, XNAV loading or runtime traversal is executed.

Repeated mounted evidence covers all 3882 sets on 3092 unchanged documents: 1359 NavOffset,
1117 NavZone, 116 NegZone, 1209 NavPath and 81 PrefPath. All frames and contributions are accepted;
18 NavPaths retain wire42 and 1191 wire43. Of 3769 layer contributions, 2537 match stored local
boxes exactly; 1232 differences remain unrepaired per-set-versus-owner observations (1219
NavOffset, 12 NavZone and one NegZone). No stock origin-only callback is present. Empty arrays,
zero signs and malformed geometry are fixtures, not stock construction or runtime successes.

Six tests cover motion metadata, point-only zones, both Path frames, full3D radii, layer/template
readback, empty/zero cases, masked refusals and unchanged structural rejection for all five peers.
301 targeted tests pass, one existing ignored; Clippy retains 27 library warnings. Evidence:
`build/tests/property-set-bounds-development/step1/navigation-callbacks/verification.json`,
validated by `tools/check-navigation-boundary-evidence.py`; native/survey reports repeat exactly.
Task2.4 graph/cache/authoring work remains open. No installed-game writes or runtime claim.

Reproduce with the built `navigation_boundary_survey.exe ..` redirected to `<evidence>/survey.json`,
then `tools/check-navigation-boundaries.py --game .. --survey <evidence>/survey.json --out
<evidence>/native.json`; repeat to `*-repeat.json`. Capture Cargo `test -j 2 -p risen-formats
--lib --test bounds_collision --test property_sets` and `clippy -j 2 -p risen-formats --lib
--example navigation_boundary_survey` into `tests.txt`/`clippy.txt`, then run the evidence checker.
Use low inherited process priority for builds and corpus scans.

## Prior checkpoint — spatial callbacks child 3.1a2d, 2026-11-08

`bounds/spatial.rs` models WeatherZone authored geometry and reads cached Occluder/PortalRoom
boxes as explicitly approximate diagnostics. These classes receive no structural edit profiles.
Weather requires its two-byte raw payload v1 and unique canonical consumed Shape/outer fields;
this is selected-input inspection, not a full weather-schema or script/environment review.

Weather Shape reads the enum value at native +0x28 (container accessor +0x20). Shape0/2
use OuterRadius +0x34 and Shape1/3 use OuterExtends +0x44. Circle and rectangle replace
the final min/max Y with initial signed g_fHuge (bits 0x5d5e0b6b); sphere/box retain all axes.
Box dimensions are widening extents, not full sizes divided by two. Inner dimensions, environment,
enabled state, scripts, owner pose and finite rectangle outer Y do not select this callback's
final interval. Negative/invalid final extents, missing/duplicate/wrongly typed fields and
unreviewed shapes stay incomplete. Unused numeric bits are preserved rather than normalized.
Native SetBox/Widen subtract from an origin box; unary negation would give different zero signs.

All 88 mounted weather Shape containers use version 201. Native Shape's property-type dispatch
is pinned through its member offset and container vtable to Read 0x943a0 / Write 0x94330.
Write emits u16 201. Read consumes the u16 without testing it, then copies four value bytes
to container +8. The new canonical-input profile accepts 201 only; other headers remain
incomplete as an inspector policy, not a claim that native rejects them. Fixture headers
follow the native writer. Original historical fields and enum numbers remain untouched.

Occluder v3 OnRead stores the box after a u32 version into +0x38; GetBoundary copies it.
Its v2 prefix is read into a stack temporary and does not establish that field, so the
diagnostic rejects v2 even though the existing reference layout can parse its entire payload.
PortalRoom v3/v4 OnRead stores the prefix box into +0x40 and GetBoundary copies it; versions
before 2 invalidate it. Full reference-layout parsing validates the remaining arrays, nested
BSP and PortalCell/proxies before exposing a cached box; incomplete/trailing data refuse.
Opaque BSP numbers not consumed by the boundary callback keep their original bits.

The stored box cannot prove the loaded contribution. Occluder OnUpdatedWorldMatrix rebuilds
from a nonempty MeshFileName; PortalRoom calls CreateFromMesh, which can replace +0x40 from
the resolved mesh resource boundary. All 380 mounted owners have nonempty mesh names.
The inspector merges available cached boxes diagnostically but always sets approximate,
including when the raw cache matches the owner's local box. Resource/cache agreement and
rebuild dependencies are still required before any exact/structural policy for these classes.

Repeated native evidence pins 44 sites and three boundary vtables, including u32 raw versions,
array strides, callbacks, matrix-change rebuilds and the Shape container reader/writer chain.
Twelve isolated SharedBase SetBox/Widen probes agree with Rust bit-for-bit for all four shapes,
zero signs, overwritten rectangle Y, large finite extents and invalid negative dimensions.
No Engine callback, native BSP loader or in-game test is executed.

The repeated census preserves all 3092 mounted files exactly. Weather: 86 layer/2 template,
two Shape0, five Shape2 and 81 Shape3, all accepted. Every layer weather contribution matches
its stored local box. Shape1 has fixture/native arithmetic evidence only. Cached diagnostics:
39 Occluder v3, nine PortalRoom v3 and 332 v4; all caches accepted but still approximate.
All occluder boxes and 217 room boxes match stored local extents; 124 room differences remain
unrepaired observations of per-set contributions versus authored aggregate state.

Evidence: `build/tests/property-set-bounds-development/step1/spatial-callbacks/verification.json`,
checked by `tools/check-spatial-boundary-evidence.py`. Native/survey reports repeat exactly;
295 targeted tests pass, one existing ignored; Clippy retains 27 library warnings. Six tests
cover weather inputs, signed zero, unused bits, cache layer/template readback, legacy refusal,
all truncated fixture prefixes and nested BSP/array validation. No installed-game writes.

Reproduce with `tools/check-spatial-boundaries.py --game .. --out <evidence>/native.json`
and `rust/target/debug/examples/spatial_boundary_survey.exe ..` redirected to `survey.json`;
repeat to `*-repeat.json`. From `rust/`, capture `cargo test -j 2 -p risen-formats --lib
--test bounds_collision --test property_sets` and `cargo clippy -j 2 -p risen-formats --lib
--example spatial_boundary_survey` into `tests.txt`/`clippy.txt`, then run the evidence checker.
Use low inherited process priority for builds and corpus scans.

## Prior checkpoint — short callbacks child 3.1a2c, 2026-11-08

`bounds/simple.rs` adds read-only contributions for eight classes: AreaBox, dynamic/static
point lights, static ambient light, directional light, hemisphere, skydome and precipitation.
Only unique canonical consumed fields are required; this is not a strict complete schema
or a new donor profile. Missing fields receive no assumed native defaults. Raw data and all
unconsumed properties remain untouched. The native catalogue still calls these bodies custom;
that classification describes dispatch rather than whether an inspector decoder exists.

Area_StringProperty copies six AreaBox/bCRange3 floats at +0x20. PointLight uses Range
at +0x88 and local Offset at +0x8c; it does not use WorldOffset. StaticAmbientLight and
StaticPointLight use Range +0x44 and Offset +0x4c. All three call bCBox::SetBox(center,radius),
giving center minus/plus Range; invalid/negative/nonfinite or overflowing boxes stay incomplete.
DirectionalLight and Hemisphere use initial SharedBase g_fHuge (bits 0x5d5e0b6b, about 1e18).
Skydome and Precipitation use a separate +/-1e10 literal (bits 0x501502f9). Neither is infinity.
Their callbacks ignore properties, enabled flags and owner pose; later world transforms are separate.

Attached layer RigidBody GetBoundary (0x658820) adds no box when HasVisual is true or native
type14 collider exists. Otherwise it clears the box to the origin. The inspector requires
the strict reviewed body schema and proven owner predicates; unknown visual state without
a collider stays incomplete. Context-free/template body inspection retains its prior refusal.
Mass, PhysicsEnabled and raw interpolation state do not select this contribution. A body-only
zero-point result does not authorize last-source structural operations.

Billboard previously used hypot, which can avoid overflow that occurs in native f32 squares.
It now follows bCVector2::GetMagnitude: sqrt(size.x*size.x + size.y*size.y), then multiply by
0.5, with separate f32 rounding. Nonfinite intermediate magnitude or final extent makes the
result incomplete. Decal now also checks its computed box before union, preventing a valid
Effect from masking overflow. Six tests cover the new callbacks, malformed fields, suppression,
overflow refusals and layer/template billboard plan/reparse. Templates carry properties and a
reported derived box; they do not serialize an LRENT-style local_box field.

Strip's existing initial OffsetLeft/OffsetRight model is confirmed for fresh project reads:
OnRead (0x6fef60) reads only the two-byte version and resets history count +0xe8 to zero at
0x6fefa5. CalculateExtents then has no history, so GetBoundary merges the two offsets.
A live populated strip instead transforms its history extents by the inverse owner matrix;
the authored calculation is not proof of live trail bounds or old-save loading.

Repeated native evidence pins 36 sites and nine callback vtables. Eight isolated SharedBase
billboard probes match Rust bit-for-bit, including native overflow and subnormal arithmetic;
a native center/radius probe verifies the light-box operation. No Engine callback is executed.
The repeated mounted census preserves all 3092 original documents exactly: 2762 contributions
across eight classes, all 4919 layer RigidBodies suppressed, 998 template body contexts unproven,
7154 billboard radii and 215 two-byte Strip payloads. All stock billboard radii match the prior
hypot calculation; the overflow correction is fixture evidence. No stock body-origin case is
claimed. Per-contribution stored-box differences are observations, not repaired aggregate extents.

Evidence: `build/tests/property-set-bounds-development/step1/short-callbacks/verification.json`,
checked by `tools/check-short-boundary-evidence.py`. Native and survey reports repeat exactly;
289 targeted tests pass, one existing ignored; Clippy retains 27 library warnings.
No installed-game writes, runtime result or structural class-policy expansion.

Reproduce from the repository root with `tools/check-short-boundaries.py --game .. --out
<evidence>/native.json` and `rust/target/debug/examples/short_boundary_survey.exe ..` redirected
to `<evidence>/survey.json`; repeat to `*-repeat.json`. Capture Cargo output from `rust/`:
`test -j 2 -p risen-formats --lib --test bounds_collision --test property_sets` in `tests.txt`
and `clippy -j 2 -p risen-formats --lib --example short_boundary_survey` in `clippy.txt`.
Run the evidence checker and use low inherited priority for corpus/build jobs.

## Prior checkpoint — attached-owner collider child 3.1a2b, 2026-11-08

`bounds::layer_bounds_with_loader` supplies the serialized layer owner's world matrix to
the read-only collider callback model in `bounds/collider.rs`. Existing object/template
inspection and structural planning retain their previous context-free refusals. This is
the boundary callback on authored inputs, not proof of runtime cooking or owner edit eligibility.

Engine `eCCollisionShape_PS::GetBoundary` (0x652b00, checked PS slot +0x240) first tests
the template-attachment flag (IsTemplateEntityAttached, 0x6b0190), owner pointer and HasVisual.
An attached nonvisual owner merges
all primary shapes' stored outer boxes (+0x6c), including disabled/nonoverriding shapes.
It then computes `(world[0]^2 + world[1]^2) + world[2]^2` with separate f32 instructions.
If `abs(squared - 1) < g_fEpsilon`, scaling is bypassed; initial epsilon bits are
0x3727c5ac (1e-5). Otherwise the factor is sqrt(squared), with an exact sqrt==1 skip.
`bCBox::Scale(float)` multiplies all six merged coordinates about the origin. It is not
a max-axis bound, a centered-box expansion or the later entity world transformation.
The visual branch merges only OverrideEntityAABB==1 shapes without this scaling.

The world row is proven by GetWorldMatrix (0x6aaff0, +0x60) and Geometry OnRead
(0x6a8a06/0x6a8a0d). Other rows, the local matrix and translation do not select the factor.
The model accepts zero/reflected/nonuniform first axes where the callback arithmetic is
finite; this is not permission to construct such physics owners. Nonfinite/overflowing
bases or output boxes refuse the exact contribution. Strict schema checks prevent a
legacy/trailing array, malformed field list or absent override metadata from becoming exact.
Unknown visual predicates and other incomplete sources cannot be masked by valid constants.

Native byte evidence pins 32 sites, module hashes and the callback vtable. Twelve isolated
SharedBase sqrt/fabs/box-scale probes match the Rust model bit-for-bit, including both sides
of the epsilon boundary and subnormal squared arithmetic. The Engine callback is not executed.
Four tests cover scaling, union order, retained constants, visual overrides, unknown/malformed
inputs, context absence, overflow, exact source readback and unchanged structural refusals.

The repeated mounted census covers 3092 byte-identical documents and all 20228 collider
owners: 18936 layer and 1292 template. Layer outcomes: 189 nonvisual valid contributions,
359 visual overriding contributions and 18388 suppressed contributions. All 189 nonvisual
owners have unit scale and exactly matching stored local boxes; there is no stock nonunit
nonvisual case. Nonunit evidence is fixtures plus native arithmetic, not stock operations.
Seven nonvisual template owners retain unavailable attached-owner context. The census also
records occurrences of 32 native custom-body classes; that list is not a classification of
all remaining bodies as implemented or unreviewed by the inspector.

Evidence: `build/tests/property-set-bounds-development/step1/owner-context/verification.json`,
checked by `tools/check-collider-boundary-context-evidence.py`. Native/survey reports repeat
exactly; 283 targeted tests pass, one existing ignored, Clippy retains 27 library warnings.
No structural geometry profile, last-source rule, installed-game write or runtime test follows.

Reproduce from the repository root with `tools/check-collider-boundary-context.py --game ..
--out <evidence>/native.json` and `rust/target/debug/examples/collider_boundary_survey.exe ..`
redirected to `<evidence>/survey.json`; repeat both to `*-repeat.json`. Build the example
and capture `cargo test -j 2 -p risen-formats --lib --test bounds_collision --test property_sets`
and `cargo clippy -j 2 -p risen-formats --lib --example collider_boundary_survey` in
`tests.txt`/`clippy.txt`, then run the evidence checker. Use low inherited process priority.

## Prior checkpoint — LOD child 3.1a2a, 2026-11-08

`bounds::mesh_lod` and `GameVfs::mesh_lods` establish the native mesh resource chain for
the mounted authoring profile. `object_bounds_with_loader` consumes that checked proof;
`property_sets::Resources` carries it into structural planning and `document::Plan` retains
its dependencies through merges. The closure-only `object_bounds` API still treats a
primary L01 header as approximate. No caller can construct a checked chain from an arbitrary box.

### Native rule and conservative profile

Engine SetMeshFileName (0x5c5c20) clears four resource slots, splits the filename, compares
the final three stem bytes with case-sensitive `L01`, then formats sequential L01–L04 names.
It stops at the first unavailable resource. GetBoundary (0x5c5b80) merges the loaded slots.
Native SplitVirtualPath removes the last extension, not the first dot: `model.detail_L01.xmsh`
is a LOD name; bare `model.detail_L01` has stem `model` and is not. Mesh loading forces
`._xmsh`. Resource cache identities use ASCII case folding, independently of the L01 test.

GetResource (0x681980) first returns a cached header; LoadResources (0x686690) establishes
that header state before inline loading. Therefore an inline file alone does not establish
the loaded boundary. This supported authoring profile requires one unique mounted mesh and
one cache entry per used level, finite valid boxes with bit-identical Boundary values,
reviewed GR01MS02/eCMeshResource2 headers and exact cache archive framing/round trip.
The first level missing from both sources stops enumeration. One-sided absence, differing
boxes, malformed headers, duplicates or ambiguous basenames refuse. ASCII stems exclude
unreviewed formatting/volume tokens. This conservative agreement policy does not assert that
all engine resource states behave like a freshly loaded inline file.

The catalogue and scoped mesh basename index are immutable snapshots; indexing retains all
duplicate candidates, and parsed assets/absences are cached only within that snapshot. Before
any final output, a fresh VFS/index rechecks mountlist bytes, cache identity/bytes, every used
resource identity/whole-file bytes and the first stopping absence. Guards from different
chains all survive plan merges. Resource/cache changes in the composed transaction refuse;
unrelated document edits remain allowed. A fifth file does not extend a four-slot chain.
Cache-wide checks deliberately refuse even unrelated cache changes after planning.

### Evidence and practical limits

`step1/lod/verification.json` under `build/tests/property-set-bounds-development` checks
three byte-identical report pairs: 25 pinned native sites with module hashes, nine actual
native path-split calls and the mounted survey. The isolated path probe loads only
SharedBase/FFC/FileSystem2, uses an empty in-memory volume and mounts no game data; it does
not launch Risen or exercise runtime rendering. Stock system version.dll is preloaded to
avoid the game's mod-loader proxy.

All 3092 source documents round-trip exactly and are re-read after the audit. All 1819
L01 owners obtain resource proofs across 389 unique chains (47 one-level, 335 two-level,
seven three-level). 149 chains/153 owners extend the primary; no stock four-level chain
exists in this corpus, so native pins and fixtures cover the four-slot cap/first-gap rule.
This is a resource-boundary census, not proof that every owner composition accepts edits.

The bounded staged sample changes only mesh filename case while preserving the L01 suffix,
then saves/reads/restores one real layer. Six candidates with peers outside the reviewed
visual family are excluded before sample selection, not counted as operation refusals.
Two real-template candidates still refuse `bounds change with native collider AABB adaptation
is unsupported`; no successful stock-template transaction is claimed or policy weakened.
Synthetic header fixtures cover LRENT/TPLE installed and standalone save/read/restore modes;
these fixtures are not complete renderable meshes and are never installed in the real game.
Thirty late-change cases refuse atomically, including merged distinct chains, before backups
or output directories. Tests also cover malformed resources, disagreement, ambiguity,
first-gap/max-four naming, unrelated composition and ignored fifth files.

296 targeted tests pass (one existing ignored); Clippy retains 27 library warnings and no
LOD-example warning. No installed-game writes, launch, runtime test or save compatibility claim.
The complete repeat was run only after a successful release build. An earlier interrupted
repeat, started before its build completed, was discarded; the Windows executable lock
blocked that build. Use direct Cargo exit status: `cmd start /wait` masked that failure.

### Reproduce this checkpoint

From `rust/`, build `cargo build --release -j 2 -p risen-formats --example mesh_lod_survey`
and wait for a successful completion before launching the example. From repository root:

```powershell
python -I tools/check-mesh-lod.py --game .. --out build/tests/property-set-bounds-development/step1/lod/native.json
python -I tools/probe-mesh-lod-names.py --game .. --out build/tests/property-set-bounds-development/step1/lod/names.json
.\rust\target\release\examples\mesh_lod_survey.exe .. build/tests/property-set-bounds-development/step1/lod/stage > build/tests/property-set-bounds-development/step1/lod/survey.json
python -I tools/check-mesh-lod-evidence.py --evidence build/tests/property-set-bounds-development/step1/lod
```

Repeat each report to its `*-repeat.json` name. Capture direct Cargo output from `rust/`
for `test -j 2 -p risen-formats --lib --test bounds_collision --test document --test property_sets --test vfs`
in `tests.txt` and `clippy -j 2 -p risen-formats --lib --example mesh_lod_survey` in `clippy.txt`.
Run heavy jobs with low inherited priority. Do not overwrite older completeness evidence.

## Prior checkpoint — 3.1a1, 2026-11-08

The native type-getter catalogue contains ten DummyCollector classes which do not inherit
eCEntityPropertySet. Their +0x240 entries are not PS boundary callbacks. The boundary catalogue
now checks x64 RTTI base lists before interpreting PS slots, leaving these entries explicitly
outside the PS classification. No serialized corpus owner uses those collector classes.

Native HasVisual calls PS slot +0x128. Of 77 exported PS vtables, 63 predicates return false,
11 true, Billboard returns !EditorBillboard, and FreePoint/Anchor depend on application state.
The missing exported vtable and ten non-PS classes have no predicate classification.
Interaction returns true; Particle returns false. Missing, duplicate, wrongly typed or
noncanonical EditorBillboard values stay unknown. A proven true peer dominates unknowns.
`visual_presence` is used by both conditional collider and circle boundary inspection.

The catalogue now has 34 base-invalid callbacks, five zero-point callbacks (including Arena),
three constant boxes (WaterZone +/-1; FreePoint/Label +/-50), 35 custom callbacks, ten non-PS
classes and one missing exported vtable. These numbers supersede the recovery snapshot below.
Constant-callback decoding does not make new owner compositions editable.

Static-circle inspection checks the strict schema and paired count/Offset/Radius arrays,
includes the origin, expands X/Z by each radius and uses the center's exact Y for both bounds.
Native HasVisual suppresses the entire contribution. EnabledAsObstacle is not consulted by
this callback. Nonfinite, overflowing, negative-radius and mismatched cases remain approximate.
The existing structural planner still refuses any bounds change beside a collision circle.

Two incomplete contribution paths are now explicit correctness refusals:

- The nonvisual collider branch applies an owner-dependent world-basis scale factor. This
  object-only inspector has no owner matrix and must not certify its raw outer box as exact.
  Unknown visual predicates and missing override metadata cannot be masked by another box.
- SetMeshFileName recognizes an L01 stem, forms `%sL%02u%s`, loads up to four resources and
  stops at the first unavailable one. GetBoundary merges all loaded resource boxes. The
  then-current single-header loader did not establish this chain or final-save dependencies,
  so L01 candidates remained approximate, including a conservative lowercase suffix check
  corrected by the native path/string review in 3.1a2a above.
  The base box remains available diagnostically; geometric plans refuse before mutation.

The mounted audit covers 188762 sets across 70 serialized classes on 3092 unchanged documents.
Only legacy Focus lacks a native class entry (35 sets); no non-PS collector appears. Among
owners with sets, 38411 prove HasVisual true, 14209 false and 452 remain unknown. The old
shortlist differs for 9894 owners, including 35 with collider/circle-dependent bounds.
All 15337 circle geometries replay exactly through the reviewed local calculation; 15298
owners actually suppress that branch by HasVisual and 39 do not. This is an offline callback
model, not native execution. The audit identifies 1819 LOD candidates and 25757 other mesh names.
The original aggregate audit remains 50233 exact unions, 171 strict supersets and two
non-supersets; no historical box is repaired or normalized.

Evidence: `build/tests/property-set-bounds-development/step1/completeness/verification.json`,
checked by `tools/check-property-set-bounds-evidence.py`. Catalogue/native/audit reports repeat
byte-identically; 51 native sites and module hashes are checked. 273 targeted tests pass,
one existing ignored; Clippy retains 27 library warnings and no audit-example warning.
Layer/template tests retain exact Effect save/readback/restore and last-source refusals,
and refuse the new incomplete LOD/nonvisual-collider paths without changing inputs.
No installed-game writes, launch, runtime test or old-save compatibility claim.

## Historical recovery checkpoint — 2026-11-08

The 2026-11-06 goal session stopped at the usage limit after beginning task 3.1a,
after the navigation pipeline checkpoint. Its last message concerned the omitted
gCEffect_PS origin contribution. The source correction, native boundary catalogue,
two bounds tests and initial test output survived; the diary still ended at navigation.
This checkpoint verifies that work and adds a layer/template transaction regression.

`bounds::object_bounds` now merges the four byte-checked native zero-point callbacks
(gCEffect_PS, gCDynamicCollisionCircle_PS, gCNavHelper_PS, eCSpeedTreeWind_PS).
An off-center visual therefore includes the origin. Known base-invalid callbacks
remain distinct from missing or unreviewed handlers. Unknown handlers and incomplete
known contributions mark the result approximate even when another contribution is valid.
No new class or owner composition becomes editable merely through this calculation.

The structural planner separately refuses a zero-point-only result. The new regression
changes a mesh next to a retained Effect in both LRENT and TPLE, checks its bounds and
unchanged Effect frame, saves/reads/restores in a temporary game-shaped tree and verifies
exact restoration. Removing the last mesh refuses for both formats without altering inputs.

## Native and mounted evidence

`check-property-set-bounds.py` pins 27 sites: native PS union, invalid contribution handling,
fallback, parent/child propagation and matrix storage. The empty native fallback is a
radius-1 box around the entity's local translation. The inspector's diagnostic radius-50
cube is approximate and is not authorization to write such a fallback.

`check-property-set-boundary-catalogue.py` checks module hashes and 88 native class vtables:
34 base-invalid, four zero-point, 49 custom handlers still unreviewed and one class without
an exported vtable. Only the constant callback classifications are consumed by the fix.
The checked-in catalogue and regenerated report are byte-identical.

The read-only aggregate audit repeats exactly on 3092 unchanged mounted documents:
412 layers / 50406 non-root entities, 50233 exact aggregate unions, 171 strict supersets
and two non-supersets. These are serialized aggregate observations, not complete
reconstructions of PS/resource contributions or permission to normalize historical boxes.

Evidence: `build/tests/property-set-bounds-development/recovery-20261108/verification.json`.
Native, catalogue and aggregate reports match the interrupted session byte-for-byte.
Current targeted tests: 151 library + six bounds + 111 property-set tests pass, one ignored.
Current Clippy library/example run passes with 27 library warnings; this differs from the
older recorded count of 29 and is not claimed as a warning cleanup. Navigation schema,
navigation dependency and PhysicsScene evidence checkers also pass on their saved reports.
No installed-game writes, launch, runtime check or existing-save compatibility result.

## Anchor seed and runtime membership — 2026-11-08

`gCAnchor_PS::GetBoundary` (Game.dll `0x7a66f0`, vtable `+0x240`) starts with
`SetBox(origin, 300)` and an explicit origin merge. It then iterates runtime Interaction
pointers (`+0x40`, count `+0x48`, stride8), obtains each geometry entity and merges its
**world position directly**, without an inverse-owner transformation. The callback does
not read AnchorType, MaxUsers, PatrolIndex or its bool argument. These three fields do
not establish an empty list, even at MaxUsers=0.

Current `OnWrite` (`0x7a6370`) emits only u16 version2. `OnRead` (`0x7a6390`) consumes
additional legacy input only for version1 into temporary storage that is then discarded;
it does not reconstruct the current list from v2 data. This diagnostic profile accepts
only the already reviewed outer2/wire2 three-field schema, not legacy v1 input.
`GetInteractPoints` (`0x7a68d0`) exposes the runtime array. `SetAnchorPoint` (`0x8bf640`)
removes/adds its Interaction to the old/new Anchor's array; Anchor's listener registers
with NavigationAdmin and updates associated Interactions. Rebuilding this runtime
membership or proving its final bounds is still open. Mere absence of authored GUID
links cannot substitute for it.

Anchor `IsVisual` (`0x7a67b0`, vtable `+0x128`) queries application virtual state and,
on the GameApp branch, runtime debug state. Its existing unknown classification remains.
`bounds/anchor.rs::seed_boundary` checks the strict schema before providing the known
`[-300,-300,-300,300,300,300]` seed. The aggregate always stays approximate, also with
another visual/Effect, and malformed Anchor data supplies no seed. Existing structural
class/peer refusals are unchanged. This is a known partial contribution, not a complete
local box; it must not replace any stored owner box.

`check-anchor-boundaries.py` pins 23 native sites, eight complete function ranges and both
vtable slots; isolated SharedBase SetBox/Merge returns the same seed bits as Rust. The
repeated mounted survey accepts all 238 Anchors (229 layer, nine template) on 3092 exact
documents and confirms all remain approximate with unknown standalone visual predicates.
145 have MaxUsers=0. One layer box equals the seed; 228 are supersets, retained without
repair. There are 231 Anchor-only compositions, four with Billboard and three with
AIZone/Arena/NavZone. None of these observations proves the complete runtime list.

Three fixtures cover layer/template byte-identical readback, zero users, six malformed
frames, union with a larger visual and retained incompleteness; the prior visual-edit
refusal fixture now includes Anchor. 304 relevant tests pass (one ignored); Clippy keeps
27 library warnings and none for the new example. Native/survey reports repeat exactly.
Evidence: `build/tests/property-set-bounds-development/step1/anchor-callback/verification.json`,
validated by `tools/check-anchor-boundary-evidence.py`. No installed-game write or launch.

## Particle and SpeedTree dependencies — 2026-11-08

`eCParticle_PS::GetBoundary` (Engine.dll `0x5d9720`) jumps to `CalcExtents` (`0x5d8410`).
Instanced (`+0x29d`) can select a ParticleModule master and return its owner's virtual
boundary. Otherwise the callback examines the live particle buffer (`+0x388`, count
`+0x390`, stride0xd0), filters its runtime records and merges accepted position-minus/
plus-extent points. A valid world-coordinate result is transformed by the inverse owner
matrix. No accepted live particle produces an origin point. StartSize, emitter shape,
Enabled or MaxNumParticles alone do not establish the current result.

OnRead (`0x5d9e10`) reads the five scale streams then calls ResetBuffers and Reset;
Reset (`0x5d7ab0`) clears the live count. Native SharedBase SetBox confirms the all-positive-
zero empty result. This proves only the fresh noninstanced/no-particle branch, not warmup,
master registration or subsequent processing. General Particle diagnostics remain approximate
and supply no guessed authored extent. Seven of the 4144 stock sets are Instanced.

The native Float/Vector/Color scale readers distinguish version1 arrays from all other
versions' discarded byte blocks. Version1's current writer stores byte count followed by
key count and raw keys (strides8/16/20); zero bytes omit the key count. The copy string
walker now handles the legacy branch correctly and refuses inconsistent version1 byte/key
counts. This conservative consistency rule does not claim the native reader checks the
declared byte count: native readers consume the key count times stride. Original curve
bytes, including discarded legacy blocks, are never rewritten or normalized.

The old Testlevel_Philipp_02 v2 payload still declares 45 tail bytes but retains 38. Its exact
reference-only exception in `strs/coverage.rs` is unchanged. All 4143 v3 copying layouts
pass, while the one truncated v2 copying layout still refuses. No general truncated-blob
fallback or new Particle edit profile was introduced.

`eCSpeedTree_PS::GetBoundary` (`0x6e9390`) resolves resource type6 from its ResourceFilePath,
caches the pointer at `+0x38`, then copies the resource's `+0x58` Boundary only when the
resource state at `+0x38` is nonzero. Otherwise the contribution is invalid. ResourceModule
checks its resource catalogue first; cached headers have state1. The `Boundary` registration
and import wrapper destination confirm `+0x58`. The compiled extension is `._xspt`.
The separate `eCSpeedTreeBBMesh_PS` callback uses a mesh resource box and remains unmodeled.

`bounds/tree.rs` validates the three observed tree field frames (including historical
AmbientEnvironment and optional LoDFactor), canonical consumed values and raw `[1,0,2,0,bool]`.
It reads strict GR01ST01 inline resource headers: offsets/sizes, resource envelope201,
the unique Boundary field, payload version201 and exact SPT byte-count framing. The SPT
content/date stay opaque. A separate strict GH04/ST01 catalogue reader preserves raw
flags/dates, rejects duplicate folded keys and verifies exact archive round trips.

General tree inspection can now include the inline box, but always remains approximate:
the Loader header alone cannot prove native cached/loaded state. No new structural class,
owner eligibility or final-save policy follows from this diagnostic support.

Mounted evidence: all 41 tree file Boundary values match their 41 catalogue entries bit-for-
bit; 39 authored names serve 5713 sets (5674 layer, 39 template). 4616 layer boxes match the
resource and 1058 differ due to other/authored state; none is repaired. Particle/tree/BB
fields pass 424796 exact typed no-ops on 3092 byte-identical source documents. All 9857 Particle/
tree diagnostics remain approximate. Reports repeat exactly; 37 native sites, 12 full reviewed
function ranges and 3 vtables are pinned. 309 tests pass (one ignored); Clippy retains 27 library
warnings and none for the example. Five fixtures cover strict malformed/truncated headers,
cache keys, layer/template readback, partial aggregates, legacy curves and retained-peer
structural refusals. The earlier exact short-tail regression still passes.

Evidence: `build/tests/property-set-bounds-development/step1/runtime-callbacks/verification.json`;
`tools/check-runtime-boundary-evidence.py` checks its reports and logs. No game write or launch.

## Animation, BodyPart and tree billboard mesh — 2026-11-08

`eCAnimation_PS::GetBoundary` (Engine.dll `0x4d5280`) optionally calls virtual `+0x270`
(`OnUpdateInternals`) when its bool argument is 1. It uses a current pose only with a live
actor pointer and a non-sentinel, non-point pose box. The normal branch merges this pose,
the fallback at `+0x108` and the runtime BodyPart list (`+0x1b0`, count `+0x1b8`). The
other branch (runtime flag bit2 or nonzero static-pose array count) expands each endpoint
by 10% of the full axis span, without traversing body parts. Missing/unusable pose returns
only the fallback. Invalidate initially creates an origin +/-1 fallback; OnUpdateInternals
resolves resource type4 and copies its `+0x58` Boundary into that fallback.

The native pose-validity helper (`0x4d0eb0`) tests sentinel endpoints and an all-point box;
it is not a general finite/ordered-box validator. `animation::expanded_pose_box` models only
the arithmetic stage for finite valid inputs, not branch selection or any pose reconstruction.
It uses separate f32 subtraction, multiply by literal `0x3dcccccd`, and endpoint subtract/add.
Eight explicit probes match isolated SharedBase vector operations bit-for-bit, including
signed zeros and overflow refusal. Point probes test arithmetic only, not native dispatch.

`eCBodyPart_PS::GetBoundary` (`0x4db8b0`) is a **nonvirtual helper**, called by the Animation
normal branch. It merges its current pose when usable and its own fallback at `+0x120`.
BodyPart's PS virtual `+0x240` instead inherits `eCEntityPropertySet::GetBoundary` (`0x6b03f0`),
which invalidates its contribution. The inspector retains this distinction and never adds
a standalone BodyPart resource box. Attachment membership is runtime state: AddBodyPart
updates the list and requests resources. The three-byte project payload does not encode it.

Animation's project writer emits base version2 plus canonical enable flag; its reader jumps
to the base reader. Strict read-only resource inspection now checks full authored outer1/
wire2 framing and both observed field lists (with/without RagDollMass), avoiding the former
prefix-only ResourceFilePath lookup. BodyPart resource dependency inspection retains its
historical missing MaterialSwitch without turning that dependency into a PS contribution.

Tree billboard mesh (`eCSpeedTreeBBMesh_PS`) writes raw version1, a flagged stride16 array,
a flagged stride12 vector array, and base version2/flag. The complete stock payload has
249 records, two vectors and 4023 bytes. These arrays remain opaque. Its virtual callback
(`0x6ec340`) invalidates the result first, then merges resource `+0x70` only if its mesh
pointer/resource state is present. SetMeshFileName resolves resource type2. New read-only
diagnostics can use that inline mesh header after full frame validation but remain approximate;
they do not reinterpret the arrays as geometry or grant copy/structural eligibility.

`animation::resource_boundary` checks complete MA02 header offsets/sizes, resource envelope201,
the unique Boundary property and raw version201. Source-extension buffer padding, dates and
the XAC/material/body payload stay opaque. The stock `0xfe` padding is preserved. The GH04/MA02
catalogue reader checks complete objects, finite boxes and unique folded keys without rewriting
flags/dates. This strict reader is also used by `resource::boundary` for MA02 files.

Mounted evidence: all 3478 authored frames pass (3322 Animation, 155 BodyPart, one BB), with
13537 exact typed no-ops on 3092 unchanged documents. All 111 actor headers parse, but 32 differ
from their matching catalogue Boundary; 79 match. These differences are retained, not normalized.
Two Animation observations and five BodyPart observations have no matching inline file under
their requested name. This is an inline-file observation, not proof of native load failure.
All 3323 Animation/BB diagnostics remain partial; all 155 standalone BodyPart sets use the base
invalid contribution. 22 layer Animation boxes match their inline resource and 2806 differ;
the BB owner's box also differs. No owner box is repaired.

36 native sites, 11 complete reviewed function ranges, three vtable slots and eight arithmetic
probes are pinned. Seven new fixtures cover historical fields, malformed frames, complete opaque
BB arrays, layer/template readback, actor file/cache framing, overflow and unchanged structural
peer refusals. 324 relevant tests pass (including eight geometry tests, one ignored); Clippy keeps
27 library warnings and none for the example. Repeated native/corpus reports are exact.
Evidence: `build/tests/property-set-bounds-development/step1/animation-callbacks/verification.json`,
checked by `tools/check-animation-boundary-evidence.py`. No game write, launch or runtime result.

## Mover, LightStreaks and Vegetation — 2026-11-08

Mover `GetBoundary` (Engine.dll `0x5d00a0`) first invalidates its result. Only a host
whose virtual `IsEditorRunning` (`+0x508`) returns true unions animation callbacks (`+0xf0`).
Base/Rotate animation callbacks invalidate their box; KFBase merges Position key values.
The checked stock GameApp slot forwards through Game.dll `0x781c5b` to the Engine
`IsEditorRunning` false stub (`0x4c1a90`). Thus editor key bounds are not the ordinary
stock GameApp contribution. General authored inspection still has no selected host context:
it reports complete Mover framing/animation dependencies but keeps the result approximate.
It does not infer host state from a valid or empty animation list.

LightStreaks (`0x5c1bb0`) directly copies its `+0x78` cached box. OnRead consumes every
polygon's two vectors and flagged vector array before reading that final box; OnWrite
preserves the same structure. Its world-matrix callback is a stub. A Mesh-property change
can rebuild the cache: resolve the mesh, copy resource Boundary `+0x70`, generate polygons
and Widen by MaxLenght in all axes. The diagnostic exposes only the fully framed stored
box and remains approximate. Six independent SharedBase Widen probes match the explicit
Rust arithmetic helper, including signed zero and overflow refusal. This helper does not
establish that the stock cache was rebuilt from those inputs.

Vegetation (`0x7077e0`) returns grid `+0x38` through its grid pointer at PS `+0x90`.
Grid OnRead (`0x702a60`) treats versions separately: v2 reads its trailing aggregate,
while v1 invalidates and unions loaded node boxes. The reference-layout reader now captures
the trailing v2 box while checking the complete names/mesh accessor/grid/node/entry frame.
Grid1 reference inspection remains supported. The later version 1 preview described above
reconstructs the node union separately from cache diagnostics. Vegetation OnRead subsequently applies
the authored GridNodeSize. SetNodeDimension may reinsert all entries while retaining the
aggregate. A separate bounds refresh can then publish the union of the new node boxes.

`bounds/special.rs` validates the reviewed root schemas, reports Mover's four observed
animation classes, and provides finite complete-frame LightStreaks/Vegetation cache diagnostics.
The common reference walker retains the same reference sites and does not gain copying
permission for these baked classes. All three generic contributions stay approximate.

Mounted checkpoint: 430 Movers (379 layer/51 template), one LightStreaks template and 15
Vegetation layers on 3092 exact documents. Mover contains 815 animations (132 Bezier,
332 Linear, 70 File, 281 Skeletal). All 16 caches parse; all 15 Vegetation boxes match their
owners. The stock streak cache differs from its mesh/MaxLenght arithmetic and is preserved.
513 root and 7054 nested typed no-ops retain every byte. Native/corpus reports repeat exactly;
30 sites/10 full reviewed function ranges/three vtables and six arithmetic probes are pinned.
330 tests pass (eight geometry, one ignored); Clippy retains 27 library warnings and none for
the example. Six new fixtures cover malformed nested data, grid1 absence, partial readback,
opaque records, Mover host dependence, widening overflow and unchanged structural refusals.
Evidence: `build/tests/property-set-bounds-development/step1/special-callbacks/verification.json`,
checked by `tools/check-special-boundary-evidence.py`. No game write or launch.

## Direct template attachment and serialized creators — 2026-11-09

`SetEntity` (Engine.dll `0x6b0760`) dynamically casts its owner from eCEntity to
eCTemplateEntity, sets/clears PS flag `+0x18/0x10` and stores the owner pointer at
`+0x10`. This is an attachment flag, not a test for an instance having a creator template.
Collider and ordinary RigidBody inherit that setter. Direct template `ReadContent` installs
its PS list through `SetPropertySets`; its optimized base-setter branch performs the same
cast/flag/pointer writes. Template virtual type lookup `+0x198` is the ordinary
eCEntity::GetPropertySet map lookup. The offline model does not execute native content loading
or map initialization.

Collider GetBoundary (`0x652b00`) tests the attachment flag before HasVisual. Direct template
attachment goes to the overrides-only loop (`0x652c68`), with no owner world-matrix scale.
Only canonical OverrideEntityAABB=1 contributes. With no overriding shape, this loop retains
the caller's scratch output; it creates no additional contribution. The diagnostic represents
that as None and retains already merged contributions. A constructed nonvisual instance
instead merges all its own primary outer boxes and applies its first-axis world scale.
The template position/quaternion does not substitute for that instance matrix.

Ordinary RigidBody GetBoundary (`0x658820`) bypasses HasVisual on template attachment,
then still looks for type14 on the attached template. A collider suppresses its contribution;
otherwise it clears the result to the origin. Exact class/schema validation excludes the
derived-body branch. All 998 mounted template bodies have colliders, so the unsuppressed
template origin and visual-peer difference are fixture evidence.

`bounds::template_attached_bounds_with_loader` is an explicit read-only direct-attachment
diagnostic. It refuses ref_template owners rather than guessing inherited content; other
callbacks retain their existing runtime/resource incompleteness. `template_bounds`, generic
object inspection and structural planners retain their previous unknown attachment context.
`collider::template_boundary` and `simple::template_rigid_body_boundary` expose the reviewed
branches independently. No template context is applied to an instance merely because it has
a creator, and no new structural profile follows from diagnostic certainty.

Bounded creation/patch review pins distinct dependencies: CreateFromTemplate first dispatches
patching and separately creates children recursively. OnPatchWithTemplate can skip ordinary
patching on equal native dates unless its mode bypasses the date check. PatchEntity can
delegate an empty local-list referenced template to a scene ID lookup and template cast, rejects an
immediate self-reference and recursively patches the resolved template. These pins do not
prove the full patch CFG, recursive alias graph, geometry adaptation or loaded resource state.
Serialized dates remain observations; equality alone does not prove loaded-instance equality.

The repeated census indexes all 5436 serialized template entities by raw GUID, including 2680
roots and 89 referenced non-root entities; 2667 non-root entities are direct. Every GUID has
one candidate in this mounted snapshot. All 1292 direct template colliders parse: 17 overriding
boxes, 1275 without their own contribution; seven owners are nonvisual. All 998 bodies are
collider-suppressed. The 50406 non-root layer owners have 49459 unique direct creator candidates,
856 absent creators and 91 missing candidates. Among resolved pairs 48480 dates match and
979 differ. Five collider-only instances point to templates with a body, illustrating that
creator roles need not be identical to instance roles. These are serialized GUID/role/date
observations, not native resolution/patch outcomes; none are repaired.

All 3092 documents re-encode exactly and are reread unchanged after inspection. Native and
corpus reports repeat byte-exactly; 38 native sites, seven vtable slots and four reviewed code
spans are pinned. Three new regressions cover template-versus-instance selection, overrides,
malformed/schema/reference refusal, body branches, unchanged generic context and structural
refusals with LRENT/TPLE byte preservation and reparse. 340 relevant tests pass (eight geometry,
one ignored); Clippy retains the same 27 library warnings and none for the example.
Evidence: `build/tests/property-set-bounds-development/step1/template-context/verification.json`,
checked by `tools/check-template-boundary-evidence.py`. No game write or native Engine execution.

## Template transfer/overlay order and dependency chains — 2026-11-09

Native `eCTemplateEntity::PatchEntity` (`0x6af050`) has two different reference paths.
An empty local PS list with a reference delegates before transferring sets, then copies the
alias owner's private data. A populated native local list instead transfers its own sets,
removes destination types absent from that list, copies private owner data and only then
attempts a reference overlay with both modes false. Without that late overlay it assigns
the creator. It finally calls owner OnUpdateBoundary `+0x1c0` and, when attached to a parent,
UpdateParentBoundaries `+0x130`. Thus a serialized reference chain is not a native merge recipe.
The TPLE wire omits a local PS list when ref_template exists; a populated referenced native
list would require additional runtime/loading evidence, not invented serialized fields.

The transfer loop looks up ordinary native types on the destination; type0/type4 take a
separate class-name/accessor route. A source whose IsReferencedByTemplate is true, or whose
explicit patch mode is true, takes Clone followed by SetPropertySet. Otherwise an existing
destination uses CopyFrom(source,true), while a missing destination requires IsCopyable before
Clone/AddPropertySet. Base IsReferencedByTemplate and IsCopyable return true. Ordinary body
inherits these; collider overrides the former with inverse IsUnique. The collider accessor
and branch both pin that field to +0x43. These are native selection rules, not approved editor
transfer policies; base Clone delegates to accessor cloning, whose class-specific effects
remain a dependency.

The owner `CopyEntityPrivateData` virtual is distinct from PS copying. Dynamic owner dispatch
passes through dynamic, geometry and base implementations. Dynamic-to-dynamic mode-controlled
copy includes local/world node boxes and local matrix; template input uses its position and
quaternion through SetLocalMatrix when the mode is enabled. Geometry input has its own mode/
dynamic-cast gate for copying matrix/box/sphere, and base code copies flag subsets with further
mode distinctions. Dynamic SetCreator writes through its entity proxy at +0x1d0. Static dispatch
and code order do not establish class-specific resource requests, cooking, collider adaptation
or final computed bounds. There is no native patch execution in this checkpoint.

`references::Index::authored_template_chain` now reports the serialized dependencies from one
immutable snapshot. A unique source is required. Layer creator (including historical wire)
or template ref_template edges retain their raw PropertyId metadata and template namespace.
The ordered links include the edge that encounters a missing/ambiguous target or closes a
cycle; all ambiguous candidates remain visible. A visited-identity set bounds iterative
traversal without recursive stack growth. Direct and absent-creator terminals are distinct.
The method shares the existing snapshot binding reader; current planner and save guards keep
their existing policies, without consuming this diagnostic as construction authorization.

Mounted census: all 3092 inputs reconstruct exactly and are reread unchanged. The snapshot
has 50818 layer identities (including 412 roots) and 5436 template identities. All 89 template
references are one hop to unique direct templates; there are no stock multihop/cyclic/ambiguous
chains. Layer outcomes are 49459 direct creators, 91 missing targets and 1268 absent creators
(including roots). All observed edge metadata is zero. Missing targets are retained; native
registry order, parent redirection, patch and resource outcomes are not inferred.

Four new regressions cover multihop order/nonzero metadata, namespace collisions, both creator
wire forms, missing/duplicate/self-cycle/two-node-cycle outcomes, immutable snapshots and a
1024-node chain/cycle. Existing guard/save regressions still pass: 344 relevant tests (eight
geometry, one ignored), Clippy same 27 library warnings and none for the new example. Native
46 sites/15 vtable slots/four reviewed code spans and the mounted census repeat byte-exactly.
Evidence: `build/tests/property-set-bounds-development/step1/template-patch/verification.json`,
checked by `tools/check-template-patch-evidence.py`. No game writes or Engine execution.

## Collider copying and live AABB adaptation — 2026-11-09

Bounded native copy review distinguishes two callbacks. Collider PS OnCopyFrom (`0x651f70`)
clones nested shape accessors and binds each clone's +0xa8 backpointer to the destination PS.
The callback itself appends using the destination count; that is not proof of the surrounding
CopyFrom wrapper's reset behavior on an existing live owner. Nested shape OnCopyFrom
(`0x5ee940`) destroys destination shape state, copies primitive geometry or mesh name/index,
retains the stored outer box and clears its source-PS backpointer and cache-in flag. Copying a
mesh name/index is not resource loading, cooking or a recreated proprietary shape.

OnUpdatedWorldTreeBoundary (`0x651290`) skips mode0, disabled shapes and shapes without a
live proprietary pointer. Mode1 reads GetLocalNodeBoundary; every other nonzero mode takes the
world tree box and transforms it by the inverse world matrix. Runtime AdaptScale then scales
the selected box about the origin. Neither this scalar nor AdaptToAABB is a registered stock
serialized property. No default is inferred for either. The state buffer additionally requires
its native object and a valid input box, then either queues the update or enters a lock and
calls SetByLocalAABB. Stored boxes alone cannot establish those runtime prerequisites.

SetByLocalAABB (`0x5eba90`) modifies the live shape through type-specific setters. It does not
write the serialized primitive payload or OuterAABBLocal. Exact f32 argument arithmetic is:

- Center: `(max + min) * 0.5 * 0.01`, with separate operations in that order.
- Box dimension vector: `(max - min) * 0.25 * 0.01` for each axis.
- Sphere radius: `GetMaxExtend * 0.25 * 0.01`. SharedBase GetMaxExtend first clamps the maximum
  axis extent to a fixed 1e-5 minimum and then multiplies by 0.5. The minimum is not zero.
- Capsule radius request: `max(dx, dz) * 0.25 * 0.01`, with native strict comparison order.
  Height uses `max(0.001, dy * 0.25 * 0.01 - 2 * radius_readback)`. The radius getter occurs
  after the setter and repeats on the unclamped branch, so substituting the requested radius
  silently assumes setter success and stable live state.

`bounds::collider::adaptation::preview` exposes only those hypothetical setter arguments for
explicit box/capsule/sphere kinds and an explicit local AABB. It does not select or invert an
owner box, apply an invented AdaptScale, establish the live type/pointer or execute setters.
Without explicit stable live radius readback, a capsule preview returns its radius request and
an unknown height. With readback it computes the guarded height arithmetic. Invalid boxes,
unreviewed kinds, nonfinite/negative readback and overflowing consumed intermediates refuse;
finite zero dimensions are previewable without claiming PhysX accepts them. Native rounding
and signed zeros are retained; no geometry or structural rule is changed.

All 20228 collider owners/21387 shapes on 3092 mounted documents reconstruct exactly, and inputs
are reread unchanged after inspection. Every authored adaptation mode is zero and all nested
AdaptToAABB properties are absent. Therefore active adaptation, nonzero modes and buffering are
static/fixture evidence, not a stock runtime result. Hypothetical previews from explicitly
supplied stored outer boxes yield 10570 box and 128 sphere parameter sets, plus 5981 capsules
with unknown height. One box and 116 capsules refuse their saved boxes without repair; no
native load-failure or complete geometry equivalence follows from these diagnostics.

50 native pins/five reviewed code spans/three vtable slots and 38 arithmetic cases repeat
exactly. The cases call only isolated pure SharedBase GetCenter/GetScaled/GetMaxExtend; Engine
scalar steps use explicit f32 reference arithmetic and supplied hypothetical getter values.
All 38 Rust results match bit-for-bit, including two overflow refusals. Four new regressions
cover native arithmetic, capsule readback/clamp, malformed/overflow inputs and unchanged
layer/template structural refusals with byte-exact reparse. 348 relevant tests pass (eight
geometry, one ignored); Clippy retains the same 27 library warnings and none for the example.
Evidence: `build/tests/property-set-bounds-development/step1/collider-adaptation/verification.json`,
checked by `tools/check-collider-adaptation-evidence.py`. No Engine callback or game write.

## Collision resource loading and CM00 headers — 2026-11-09

Native `eCCollisionShape_PS::OnCacheIn` (`0x652a00`) examines the first primary shape for
triangle/convex resource prefetch, resolves resource type7 and requests mode1 data after runtime
state checks. A separate range branch can create the owner's physics object. Prefetch is not
an exhaustive resource validation loop and does not prove a live shape for every authored set.

`eCCollisionMeshResource2::OnLoadData` (`0x68a0d0`) requires native physics readiness and reads
triangle and convex cooked streams through separate SDK factories, followed by material data.
Null factory results stop their creation loops. Its final true result alone does not prove all
SDK mesh creations succeeded. Raw payload decoding in Rust is therefore kept separate from
native loading, resource states and proprietary shape construction.

CM00 registers IsConvex at +0x58, Boundary at +0x5c and SubBoundaries at +0x78. Native
GetIndexedBoundary (`0x68ada0`) checks index against +0x80, then copies the selected stride24
entry without testing box validity or adding a cooked-kind offset. An absent index returns
without touching caller output. It does not substitute the aggregate or recompute cooked bounds.

`bounds::collider::resource` now reads strict CM00 inline and GH04/CM00 catalogue frames:
object/length/version fields, the three ordered typed fields and complete flagged box arrays.
Catalogue keys must be valid and unique after case folding. Header box floats remain raw bits,
including native invalid sentinels and nonfinite values; schema acceptance is not geometric
validity. `Header::indexed_boundary` returns the stored entry or None, exposing native absence
without pretending that an empty caller scratch box or another data source is the same result.
Opaque dates/source-extension padding and cooked payload bytes are not rewritten. Header-only
acceptance does not decode or validate the cooked payload; callers use CollisionMesh separately.

`SetMeshResourceName` (`0x5eb820`) is unsuitable as a read-only resolution probe. Triangle and
convex source handling differ; the convex route can fall back through CreateFromMesh and
SaveAs. The observed call does not test CreateFromMesh's return before filename handling.
The bounded reviewed ComputeNovodexMesh export has false-return exits after temporary-array
work; this is not a claim about every indirect generation path or external SDK. Neither the
name setter, its fallback nor a cooking operation was executed in this checkpoint.

The repeated mounted checkpoint inspects 641 resources and 641 catalogue entries (the current
mounted installation, not just the original 637-file PAK). All headers match bit-for-bit using
explicit extensionless catalogue keys; the original key list is retained. Aggregate headers
are invalid for 637 original resources and valid for four mounted additions. Across 1093
cooked meshes, indexed headers are absent128, invalid586, different261 and equal118. These
are separate observations, not corrected bounds or proof of native loading failure.

All 21387 authored shapes/3092 documents retain exact round trips and reread baselines. Of
4591 mesh requests, 4590 resolve with the requested cooked kind/index; the existing missing
obj_dec_crate_01 resource remains unresolved. Requested indexed headers are absent3474,
invalid660 and valid456. Unique basename lookups use a complete scoped VFS name inventory and
then a verified full-path lookup; absent/ambiguous names retain the original VFS lookup/error.
This avoids repeated full scans without selecting a first candidate or changing core VFS rules.

44 native pins/five reviewed code spans and both resource/document reports repeat exactly.
Three new regressions cover complete/late frame refusal, catalogue ambiguity, absent indices,
raw invalid/nonfinite bits and the separation of header versus cooked-payload acceptance.
356 relevant tests pass (eight geometry and five XCOM tests, one ignored); Clippy keeps the
same 27 library warnings and none for the example. Evidence:
`build/tests/property-set-bounds-development/step1/collider-resources/verification.json`,
checked by `tools/check-collider-resource-evidence.py`. No cooking, Engine execution or game write.

## Historical checkpoints

Tasks 3.1a1 and children 3.1a2a (LOD), 3.1a2b (attached collider), 3.1a2c (short callbacks)
3.1a2d (weather/cached spatial diagnostics), 3.1a2e (five authored navigation callbacks) and
3.1a2f (partial Anchor seed/runtime dependencies), 3.1a2g (Particle/SpeedTree diagnostics) and
3.1a2h (Animation/BodyPart/BB resource diagnostics), 3.1a2i (Mover/Streaks/Vegetation) and
3.1a2j (non-corpus Editor/DummyVisual/VegetationBrush static dependency review) and
3.1a2k (spatial mesh refresh/dependency diagnostics) and
3.1a2l (direct template attachment and serialized creator census) and
3.1a2m (native patch order and serialized template dependency chains) and
3.1a2n (bounded collider copying and explicit live AABB setter previews) and
3.1a2o (strict CM00 observations and bounded load/cooking dependencies) and
3.1a2p (generic accessor/object copy protocol and bounded full/patch-only dispatch) and
3.1a2q (concrete physical descriptors, notifying writes and factory initialization) and
3.1a2r (deferred loading, native registry behavior and boundary dispatch) and
3.1a2s through 3.1a2w (room tree, stored links and opening preview),
3.1a2x through 3.1a2aa (occluder geometry), 3.1a2ab through 3.1a2ac
(marker provenance and volume preview), and 3.1a2ad through 3.1a2af
(occluder opening, ordered cell replay and mixed marker dispatch), 3.1a2ag
(immediate parent boundary propagation), 3.1a2ah (attached world node update),
3.1a2ai (matrix dependency callbacks), 3.1a2aj (prefetch), 3.1a2ak (mesh slot
state), 3.1a2al (direct root dispatch) and 3.1a2am (mesh cache transitions)
are complete. The subsequent owner construction and refresh checkpoints
above cover the resource inputs used by the supported editor profiles.
The direct root callback's initial box remains indeterminate. See the
completion summary for the current editing rules and remaining research.

## Reproduce from repository root

```powershell
python -I tools/check-property-set-bounds.py --game .. --out build/tests/property-set-bounds-development/step1/completeness/native.json
python -I tools/check-property-set-boundary-catalogue.py --game .. --out build/tests/property-set-bounds-development/step1/completeness/catalogue.json
.\rust\target\debug\examples\property_set_bounds_audit.exe .. > build/tests/property-set-bounds-development/step1/completeness/survey.json
python -I tools/check-property-set-bounds-evidence.py --evidence build/tests/property-set-bounds-development/step1/completeness
```

Build the audit with Cargo from `rust/`. Repeat all three reports to their `*-repeat.json`
names. Save output of `cargo test -j 2 -p risen-formats --lib --test bounds_collision --test property_sets`
to the evidence directory's `tests.txt`, and `cargo clippy -j 2 -p risen-formats --lib --example property_set_bounds_audit`
to `clippy.txt`. The checker validates these local logs/reports. Earlier recovery artifacts
are historical; do not regenerate them with the new catalogue or use their old helper to
certify current code.
