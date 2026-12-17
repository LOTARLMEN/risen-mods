# Navigation wire and schema review — Rev.2045

2026-11-06, task 2.4a: strict read-only inspection. This does not enable a navigation donor,
geometry edit, cache rebuild or actor construction profile. Task 2.4 and the wider objective
remain open for consumer/dependency review and guarded operations.

## Evidence and schema boundary

`tools/check-navigation-wire.py` verifies the installed Game/Engine/SharedBase hashes,
fourteen native type/version getters, 79 registered field accessors and fourteen vtables.
All current property lists match native registration order exactly. The checker pins current
writer stream calls (u16, followed by bCDateTime for five classes) and 21 reader/save branches.
SharedBase +0x67f20/+0x1fc50 copy exactly eight date bytes; inspection preserves those bits
without conversion, validation of the date's meaning or updating a timestamp.

The schema catalogue `data/navigation-schemas-rev2045.json` contains 18 exact observed
combinations of outer class version, internal wire version and ordered field names/types.
The generator checks each current list against native order; historical lists are separate
profiles, never inferred by dropping fields or accepting all versions between observations.
`property_sets::navigation::check_navigation_schema` checks object/list/property headers,
exact frame/list correspondence and complete two-/ten-byte class payloads. Generic typed
validation retains signed/unknown enum observations but refuses malformed/nonfinite values.
No enum domain, geometry consistency or donor policy follows from schema acceptance.

| Class | Type | Outer class version | Observed internal version | Class bytes |
|---|---:|---|---|---:|
| gCCollisionCircle_PS | 7 | 1 | 40 | 10 |
| gCDynamicCollisionCircle_PS | 6 | 1 | 37 | 2 |
| gCNavigation_PS | 5 | 1 / 38 / 39 / 40 | 38 / 39 / 40 | 2 |
| gCNavZone_PS | 8 | 1 | 43 | 10 |
| gCNegZone_PS | 9 | 1 | 39 | 10 |
| gCNavPath_PS | 10 | 1 | 42 / 43 | 10 |
| gCPrefPath_PS | 11 | 1 | 39 | 10 |
| gCNavHelper_PS | 12 | 1 | 38 | 2 |
| gCNavOffset_PS | 49 | 1 | 1 | 2 |
| gCAnchor_PS | 65 | 2 | 2 | 2 |
| gCAIHelper_FreePoint_PS | 27 | 1 | 1 | 2 |
| gCAIHelper_Label_PS | 26 | 1 | 1 | 2 |
| gCAIZone_PS | 74 | 1 | 1 | 2 |
| gCArena_PS | 50 | 1 | 1 | 2 |

Outer and internal versions are deliberately independent. In particular, gCNavigation's 62
outer-v1 records have internal v38 and a list without water callbacks; the sole outer-v38
record retains water callbacks and old Trail. The 58 outer-v39 records use BackTrail without
VisitedNavClusters; 2575 v40 records include VisitedNavClusters. The current native constructor
registers BackTrail, not Trail. Inspection preserves both exact historical types/lists and
does not relabel or upgrade either. Existing generic structured-value/reference decoders
cover the qualified gSRoutine/gSTrailElement/gSVisitedNavCluster records; this work does not
change their format or missing-reference policy.

NavPath's 18 internal-v42 records omit OnlyPlayerAsTarget; 1191 v43 records include it.
Native OnRead initializes that member false before v43 (+0x9376f9/+0x9376ff), but the schema
does not insert the absent field into serialized project data. Other reviewed reader branches
initialize historical tolerances, cost factors and proxy data; unobserved older array layouts
are not accepted merely because the native reader has a branch for them.

Save relevance/encoding is a separate boundary: Navigation returns relevance1 and writes a
native payload including routines/proxies; Arena returns relevance2 (object saving); Anchor
and AIZone return relevance0 directly, remaining classes inherit Engine relevance0. Current
project u16/date payloads must not be confused with saved actor navigation state. This review
does not add a save writer, migration or runtime compatibility guarantee.

## Mounted checks

`navigation_set_survey` uses effective mounted LRENT/TPLE inputs, verifies whole-document
round trips and re-reads original bytes at the end. It assesses all fourteen classes in one
pass: 27509/27509 sets accepted, 197802 exact typed no-ops, 3092 exact documents. Scalar
values, array sizes, native dates, peers and every schema/version frame remain visible in
the JSON. Typed preservation does not prove that a point/radius/count tuple is geometrically
valid for native navigation; no repair, sorting or consistency normalization is performed.

Two tests cover all 18 schemas, exact arbitrary date bits, signed values, unknown enums,
disabled donor profiles and 316 malformed variants without rewriting the object. Existing
GUID/name indices and runtime-tolerated missing navigation targets are unchanged.

Evidence: `build/tests/navigation-development/step1/verification.json`. Native and strict-schema
reports repeat byte-identically (47420 / 1432617 bytes). Generator --check reproduces all
18 frames; `tools/check-navigation-evidence.py` checks the counts, tests and repeats.
The relevant library/property_sets/document/registry suites pass 410 tests (one existing
ignored); Clippy retains 29 library warnings and no new example warnings.
No game files were written and the game was not launched.

## Consumer census and owner/cache checkpoint — 2.4b, 2026-11-06

`tools/check-navigation-consumers.py` pins four installed module hashes and surveys type
immediates/LEA displacements before virtual +0x198 / imported GetPropertySet calls at windows
128 and 256. It also includes direct imported APIs and PSNavigation/PSAnchor/PSAIZone/PSArena
script wrappers; Script_Game has no such immediate candidates but has 228 wrapper call sites.
The 329 raw candidates are not 329 proven consumers. One window disagreement is retained and
explained; the larger scan is not silently discarded to make the windows agree.

| Class | Game candidates | Script candidates | Script_Game import sites |
|---|---:|---:|---:|
| FreePoint | 3 | 0 | 0 |
| Label | 0 | 0 | 0 |
| AIZone | 0 | 21 | 5 |
| Anchor | 6 | 17 | 9 |
| Arena | 5 | 3 | 6 |
| CollisionCircle | 5 | 0 | 0 |
| DynamicCollisionCircle | 13 | 4 | 0 |
| NavHelper | 1 | 0 | 0 |
| NavOffset | 9 | 1 | 0 |
| NavPath | 28 | 1 | 0 |
| NavZone | 36 | 1 | 0 |
| Navigation | 43 | 129 | 208 |
| NegZone | 2 | 0 | 0 |
| PrefPath | 0 | 0 | 0 |

The additional Engine type8 candidate is false: constant +0x34a1eb belongs to a PhysX function
ending +0x34a21e, while the virtual call +0x34a28c belongs to the next function. Game's apparent
Anchor +0x8e3d97 is also false: the preceding branch requires R14D=11, so LEA EDX,[R14+65]
requests type76 Effect. The regex starts inside the REX-prefixed instruction. Conversely,
Script Entity::CanGoto +0x2089ff/+0x208a0f is genuine type5 despite crossing pdata ranges:
EDI was zeroed and the returned RBX is checked locally. Do not use pdata range crossing alone
to discard a hit or infer that it is genuine. The other LEA bases, intervening register writes,
result lifetimes and unobserved indirect/variable-type/RTTI paths are not a complete CFG audit.
All candidates retain bytes and explicit review labels. Entity::IsNPC +0x20e044 requests
Navigation type5; this neither proves NPC membership nor authorizes character construction.

The report records 15 lifecycle slots per class (210 total), including template referencing,
listener/notification, save callbacks, process entry/exit, boundary and OnListenEntityEvent;
FF25 forwarders retain their imported target names. `tools/check-navigation-lifecycle.py`
separately pins 75 semantically reviewed sites, not every candidate above.

### Mounted owner and reference observations

`navigation_owner_survey` uses the same 3092 effective mounted LRENT/TPLE inputs, checks each
navigation schema, builds a diagnostic GUID graph from those exact documents and uses the
mounted registry for world membership. The graph is deliberately not an authoring snapshot;
its evidence cannot bypass mounted final-save requirements. At the end all original documents,
registry inputs and both compiled cache inputs are read again from a fresh VFS. Generic GENOMFLE
round trips of the opaque XNAV bodies are exact; this is not a graph codec test.

All 27509 sets have owner/peer/creator/world observations. Missing creators occur in 41
DynamicCollisionCircle and 46 Navigation owners; these are not donor construction candidates.
FreePoint/Label references are not the whole dependency surface: names, scripts, interaction
lookups and runtime registration also matter. No class acquires an add/remove profile here.

The surveyed Navigation/NegZone/PrefPath fields have 9872 currently missing references covered
by the existing runtime-tolerated field policy. Another ten missing references are strict:
one NavHelper LinkedToEntityProxy, four NavPath ZoneAEntityProxy and five ZoneBEntityProxy.
There are no ambiguous targets in these observed references. Missing allowances are preserved
only with the original owner/field/namespace/GUID/extra and continued missing resolution;
they never admit a newly missing binding. The existing rationale/native sites remain in
`notes/project-references.md`; this census does not alter that policy.

Paired corpus cardinalities agree: all 15337 circles have CircleCount=Offset.len=Radius.len
(8382 one-circle, 6955 two-circle); all 1359 NavOffsets pair motion/direction counts (1039 one,
320 two); all 1209 NavPaths and 81 PrefPaths pair points/radii. Array radii are positive.
Four NavPath records, two NavZone records and one NegZone/PrefPath record each contain
one point. A stock prototype/schema match therefore does not prove usable path/polygon
construction. No array is resized, repaired, reordered or converted by the survey.

### Native map and compiled header dependencies

Native listener events3/4 register/deregister Zone, Path, Circle, PrefPath, FreePoint and
NavOffset only when attached to geometry and referring to the owning set. Zone and Path cache
the inverse owner world matrix. Circle registration additionally requires EnabledAsObstacle.
Circle/PrefPath runtime objects transform their local points by the owner world matrix.
NavZone GetBoundary merges Point values; NavOffset merges the origin and each motion position
(28-byte elements). Thus geometry and bounds/pose are linked even when class wire is small.
Anchor uses a separate NavigationAdmin list; removal clears associated Interaction anchor
pointers. Absence of an Anchor count in XNAV does not establish independence.

OnPostRead also normalizes runtime state: Circle overwrites CircleCount from Offset.len and
converts zero DefaultRadius to 200; Navigation GameReset can create a Start routine when empty.
Navigation OnProcess binds DynamicCollisionCircle and CharacterMovement pointers and attaches
the circle to a zone. Saved navigation state and project authoring data remain different formats.

`gCNavigationMapCompiler::WriteLists` +0x908af0 emits, inside GENOMFLE:
11-byte `GE3-NAV-MAP`, u32 version6, u32 zero, eight date bytes, then six u32 list counts in
order Zone/Path/PrefPath/NegZone/CollisionCircle/Interaction. Their map count offsets are
+0x68/+0x80/+0xc8/+0x98/+0xb0/+0x158, verified against the registration routines.
See the following checkpoints for the body arrays. Both mounted files have that header and
five archive strings:

| World | XNAV bytes | Zone | Path | Pref | Neg | Circle | Interaction |
|---|---:|---:|---:|---:|---:|---:|---:|
| Testlevel | 38347 | 20 | 16 | 0 | 0 | 76 | 290 |
| World | 1869592 | 1089 | 1188 | 80 | 115 | 7889 | 6085 |

The registered Testlevel document counts match this header. World document counts have one
more Path, 45 more enabled circles and four more Interactions. These are diagnostic counts
of registered project sets, not a reconstruction of native loading/filtering. They do not
prove that stock data is corrupt, nor may a save silently normalize the difference.

`RecompilationNeeded` +0x907880 can return false early under VFS +0x18, identified by
Engine +0x282970 as `IsCompiledProjectFolder` (not NoPacked/NoPhysical);
otherwise it checks signature, version>=6, latest date and the six counts. `GetLatestModificationTime`
+0x907b60 scans Zone +0x1c0, Path +0x170, **PrefPath** +0x88 and NegZone +0x78. It does not scan
Circle dates, despite Circle notifications writing +0x88. A timestamp update alone therefore
does not prove cache invalidation. `CompileStaticNavigationScene` +0x90eea0 resets Zone/Path
runtime state, chooses ReadLists or CreatePSObjects/RecompileStaticNavigationScene based on
flags/staleness/read success, then prepares additional runtime maps. Project PS edits alone
cannot be equated to that pipeline. Rebuilding the cache from authored data and proving
invalidation remain open.

The separate `tools/check-navigation-pipeline.py` pins 57 additional compiler/load sites:
the reviewed NavigationAdmin call +0x8facef passes the last bool=true, so this call bypasses
the optional RecompilationNeeded branch. The cache selection review below traces this path
from the new-game and saved-game menu actions.
Recompile requires a native map tester, runs quad/path/neg/circle/pref/helper/cluster/intersection/
map/interaction passes and writes XNAV only under its separate boolean gate. Path endpoint
ZoneA/B and NavTestResult are derived there. Intersection computation requires >=2 points and
uses owner world transforms; zone legality can check >=3 points and segment intersections.
Those checks are not reproduced by accepting the serialized arrays alone.

ReadLists marks compiled-data mode and restores topology, Path intersection properties and
Interaction navigation-zone bindings from cached set proxies. Reviewed proxy results are checked
before these writes; this does not establish a complete bounds/null audit. It also constructs
cached NegZone/Circle/PrefPath runtime geometry. Editing an apparently derived project property
can therefore be overwritten by the cache. Full XNAV correspondence is an authoring dependency,
not merely an optional optimization or a timestamp to bump.

Label is template-referenced (native +0x7a6340 returns true). Label and FreePoint GetBoundary
both call SetBox around the origin with constant50; this is a confirmed boundary contribution,
not evidence that Label can be added/removed from arbitrary owners without final-save checks.

Evidence: `build/tests/navigation-development/step2/verification.json`, checked by
`tools/check-navigation-dependency-evidence.py`. Owner/candidate/lifecycle/pipeline reports repeat
byte-identically. Clippy has the same 29 library warnings, no owner-survey warning. No game
file writes, launch, navigation runtime test or old-save claim.

## Compiled spatial grid — 2.4b2b1, 2026-11-23

`WriteLists` at `0x908d0e` writes the grid after the 51-byte XNAV v6 body
header. The outer columns, each column's cells, and both lists in each cell
use a marker byte `1` followed by a signed 32-bit count. `RunQuadDetection`
appends zones to the first list (`0x905388`) and paths to the second
(`0x905645`). Each entry is an `eCEntityProxy` v1. The presence byte gates a
20-byte `bCPropertyID`, including its metadata word. The six floats after
the grid are min/max X, min/max Z, and X/Z cell widths. `ReadLists` calls the
nested reader at `0x6bb270` before loading these six fields.

`xnav::Grid` preserves the date, metadata, order, empty proxies, float bits
and remaining graph bytes. Its cell lookup follows the indexed branch at
`0x90192d`. Subtract each axis origin, divide by the corresponding width,
truncate in single precision and clamp to the grid. Treat an integer
conversion overflow as index zero, as in the native branch. Entity
resolution, geometry filters and the native full-list fallback follow
separately. Malformed markers, counts, proxy headers and truncated prefixes
refuse. The rest of the compiled graph remains opaque.

Testlevel has a 2 × 2 grid with 23 zone and 17 path entries. World has an
11 × 14 grid with 1,654 zone and 1,319 path entries. All 3,013 entries
resolve to their expected class in a selected sector of the corresponding
world. The distinct zone/path counts agree with both headers. The extra
mounted World path is `Nav_Path_Low` in `Game_Start_NPC_01.lrent` at index
11. A fresh `override_diff` shows it is present only in the loose override.
This identifies the specific path difference. Circle and Interaction
differences remain separate.

The two reports match on 3,092 exact mounted layer and template documents.
Both compiled archives round-trip, including the reconstructed grid and
unparsed remainder. The survey checks 158 cell coordinates and preserves
the existing owner/header observations. Eight native code spans and 418
Rust tests pass, with one test ignored. Evidence is under
`build/tests/navigation-development/step2/grid`.

```powershell
$report = 'build/tests/navigation-development/step2/grid'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\navigation_owner_survey.exe .. --grid > "$report/owners-grid.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --grid > "$report/owners-grid-repeat.json"
python -I tools/check-navigation-grid.py --game .. --evidence $report
.\rust\target\release\examples\override_diff.exe .. Game_Start_NPC_01.lrent > "$report/override-diff.txt"
```

## Cached geometry — 2.4b2b2, 2026-11-24

`WriteLists` follows the six spatial parameters with five arrays. The
writer starts the negative-zone pair at `0x90929a`, circles at `0x9098c8`,
and the preferred-path pair at `0x909ea5`. Each array uses marker `1` and
a signed 32-bit count. Nested arrays use the same framing.

| Array | Fields in stream order |
|---|---|
| Negative-zone metadata | Navigation test result (`u32`) |
| Negative-zone geometry | World points, radius, world radius offset, counterclockwise byte, zone ID, owner ID |
| Collision-circle geometry | World offsets, radii, obstacle type (`u32`), area IDs, owner ID, world Y |
| Preferred-path metadata | Navigation test result (`u32`), owner ID |
| Preferred-path geometry | World points, point radii, radius, world radius offset, zone ID |

Each ID is a direct `bCPropertyID` with a 16-byte GUID and a four-byte
metadata word. `ReadLists` pairs the metadata with geometry by position.
It uses helpers `0x6bb5c0`, `0x6bb790` and `0x6bba20`, then populates the
three runtime arrays. The registration index comes from the runtime loop.
The separately stored test result is copied to the field returned by the
corresponding `GetNavTestResult` getter. A circle's area list can refer to
both navigation zones and paths. The native area detection calls `GetZone`
overloads at `0x9018b0` and `0x8fe6c0`. The second tests both path heights
and 3D path inclusion.

`Grid::geometry` reads these records and leaves the later topology verbatim.
Check paired array lengths before interpreting the records. Check marker,
count and winding encodings. Retain bit patterns, metadata and array order.
The read-only comparison preserves differences from the mounted project.

| World | Negative zones | Circles | Preferred paths | Geometry bytes | Remaining topology bytes |
|---|---:|---:|---:|---:|---:|
| Testlevel | 0 | 76 | 0 | 6,865 | 30,322 |
| World | 115 | 7,889 | 80 | 642,898 | 1,156,530 |

All 4,826 area references resolve in the selected worlds. The 55 World
references to `gCNavPath_PS` are all in collision-circle area lists. Of
8,160 cached owners, 8,159 resolve to the matching class in the selected
world. World contains 46 additional enabled circles in two test layers
and one absent cache owner. The 42 circles in `RisenMods_NewLayer_Test`
and four in `RisenMods_Assets_Test` account for the additions. The absent
GUID identifies `Obj_Dec_Barrel_Broken` at index 1126 in the packed
`Game_Start_Dyn.lrent` hidden by its loose override. The 46 additions
and one removal account for the full count difference of 45.

Evidence: `build/tests/navigation-development/step2/geometry/verification.json`.
The check reconstructs both archives, compares two surveys of 3,092 exact
documents and checks 13 native spans. The targeted Rust suites pass 420 tests,
with one ignored. An independent archive scan verifies record counts, offsets,
array shapes and ID counts against the survey.

```powershell
$report = 'build/tests/navigation-development/step2/geometry'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --geometry > "$report/owners-geometry.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --geometry > "$report/owners-geometry-repeat.json"
python -I tools/check-navigation-geometry.py --game .. --evidence $report
```

## Zone topology — 2.4b2b3, 2026-11-24

`WriteLists` at `0x90a35c` writes an array of zone `NavTestResult` values
followed by an array of topology records. Pair the two arrays by position.
Each record contains the property-set proxy, the `u32` `NetIndex`, and
ordered `u32` index arrays for negative zones, collision circles and
preferred paths in that order. The native lookup interprets the indices as
signed and indexes the corresponding cached geometry arrays.

The Engine proxy writer at `0x6b32f0` writes a version 1 header and a class
presence byte. A present class is a GENOMFLE string-table reference. The
nested entity proxy has its own version 1 header and presence byte, followed
by the full 20-byte property ID when present. The zone class name in both
caches is `gCNavZone_PS`.

`ReadLists` reads these arrays at `0x90c26f`. It resolves each property-set
proxy before clearing and restoring its three runtime geometry lists. It
restores the field at `+0x17c`, confirmed as `NetIndex` by `GetNetIndex`
at `0x940780`. It also restores the authored `NavTestResult` at `+0x68`
between two property callbacks. The loader skips these writes when the zone
proxy does not resolve. `Geometry::zone_topology` checks the records and
index bounds from the decoded geometry. It retains the remaining bytes.

| World | Zones | Negative-zone links | Circle links | Preferred-path links | Topology bytes | Remaining bytes |
|---|---:|---:|---:|---:|---:|---:|
| Testlevel | 20 | 0 | 73 | 0 | 1,322 | 29,000 |
| World | 1,089 | 115 | 4,503 | 80 | 74,341 | 1,082,189 |

The topology and grid have identical zone ID sets in both worlds, with all
1,109 owners resolved. Each of the 4,771 links is in range and has its
reciprocal area ID in the geometry. A further 55 circle area IDs refer to
`gCNavPath_PS` outside this zone block. World zone `Nav_Zone_Pos`
`{EAABD6ED-800A-4CF9-B8FE-705BCCFD1831}` links to circle 3243, the circle
for the barrel found in the revealed packed layer. The geometry record
and its link remain present in the archive.

Both caches store `NavTestResult=0` (`Succeeded`) for every zone. The
mounted `Gyrger_Island_Nav.lrent` stores `8` (`NavZoneInConflict`) on
`Nav_Zone_Pos` at indices 3 and 4. The resolved-zone writeback uses the
cached `0` in both cases. This is an observed project/cache difference and
a static trace of the compiled-data branch.

Evidence: `build/tests/navigation-development/step2/zone-topology/verification.json`.
The paired reports check 3,092 exact documents and two exact archives. An
independent archive scan confirms all zone IDs and reciprocal links. Eight
native spans and 422 targeted Rust tests pass, with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/zone-topology'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --zone-topology > "$report/owners-zone-topology.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --zone-topology > "$report/owners-zone-topology-repeat.json"
python -I tools/check-navigation-zone-topology.py --game .. --evidence $report
```

## Collision-circle clusters — 2.4b2b4, 2026-11-24

`WriteLists` at `0x90a731` writes an array of circle records. Each record
has a signed 32-bit circle index and an array of groups. Each group has a
20-byte `bCPropertyID` area key and an ordered array of 32-bit neighbor
indices. The three arrays use marker `1` and a signed 32-bit count.
`CircleClusters` checks both index ranges against the decoded circle
geometry and preserves the original order, IDs and following bytes.

`ReadLists` at `0x90c7bb` reads these records. It resolves the source index
against the reconstructed circle pointer array, skips a null source, clears
its prior groups at `+0x90` and appends the groups from the cache. The read
branch resolves each neighbor index to a pointer in the same array. The
zone GUID is the lookup key. The native `bCPropertyID` comparison checks
the 16-byte GUID and leaves the metadata outside the comparison.

`gCNavZone_PS::BuildClusterLists` at `0x93fa20` checks the enabled byte on
both circles and calls `Intersects`. It appends each intersecting pair to
both lists under the zone's area ID. `ExpandCollisionCircleCluster`
at `0x911dd0` follows these links recursively when needed. The groups
therefore describe direct neighbors within each zone. Recomputing the
shape intersection predicate remains separate from this inspection.

| World | Circle records | Area groups | Zones with groups | Directed links | Block bytes | Remaining bytes |
|---|---:|---:|---:|---:|---:|---:|
| Testlevel | 76 | 31 | 2 | 56 | 1,688 | 27,312 |
| World | 7,889 | 3,121 | 407 | 6,550 | 175,231 | 906,958 |

All 6,606 links have reciprocal entries. Both endpoints belong to the
same area in the circle geometry and the zone topology. All grouped
circles resolve to mounted owners. The cached circle for the hidden
barrel has an empty group list and no incoming cluster links. The linked
graphs contain 950 connected components across both caches. Of these,
342 lack at least one direct pair, and the largest has 31 circles.

Evidence: `build/tests/navigation-development/step2/circle-clusters/verification.json`.
Two surveys check exact round trips on both archives and 3,092 mounted
documents. An independent archive scan compares groups and topology. Eight
native spans and 424 targeted Rust tests pass, with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/circle-clusters'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --circle-clusters > "$report/owners-circle-clusters.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --circle-clusters > "$report/owners-circle-clusters-repeat.json"
python -I tools/check-navigation-circle-clusters.py --game .. --evidence $report
```

## Path topology — 2.4b2b5, 2026-11-24

`WriteLists` at `0x90aafc` writes the path `NavTestResult` array followed
by the path topology array. Pair the arrays by position. Each record
contains a version 1 `gCNavPath_PS` property-set proxy, `u32` `NetIndex`
and six vectors. The order is `ZoneAIntersectionCenter`, `Margin1`,
`Margin2`, followed by the same three fields for zone B. Reuse the
reviewed class and entity proxy framing from zone topology. Keep the
original vector bits, metadata, order and following bytes.

`ReadLists` at `0x90caa3` resolves the path property-set proxy. A resolved
path receives the cached intersection values and `NavTestResult` between
property callbacks. The loader also copies `NetIndex` to `+0x128`, the
field read by `GetNetIndex` at `0x93a970`. A null path skips these writes.
The cached fields in this block describe the intersections. The two
authored zone entity proxies belong to the path property set.

| World | Cached paths | Distinct network indices | Intersection vectors | Block bytes | Remaining bytes |
|---|---:|---:|---:|---:|---:|
| Testlevel | 16 | 4 | 96 | 1,738 | 25,574 |
| World | 1,188 | 42 | 7,128 | 128,314 | 778,644 |

All 1,204 cached paths resolve to their selected worlds. Their IDs match
the path sets in both cached grids. The loose-only `Nav_Path_Low` remains
outside the World cache. Every cached `NavTestResult` is `0` (`Succeeded`).
Two mounted paths have `1` (`NavPathWithOneDeadEnd`), at
`Gyrger_Island_Nav.lrent` index 23 and `Dungeon_Gyrger_Nav.lrent` index 32.
The compiled-data branch restores the cached result for each path.

Of 7,224 compared vectors, 2,266 match bit for bit and 4,958 differ
numerically. There are no signed-zero-only differences. At least one
intersection vector differs on 15 Testlevel and 1,177 World paths. The
largest Testlevel component difference is 0.000244 cm. In World, all six
largest per-field differences come from `Nav_Path_Low` at index 106 in
`Pirate_Coast_Nav.lrent`. The maximum delta is 495.961 cm across fields
with the same name. Comparing A against B and exchanging the two margin
labels reduces the maximum on this path to 5.755 cm. This comparison
describes the cached coordinates. The loader keeps the serialized field
order when applying them.

Evidence: `build/tests/navigation-development/step2/path-topology/verification.json`.
The paired surveys check exact round trips on both caches and 3,092 mounted
documents. The independent archive scan checks path IDs, network indices,
test results and the vector bit sums for each field and coordinate. Five
native spans and 426 targeted Rust tests pass, with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/path-topology'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --path-topology > "$report/owners-path-topology.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --path-topology > "$report/owners-path-topology-repeat.json"
python -I tools/check-navigation-path-topology.py --game .. --evidence $report
```

## Interaction bindings — 2.4b2b6, 2026-11-24

`WriteLists` at `0x90adbd` writes one ordered array of pairs. Each pair
contains a version 1 `gCInteraction_PS` property-set proxy and a version 1
area proxy. The writer tries `gCNavZone_PS` before `gCNavPath_PS` when the
Interaction has an area entity. The array begins at file offsets
`0x3185` in Testlevel and `0x10a524` in World. The reader preserves each
class index and complete entity ID, both kinds of empty proxy and the
following bytes.

`WriteLists` at `0x90abf0` constructs two temporary proxies before looping
over the registered Interactions. Owners with `gCNavigation_PS` (type 5)
or `gCItem_PS` (type 39) bypass the updates to these temporaries. The
writer still appends a row. This branch can emit the initial empty pair
or repeat a previous pair. An owner with a null navigation area updates
the first temporary and skips the area update. The stream keeps the rows
in their original order.

`ReadLists` at `0x90ce3a` reads both proxies, then applies the rows in order.
A missing Interaction property set skips the row. For a resolved owner,
the loader calls `GetEntity` on the area proxy and passes its result to
`SetEntity` for the Interaction field at `+0x1e8`. A null area clears the
field. The loader separately sets `+0x1f8` by checking whether the cached
class contains `Path`. These steps correspond to `GetNavigationZoneID`
and `GetNavigationZoneIsPath`. A later row for the same resolved owner
can overwrite both fields. Class and world checks in the survey describe
the mounted data. The native area lookup uses the entity proxy directly.

| World | Rows | Distinct Interaction IDs | Zone rows | Path rows | Empty owner / empty area with owner | Block bytes | Remaining bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| Testlevel | 290 | 171 | 277 | 5 | 8 / 0 | 15,893 | 9,681 |
| World | 6,085 | 2,537 | 5,920 | 159 | 0 / 6 | 340,633 | 438,011 |

All 6,367 nonempty Interaction proxies and 6,361 nonempty area proxies
resolve in their selected world. Every area also occurs in the matching
grid. Repeated rows cover 17 owners in Testlevel and 35 in World. No owner
has conflicting bindings in these files. The longest runs are 23 and
398 identical pairs. The six World rows with an empty area belong to six
distinct door mover entities in `Monastery_Events.lrent`. Each clears its
area and sets its path flag to false. The 119 Testlevel and 3,552 World
mounted owners outside the cache all meet a writer exclusion. World has
6,089 mounted Interactions and 6,085 cached rows.

Evidence: `build/tests/navigation-development/step2/interaction-bindings/verification.json`.
Two surveys compare the exact bytes of 3,092 mounted documents and both
caches. An independent archive scan checks framing, row shapes, repetitions
and block lengths. Eight native spans and 428 targeted Rust tests pass,
with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/interaction-bindings'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --interaction-bindings > "$report/owners-interaction-bindings.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --interaction-bindings > "$report/owners-interaction-bindings-repeat.json"
python -I tools/check-navigation-interaction-bindings.py --game .. --evidence $report
```

## FreePoint and NavOffset test results — 2.4b2b7, 2026-11-24

`WriteLists` at `0x90ae07` and `0x90af8a` builds the FreePoint array
followed by the NavOffset array. Each row contains a version 1 property-set
proxy and one `u32` `NavTestResult`. `ReadLists` at `0x90cf33` and `0x90d072`
streams each array, resolves its property-set proxies, then applies the
cached result between the `NavTestResult` property callbacks. The value
lands at `+0x28` for FreePoint and `+0x60` for NavOffset, as in their
exported setters. A null property set skips the write. Inspection keeps
each result number, the complete proxy and the later bytes.

| World | FreePoints | NavOffsets | Different FreePoint results | Different NavOffset results | Block bytes | Remaining bytes |
|---|---:|---:|---:|---:|---:|---:|
| Testlevel | 56 | 95 | 3 | 26 | 4,842 | 4,839 |
| World | 1,106 | 1,152 | 40 | 103 | 72,266 | 365,745 |

All 2,409 cached owners resolve uniquely and cover the mounted FreePoint
and NavOffset sets in both selected worlds. In World, 32 FreePoints move
from success (`0`) to collision circle (`14`), seven from outside the area
(`12`) to success, and one from outside the area to collision circle.
Across both worlds, 127 NavOffsets move from outside the area (`16`) to
success and two move in the other direction.

Two `FP_Boss` entries and one `FP_DropCrate` in Testlevel move from `0` to
the unnamed value `15`. `TestFreePoint` at `0x91db44` checks the intersected
circle's owner for an Interaction set (type `0x28`). The return at
`0x91dbb4` selects `15` when that set is present and `14` otherwise.
The enum catalogue has no registered label for `15`; the cache reader
exposes the original number.

Evidence: `build/tests/navigation-development/step2/helper-test-results/verification.json`.
Two surveys preserve both caches and 3,092 mounted documents byte for
byte. An independent archive scan checks framing, owner counts and raw
result distributions. Nine native spans and 430 targeted Rust tests pass,
with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/helper-test-results'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --helper-test-results > "$report/owners-helper-test-results.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --helper-test-results > "$report/owners-helper-test-results-repeat.json"
python -I tools/check-navigation-helper-test-results.py --game .. --evidence $report
```

## Area graph — 2.4b2b8, 2026-11-24

`WriteLists` at `0x90b097` and `ReadLists` at `0x90d1e4` stream three
arrays to the end of the XNAV body. The area array contains a property-set
proxy, a path flag and an ordered array of node indices. Each node contains
a position vector followed by zone and path property-set proxies. Each
adjacency list belongs to the node at the same index. Its edges store an
`f32` cost, a path flag, three padding bytes and a `u32` target node index.
The reader bounds both kinds of indices and checks the adjacency count.
It keeps the exact position and cost bits and all bytes of each record.

`BuildMap` at `0x906229` and `0x9064ac` transforms the two path intersection
centers by the path entity's world matrix. It stores each node with its
side's zone and the same path. The path edges use `GetCosts` at `0x93a8d0`,
which adds the lengths of successive path segments and multiplies by the
path's `CostFactor`. The zone edges at `0x906a40` use the magnitude of the
vector between two transition nodes multiplied by the zone's `CostFactor`.
Both branches store reciprocal edges. `ReadLists` restores the arrays
directly. A layer `CostFactor` edit can therefore leave the loaded graph
weights unchanged when the existing cache is used.

| World | Zones | Paths | Nodes | Directed zone edges | Directed path edges | Graph bytes | Unparsed body bytes |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Testlevel | 20 | 16 | 32 | 52 | 32 | 4,839 | 0 |
| World | 1,089 | 1,188 | 2,376 | 5,612 | 2,376 | 365,745 | 0 |

The area IDs match the cached grids and all 2,313 resolve in the selected
worlds. All 2,408 nodes occur once in their zone's index list and once in
their path's list. There are 28 zones with empty lists. Each of the 8,072
directed edges has a reverse edge of the same kind and cost bits. Five
zone/path pairs share two distinct nodes and have both edge kinds. All
stock edge records carry `ff ce 00` padding, which the writer copies as
part of the 12-byte record.

Evidence: `build/tests/navigation-development/step2/area-graph/verification.json`.
Both surveys preserve the two archives and 3,092 mounted documents byte
for byte. The independent scan checks the complete graph, including edge
flags, cost bits and padding. Seven native spans and 432 targeted Rust
tests pass, with one test ignored.

```powershell
$report = 'build/tests/navigation-development/step2/area-graph'
New-Item -ItemType Directory -Force $report | Out-Null
foreach ($world in 'Testlevel', 'World') {
    .\rust\target\release\risen.exe pak-extract ../data/compiled/navigation.pak "compiled_navigation_$world.xnav" "$report/$world.xnav"
}
.\rust\target\debug\examples\navigation_owner_survey.exe .. --area-graph > "$report/owners-area-graph.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --area-graph > "$report/owners-area-graph-repeat.json"
python -I tools/check-navigation-area-graph.py --game .. --evidence $report
```

## Area graph inputs — 2.4b2b9, 2026-11-24

Use the two ordered node indices per path as sides A and B. Read each
mounted path's `Point`, `CostFactor`, two `Zone*EntityProxy` fields, two
`Zone*IntersectionCenter` fields, and world matrix. Read the mounted
`CostFactor` on each graph zone. Recompute each node with both the cached
center from the path topology and the mounted center under the same
mounted matrix. Recompute each path edge from successive local `Point`
segments and its mounted factor. Recompute each zone edge from both
position sources and its mounted factor. Keep cached incidence fixed in
the cost comparisons and report zone ID differences separately.

| World | Nodes matching with cached centers | Nodes differing with layer centers | Path edge costs matching | Zone edge costs matching with cached positions | Zone edge costs differing with layer positions |
|---|---:|---:|---:|---:|---:|
| Testlevel | 32 / 32 | 11 | 32 / 32 | 52 / 52 | 18 |
| World | 2,376 / 2,376 | 275 | 2,376 / 2,376 | 5,612 / 5,612 | 900 |

All matches are bit identical. The largest coordinate difference with
layer centers is 489.166016 cm on side A of `Nav_Path_Low`, index 106 in
`Pirate_Coast_Nav.lrent`. The largest zone cost difference on the fixed
graph is 432.377441 between nodes 867 and 871. The other mounted inputs
used here reproduce the stored weights when the cached node positions
are retained.

Of 2,408 endpoint IDs, 2,406 match with metadata. Side B of `Nav_Path_High`
at index 2 in `Pirate_Coast_Nav.lrent` has a different zone GUID. Side A
of `Nav_Path_Low` at index 23 in `Gyrger_Island_Nav.lrent` has an empty
layer proxy and a filled cache proxy. `ReadLists` restores intersection
vectors and graph proxies in their separate locations. These comparisons
identify the input differences for the checked graph. Cache construction
and invalidation remain separate requirements.

The verifier calls `bCMatrix::operator*`, `bCVector::GetInvTranslated`
and `bCVector::GetMagnitude` in isolated `SharedBase.dll`. It checks 4,816
projections and 12,864 distances, including 1,536 path segments. Ten native
code spans match. Both surveys repeat on 3,092 exact documents and both
caches. The sixteen XNAV tests pass. The earlier area graph report provides
the independent archive baseline for the stored positions and costs.

```powershell
$report = 'build/tests/navigation-development/step2/area-graph-inputs'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\navigation_owner_survey.exe .. --area-graph-inputs > "$report/owners-area-graph-inputs.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --area-graph-inputs > "$report/owners-area-graph-inputs-repeat.json"
python -I tools/check-navigation-area-graph-inputs.py --game .. --evidence $report
```

## Cache freshness and session selection — 2.4b2b10, 2026-11-24

The NavPath and NavZone `SetCostFactor` methods call the enter and exit
dispatchers around their field write at `+0xc0` and `+0x4c` respectively.
`NotifyPropertyValueChangedExitEx` dispatches through vtable slot `+0xc8`.
Each class callback checks for a non-null property name and a false
notification flag. It updates heights when attached to geometry, then
stores UTC `FILETIME` rounded down to a two-second interval. It does not
compare the previous and new factor. The same date branch is used for
other non-null property names on these classes. `ReadLists` also uses
these callbacks for resolved Zone `NavTestResult` and Path intersection
writebacks. Loading cached values can therefore refresh the in-memory
property dates.

`GetLatestModificationTime` takes the unsigned maximum across registered
Zone, Path, PrefPath and NegZone dates. The collision-circle callback
updates its own date, and the `EnabledAsObstacle` branch changes circle
registration. The latest-date scan excludes circles. When the optional
check runs, `RecompilationNeeded` compares dates for equality, then
compares six registration counts. A later or earlier maximum differs.
`IsCompiledProjectFolder` suppresses this check within `RecompilationNeeded`.
The check does not compare graph weights or file modification times.

`gCHUDFileManager::NewGame` at `0x87b1a6` passes `Start(0)`, and
`LoadGame` at `0x87af95` passes `Start(1)`. Both reach the same
`CompileNavigationScene` call at `0x973e2a` with the first bool false.
The admin supplies the final static compiler bool as true, bypassing
`RecompilationNeeded`. `ReadLists` reads the date and six counts without
comparing them to mounted data. If it succeeds, the compiler uses the
cache. If it returns zero, the compiler builds runtime data with the
write flag still false. A forced build or a positive optional freshness
check supplies the flag that enables `WriteLists` if compilation reaches
that gate. `Start(2)` reuses the previous compile result at this call site.

The cached date matches the observed mounted maximum in both worlds and
comes from a NavPath. Testlevel's six header counts also match. The
mounted World counts exceed its header by one Path, 45 enabled circles
and four Interactions. The optional check would first flag the Path
count for these inputs. The session branch uses `ReadLists` in both cases.
Each world has one mounted circle with a date later than its cache, by
26 seconds in Testlevel and 160 seconds in World. Both dates fall outside
the four-class maximum.

Both surveys cover 3,092 exact documents and both archives. The verifier
checks 22 native spans, 15 vtable entries, ten isolated FILETIME rounding
cases and 21 modeled branch outcomes. It also checks unsigned date maxima
with the isolated `SharedBase.dll` operators. All sixteen XNAV tests pass.
Evidence: `build/tests/navigation-development/step2/cache-freshness/verification.json`.

```powershell
$report = 'build/tests/navigation-development/step2/cache-freshness'
New-Item -ItemType Directory -Force $report | Out-Null
.\rust\target\debug\examples\navigation_owner_survey.exe .. --cache-freshness > "$report/owners-cache-freshness.json"
.\rust\target\debug\examples\navigation_owner_survey.exe .. --cache-freshness > "$report/owners-cache-freshness-repeat.json"
python -I tools/check-navigation-cache-freshness.py --game .. --evidence $report
```

## Authoring review — 2.4b3, 2026-11-24

The [navigation authoring review](navigation-authoring-review.md) covers
all 80 class-qualified properties across the 18 reviewed frames. It
records the final-save dependencies and test cases for approved edits.
The next decision is the first replacement profile in 2.4c. The review
compares an AIZone guild edit with a graph-dependent cost-factor edit.

## Reproduce

The separate bounds checkpoint 3.1a2e (2026-11-08) now models authored NavOffset/Zone/NegZone/
Path/PrefPath callbacks after these strict schemas. Origin is always included; paths use full3D
per-point radii, while zone scalar radii and NavOffset rotations do not expand their callbacks.
All 3882 sets/3092 documents are exact and repeated; 27 native sites and 12 arithmetic probes
agree. This does not resolve the XNAV/load correspondence or enable donor/presence operations.
See `notes/property-set-bounds-review.md` and the `step1/navigation-callbacks/verification.json`
report under `build/tests/property-set-bounds-development/`. Task2.4 remains open.

Build `navigation_set_survey` from rust/, then from the repository root:

```powershell
.\rust\target\debug\examples\navigation_set_survey.exe .. > build/tests/navigation-development/step1/survey.json
python -I tools/check-navigation-wire.py --game .. --survey build/tests/navigation-development/step1/survey.json --out build/tests/navigation-development/step1/native.json
python -I tools/generate-navigation-schemas.py --native build/tests/navigation-development/step1/native.json --survey build/tests/navigation-development/step1/survey.json --out rust/risen-formats/data/navigation-schemas-rev2045.json --check
```

Step2, after building `navigation_owner_survey` (repeat each report to `*-repeat.json`):

```powershell
.\rust\target\debug\examples\navigation_owner_survey.exe .. > build/tests/navigation-development/step2/owners.json
python -I tools/check-navigation-consumers.py --game .. --out build/tests/navigation-development/step2/consumers.json
python -I tools/check-navigation-lifecycle.py --game .. --out build/tests/navigation-development/step2/lifecycle.json
python -I tools/check-navigation-pipeline.py --game .. --out build/tests/navigation-development/step2/pipeline.json
python -I tools/check-navigation-dependency-evidence.py --evidence build/tests/navigation-development/step2
```
