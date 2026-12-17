# Proposal

## Why

Editor core item 1.3. Typed values cover the whole corpus (2.5M values, no opaque/refused), but safe
property-set operations exist only for the first visual profile (mesh, illumination, billboard, decal,
strip). Gameplay, physics and navigation sets, 15 enum types and some bounds cases are still refused,
so an editor cannot change most real objects.

## What Changes

- Review donor add/remove/replace for gameplay, physics and navigation property-set classes.
  Enable the reviewed operations with native class IDs, verified layouts and dependency guards.
- Review the 15 enum types without reference schemas (719 corpus values) against native code.
  User decision 2026-10-23: their complete historical definitions are not established; preserve
  the old values exactly, add no default domains/aliases, and continue set-class work. Native
  deprecated-field handling is documented without relabelling old types as modern ones.
  The 17 unknown `eEPhysicRangeType` numbers also stay non-selectable.
- Allow removing the last bounds source and narrowing authored aggregate extents only with an exact rule.
- Close unverified layouts/schemas listed in `notes/typed-properties.md` and `notes/property-sets.md`.

Out of scope: non-entity GUID schemas (`editor-core-world-dependencies` 3.1), CLI `set` command
(`editor-cli-full-coverage`), and broader physics construction deferred in `TODO.md`.
Details: `notes/property-sets.md`, `notes/typed-properties.md`, `notes/enum-catalog.md`.

## Capabilities

### New Capabilities
- `editor-property-sets`: safe add/remove/replace of entity property sets and their checks.

### Modified Capabilities

## Impact

`rust/risen-formats` (`property_sets.rs`, `value/`, `enums.rs`, enum generator), corpus round trips.

## Resume point — 2026-12-01

The user deferred physical buildings and broader physics construction to
the long-term backlog in `TODO.md`. The current editor scope retains the
verified test conversion and completes the reviewed physics profiles.
Continue editor core item 1.4 in `editor-core-transforms-templates`. The
gameplay actor construction scope decision in 2.2 stays open.

## Deferred physics checkpoints

Task 2.3d compares 93 mounted crates with their stock creator and both
navigation caches. Among 63 active placements, the 31 enabled circles
have cached geometry. The inherited matrix callback does not update it.
The 32 disabled circles have no cache records and 27 placements have
rigid unit-scale poses. Use Game_Start_Dyn records 792 and 832 to check
a dedicated disabled creator on a fresh game load. See
`notes/physics-rigidbody-review.md`.

Task 2.3d exposes conversion and reversal entry points for the reviewed
Testlevel_Plane crate. The transaction keeps the original placement
identity and peer frames. It verifies the active sector, mounted inputs,
exclusive creator binding and both output paths before writing. The
reverse uses the original layer from the forward backup and rejects
borrowers and packed creator fallbacks. Other construction profiles
still require their own owner, resource and lifecycle evidence. See
`notes/physics-rigidbody-review.md`.

Task 2.3d checks a separate crate creator with a 25 kg body and the Static
and Dynamic shape pair. A differing date restores both shapes and the body,
including on a placement without a body. Matching dates retain the layer's
body and shape state. Three two-box cases land and support the hero.
See `notes/physics-rigidbody-review.md`.

Task 2.3d compares three serialized shape filters in two Testlevel_Plane loads.
One Static box falls through the plane. One Dynamic box lands and the hero
stands on the plane beneath it. The Static and Dynamic pair lands and
supports the hero. A stale date with the stock creator removes the body and
restores the single Static box. See `notes/physics-rigidbody-review.md`.

Task 2.3d compares five staged placements with the stock crate creator in
two fresh Testlevel_Plane loads. With a matching date, the body survives and
the Dynamic collider group creates a dynamic actor at 25 kg. A Static group
or an absent body yields a static actor. A different date removes the body
and restores the creator's Static collider group. Use these results to define
the placement and creator rules for a structural profile before changing the
editor's presence policy. See `notes/physics-rigidbody-review.md`.

Task 2.3d verifies two actor rebuild cycles on a temporary Testlevel_Plane
crate. Adding a body in processing range releases the old actor. Recreating
with the Static collider group gives a static actor. The Dynamic group gives
a dynamic actor. Removing the body outside processing range retains that actor
until explicit destruction. See `notes/physics-rigidbody-review.md`.

Task 2.3d verifies that stock Testlevel restores RigidBody from the creator
on all five destructible temple doors with different timestamps. The layer
reader runs existing post-read callbacks before that patch. Verify both
placement and creator and check native actor construction before approving
a structural operation. See `notes/physics-rigidbody-review.md`.

Task 2.3d verifies the active difference between authored and synthesized
PhysicsScene using stock Testlevel_Plane and Testlevel_Physics. The authored
scene applies the checked INI configuration and two different sleep thresholds.
The synthesized scene retains startup settings. Keep scene add/remove refused.
The broader collider/body construction policy is open. See
`notes/physics-scene-review.md`.

Task 2.2 has a current gameplay operation list in `notes/gameplay-property-sets.md`.
The review repeats 471 removals, 471 replacements, 32 add/remove cycles and
four staged save/readback/restore cases. The construction and removal of actors
through interdependent sets remains the scope decision for 2.2.

Bounds tasks 3.1 and 3.2 are complete for the editor write profiles. Narrow
known unions. Preserve unexplained extents and refuse geometry edits with
unresolved inputs. The bounds review records the remaining runtime research.
The remaining gameplay actor construction question is tracked under 2.2.

## Earlier checkpoints

Bounds task 3.1a2 previews Animation from explicit actor and BodyPart
snapshots after resource refresh. Two isolated Engine reports match 13
cases bit for bit and confirm the overflow refusal. The authored survey
matches on 3,092 exact documents. Continue with the runtime resource refresh
and actual attached pose snapshots. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies attached tree billboard refresh in two
Testlevel_Plane launches with bridge 0.9.56. The setter changes the
callback result immediately. The stored child boxes update on explicit
refresh. The parent keeps its larger extent after the child shrinks.
Stock mesh restoration triggers the parent rebuild. Both 98-box reports
match byte for byte. The survey matches on 3,092 exact documents.
Continue with the remaining class-specific construction and refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies live tree billboard replacement in
Testlevel_Plane with bridge 0.9.55. An absent mesh resolves to state zero.
The setter retains the prior mesh and its callback box on that branch.
Twelve callback boxes match. Continue with attached owner refresh and the
remaining class-specific states. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies SpeedTree and tree billboard cache behaviour
when resource names change. The tree retains a bound resource when its
path changes. The billboard retains its previous mesh on a failed lookup.
An explicit snapshot now previews the available callback contribution.
Continue with the remaining class-specific construction and refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies the initial LightStreaks clone order. The
factory initializes MaxLenght to 200 cm. Full descriptor copy sends the
Mesh notification before assigning the donor length. Two private copies
and both captured stock windows confirm the resulting bounds. Continue
with the remaining class-specific construction and refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies Vegetation grid reinsertion and explicit
aggregate refresh. Four native fixtures show that the authored node
dimension can rebuild the cells while the aggregate remains the load-time
box. An explicit refresh publishes the new union or the empty-grid cube.
Continue with the remaining class-specific refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 previews the Vegetation version 1 grid at the end of
the native reader. Ascending slot order and last-record overwrite match
the isolated Engine reader. General inspection labels the result as
approximate because a later aggregate refresh can change it.
Continue with the remaining class-specific refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies natural master creation and reuse for two
instances of the stock Titan appearance template. Two launches match
56 boxes on 3,092 exact documents each. The registry entry disappears at
the last removal. The flagged master owner stays attached and is absent
from the scene kill queue. Keep this runtime lifetime finding open and
continue with the other class-specific construction and refresh states.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 identifies the creator key for the instanced Particle
master lookup and the master owner's local box as the delegated result.
Six isolated lookup cases and two missing-creator buffer fallbacks pass.
The repeated survey identifies six templates and one placed instance on
3,092 exact documents. It identifies the Titan appearance template for
the live test.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies construction, simulation and explicit reset on
two stock fire emitters in Testlevel_Plane. Two quiet launches with
bridge 0.9.45 match 113 live records, 64 boxes and four resets. Each
report checks 3,092 exact documents. The offline callback samples also
pass. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies Anchor membership and refresh in Testlevel_Plane.
Two launches check two poses and 80 boxes. Attach and detach update the
callback immediately. The stored local, world node and world tree boxes
change when explicitly refreshed. Both reports match on 3,092 exact
documents. Continue with the remaining class-specific construction and
runtime refresh states. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 constructs the stock nested urn and bone-pile prefabs.
Two runs check 12 owners per run and match 72 boxes across two child levels.
The predicted descendant union extends both ancestor levels in both fixtures.
Both reports repeat on 3,092 exact documents. Continue with the remaining
class-specific construction and runtime refresh states. See
`notes/property-set-bounds-review.md`.

Bounds task 3.1a2 constructs `MT_Nature_Stone_01.tple` through its mounted
path. Two runs verify the empty root and five referenced children, including
36 bit-exact box comparisons and 3,092 byte-exact document round trips per
report. Both SpeedTree headers match this fixture and retain their approximate
policy. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies constructed local, world node and world tree
boxes for six stock direct templates. Two silent runs supply 24 captures
and 36 box comparisons. Both reports match across 3,092 exact mounted
documents. The isolated anchor matches its seed and retains its approximate
policy. The script's name lookup rejected `MT_Nature_Stone_01` in that test.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies position-only adaptation on the attached stock
triangle and convex shapes in Testlevel_Plane. Two runs match 14 queued
requests, four immediate callbacks and 36 constructed-owner box checks.
Both mounted corpus passes match the previous report on 3,092 documents.
Continue with the remaining class-specific construction and boundary
refresh contexts. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies sphere adaptation and attachment controls on the
temporary crate in Testlevel_Plane. Two runs match 14 sphere requests and
eight radii. Five controls preserve the shape and queue counts. Both combined
reports match, and four Rust adaptation tests pass. Continue with resource-driven
shapes and exact owner boundaries after class-specific template construction.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies capsule adaptation on attached Chicken and Sara
fixtures in Testlevel_Plane. Three runs match 21 queued requests and 12
live radius and cylinder-height pairs. The explicit tall-box replay
matches a 0.45 m cylinder height. The binary check pins the disabled,
missing-shape and no-actor gates. Continue with the remaining live
attachment cases and sphere readback.

Bounds task 3.1a2 verifies native callback submission under controlled SDK
lock contention in Testlevel_Plane. Bridge 0.9.34 and Test Start 0.2 match
seven queued boxes, four live half-extent reads and two mode-0 holds.
The native queue leaves the live shape unchanged until execution. Three
standalone cases verify worker acquisition, refusal and timeout cleanup.
Continue with capsule readback and the remaining attachment conditions.
See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 verifies native buffered execution in Testlevel_Plane.
The 0.9.33 replay matched seven appended boxes and four live half-extent
reads. The buffer left the shape unchanged before execution and drained
last-to-first. The first request supplies the final box when both target
the same shape. The fixed-step probe fetched successfully but the SDK scene
was available to its calling thread. See `notes/property-set-bounds-review.md`.

Bounds task 3.1a2 checks immediate collider adaptation on an attached box.
In two quiet Testlevel_Plane runs, eight active cases match the expected live
half-extents bit for bit and four mode-0 cases preserve the shape. The maximum
local center difference is 3.12e-7 m after the native coordinate round trip.
The Rust owner-box and setter previews match SharedBase. Continue with the
queued execution branch and other runtime attachment conditions.

Bounds task 3.1a2 previews the ordered dynamic ancestor tree writes, spheres
and context update. Two passes on 3,092 exact documents match 52,835 writes
with the isolated SharedBase reference. The property-set notification census
identifies the collider adaptation override as an active runtime dependency.
Continue with live collider attachment and nonzero adaptation inputs.

Bounds task 3.1a2 checks `UpdateBoundary` on the attached Testlevel church.
The loaded mesh widens the owner and root to +/-2,400 cm in X. The failed
and absent slots keep the fallback node boxes. Rebuilding their child trees
still narrows one endpoint by one float step. Both refreshes, all five
boxes and all three resource states match the Rust previews. Continue
with the remaining owner-dependent callback contexts.

Bounds task 3.1a2 compares absent, loaded and failed resource slots for one
Testlevel owner. The failed slot keeps the same cached box as the loaded
slot and contributes no mesh boundary. The stored owner boxes match in all
three cases. Verify 28 native snapshots and three stock queued-to-loaded
transitions. Both asset transactions restore their inputs. Continue with
the owner refresh and remaining owner-dependent callbacks.

Bounds task 3.1a2 verifies the native split between header registration and
later mesh payload loading. Bound both file ranges and the embedded object's
body size before using its box. All 1,670 mounted static meshes retain their
previous boundary bits. Both reports match on 3,092 exact documents and 450
targeted tests pass. Runtime slot transitions and owner-dependent callbacks
remain open.

Bounds task 3.1a2 uses one complete MS02 header check for ordinary meshes,
L01 and spatial diagnostics. Both edit planners refuse an incomplete or
ambiguous header even when the first Boundary agrees with the cache.
All 440 targeted tests pass. Ordinary and L01 reports match the previous
results on 3,092 exact documents. Continue with native resource readiness
and the remaining owner-dependent callbacks.

Bounds task 3.1a2 rechecks the ordinary mesh file and its cache record
before saving geometry. Require matching inline and cache boundary bits
when both exist. All 661 present pairs agree across 25,756 ordinary owners.
One owner has neither source. Three surveys agree on 3,092 exact documents,
the LOD control matches its baseline and 436 tests pass. Native resource
readiness and other owner-dependent callbacks remain open.
See `notes/property-set-bounds-review.md`.

Navigation 2.4b is complete. The authoring review covers 80 fields across
14 classes and 18 frames and records final-save and rollback requirements.
Navigation 2.4c1 is complete. The approved AIZone Guild replacement preserves
the NavZone peer, creator chain, world registration and XNAV bytes. The
stock Testlevel edit changes one byte and stages and restores successfully.
Isolated trees cover installed-copy rollback and conflicting composed saves.
The 2.4c2a path-cost preview verifies 2,883 stock alternatives on 961 of
1,204 cached paths. In-memory readback and reversal preserve all other
archive bytes. A persistent cost edit requires a jointly guarded layer
and XNAV document transaction. Task 2.4c2b implements that transaction
for one reviewed path. Stock staging, isolated installed writes, paired
rollback and stale-input refusal pass. The 2.4c2c preview checks 1,020 stock
factor alternatives on 510 zones. Task 2.4c2d uses the paired transaction
for one reviewed zone and checks its mounted path transitions and full
reciprocal edge set. Staged copies of both stock worlds restore exactly.
Task 2.4c2e identifies four live route checks for NavPath OnlyPlayerAsTarget.
The survey verifies 1,191 reversible boolean probes and the absent v42 field.
All 16 restricted instances in World resolve to the two stock attack-path templates.
Task 2.4c2f verifies 32 native World route queries. With the flag set, point queries
fail and queries targeting the player at the same position succeed. Task 2.4c2g
implements the guarded layer replacement for the reviewed attack paths. All 16 stock
paths change one boolean byte. Both sampled layer writes restore exactly and preserve XNAV.
Task 2.4c2h verifies both native template patch branches for Label. All 212 layer Labels
match their creators and resolve as FreePoint in the compiled result lists. All five
sampled presence edits refuse. Independent Label presence changes require a creator and
instance profile. Task 2.4c2i verifies NavHelper links on 178 doors. The first proxy
supplies the world position for the native door/path query. The second is empty in
all stock records. All five edit probes refuse. Task 2.4c2j records
two matching passes over all 139 World doors, including both reciprocal cross-layer
pairs. There are 134 doors with 130 distinct paths and three shared paths.
Task 2.4c2k checks all 111 stock World markers. The 109 hits resolve to distinct
paths. All three apparent alternatives concern empty first links. Task 2.4c2l
scans 152 live Door sets. The secret door in `BD_VulcanRight_Events.lrent#32`
is the sole claimant of its reciprocal path. Its creator marker keeps segment
0 but changes the two floats used by HasOpenWay from 0.498190 to 0.813015.
Keep the NavHelper edit refusal for this candidate. Task 2.4c2m verifies
the Group comparisons in room attitude and perception. The 54 nonempty
Groups all belong to portal rooms. World NPCs share 39 of the 42 labels.
Five sampled Group replacements refuse. A portal-room profile requires
explicit NPC and room relationship checks. Task 2.4c2n traces `SecurityLevelFunc`
through the registered Script table and the room-security helper. All 86 populated
proxies belong to portal rooms. The 83 resolved proxies use 12 names. Preserve the
three unresolved `SL_None` proxies and the Guild-only replacement profile.
Task 2.4c2o traces Arena Status from the `None` default to quest transitions
and relevance-2 saved-object restore. The loader skips a saved payload when the
current Arena set is missing. The two stock arenas share one creator, and all
three authored values are `None`. All nine planner probes refuse. Task 2.4c2p
traces Anchor registration, child attachment and Interaction membership. An
Anchor add event registers the set. Direct child events and Interaction add
events bind the child. The 448 direct children match 1,007 XNAV area rows, with
separate area identities. All 12 presence probes refuse. Task 2.4c2q verifies
the separate capacity calculations for `MaxUsers`. Nine authored limits exceed
their direct point counts. The 57 Patrol points form 20 exact-name groups. Four
fallbacks have duplicate index-zero candidates. Task 2.4c2r traces the
`AnchorType` branches. Roam picks a same-name alternative with free capacity.
Patrol advances from the current same-name Anchor. All 516 authored routine
references reach direct Interaction children. The four type replacements refuse.
Task 2.4c2s traces exact-name selection, bounds checks and relevance-1
restoration of the index and list. All 10,977 comparisons with mounted
owners have the same ordered list. The saved index selects a different
routine in 68 comparisons. Keep the three replacement refusals. Task 2.4c2t
maps the four saved proxies and the path flag. Track absent proxies separately
from present zero IDs. The save post-read reset preserves these fields.
Later queries can replace the area fields. All five replacement probes refuse.
Task 2.4c2u verifies Navigation water callback registration and dispatch.
The 62 historical records lack the fields. The four PC_Hero owners have all
three registered callbacks. All six activation and clearing probes refuse.
Task 2.4c2v verifies the trail and visited-network updates and save frames.
All 10,795 saved World indices appear in its cache. EditorPlay01 has one
entry and no effective cache. Preserve legacy Trail and keep all three
replacement refusals. Task 2.4c2w traces GuideWalkMode from guide activation
through the extended goto instruction. All 2,696 authored sets store Run.
The v40 Navigation save frame omits the mode. All three replacements refuse.
Task 2.4c2x verifies StartPosition. Its v40 save reader restores the stored
vector before GameReset clears it. All 2,696 authored vectors are zero and
3,228 of 10,981 saved vectors are nonzero. Both replacements refuse.
Task 2.4c2y verifies last usable position updates, save restore and NPC
recovery. The last area must resolve even when a visited entry supplies
the candidate. Three of 2,253 layer vectors differ from the owner position.
All 10,981 saved vectors are finite and nonzero, with 189 absent area proxies.
Both vector replacements refuse. Task 2.4c2z verifies NavOffset pose and
animation-direction pairing. The ordinary branch uses the selected index.
The circular branch uses the first pair. All 1,359 mounted sets are paired.
Of 1,247 cached helpers, 1,215 match same-owner Interaction rows. All eight
replacements refuse. Task 2.4c2aa traces CollisionCircle registration and
XNAV restoration. World has 46 enabled circles outside its cache and one
cached circle with a zone link whose mounted owner is absent. All three
flag replacements refuse. Task 2.4c2ab traces circle-array notifications
and world projection. All 15,337 mounted sets have matching lengths.
Two Testlevel anvils have one authored circle and a cached pair.
All 11,733 compared radii match exactly and all 28 probes refuse.
Task 2.4c2ac traces CollisionCircle Type and area detection. All 15,337
authored proxy arrays are empty. Both caches store 4,576 reciprocal zone
associations and 55 path associations. All ten replacement probes refuse.
Task 2.4c2ad traces three uses of the DynamicCollisionCircle radius and
the movement, area and creator dependencies. All 2,140 resolved creators
match their instances. The 45 sets with 10 cm fail the zone radius gate.
There are no type-6 records in eight indexed saves. All six probes refuse.
Task 2.4c2ae links all 1,162 cached FreePoints to their mounted owners and
1,828 same-owner Interaction rows. It reports 43 test-result differences
and 10 planner refusals. Task 2.4c2af reproduces all 115 cached NegZone
polygons and verifies their reciprocal zone links. The 103 present
authored area proxies differ from the compiled IDs. All 12 changes refuse.
Task 2.4c2ag reproduces 364 point/radius pairs across all 80 cached PrefPaths
and verifies 80 reciprocal zone links. The 64 present layer proxies differ
from the compiled IDs. All 16 field and resize probes refuse. Task 2.4c2ah
replays 7,224 NavPath endpoint samples and verifies 2,408 reciprocal graph
nodes. All samples include their bound zone among the grid candidates.
Two authored bindings differ and all 32 edit probes refuse. Task 2.4c2ai
verifies 8,491 NavZone vertex heights and 5,575 band probes. All 2,408
transitions are in their height bands. One World transition takes the
horizontal boundary branch. All 18 replacement probes refuse.
The NavPath height check distinguishes the world band used for path
selection from the local segment gate. Both passes match on 3,092
documents. All 2,408 compiled transitions are inside their path's
world band. All 24 height and priority probes refuse. Geometry or
placement changes require both height checks alongside the grid,
endpoint intersections and graph update.
The NavPath endpoint check matches all 7,224 cached center and margin
vectors to the compiler's reviewed stretch outputs. All 2,408 cached
centers project exactly to their graph nodes. Only 2,263 authored
vectors match the cache. A geometry edit must recompute the zone and
negative-zone distances for each stretch before updating the graph.
The crossing replay now recomputes those distances for all 7,224 stock
stretches on the existing cache bindings. All output vectors match.
World's 47 negative-zone contour results leave the cutoff unchanged.
A synthetic exclusion shortens it. The guarded Testlevel preview checks
64 stock moves. One selected 25 cm move preserves the bound zones and
grid cells and updates two nodes and six directed weights. The 83-byte
in-memory cache change reverses exactly. A persistent geometry change
still requires a guarded layer/cache transaction. Two Testlevel live runs
verify the retail path tester before the move, with the changed point and
after restoration. Both zone IDs stay equal and all twelve native
crossing distances match the preview per run.
The opt-in Testlevel save check stages the verified endpoint move with its
XNAV. The layer refreshes bounds and changes 86 bytes. The cache changes
83 bytes and matches the preview hash. Staged and isolated installed copies
restore exactly, including rollback after either write fails. On 2026-11-26,
stock and paired Testlevel loads each match two reads of the points, network
index and six XNAV vectors with compiled mode active. The installed pair and
test configuration restore. The retail editor-mode gate skips the ray and
scene blocker collectors. The typed save check reproduces the live-tested
pair with indexed topology and graph writes, reciprocal weight recomputation
and grid and cached-circle guards. Five Testlevel paths have at least one
cached Interaction binding. Stock and edited Testlevel each confirm the two
Door owners of the fixture and the blue door's cached Interaction row.
The reciprocal temple gate stays on segment 0. Its recomputed bounds-point
projection matches the stored threshold in both variants. The editor library
now plans the exact reviewed move using the selected project registrations,
layer and template snapshots and the original XNAV. It checks the cached
blue door binding and both temple gate projections before planning a paired
save. Both staged outputs match the pair loaded in the retail game. The stock
check verifies paired restore and changed-cache refusal. The library now
recomputes all six intersections from the bound zone contours and path
geometry. The calculation checks reciprocal exclusion links and clips to
the nearest eligible contour. All 7,224 stock vectors match the two caches.
The recomputed Testlevel move produces the same verified pair.
The World preview checks 4,752 moves across the 1,188 compiled paths.
There are 1,668 candidates on 451 paths, including 374 with linked exclusions.
Both selected Monastery paths retain cell (6, 5) and pass in-memory cache
readback and reversal. The World preview is a diagnostic.
The retail World replay checks both selected moves twice. The native tester
keeps both zone IDs and all 48 crossing queries match. The stock points and
compiled intersections still match after restoration. Neither path has a
live Door owner among the 152 loaded Door sets. The editor library now
saves either reviewed move from the stock World snapshot. Both cache
outputs match the independent preview hashes. Two reads of both paths in
each of three game loads match the original and edited points, network
index and six cached vectors. Each layer and cache pair restores together.
The combined operation now writes both moves in one pair. Both outputs
match the disjoint byte changes from the single-path pairs. A retail load
checks both edited paths twice and restores both files from one backup.
The Label removal preview follows all six templates to 212 layer owners.
All 218 removals preserve local bounds and reverse exactly on in-memory
copies. The smallest candidate is SP_Monastery and its single World owner.
ZS_Statistics uses that name as a teleport destination. The stock and paired
retail loads now match the name lookup, owner ID, exact pose and native
FreePoint result. The pair removes Label from both documents and restores
both under one backup. The evidence applies to the exact SP_Monastery pair.
The library now exposes that paired removal with exact input and output
hashes. The final save rechecks the selected-world registry, creator and
name references, and the effective World cache.
The paired addition takes both original Label frames from the packed donors
beneath the exact edited layer and template. Both outputs match stock bytes.
The isolated save tests verify staged and installed restore and refusal when
the pair or the packed donors differ.
The library also removes Label from the SP_Harbour template and both World
instances in one pair. Eight retail reads verify SP_Harbour and SP_Sound by
name and full ID. Both poses and zone bindings match. SP_Sound keeps stored
FreePoint result 12 and returns 0 on the fresh native test in both loads.
The staged library output matches the verified retail pair.
The paired SP_Harbour addition reconstructs the two stock documents from
the mounted archive donors. The isolated test checks both save modes,
paired restore, a partial layer and missing or changed donors.
The SP_Don pair removes and restores Label on a template and ten World
owners. Forty retail reads verify both states for all ten names. The exact
layer and template match the verified files. The isolated transaction
checks staged and installed stock reconstruction and rejects an eleventh
creator link.
The combined start-point transaction applies the three verified removals to
one shared layer and its three templates. Fifty-two retail reads verify all
thirteen owners. Both directions save four exact documents under one backup.
The stock reconstruction binds all four packed donors.
The shared SP_Start Label fixture has six World owners and four Testlevel
owners. Its staged three-file removal preserves all eleven local bounds.
Four retail loads verify 40 owner reads and 24 native name-list reads.
SP_Start binds separately in each loaded world. The World beach list keeps
four full IDs in order. The layers and template restore from one backup.
The library now saves that same three-file removal and reconstructs all
three stock files from their packed copies. It rechecks both selected
worlds and caches, all ten creator links and the reviewed name matches
before saving. The isolated checks restore both directions and refuse
partial edits and late cache, source and donor changes.
The Hlp_Guard audit matches nine NPC GuardPoint links to nine distinct
World entities, five with the same name. The native getter resolves the
NPC proxy and the two registered gate scripts use the entity or its pose.
The nine-document preview keeps 21 local bounds and reverses exactly.
Four retail loads compare 80 FreePoint reads and 36 NPC proxy reads.
The two worlds retain the reviewed poses, navigation results and full
GuardPoint bindings. One document backup restores all nine overrides.
This evidence covers the exact nine-document removal.
The library now saves that removal and reconstructs all nine stock files
from their packed copies. It checks the 20 creator links, nine GuardPoint
bindings, eight layer registrations and both caches before planning. The
final save reopens the mounted dependencies and the required donors.
The Hlp_Story preview preserves MapInfo bytes on 169 instances
and the shared template. All 29 documents reverse exactly. The mounted
quest archive gives 26 actor references and 35 destinations. The retail
loads match all 676 point reads and 104 marker reads across 18 quests.
The first and ordered matches for the five same-name World owners stay
the same. The Hlp_Story library save reproduces all 29 retail outputs.
Addition uses the three packed Label frames to recover the exact prior
loose Game_Start_Dyn bytes. Both directions restore in staging and on an
isolated installed copy. Six individual dependency refusals pass.
Navigation 2.4 is complete for the supported write profiles in
`notes/navigation-authoring-review.md`. The final pass verifies 53 tests
and repeats the schema report on 3,092 byte-exact documents. The report
covers 27,509 sets and all 14 classes. Use the open completion checkpoints
in `tasks.md` to select the next work.

Previous cache freshness checkpoint:

Navigation 2.4b2 is complete through the cache freshness review. Both
New Game and Load Game bypass the optional date/count check. A reported
read failure takes the in-memory rebuild branch with the write flag
clear. Both cached dates match the four-class maximum, and World differs
in three registration counts.

Previous graph input checkpoint:

Navigation 2.4b2b9 is complete. Current matrices reproduce all 2,408 graph
positions from cached centers, and current cost factors reproduce all 8,072
weights with cached positions. Current layer centers change 286 nodes and
918 zone weights on fixed incidence. Two endpoint IDs differ. SharedBase
arithmetic and two surveys on 3,092 exact documents agree.

Previous area graph checkpoint:

Navigation 2.4b2b8 is complete. The reader consumes both XNAV v6 bodies.
The area graph resolves 2,313 owners, 2,408 transition nodes and 8,072
directed edges. Every edge has a reverse of the same kind and cost bits.
Two surveys match across 3,092 exact documents and both caches.

Previous helper test-result checkpoint:

Navigation 2.4b2b7 is complete. Read 2,409 cached FreePoint and NavOffset
test results. All owners resolve and 172 results differ from the mounted
properties. Keep the three raw Testlevel results of 15. Two surveys match
across 3,092 exact documents and both caches.

Previous Interaction binding checkpoint:

Navigation 2.4b2b6 is complete. Read 6,375 ordered Interaction binding rows.
All 2,708 distinct Interaction IDs resolve. The cache includes eight empty
pairs and six owners with empty areas. Repeated rows preserve the same
binding. Two surveys match across 3,092 exact documents and both caches.

Previous path topology checkpoint:

Navigation 2.4b2b5 is complete. Inspect all 1,204 cached path records.
Compare 7,224 intersection vectors against the mounted path sets. The
compiled-data branch writes cached success over two authored dead-end
results. Two surveys match across 3,092 exact documents and both caches.

Previous circle cluster checkpoint:

Navigation 2.4b2b4 is complete. Inspect 7,965 circle records, 3,152 area
groups and 6,606 directed links. Both endpoints agree with circle geometry
and zone topology, and all links have reciprocal entries. Both caches and
3,092 documents round-trip exactly in repeated surveys.

Previous zone topology checkpoint:

Navigation 2.4b2b3 is complete. Zone topology matches the grid's 1,109
zones and the 4,771 reciprocal geometry links. The compiled-data load
restores `NavTestResult=0` over two authored conflicts in `Gyrger_Island_Nav`.
Two surveys match on 3,092 exact documents and both caches.

Previous navigation geometry checkpoint:

Navigation 2.4b2b2 is complete. Read 8,160 negative-zone, collision-circle
and preferred-path records from two XNAV caches. All 4,826 area references
resolve. The World circle difference comes from 46 new test-layer circles
and one cached owner hidden by the loose `Game_Start_Dyn.lrent`. Both caches
and 3,092 mounted documents round-trip exactly in two identical surveys.

Previous navigation grid checkpoint:

Navigation 2.4b2b1 is complete. The XNAV v6 reader exposes ordered zone
and path candidates and native X/Z cell lookup. Both grids round-trip
exactly. All 3,013 proxy occurrences resolve in their selected world.
The extra World path is the loose-only `Nav_Path_Low`.

Previous covered bounds checkpoint:

For 3.2, the report detects growth that covers a previously distinguishable
extent. In a two-save fixture, different inputs produce identical bytes
after growth. A subsequent shrink sees the same baseline for both inputs.
Recovering the original extent after reopening requires a separate source.

Previous sphere narrowing checkpoint:

For 3.2, changed spheres now follow the dynamic world/tree setters. The
geometry reader and writer store the tree box and sphere separately. The
stored tree box reproduces 136 of the 173 exceptional spheres. The
immediate hierarchy union reproduces none. These fields still do not
identify an independent retained contribution for exact narrowing.

Previous packed layer and sphere preservation checkpoint:

For 3.2, preserve serialized world and tree spheres for boxes that compare
equal after the edit. The mounted archive supplies counterparts for three
loose layers, with no counterpart for any of the 173 unusual tree boxes.
Two reports match across 3,092 exact documents. Exact shrinking of those
stored extents still needs a separate source of the retained contribution.

Previous owner and creator replay checkpoint:

For 3.2, the current layer set and resource calculation reproduces 137
archived local boxes. Direct creators and recomposed parent poses do not
explain the 173 unusual stored tree boxes. Conservative reporting now checks
whether a retained extent actually changes the resulting union. Exact
narrowing still requires separate evidence for the retained contribution.

Previous layer aggregate checkpoint:

Task 3.2 now preserves separately stored root and context extents during
property-set geometry edits and narrows the side that matched the old union.
All 412 mounted layers match that union on both sides. No replay explains
the 173 non-root differences. Continue exact narrowing only where another
serialized or native source establishes the retained contribution.

Previous independent mesh leaf checkpoint:

Task 3.1b is complete for the reviewed independent layer leaf. The checked
edit retains illumination and uses the native owner fallback after mesh
removal. Staged and installed fixture saves restore exactly. Final saves
recheck the destination and reject incoming references added by composed
edits. The corpus reports repeat on 3,092 exact documents. Progress 144/157.
The wider boundary-source review and authored aggregate narrowing remain open.

Previous last-source review checkpoint:

The 3.1b planner now distinguishes empty, fixed-origin and incomplete
contributions. The project planner refused all 85 mesh-and-illumination layer
owners without a creator. All 85 are named and 54 are explicitly save-relevant.
Of 126 comparable ordinary direct templates, 115 have incoming template
references. Continue 3.1b with an owner-specific write rule and composed-save
checks. See `notes/property-set-bounds-review.md`.

Previous scaled empty collider checkpoint:

The scaled empty collider propagation review under 3.1a2 is complete. Reversed
infinities in the collider's output leave the empty aggregate intact and trigger
the ordinary local fallback. All three mounted cases write finite world nodes.
Their immediate parent actions are two root widenings and one retention. The
parent callback uses the owner tree written by the node refresh. Reports repeat
on 3,092 exact documents. Evidence at step1/scaled-empty-collider-boundary/
verification.json under property-set-bounds-development. Continue with the
last-source rule review in 3.1b using the verified dynamic and template cases.

Previous retained physical refresh checkpoint:

The retained physical refresh review under 3.1a2 is complete. The read-only
preview replays ordinary collider, rigid-body and illumination callbacks with
the shared output box. The strict shape reader preserves native empty boxes.
All 3,767 comparisons agree across 1,339 instance inputs and 1,214 creator
comparisons. A direct template's empty box differs from its dynamic result in
1,211 complete pairs. Three scaled empty boxes overflow to reversed extents and
refuse. Reports repeat on 3,092 exact documents. Evidence:
step1/physical-boundary-refresh/verification.json under property-set-bounds-development.

Previous mesh removal checkpoint:

Bounds child 3.1a2ao is complete. Empty-name removal dispatches event 4 before
detaching the mesh and recomputes the listener bit after the optional cache cycle.
The template patch refreshes boundaries separately. Both supplied cache states
agree on 94 signatures covering 27,576 mounted owners. An explicit local refresh
gives a different box on 12,527 of 12,528 owners whose retained sets have empty
outputs. Reports repeat on 3,092 exact documents. 394 tests pass, one ignored.
Progress 143/157. Evidence: step1/mesh-removal/verification.json under
property-set-bounds-development.

Previous mesh assignment checkpoint:

Bounds child 3.1a2an is complete. Explicit mesh lookups reproduce the four
resource slots and stored level count. `SetMeshVisual` can call `UpdateAll(false)`
after assignment. The exact dynamic owner merges callback outputs in reverse
order and uses a 1 cm half-extent at its local translation if the union is empty.
All 5,457 assignment probes and ten owner box comparisons agree. Two measured
archived local boxes match. Reports repeat on 3,092 exact documents. 392 tests
pass, one ignored. Progress 142/156. Evidence: step1/mesh-assignment/verification.json
under property-set-bounds-development.

Previous mesh cache checkpoint:

Bounds child 3.1a2am is complete. A mesh cache preview reports the immediate
state and prefetch action for a supplied open or data-load outcome. Eviction
retains the header. Failure changes 47 single-slot and 149 multi-slot boxes.
All 18,190 transitions agree on 1,819 mounted owners. Reports repeat on 3,092
exact documents. Ten tests pass. Progress 141/155. Evidence:
step1/mesh-cache-transitions/verification.json under property-set-bounds-development.

Previous direct root boundary checkpoint:

Bounds child 3.1a2al is complete. The direct parentless callback reads an
uninitialized box before merging the child trees. Two direct entries and
the legacy `UpdateAll` load path reach that callback. All 412 mounted roots
use versions 211 or 212 and skip the legacy gate. Their archived tree
boxes match the separate matrix preview. The reports repeat on 3092 exact
documents, and eight targeted tests pass. Progress 140/154. Evidence:
step1/root-boundary/verification.json under property-set-bounds-development.
Continue 3.1a2 with the resource cache transitions after a mesh prefetch
request and the resource state available to the attached owner.

Previous mesh resource state checkpoint:

Bounds child 3.1a2ak is complete. The mesh preview selects a prefetch slot
with explicit ranges and calculates local bounds by merging all present
nonzero-state slots. All 3,595 box comparisons and 7,293 query comparisons
agree. The last slot changes 149 of the 1,772 multi-slot owner boxes when its
state is zero. Reports repeat on 3092 exact documents. 690 tests pass, with
one ignored. Progress 139/153. Evidence is at step1/mesh-resource-state/
verification.json under property-set-bounds-development. Continue 3.1a2 with
the reachable callers of the parentless direct boundary callback. Actual
resource readiness remains an explicit input to the mesh preview.

Previous prefetch sphere checkpoint:

Bounds child 3.1a2aj is complete. The prefetch preview reports add, refresh,
remove or retain from explicit node and registration state. It preserves the
original node sphere for a scene refresh. The 50,818 mounted snapshots repeat
on 3092 exact documents. All 1,611 independent comparisons and 690 tests pass,
with one test ignored. Progress 138/152. Evidence at step1/prefetch-boundary/
verification.json under property-set-bounds-development. Continue 3.1a2 with
mesh resource readiness. Review how selected levels and live resource states
influence the calculated local boundary. The parentless direct boundary callback
also remains open.

Previous dynamic matrix dependency checkpoint:

Bounds child 3.1a2ai is complete. The dynamic matrix dependency preview copies
the root pose and merges child trees from an explicit empty seed. A changed
attached matrix forces the node setter even if its box compares equal. All 412
archived roots match, and 942 isolated checks agree. Reports repeat on 3092 exact
documents. 690 tests pass, with one ignored. Progress 137/151. Evidence at
step1/matrix-dependencies/verification.json under property-set-bounds-development.
Continue 3.1a2 with prefetch and loaded-resource dependencies. The separate
parentless direct boundary callback remains unresolved.

Previous attached world node checkpoint:

Bounds child 3.1a2ah is complete. The attached-node preview follows the native
affine and projective box transforms and the sphere update gate. Of 50,406
archived boxes, 47,788 match bit for bit and 2,618 remain recorded differences.
All 533 independent checks agree. Reports repeat on 3092 exact documents.
688 tests pass, with one ignored. Progress 136/150. Evidence at
step1/world-node/verification.json under property-set-bounds-development.
Continue 3.1a2 with root and world-matrix callbacks and resource readiness.

Previous dynamic parent boundary checkpoint:

Bounds child 3.1a2ag is complete. The dynamic parent boundary preview reports
the next parent or context action from explicit tree boxes. The archived census
covers 50,818 inputs, and isolated SharedBase checks agree on 185 samples including
all 173 tree differences. Reports repeat on 3092 exact documents. 685 tests pass,
with one ignored. Progress 135/149. Evidence at step1/parent-boundary/verification.json
under property-set-bounds-development. Continue 3.1a2 upstream of this dispatch
with local-to-world node updates and remaining loaded-resource dependencies.

Previous mixed marker dispatch checkpoint:

Bounds child 3.1a2af is complete. The explicit marker preview evaluates ordered
room and occluder registrations before building the requested openings. It retains
requests without geometry. The independent check covers 5,616 queries across 117
mounted cases and nine fixtures, including both mixed reciprocal orders. Reports
repeat on 3092 exact documents. 682 tests pass, with one ignored. Progress 134/148.
Evidence at step1/portal-marker-dispatch/verification.json under
property-set-bounds-development. Continue 3.1a2 with the remaining resource and
constructed-owner dependencies. Original marker placement and historical cell order
remain unresolved.

Previous portal registration checkpoint:

Bounds child 3.1a2ae is complete. Constructors append rooms and occluders
to the combined array. Destructors remove the last matching pointer and
preserve the order of entries that remain. The importer scans the array
before issuing outdoor or reciprocal requests. The replay checks 26 code
spans, 780 archive-derived dispatch probes and 15 fixture steps. Reports
repeat on 3092 exact documents. 680 tests pass, with one ignored.
Progress 133/147. Evidence at step1/portal-registration/verification.json
under property-set-bounds-development. Continue 3.1a2 with explicit
marker dispatch across both cell classes. Historical registration order
and original marker transforms remain unresolved.

Previous occluder frustum checkpoint:

Bounds child 3.1a2ad is complete. The occluder uses its attached owner's world
node box and tests stored triangles in order. Its reciprocal opening comes
from the target room. It reverses the corners and normal and calculates area
in room order. All 390 cell queries and 73 reciprocal openings match the
reviewed native calculations. All nine archived reciprocal geometries match
and their area differences remain observations. Reports repeat on 3092 exact
documents. 677 tests pass, with one ignored. Progress 132/146.
Evidence at step1/occluder-frustum/verification.json under
property-set-bounds-development. Continue 3.1a2 at the portal admin's
add/remove cell methods (`0x6722f0` and `0x671f10`) and review the
registration order used by importer dispatch.

Previous portal marker preview checkpoint:

Bounds child 3.1a2ac is complete. The preview builds the volume used for room
clipping from the compiled vertex streams and a caller-supplied transform.
SharedBase matches 39 mounted volumes, six fixture volumes and all 351 room
queries. The 3092 documents round-trip exactly, and the previous 1019-link
report matches. 674 library and command-line tests pass, with one ignored.
Progress 131/145. Evidence at step1/portal-marker-preview/verification.json
under property-set-bounds-development. Continue 3.1a2 with occluder-cell frustum
intersection at `0x6763c0` and opening selection at `0x676530`. Then review
runtime cell registration and the outstanding resource dependencies. The
original marker transforms remain open.

Previous portal importer checkpoint:

Bounds child 3.1a2ab is complete. The importer uses a source scene transform
and a marker mesh's position and normal buffers. It tests the resulting
frustum against registered cells and dispatches one outdoor or two reciprocal
requests. Thirteen Testlevel marker meshes survive. Their original placements
remain unverified. Explicit identity probes reproduce zero saved links.
Three reports repeat on 3092 exact documents. Evidence at step1/portal-importer/
verification.json under property-set-bounds-development. Progress 130/144.
Continue 3.1a2 with a library preview for explicitly placed markers and
the outstanding runtime resource dependencies.

Previous occluder geometry checkpoint:

Bounds child 3.1a2aa is complete. The native tie order, sorted triangle and
edge ranges, and second edge pass match all 39 mounted occluders. Sphere
merges match isolated SharedBase arithmetic. Sixteen stored spheres match
bit for bit. The maximum stored component difference is 0.001953125 cm.
Both reports repeat on 3092 exact documents, and 671 tests pass with one
existing ignored test. Evidence: step1/occluder-geometry/verification.json
under property-set-bounds-development. Progress: 129/143.
Continue 3.1a2 with construction of the frusta supplied to stored portal
links and the outstanding runtime resource dependencies.

Previous occluder group checkpoint:

Bounds child 3.1a2z is complete. Preview and stored shape membership agree
for all 172 triangles across 39 occluders. Extrema from 2028 classifications
match isolated SharedBase arithmetic. Seven stored groups have different
extrema, and all stored groups pass the gate. Both reports repeat on 3092
exact documents, and 670 tests pass with one existing ignored test.
Evidence: step1/occluder-groups/verification.json under property-set-bounds-development.
Progress: 128/142. Continue 3.1a2 with the native equal-ID sort order, shape
spheres, triangle and edge ranges and the second edge pass.

Previous occluder edge checkpoint:

Bounds child 3.1a2y is complete. Directed edge pairing matches the reviewed
linear scan for all 258 edges and 516 triangle edge indices across 39 meshes.
The same scan reproduces all serialized edge records when replayed in
stored triangle order with stored shape IDs. Both reports repeat on 3092
exact documents, and 667 tests pass with one existing ignored test.
Evidence: step1/occluder-edges/verification.json under property-set-bounds-development.
Progress: 127/141. Continue 3.1a2 with convex shape groups at `0x677700`.

Previous occluder input checkpoint:

Bounds child 3.1a2x is complete. Occluder submesh ranges, local point merging
and triangle inputs match isolated SharedBase arithmetic for 164 positions
and 172 triangles across all 39 mounted occluders. All stored position lists
match and 38 stored triangle lists rotate the first row to the end. The stored
normal and area differences remain observations. Both reports repeat on 3092
exact documents. 381 tests pass with one existing ignored test. Evidence:
step1/occluder-inputs/verification.json under property-set-bounds-development.
Progress: 126/140. Continue 3.1a2 with directed edge pairing at `0x677320`
and closed-mesh validation, followed by convex shape groups at `0x677700`.

Previous room frustum checkpoint:

Bounds child 3.1a2w is complete. Explicit frusta on nine mounted room meshes
produce 337 clipped fragments and 73 openings across all six faces. All 90
queries, including 17 empty intersections, match the isolated SharedBase
arithmetic. Both reports and the previous tree survey repeat on 3092 exact
documents. 370 tests pass with one existing ignored test. Evidence:
step1/portal-frustum/verification.json under property-set-bounds-development.
Progress: 125/139. Continue 3.1a2 with occluder shape generation in
`eCOccluder_PS::CreateFromMesh` at `0x676720`. The origin of the stored links'
frusta and runtime resource dependencies remain open.

Previous stored portal link checkpoint:

Bounds child 3.1a2v is complete. Stored room and occluder links retain their
wire bytes and target metadata. All 1019 records match isolated point-box
and area arithmetic. The 620 populated targets resolve uniquely in mounted
layers with reverse links, and 399 proxies are empty. Stored area differences
remain diagnostic observations. Reports repeat on 3092 exact documents.
366 tests pass with one existing ignored test. Evidence: step1/portal-links/
verification.json under property-set-bounds-development. Progress: 124/138.
Continue 3.1a2 with frustum-to-portal geometry (`0x6728c0`, polygon traversal
`0x674100`), then occluder shapes and outstanding runtime resource dependencies.

Previous recursive room checkpoint:

Bounds child 3.1a2u is complete. Ordered recursive nodes and spheres match the
isolated SharedBase arithmetic reconstruction in 11 nodes from nine rooms.
One stored sphere matches and ten differ by at most 0.0009765625 cm. Reports
repeat on 3092 exact documents, including the earlier root survey. 364 tests
pass with one existing ignored test. Evidence: step1/portal-bsp-tree/verification.json
under property-set-bounds-development. Progress: 123/137. Continue 3.1a2 with
portal cells and link construction, occluder shapes and runtime resource dependencies.

Previous room root checkpoint:

Bounds child 3.1a2t is complete. The room root preview reproduces plane selection,
clipping and ordered child inputs. All nine available meshes match the stored
root kinds, including one bit-identical splitter plane and polygon. Its child
lists contain the same 10 and 13 fragments by polygon and point counts. Four
stored plane components and four stored vertex components differ from the
preview across three lists and remain untouched. Isolated SharedBase arithmetic
and the static reconstruction agree. The reports repeat on 3092 exact documents.
361 targeted tests pass with one existing ignored test. Evidence:
step1/portal-bsp-split/verification.json under property-set-bounds-development.
Progress: 122/136. Continue 3.1a2 with recursive room nodes and bounding spheres,
portal cells, occluder shapes and outstanding runtime resource dependencies.

Previous room mesh-input checkpoint:

Bounds child 3.1a2s is complete. An explicit decoded mesh and owner matrix give a
read-only PortalRoom preview of the world positions and reversed-winding planes
passed to the room BSP builder. Isolated SharedBase arithmetic matches all
232 positions and 116 planes from nine mounted meshes bit for bit. Both reports
repeat on 3092 exact documents. All 206 targeted Rust tests pass, including
three new fixtures. Evidence: step1/portal-room-inputs/verification.json under
property-set-bounds-development. Progress: 121/135. Continue 3.1a2 with the room
BSP construction helper, occluder shape generation and outstanding runtime
resource and adaptation dependencies. Last-source and structural save rules
require complete contributions.

Previous deferred template loading checkpoint:

Bounds child 3.1a2r is complete. The static review pins deferred template loading,
tree-parent reload, scene ID lookup and registration, early and late patching, and
owner boundary dispatch at 112 sites, 21 slots, 20 code spans and four type descriptors.
The native shared ID lookup ignores its type argument. Template reference and patch
callers cast the result afterwards. Instance creation attaches each child before
recursion. The repeated report and both prior static cross-checks match byte for byte.
Evidence: step1/template-loading/verification.json under property-set-bounds-development.
Progress: 120/134. Continue the 3.1a2 review with native class allocation and resource
readiness, live shape adaptation, and the remaining custom callbacks including exact
portal and occluder rebuilding. Complete contributions precede structural owner,
final-save and last-source rules.

Previous concrete physical copying checkpoint:

Bounds child 3.1a2q is complete: concrete collider/shape/body descriptors and factory/binding
order pinned at 152 unique sites/70 slots/83 code spans. Only collider Group/Range are
patchable; notifying setters can update/create physics despite a no-op patch-only class
callback. Real factories are statically linked through constructors and BindPOType, with
explicit initialization separate from source copying. A complete 86-byte raw-body default
projection is not an authored-byte replacement policy. 22 isolated SharedBase synthetic
binding/notification cases pass, reports repeat and prior generic/wire checks pass. No Engine
execution, Rust writer/schema changes, new corpus or runtime result. Evidence:
step1/physical-copy/verification.json under property-set-bounds-development.
Progress: 119/133; 3.1a2/3.1a remain open. Next: native recursive template loading and
constructed-owner attachment/resource/boundary timing, actual native class allocation and
live adaptation/resource state, remaining callbacks and exact portal/occluder rebuilding.
Complete contributions precede structural owner/final-save/last-source rules. No game writes
or launch.

Previous generic copy checkpoint:

Bounds child 3.1a2p is complete: generic accessor/object copy dispatch pinned at 37 sites,
18 vtable slots and seven code spans, with 22 repeated isolated SharedBase synthetic cases.
Accessor CopyFrom rebinds references; full and patch-only object copying select different
class callbacks after descriptor filtering/inherited iteration. Collider's patch-only
callback is inherited/no-op, while the full callback appends cloned shapes; no generic
reset is implied. Real descriptor side effects and factories remain unreviewed. Reports
repeat exactly; no Rust schema/writer changes, new corpus or Rust test claims. Evidence:
step1/property-copy/verification.json under property-set-bounds-development.
Progress: 118/132; 3.1a2/3.1a remain open. Next: concrete property-descriptor copying and
class-factory/default state, native recursive template loading and constructed-owner
resource/boundary dependencies; actual native factory/load/cooking and adaptation state,
remaining callbacks/portal/occluder rebuilding precede structural owner/final-save/last-source
rules. No Engine execution, game writes or launch.

Previous collision resource checkpoint:

Bounds child 3.1a2o is complete: strict read-only CM00 inline/catalogue envelopes and raw
aggregate/SubBoundaries diagnostics, with bounded native prefetch/load/cooking/SaveAs paths
pinned at 44 sites/five code spans. All 641 mounted resource headers match explicit extensionless
catalogue keys. Across 1093 cooked meshes indexed headers are absent128/invalid586/different261/
equal118; all differences remain observations. 4590 of4591 shape requests resolve their cooked
kind/index; the existing missing crate resource remains unresolved. All 3092 documents are
exact and resources reread unchanged; native/corpus reports repeat. Three new regressions,
356 relevant tests pass (one ignored), Clippy same27. Evidence:
step1/collider-resources/verification.json under property-set-bounds-development.
Progress: 117/131; 3.1a2/3.1a remain open. Next: generic accessor clone/CopyFrom wrapper and
constructed-owner resource/boundary dependencies; actual native factory/load/cooking and
adaptation state remain unproven. Continue recursive template loading and remaining callbacks/
portal/occluder BSP/cell/shape rebuilding before structural owner/final-save/last-source rules.
Header equality is not complete contribution evidence. No game writes or launch.

Previous collider adaptation checkpoint:

Bounds child 3.1a2n is complete: bounded nested collider copy/backpointer/cache-reset and
tree-boundary/buffer adaptation dependencies, 50 native pins/five code spans/three vtable
slots. Explicit read-only AABB setter-argument previews preserve native f32 order, quarter
factors, sphere minimum/half extent and capsule live-radius dependency. No readback means
unknown capsule height; no source geometry or structural policy changes. All 21387 shapes
on 3092 exact inputs have mode0. 117 hypothetical stored-box refusals are retained, and all
38 isolated SharedBase/reference arithmetic cases match bit-for-bit. Native/corpus reports
repeat. Four new regressions; 348 relevant tests pass (one ignored), Clippy same27.
Evidence: step1/collider-adaptation/verification.json under property-set-bounds-development.
Progress: 116/130; 3.1a2/3.1a remain open. Next: generic accessor clone/CopyFrom wrapper and
native mesh CacheIn/resource/cooking dependencies, actual adaptation/runtime state and
recursive template loading, remaining callbacks and exact portal/occluder BSP/cell/shape
rebuilding. Structural owner/final-save/last-source rules follow. No game writes or launch.

Previous template patch checkpoint:

Bounds child 3.1a2m is complete: native template transfer/early delegation/late overlay,
private-owner copy and creator/boundary dispatch dependencies are pinned at 46 sites/15
vtable slots/four code spans. Read-only authored_template_chain uses the existing reference
snapshot, preserving ordered metadata/namespace and missing/ambiguous/cyclic outcomes.
All 56254 layer/template identities and 89 one-hop template references on 3092 exact inputs
were inspected; 91 missing layer creator targets retained. Native/corpus reports repeat.
Four new regressions include nonzero metadata, both creator wires, cycles and a 1024-node
chain plus immutable snapshots. 344 relevant tests pass (one ignored), Clippy same27.
Evidence: step1/template-patch/verification.json under property-set-bounds-development.
Progress: 115/129; 3.1a2/3.1a remain open. Next: class-specific accessor clone/CopyFrom,
collider resource/adaptation and native recursive loading dependencies, remaining runtime
state and exact portal/occluder BSP/cell/shape rebuilding. A serialized chain/direct terminal
is not a native merge/constructed-bounds recipe. Structural owner/final-save/last-source
rules follow. No game writes or launch.

Previous direct template attachment checkpoint:

Bounds child 3.1a2l is complete: explicit read-only direct-template attachment diagnostics
for collider/body branches, separate from generic planning and constructed-instance bounds.
Native SetEntity/SetPropertySets casts/flags, template type lookup and bounded creation/patch
dependencies are pinned at 38 sites/seven vtable slots/four code spans. All 1292 template
colliders (17 overriding boxes) and 998 collider-suppressed bodies, 5436 serialized template
GUID candidates and 50406 layer owners were inspected on 3092 exact documents. 91 missing
creator candidates and 979 resolved-pair date differences remain observations; reports repeat.
Three new fixture tests; 340 relevant tests pass (one ignored), Clippy same27. Evidence:
step1/template-context/verification.json under property-set-bounds-development.
Progress: 114/128; 3.1a2/3.1a remain open. Next: full creator/instance patch and geometry
adaptation dependencies, recursive template references, remaining resource/runtime state
and exact portal/occluder BSP/cell/shape rebuilding. Direct attachment certainty does not
establish a constructed instance's complete contributions. Structural owner/final-save/
last-source rules follow. No game writes or launch.

Previous spatial mesh checkpoint:

Bounds child 3.1a2k is complete: strict Occluder3/Room3/4 authored mesh-dependency
inspection and separate stored/inline/catalogue box diagnostics. Native matrix/setter/
OnPostRead triggers, resource-state gates and owner-transform/topology dependencies are
pinned at 40 sites/seven contiguous code spans/two vtables. Isolated SharedBase IsValid
accepts all 380 stock boxes. 739 typed no-ops on 3092 exact documents; 48 stored/file/cache
boxes match, while 332 Room4 names have no mounted inline/cache dependency. These remain
observations without repair or a native load-failure claim; reports repeat exactly.
Four new fixtures, 337 relevant tests pass (one ignored), Clippy same27. Evidence:
step1/spatial-mesh/verification.json under property-set-bounds-development.
Progress: 113/127; 3.1a2/3.1a remain open. Next: template/creator owner-context dependencies,
remaining resource/runtime state and exact portal/occluder BSP/cell/shape rebuilding.
Do not infer complete contributions from stored/header equality. Structural owner/final-save/
last-source rules follow. No game writes or launch.

Previous non-corpus editor checkpoint:
Bounds child 3.1a2j is complete: static review of non-corpus Editor/DummyVisual and
VegetationBrush callbacks, including six inherited vtables and writer/reader dependencies.
Editor writes its +/-100 fallback conditionally and otherwise leaves caller output untouched;
this is separate from the inspector's unresolved +/-50 diagnostic. Brush selects Size or
RubberRadius without halving. 40 native sites/six full ranges; all six classes absent on
53073 owners/188762 sets/3092 exact documents. Native and mounted reports repeat exactly.
Three synthetic layer/template preservation, incompleteness and structural-refusal tests pass;
Clippy same27. Evidence: step1/editor-callbacks/verification.json under
property-set-bounds-development. Progress: 112/126; no contribution schemas or structural
profiles added, 3.1a2/3.1a remain open. Next: remaining non-LOD resource/cache behavior,
template/creator dependencies and exact portal/occluder rebuilds. Structural owner/final-save/
last-source rules follow. No game writes or launch.

Previous Mover/LightStreaks/Vegetation checkpoint:
Bounds child 3.1a2i is complete: full-frame LightStreaks/Vegetation cached-box diagnostics
and Mover host-mode dependencies. Stock GameApp forwards IsEditorRunning to the false Engine
stub; generic host context and all mesh/grid rebuild results stay incomplete. Grid1 cache
inspection explicitly refuses an absent aggregate. 30 native sites/10 full ranges/three
vtables/six exact widening probes; 446 sets/815 Mover animations and 7567 typed no-ops on
3092 unchanged documents, repeated reports exact. All 15 Vegetation boxes match their
owners; one streak mesh/cache difference stays unrepaired. 330 relevant tests pass (eight
geometry; one ignored), Clippy same27. Evidence: step1/special-callbacks/verification.json
under property-set-bounds-development. Current progress: 111/125; 3.1a2/3.1a remain open.
Next: non-corpus editor/vegetation-brush/dummy-visual callbacks needed for completeness,
remaining resource/cache and template/creator dependencies and exact portal/occluder rebuilds.
Structural owner/final-save/last-source rules follow. No game writes or launch.

Previous Animation checkpoint:
Bounds child 3.1a2h is complete: strict authored Animation/BodyPart and tree billboard
frames, complete MA02 file/cache headers and partial resource diagnostics. BodyPart's
nonvirtual helper stays separate from its inherited base-invalid virtual callback; pose/
fallback/attachment branches remain runtime dependencies. 36 native sites/11 full ranges/
three vtables/eight exact arithmetic probes; all 3478 frames/13537 typed no-ops on 3092
unchanged documents, repeated native/corpus reports match. 111 actor resources retain 32
cache/file Boundary differences and seven missing-inline observations without repair.
324 relevant tests pass (eight geometry; one ignored), Clippy same27. Evidence:
step1/animation-callbacks/verification.json under property-set-bounds-development.
Current progress: 110/124; 3.1a2/3.1a remain open. Next: Mover, LightStreaks and Vegetation
callbacks, non-corpus specialized callbacks needed for completeness, then remaining
resource/cache and template/creator dependencies and exact portal/occluder rebuilds.
Structural owner/final-save/last-source rules follow. No game writes or launch.

Previous Particle/SpeedTree checkpoint:
Bounds child 3.1a2g is complete: Particle master/live-buffer boundary dependencies and
strict SpeedTree ST01 file/catalogue inspection. Tree header boxes now contribute only to
approximate diagnostics; copying curve framing distinguishes version1 arrays from discarded
legacy bytes, with the known truncated stock v2 tail still refused. 37 native sites/12 full
function ranges/three vtables and 41 exact file/catalogue pairs; all 5713 tree and 4144 Particle
sets on 3092 unchanged documents, 424796 exact typed no-ops, repeated reports identical.
1058 stored tree-box differences remain unrepaired. 309 targeted tests pass (one ignored),
Clippy same27. Evidence: step1/runtime-callbacks/verification.json under
property-set-bounds-development. Current progress: 109/123; 3.1a2/3.1a remain open.
Next: Animation, BodyPart, tree billboard mesh and other specialized callbacks, remaining
non-LOD cache/resource and template/creator dependencies, exact portal/occluder rebuilds;
then structural owner/final-save and last-source rules. No game writes or launch.

Previous Anchor checkpoint:
Bounds child 3.1a2f is complete: strict Anchor v2 seed diagnostics and runtime Interaction
membership/application visual dependencies. The callback's known +/-300 seed now contributes
without claiming a complete local boundary. 23 native sites/eight complete functions and
isolated native seed arithmetic agree; all 238 Anchors on 3092 unchanged documents remain
approximate, including 145 with zero MaxUsers. 228 stored layer supersets remain unrepaired.
Repeated native/survey reports match; 304 targeted tests pass (one ignored), Clippy same27.
Evidence: step1/anchor-callback/verification.json under property-set-bounds-development.
Current progress: 108/122. 3.1a2/3.1a and Navigation task2.4 remain open; complete runtime
Interaction membership and resource/runtime contributions are not established.
Next: remaining specialized/resource/runtime handlers (particle/tree, animation and specialized
bodies), non-LOD cache/resource and template/creator dependencies, exact portal/occluder
rebuilds; then structural owner/final-save and last-source rules. No game writes or launch.

Previous authored-navigation checkpoint:
Bounds child 3.1a2e is complete: strict authored NavOffset/Zone/NegZone/Path/PrefPath
contributions, native origin inclusion, full3D per-point path radii and strict merge comparisons.
27 native sites/five vtables/12 arithmetic probes and repeated 3092-document census agree:
all 3882 sets accepted, 2537 layer boxes match and 1232 per-set/owner differences remain
unrepaired. Historical Path42/43 frames and raw dates retain exact bytes. Six fixtures cover
unused motion metadata, empty/zero cases, malformed arrays/overflow and unchanged retained
navigation-peer refusal for visual edits. 301 targeted tests pass (one ignored), Clippy same27.
Evidence: step1/navigation-callbacks/verification.json under property-set-bounds-development.
Current progress: 107/121. 3.1a2/3.1a and Navigation task2.4 remain open; callback modeling
does not establish XNAV/loading/path legality or enable donor/presence operations.
Next: remaining Anchor/specialized and resource/runtime handlers, non-LOD cache/resource
and template/creator dependencies, including exact portal/occluder rebuilds; then structural
owner/final-save and last-source rules. No installed-game writes or runtime result.

Previous spatial checkpoint:
Bounds child 3.1a2d is complete: authored weather geometry and approximate serialized
occluder/portal diagnostics, with full nested framing and mesh/world-matrix rebuild review.
44 native sites/three vtables/12 arithmetic probes and repeated 3092-document census agree:
88 weather owners accepted, all 86 layer boxes exact; 39 occluder and 341 room caches stay
approximate, 124 room differences unrepaired. All Shape containers use native-writer version201;
the native reader consumes that word without testing it. Other container headers stay incomplete
in this canonical profile. Shape1 has fixture/native arithmetic evidence only, no stock case.
295 targeted tests pass (one ignored), Clippy same27. Evidence: step1/spatial-callbacks/
verification.json under property-set-bounds-development.
3.1a2 and 3.1a remain open. Next: remaining navigation/resource/runtime custom contributions,
non-LOD resource and template/creator dependencies, including exact portal/occluder rebuilds;
then structural owner/final-save and last-source rules. No structural policy expansion,
installed-game writes or runtime result.

Previous short-callback checkpoint:
Bounds 3.1a1 and children 3.1a2a (LOD), 3.1a2b (attached collider) and 3.1a2c (short
callbacks) are complete. Latest checkpoint: eight authored AreaBox/light/sky/precipitation
callbacks plus attached RigidBody suppression/origin rules, native f32 billboard arithmetic
and masked-overflow refusals. Fresh Strip project OnRead clears trail history. 36 native
sites/nine vtables/eight arithmetic probes and repeated 3092-document census agree: 2762
short contributions, all 4919 layer bodies suppressed, 7154 billboard radii unchanged versus
prior hypot, 215 two-byte strip payloads. Non-suppressed body/overflow and layer/template
billboard plan/readback evidence is fixtures, not stock or runtime operations. 289 targeted
tests pass (one ignored), Clippy same27. Evidence: step1/short-callbacks/verification.json
under property-set-bounds-development. 3.1a2 and 3.1a remain open.
Next: remaining geometric/resource/runtime custom handlers (occluder/portal, weather,
navigation, animation/particle/tree and specialized bodies), non-LOD resource and
template/creator dependencies; then structural owner/final-save and last-source rules.
No installed-game/runtime result or structural class-policy expansion.

Previous attached-owner checkpoint:
The read-only layer-context inspector now models the nonvisual collider's first world-axis
magnitude, f32 squared-length epsilon and origin scaling, without changing structural eligibility
or inferring template attachment. 32 native sites and 12 isolated native/Rust arithmetic probes
agree; all 18936 layer/1292 template collider owners are accounted for on 3092 exact documents.
All 189 nonvisual layer cases have unit scale and matching stored local boxes; nonunit evidence
is fixtures only. Native/census reports repeat, 283 targeted tests pass (one ignored), Clippy
retains 27 existing warnings. Evidence: step1/owner-context/verification.json under
property-set-bounds-development. 3.1a2 and 3.1a remain open.
Next: remaining custom handlers and non-LOD resource/template/creator dependencies, then
composed structural owner checks and last-source policy. No installed-game/runtime result.

Native IsVisual/RTTI, constants and circle
contributions remain as reviewed in the completeness checkpoint. GameVfs now resolves native
case-sensitive L01 chains, requiring matching cache/inline boundaries; first-gap/max-four
enumeration and final-save cache/resource/mount/absence guards survive merged plans.
All 1819 LOD owners resolve across 389 chains on 3092 unchanged documents; 149 chains/153
owners extend the primary. Native sites, native path probe and mounted reports repeat exactly.
296 targeted tests pass (one ignored), 30 atomic late refusals, Clippy 27 existing warnings.
One real layer staged save/read/restore succeeds; stock templates retain the collider-adaptation
refusal, while fixtures verify both template save modes. This is resource eligibility, not an
all-owner operation census or a runtime result. A primary-only loader still proves no LOD chain.
Immediate continuation: remaining 3.1a2 custom contributions and structural owner context, then
last-source/final-save rules in 3.1b. Nonvisual colliders without owner scale context, unknown
contributions, zero-point-only results and navigation edits still refuse; 3.1a remains open.
See notes/property-set-bounds-review.md and
build/tests/property-set-bounds-development/step1/lod/verification.json.

Current checkpoint: Collider 2.3a and RigidBody 2.3b are complete as the accepted offline
IsClimbable and ordinary Item TotalMass-only profiles. RigidBody R1–R7 guards, atomic refusals,
full operation census/repeat and staged layer/template save/restore are verified. PhysicsScene
2.3c is complete for the user-accepted R1–R7 vertical-gravity-only offline profile: four real
owners, 98 forbidden operations, 95 atomic late refusals and exact repeated/final-source
operation reports with four staged restores per run on 3092 unchanged inputs. Broader physics
presence/construction remains explicitly open as 2.3d; replacements do not close task 2.3.

Navigation 2.4a is complete: strict read-only inspection of 18 frames across 14 classes,
79 native accessors and 21 reader/save sites; 27509 accepted sets, 197802 typed no-ops,
316 malformed refusals and 3092 exact documents. Native/corpus reports repeat exactly.
Navigation 2.4b1 and 2.4b2a are complete as a bounded dependency checkpoint: 329 raw lookup
candidates (two false hits pinned), 308 imported API/wrapper sites, 210 lifecycle slots,
75 reviewed native dependencies and all 27509 owner/creator/reference observations.
9872 existing tolerated missing references and ten strict missing targets stay distinct.
Owner/native/candidate reports repeat; both opaque XNAV archives round-trip exactly and
their version6/date/six-count headers are confirmed. World count differences are retained
without claiming corruption or native load equivalence. Evidence: navigation-development/step2.
Navigation continuation: 2.4b2b image/graph construction/loading/filtering/invalidation, 2.4b3 authored/runtime
and final-save rules, then reviewed operations. See notes/physics-scene-review.md and
notes/navigation-review.md. No Navigation donor/presence profile is enabled by this checkpoint.
The separate 57-site pipeline review identifies compiled-project mode/stale-check bypass,
compiler-generated endpoint/intersection state and XNAV load writebacks; reports repeat.
Complete graph correspondence and guarded operations are still required.
410 relevant tests pass (one ignored), Clippy same 29. No installed-game/runtime claim.
Broader gameplay presence/construction, physics presence, Navigation operations and bounds
remain open; the full objective is unchanged.

Tasks 1.1 and 2.1 are complete under the accepted legacy-enum policy. Task 2.2 supports
Book/Letter/Recipe/CastInfo, Item/Interaction, Lock, Inventory, StateGraph and constrained NPC/Dialog donor edits,
with class-specific guards and real-owner operation checks (see the corresponding
`notes/gameplay-*-review.md` files and `notes/gameplay-property-sets.md`). Four initial
manual-test TPLEs remain staged, not installed or user-confirmed.

NPC step 1 is complete: native wire/accessor review and strict read-only schema, eight
observed lists across v78/79/80, 2699/2699 valid sets and 3092 exact document round trips.
NPC step 2 reviewed native consumers and inherited geometry callbacks. Voice/Info dereference
NPC without result checks; Entity::IsNPC tests Navigation rather than NPC.

NPC step 3 enables current-list fresh-state donors and appearance-preserving character replacements.
Presence changes are metadata-only, without character systems; removal requires an unnamed,
isolated owner. A mounted snapshot rechecks required/absent peers, name and isolation at final
save. Native empty-name registration guards checked; LRENT/TPLE fixture save cycles and atomic
late-ref/name/peer refusals pass. Census: all 2699 stock owners attempted, 2567 exact no-ops,
1000 actual metadata replacements (version-only changes excluded), every stock removal refused;
3092 byte-identical inputs. No eligible stock metadata-add owners; do not claim corpus add cycles.
All 407 workspace tests pass (1 existing ignored); no new Clippy warnings. No game installation.

Dialog steps 1-3 support strict current/legacy inspection and current fresh-state donors with
observed trade/teaching values. Replacements keep party bindings/peers; presence changes need
unnamed scriptless non-actors, additions retain the reviewed save envelope without geometry
changes, removals require isolation. Relevance2 Object saving rechecks final authored values,
peers and string meanings, scripts/names/classes, bindings and save flags before backup/write.
All 1501 stock owners are attempted: 1438 exact no-ops, 1499 actual metadata replacements,
every removal refused, no stock addition candidates; fixture add/remove saves and atomic late
condition failures pass. Standalone outputs are assessed as their virtual sources, including
merged staged links; duplicate source outputs refuse. All 3092 inputs round-trip exactly,
419 workspace tests pass (1 existing ignored) and Clippy has no new warnings. Native
reports reproduce exactly. No game installation or manual test.

Damage/Door steps 1-2 are complete: strict read-only v77/v78 Damage and v1 Door schemas,
3030/3030 and 205/205 valid sets, 18325 exact typed no-ops and 3092 byte-identical documents.
Native reports pin modules and verify wire/accessors, relevance0/2 and Door navigation
lifecycle. Consumer scan covers both virtual and imported GetPropertySet: Damage 10 Game /
17 Script lookups, 81 Script_Game calls / 45 exports; Door 2/3, 6 calls / 6 exports. The
reviewed results are guarded, but removal can silently break combat/navigation/quests.
423 workspace tests pass (1 existing ignored), regular Clippy has no new warnings; broader
--all-targets encounters an existing approx_constant error in curved_ground.rs:44. Donor
edits stay disabled; no installation or runtime test. Details: `notes/gameplay-damage-door-review.md`.

Damage/Door step 3 (2026-10-26) enables constrained offline donors. Current Damage preserves
type/script and peers with authored amount 0..200, zero bonus, unit multiplier and null
aggressor; historical inputs remain replaceable without becoming donors. Physical Door
replacements retain Status. Presence/status transitions require unnamed isolated scriptless
metadata owners, direct children of empty roots without children or template indirection;
Damage presence is neutral, Door presence Closed, Door additions keep relevance2 flags.
Mounted final-save policies recheck values, bindings, names, hierarchy, links, outer class/
version consistency and complete peer frames/string meanings before backup/write. LRENT/
TPLE fixture cycles and atomic late failures pass; 429 workspace tests pass (one existing
ignored). All 3092 mounted files reconstruct/re-read exactly: 3175 no-ops, 292 changed
Damage amounts, 60 separate legacy upgrades. Stock removals all refuse and there are no
neutral stock addition candidates; Door status changes remain fixture-only evidence.
Clippy has no new warnings in changed code; native repeat and strict OpenSpec checks pass.
Full-corpus operation evidence is in `notes/gameplay-damage-door-review.md`.

CharacterMovement step 1 (2026-10-26) adds strict read-only schemas for four observed v79
lists, preserving historical AniVelocityInertia and absent new fields. Native proof pins
58 registrations, 60 simple accessors, ten vtable slots, u16-only class data and relevance0;
runtime-only gravity/sensor/report APIs and cached body/collider/NPC pointers are separate.
All 2695 sets validate, 156045 typed no-ops and 3092 documents retain exact bytes; the current
list matches native names/types/order and all bool encodings are canonical. 433 workspace
tests pass (one existing ignored); Clippy has no new warnings. Details and corpus evidence:
`notes/gameplay-character-movement-review.md`. Donor edits stay disabled.
The old NPC IsDown/IsDead label is corrected: type0x24 is ScriptRoutine, not CharacterMovement
(type0x15); the NPC consumer report is byte-identical and existing guards are unchanged.

CharacterMovement step 2 (2026-10-26) completes bounded consumer/lifecycle review: 50 Game,
210 Script and one Script_Game type21 lookups; 150 native IAT sites in Script and 217
sites under 79 Script_Game export labels. Windows128/256 agree; window16 misses two
register-save cases. Combat/sensor/free-jump/control paths use Movement without local
checks; delayed tests, repeated wrapper lookups, nullable caches and unused IsSneaking
stubs are distinguished. Ordinary OnProcess checks RigidBody, but the fixed-floor matrix
callback uses it without a separate check. Shape setup mutates collider materials/groups
and constructs capsules. Reports repeat exactly; wire and default Damage/Door reports
are unchanged. Rust/Cargo were unchanged/not rerun; no installation/runtime test.

CharacterMovement step 3a (2026-10-26) adds read-only owner/tuning evidence, not an edit
profile: both native 16-mode modifier tables checked (raw modes6/15 differ), directional
speed/geometry/modifier coupling pinned. All 2695 owners are named actors, all 2253 layer
owners have creators, 2656 have indexed incoming GUIDs and four indexed names; 3092 files
round-trip/re-read exactly. Current/fresh scalar census: 2565 owners, 20 non-speed families /
22 full profiles; 297 scalar-only candidates in two families, but no alternative speed
tuple shares the full NPC appearance key or the separately compared joint kind/full body
objects. Those exact diagnostics are not proven necessary invariants or a universal
safety verdict. Three comparator tests pass, no example Clippy warnings, native/owner
reports repeat exactly. Evidence: `notes/gameplay-character-movement-review.md` and
`build/tests/gameplay-character-movement-development/{owner-survey,tuning-native}.json`.

CharacterMovement step 3b (2026-10-26) checks selected numeric/animation coupling:
34 byte sites, 18 direct edges and 8 imports, filename-derived nominal speed divisors,
motion selection dependencies and -2 * MoveDecceleration stopping arithmetic. Mounted
names: 2333 motions, 2328 tagged / 5 untagged; zero suffixes alone do not prove a
reachable fault. In-memory self-derived 0.5/0.75 probes yield 5130 changed candidates
on 2565 current/fresh owners, 15390 float changes / 854 document variants. Reparse and
restore-only-movement recover all original bytes; all 3092 inputs round-trip/read back
exactly. Experimental factors do not become numeric domains or approved donor operations.
Four targeted schema tests pass; release example and Clippy pass without example warnings.
Reports reproduce exactly and preceding native reports remain unchanged. No library
profile or game file changed; full details in the same review note.

CharacterMovement step 3c (2026-10-26) enables constrained offline replacement of complete
current/fresh profiles: an exact 22-tuple catalogue, 55 retained non-speed fields, unchanged
forward cap, wrapper/header and actor peers. Mounted final-save guards retain planned
frames/string meanings, owner/ancestor envelopes, hierarchy/context and uniquely resolved
acyclic creator/template chains. On 3092 exact inputs, 2565 no-ops and 255 changed replaces
pass; 42 scalar candidates lack creators and refuse, as do all stock removals and all
presence/legacy/experimental-scaling transitions. A real LRENT and TPLE pass staged guarded
save/readback/restore. Six new tests; 439 workspace tests pass (one existing ignored),
Clippy adds no warnings, reports/catalogue reproduce. No installation/runtime success.

CharacterMovement step 3d (2026-10-26) pins native factory/BindPOType/default dispatch:
omitted LevitationModifier=0.75, FallXZDecceleration=-2000 and warm-up=0.2 (exact f32 bits).
Two missing-only historical lists may receive an approved current donor only when every
existing property and wrapper remains exact; no simultaneous tuning change or historical
donor is allowed. Full composed-save guards remain mandatory. On all 3092 exact inputs,
24 template upgrades pass, 105 AniVelocityInertia migrations and one unmatched missing-only
layer refuse; current 2565 no-ops / 255 changed replacements are unchanged. One real
template upgrade saves/restores in staging; layer upgrades have fixture-only evidence,
not a successful stock case. The missing-set census finds one template with all thirteen
actor peers but no Movement; this is a construction-review candidate, not an authorized
addition. 441 workspace tests pass (one existing ignored), plus one projection test;
release examples and Clippy pass without new warnings, native/survey reports repeat exactly.
No game installation/runtime success. Details: `notes/gameplay-character-movement-review.md`.

CharacterMovement step 3e (2026-10-26) pins the native unregistered-name path: ReadData
resolves no property for AniVelocityInertia and PropertyReadSkip discards exactly its
payload through the base deprecated handler. The LegacyAnimationInertia list may now
upgrade by dropping only that field and adding the three native defaults; the loaded
state is unchanged. Census: 104 of 105 inertia sets upgrade (one lacks its creator),
all other operations unchanged; a stock layer upgrade saves/restores in staging.

Movement presence is refused by the accepted policy (2026-10-26); whole-actor copies are the
construction route. CombatSystem now has constrained NPC-only replacement of resolving
species/FightAI names, exact retained state/wrappers and mounted final-save frame/envelope
and fresh library checks. Presence, Item changes and mixed edits refuse; exact stock no-ops
retain test outliers. All 450 workspace tests pass (one existing ignored); release CLI/example,
Clippy (same 29 previous library diagnostics) and strict OpenSpec validation pass.
Details and corpus evidence: `notes/gameplay-combat-system-review.md`.
Mounted census: all 3092 inputs exact, 2715 no-ops and 2696 self-derived changed replacements
(2253 layer / 443 template); 19 Item replacements, 2715 removals and three additions refuse.
Real layer/template staged saves restore, full repeat is byte-identical. A scoped shared-prefix
remap retains duplicate string indices without relaxing the exact retained-byte policy.

Skills step 1 (2026-10-27): native project wire is u16 + 34 signed base longs, with an empty
ordinary property list. Runtime modifiers and the Native save payload remain separate.
Strict read-only v1/v4 schema accepts all 2715 sets (78 v1, 2637 v4); all 92310 words and
3092 documents reconstruct exactly. Three new tests (453 workspace tests total, one existing
ignored), unchanged 29 Clippy diagnostics, byte-identical native/specialized/generic repeats.
Twelve stock protection values of -1 stay signed; observations define no edit range. No donor
profile is enabled. Details: `notes/gameplay-skills-review.md`.

Skills step 2 (2026-10-27): bounded consumer scan pins 30 Game/35 Script type86 lookups,
six Game paths without local tests (one through nullable RTTI into weapon-config reads),
17 guarded Script groups and 34 fixed-index wrapper pairs; 21 Script / 221 Script_Game IAT
sites. Missing GetTotal=-1 can cancel damage through the negative-protection branch.
Native setters, HP/MP/XP coupling and current-save array replacement are distinct from raw
OnRead. Owner census: 3 special NPCs and 12 Routine owners without Skills, 19 nonneutral
Item owners, 49 NPCs with authored nonpositive max HP. All 3092 inputs unchanged; reports
repeat exactly, earlier native/survey reports unchanged, no new Clippy diagnostics. Rust
library/tests unchanged/not rerun; no edits or runtime claim. Details in the same review note.

Skills step 3 (2026-10-28, narrow policy chosen by the user): native ms_arrSkillInfos min/max
and the GetXPNext relation are pinned (`tools/check-gameplay-skills-domain.py`) and drive a
seven-rule table on changed words only. NPC-only replacements; presence, Item owners and mixed
edits refuse; final saves recheck frames/strings/envelopes and rules. Census: 3092 exact inputs,
2715 no-ops, 2696 self-derived STR replacements (2253 layer / 443 template), 19 Item, 2715 STR 201,
2715 removal and 3 addition refusals; real layer/template staged saves restore; repeat identical.
459 workspace tests (one existing ignored), same 29 Clippy diagnostics.

Party (2.2c, 2026-10-28, policy chosen by the user): native wire, gCPartyAdmin (runtime only,
rebuilt from member names at load) and Script/Script_Game consumers are pinned; PartyArea gates
dialog infos by a case-sensitive area-name match. Strict schema for 2696/2696 sets. Edits:
replacements of PartyMemberType/Waiting/AutoRejoin/PartyArea only, on NPC owners incl. PC_Hero;
class data byte-exact, legacy v1/v2, presence and mixed edits refuse; final saves recheck frames
and areas of the merged project. Census: 3092 exact inputs, 2696 no-ops, 2635 Waiting and
666 PartyArea replacements, 61 legacy, member-type-7, unknown-area and presence refusals; real
layer/template staged saves restore; repeat identical. 467 tests, same 29 Clippy diagnostics.

ScriptRoutine (2.2d, 2026-10-28, user-selected policy): only Routine changes on current-list
NPC owners without Item, incl. PC_Hero; new names are exactly ContinueRoutine + 30 native Rtn_*
registrations. Empty/absent names, legacy, presence and mixed edits refuse. Runtime fields,
wrappers, peers and owner/ancestor envelopes remain exact, checked again at final save.
Nineteen atomic late-refusal cases and a duplicate-string remap regression pass. Mounted census:
3092 exact inputs, 2708 no-ops, 2636 changed replacements (2218 layer / 418 template), 63 legacy
and 9 non-NPC changed replacements refused; real layer/template staged saves restore.
The full operation report repeats byte-for-byte.
476 workspace tests pass (one existing ignored); Clippy has the same 29 library diagnostics.
No game installation, runtime AI or existing-save compatibility claim.

Effect step 1 (2026-10-28): strict read-only schema for four observed v1 lists, all 6898 sets,
103001 exact typed no-ops and 3092 exact documents. Native project u16-only wire and separate
Enabled-only Native save payload pinned, with all 15 registrations/getter offsets and enums;
both reports reproduce exactly. Three new tests, 84 library unit tests pass (one existing
ignored), Clippy unchanged at 29.
Effect step 2: 51 native sites, bounded 2 Game/20 Script lookups and 57 Script_Game IAT calls
under 21 labels. Main/runtime effects separated; quality fallback, lowercase library keys,
target handling, ranges and owner termination reviewed. Survey: 818 exact library envelopes,
6898 owners in 28 signatures, two unresolved names and special target/kill templates. Reports
repeat byte-for-byte. Sequence commands/transitive dependencies remain opaque.
Effect step 3 (accepted by the user 2026-10-28): current-list replacements of the three resolving
names, Offset and Enabled only; ordinary Self/Decay modes, absent TargetScript, no Item/Projectile
and reviewed unchanged peers. Frozen metadata/wrappers/ranges and fresh mounted-library/owner
final-save guards. Six unit tests and four integration tests cover rules, duplicate indices,
layer/template save/restore, 25 atomic late owner refusals and stale/missing library failures.
Full census: 3092 exact inputs, 6898 no-ops, 6705 changed five-field replacements
(6323 layer / 382 template), 193 refused changed owners, all unknown-name/removal probes and
three additions refused; real staged layer/template saves restore. 486 workspace tests pass
(one existing ignored), Clippy unchanged at 29; full operation reports repeat byte-for-byte.
Task 2.2e closes as an offline profile; no runtime or existing-save compatibility result.

MapInfo/Map (2.2f, 2026-10-28/29): strict read-only schemas for all 177 + 12 sets; consumers,
owners and loc/CanUse domains pinned by three native checkers. Accepted narrow replacement profile:
stock MapImage, mounted-loc ToolTip/Title, registered CanUse_Map_* scripts, Priority 0..i32::MAX,
stock-oriented bounds; Marker/images frozen; NPC/FreePoint and map-item owners only; fresh
localisation and owner checks at final save. Frozen {PC_Hero} markers are retained without name
resolution (ambiguous in the corpus). Full census: 3092 exact inputs, all 189 owners accept exact
no-ops and changed all-field replacements (173 layer / 4 template MapInfo, 1 / 11 Map), every
value/removal/addition probe refuses, staged layer/template saves restore for both classes; report
repeats byte-for-byte. 497 workspace tests (one ignored), Clippy unchanged at 29. Task 2.2f closes
as an offline profile; runtime marker persistence and old-save compatibility are not claimed.

Projectile2 (2.2g) step 1 (2026-10-29): native wire pinned (type 70/v1, no class data, not saved,
embedded flight paths without class data) and a strict read-only schema for four observed
layouts accepts all 40 sets; no edit profile. Step 2: consumers/owners pinned (flight path
selection, sweep/script handling, runtime-only DistanceToImpact and Seeking target, empty
GetDependencies, 3 unregistered scripts on the legacy Seeking event template). Step 3 (accepted
narrow replacement profile): non-legacy layouts only; positive velocity/sweep radius, finite pivots,
spin and Ballistic floats; ShootEffect from the mounted effect library; scripts from generated
per-role registered stock lists; FlightPathType/Seeking/DistanceToImpact frozen; 7 stock owner
signatures; fresh library and owner checks at final save. Full census: 3092 exact inputs, all 40
owners accept exact no-ops, 39 accept changed replacements (18 layer / 21 template; the legacy
WithoutSweepTest template refuses), every effect/script/FlightPathType/removal/addition probe
refuses, staged layer/template saves restore; report repeats byte-for-byte. 504 workspace tests
(one ignored), Clippy unchanged at 29. Task 2.2g closes as an offline profile; runtime flight and
old-save compatibility are not claimed.

WaterZone (2.2h) step 1 (2026-10-29): native wire pinned (type 91/v79, class data u16 1, not
saved, not template-referenced; sub-zones are bCObjectBase v201 with their own payload) and a
strict read-only schema for the single observed layout accepts all 37 layer sets; no edit profile.
Step 2: consumers pinned (navigation registration, DetectWaterContact sub-zone tests and
OnContact, wade mode, melee/script water effects from EffectMaterial, emitter respawn; sub-zone
caches derived only by an editor-side function) and owners surveyed (37 level-mesh owners,
water/lava/fog, all set Emitters missing, caches consistent with the points).

WaterZone step 3a pins the accepted R1-R7 value domains; step 3b (2026-11-02) enables layer-only
replacement with exact stock peers, frozen SubZones/Emitter and mounted final-save guards.
Layer fixtures cover all editable fields, refusals and actual staged/installed save/restore.
Step 3c (2026-11-02) confirms 70 atomic installed/staged refusals for late owner edits, composed
template removal/GUID change/ambiguity and mounted template replacement/removal; four positive
save/readback/restore cycles pass, including composed unrelated template changes. 105 library
and 101 property_sets tests pass (one ignored); no production-guard changes were needed.
WaterZone step 3d closes 2.2h as an offline profile: 3092 exact inputs, all 37 layer no-ops and
five-field replacements, 302 expected refusals, real layer staged save/readback/restore and
byte-identical report repeats. Native reports remain exact; targeted release/Clippy pass, with
the same 29 library warnings. No installed-game change, runtime water or old-save result.
System owners (2.2i) step 1 (2026-11-02): strict read-only schemas for Clock v74, GameScript v1
and SectorPersistence v1; 62 native byte/import sites and exact registration/accessor lists.
Clock's exported trigger accessors are not registered fields. All 15 sets on five World_MCP
owners validate; 75 typed no-ops, 349 persistence entries, 3092 exact documents, identical native
and census repeats. Persistence reuses its existing registry decoder; structural profiles remain
disabled. 108 library tests pass (one ignored), same 29 Clippy warnings.
System-owner step 2 pins 64 consumer/lifecycle sites, reviewed bounded lookups and seven stock
registered callbacks. MCP construction, Clock timing/weather/quest dependencies and GameScript
global lifecycle effects are distinct from passive metadata. Owner reports repeat, five system
layers bind uniquely to worlds, and the current persistence audit equals its earlier baseline
(776 documents / 349 exact encodes / six accepted dry plans and two guard refusals).
The user accepted the narrow initial Clock-time profile (2026-11-02): only Hour 0..23 and
Minute/Second 0..59; all other values/peers exact, world-bound MCP only, registry final-save
guards, no generic GameScript/Persistence or presence/template/mixed edits.
Step 3a value rules are complete: exact schema/metadata, bounded final time tuple and frozen
other values without stock-baseline normalization. Five mounted no-ops, 15 accepted tuples and
55 refusals on 3092 exact inputs; identical repeat. 110 library tests (one ignored), Clippy unchanged.
Step 3b enables the constrained Clock replacement with exact peers/frames/envelopes and cached
registry baseline plus final-composition world/source guards (installed and staged). MCP uniqueness
is world-scoped; ambiguous/shared bindings refuse. Four integration tests cover all signatures,
refusals and actual save/readback/restore, stale registry and composed detach/comment cases.
357 relevant tests pass (one ignored), Clippy retains the same 29 diagnostics.
Step 3c confirms 117 atomic installed/staged refusals and six exact positive save/restore cycles.
New composed SysDyn-sector fixtures exposed lost case in new document names; staging retains
native spelling separately from normalized reference keys, and final registry composition uses it.
361 relevant tests pass (one ignored); Clippy remains at 29 existing diagnostics.
Step 3d closes 2.2i as the accepted offline profile: all five Clock owners accept no-ops,
combined/per-field time edits and both boundaries on 3092 exact mounted inputs; five actual
staged saves/readbacks/restores per run and 108 expected refusals. The final 3532-byte reports
repeat exactly. Retained opaque billboard data and spelling of newly introduced/revealed PAK
registry sources are guarded; no generic peer editing is enabled. 363 tests pass (one ignored),
Clippy retains 29 warnings; native/consumer/owner reports match earlier baselines. Value domains
are unchanged; the value-only example's old profile flag was renamed after planner enablement.
Legacy Focus (2.2j) is complete as read-only inspection: the exact v44 header, 80 ordered fields
and two-byte class data accept all 35 sets in one Testlevel layer. All 3092 documents remain
exact, 2800 typed no-ops and 111 generic edit refusals; native and corpus reports repeat exactly.
Five reviewed native images lack the class and three old enum identifiers; no native ID,
editable enum domain or structural profile is added. 118 lib + 105 property_sets tests pass
(one ignored), Clippy unchanged. Details: `notes/gameplay-legacy-focus-review.md`.
Physics (2.3) is split into collider, rigid body and PhysicsScene review. Collider step 1 is done
(2026-11-02): native type14/PS v63/shape v74, 23 registrations and 76 pinned sites; strict
read-only schemas for three PS and two nested lists. All 20228 PS and 21387 shapes pass on
3092 exact documents, 482295 typed no-ops; native and corpus reports repeat identically.
Three raw negative-infinite box extents in one test shape are retained and diagnosed. Exported
AdaptToAABB/AdaptScale are not serialized registrations; legacy EnabledAsClimbTarget is not aliased.
226 targeted tests pass (one ignored), Clippy retains 29 library warnings; generic collider edits
remain disabled. Details: `notes/physics-collider-review.md`.
Collider step 2 is complete: 68 bounded lookup candidates, 33 selected sites, seven lifecycle
slots; creator-dependent effective climbability, template sharing, body/movement caches,
notifications, bounds and scale reviewed. A 3092-document owner/resource census has 70 signatures,
614 no-creator and 58 missing-creator layer instances; 4590 cooked kind/index matches, one
missing test resource, one scaled triangle and one nonuniform layer owner. Reports repeat exactly.
The user accepted the narrow step 3 policy (2026-11-02): only existing IsClimbable on reviewed
layer instances with unique creator bindings and retained geometry/peers/envelopes; template,
presence/mixed edits and anomalous cases remain read-only. Continue implementation through
3a value rules, 3b profile/eligibility/final guards, 3c atomic late refusals and 3d mounted operations.
Steps 3a–3c enable the accepted flag-only layer profile with frozen nested wire, reviewed peers,
unique direct creator and conservative geometry/resource eligibility. Final saving rechecks
planned owner/ancestor/creator frames, strings and fresh resources/VFS. Five integration and five
private save tests cover installed/staged save/restore, 102 atomic late refusals, three early
resource-edit refusals and four positive composed cycles. All 380 relevant tests pass (one ignored),
Clippy retains 29 warnings. Step 3d is complete (2026-11-04): all 20228 owners assessed,
15545 layer no-ops/toggles with exact byte restoration, 101140 forbidden-operation refusals,
3391 read-only layer / 1292 read-only template owners. Both real-layer staged save/restore
cycles pass per run; 11724-byte reports repeat exactly. All refusal reasons are reviewed,
including an independent audit of 2683 conservative outer-AABB refusals. Immutable baseline
decode caches retain all fresh/final guards; 382 tests pass (one ignored), Clippy same 29.
Evidence: physics-collider-development/step3/3d; `notes/physics-collider-review.md`.
Interrupted outputs are not evidence. No game writes/runtime/save-compatibility claim.
Do not repeat completed collider phases or ask the accepted IsClimbable policy again.
RigidBody (2.3b) step 1 is complete (2026-11-04): strict read-only v65 schema, 13 own properties
plus inherited PhysicsEnabled, exact 86-byte state payload and inherited save relevance 0;
50 native sites. All 5917 sets validate, 82838 typed no-ops and 3092 exact documents; native/
corpus reports repeat exactly. Raw vector bits/28-byte blocks stay unchanged and separate from
authored values. Two unit tests cover preservation and 19 malformed frames; 382 relevant tests
pass (one ignored), Clippy retains 29 warnings. Step 2 is complete: 66 pinned sites, 76 lookup
candidates, ten lifecycle/template slots and all 5917 owners / 30 signatures on 3092 exact inputs;
reports repeat. Template patch can clone/replace body sets; raw caches are interpolation state.
The user accepted R1-R7 TotalMass-only ordinary Item edits, finite 0.2..300, every other field/raw
byte/peer/envelope frozen, checked creators/resources and final-save guards. 3a is complete:
5653 value no-ops, 22612 accepted values, 113060 refusals, 264 special-state owners; repeat exact,
four targeted tests pass. Steps 3b–3d are complete: 13 reviewed peer signatures, 144 atomic late
refusals, eight initial and eight composed save/restore cycles; 392 relevant tests pass (one
ignored), same 29 Clippy warnings. All 2393 eligible layers / 503 templates accept exact no-ops
and mass replacements; 35502 forbidden operations refuse. Both full reports match exactly
(4192 bytes, SHA256 9dc060a5c1e1a512906fd3ea39081e9019e7ca744fddedccbf268cc2291e0c00),
with real staged layer/template saves restored and all 3092 mounted inputs unchanged. The
refusal audit confirms 53 Animation/Projectile2 Item exclusions, one nonfinite collider and
six missing creators after geometry checks; no ordinary-source/nonordinary-creator mismatch.
2.3b closes for the accepted offline profile; no runtime/old-save/template-patch persistence claim.
See `notes/physics-rigidbody-review.md`.
Task 2.2 remains open for its broader presence/construction scope; replacement and read-only
profiles do not establish general actor construction or removal.
Details: `notes/gameplay-system-owners-review.md`. Preserve fail-closed actor/geometry dependencies; do not
claim unreviewed actor construction/removal or close 2.2 from replacement-only evidence.
Details: `notes/gameplay-character-movement-review.md`.
Physical Door graph/geometry transitions and broader Damage value/script policies remain
refused; fixture metadata cycles do not establish stock presence transitions or runtime
success. Physics/navigation/bounds remain open; the full objective is unchanged.
