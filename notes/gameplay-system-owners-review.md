# System-owner property sets — Rev.2045

OpenSpec `editor-core-property-coverage` 2.2i. Steps 1-2 reviewed 2026-11-02. The user chose the
narrow initial Clock-time profile on that date; steps 3a-3d are complete as an offline replacement
profile. Generic GameScript/Persistence edit profiles remain disabled. Runtime behaviour and
existing-save compatibility remain unverified.

## Native project and save wire

`tools/check-gameplay-system-owners.py --game .. --out REPORT` verifies the Game.dll SHA256,
vtable/type/version/relevance/project reader/writer slots, native save slots for Clock/GameScript,
registered names and exported accessor offsets, and 62 concrete byte/import sites.

| Class | Native ID/version | Project class data | Save relevance/encoding | Registered properties |
| --- | --- | --- | --- | --- |
| gCClock_PS | 32 / 74 | u16 74 only | 1 / Native | 7 long + Factor float |
| gCGameScript_PS | 100 / 1 | u16 1 only | 1 / Native, empty payload | 7 eCScriptProxyScript |
| gCSectorPersistence_PS | 88 / 1 | u16 1; array u8 1/u32 count; entries u16 1/string/bool | 2 / Object | none |

- Clock registers SecondsPlayed, DaysPlayed, Year, Day, Hour, Minute, Second, Factor, at offsets
  0x20..0x3c. TriggerStartHour/TriggerEndHour accessors at 0x40/0x44 are exported but neither field
  is registered in StaticConstructor. The initial export inventory therefore does not establish
  ten serializable properties; the native list and all five corpus lists have eight.
- Clock project OnWrite writes u16 74. OnRead reads the u16 without a version comparison and
  invokes virtual +0xc8 with null/false arguments. The callback's lifecycle meaning is left for
  step 2. Native save WriteSaveGame/ReadSaveGame use seven unsigned 32-bit words followed by
  Factor float (32 bytes); the exported trigger fields are absent. Project properties spell the
  integral type `long`; read-only inspection retains the exact signed typed interpretation/bits
  and defines no edit ranges or legacy type aliases.
- GameScript registers OnGameInit, OnGameStart, OnGameEnd, OnGameProcess, OnGamePauseStart,
  OnGamePauseProcess, OnGamePauseEnd at +0x20..+0x80 (stride 0x10). Project class data is u16 1;
  both Native save methods return success without reading/writing bytes. This does not establish
  that its callbacks are safe to replace or remove.
- Persistence OnWrite calls CollectSectors, writes array flag 1/count and v1/name/bool entries;
  OnRead reads outer/entry versions and the array header without validating them. The existing
  registry decoder deliberately accepts only the reviewed strict wire, with canonical flags,
  valid string indices, exact count and no case-insensitive duplicate names. See
  [project-registry.md](project-registry.md#sector-persistence-gcsectorpersistence_ps-2026-10-20)
  and [sector-activation.md](sector-activation.md) for previously reviewed world/SEC semantics.

## Strict read-only library schema

`property_sets::system_owner::check_system_owner_schema` accepts the observed object/header,
class version, exact registered field order/types/property version 30, and complete class data.
It returns typed property values and persistence sector names/flags. Names are not resolved and
no runtime ranges are inferred by inspection; Clock's separate edit profile is described below.

Persistence reuses `registry::persistence::decode` through a crate-private alias. Its strict
guards and registry edit semantics are unchanged. The generic donor walker intentionally still
refuses persistence class data: recognizing its sector strings for inspection does not authorize
copying them outside the registry's world policy.

Three unit tests cover exact payload inspection and disabled profiles, raw signed Clock bits,
39 header/field/data refusals plus nonfinite Factor, and malformed/duplicate persistence entries
(including case-fold duplicates). The library test suite passes 108 tests (one existing ignored).
All 11 persistence registry integration tests also pass, including registration, rename,
unregister/transfer, refusal and byte-exact restoration checks.

## Mounted census

`examples/system_owner_survey GAME` parses and writes every mounted LRENT/TPLE byte-identically,
then checks every occurrence of these classes through the strict schema. Every ordinary property
is decoded and written unchanged with no string-table change.

- 3092 exact files; 15 sets, all on the five SysDyn World_MCP layer entities, no template sets.
- Clock 5, GameScript 5, Persistence 5; 75 typed no-ops, 349 persistence entries (World 288,
  Testlevel 35, Testlevel_Plane 16, Work_Import_Meshes 8, Testlevel_Physics 2).
- Clock Factor 12 everywhere; Hour 12 in four test worlds and 10 in World, other clock words 0.
  Every GameScript property contains the matching stock callback name. These observations are
  evidence, not new value domains or edit permission.
- Full ordered peer lists and headers are preserved in the report for step 2. Native and census
  reports each repeat byte-for-byte. Evidence:
  `build/tests/gameplay-system-owners-development/step1/{native,survey}{,-repeat}.json` and logs.
- Targeted debug example build and Clippy pass; no new diagnostics, same 29 library warnings.

The game was not changed or launched. Do not enable donor edits from schema or co-occurrence
evidence alone.

## Step 2: native consumers and lifecycle

`tools/check-gameplay-system-consumers.py --game .. --owners OWNERS --registry REGISTRY --out REPORT`
checks four module SHA256 values and 64 concrete byte/import sites. Its bounded lookup scans
use 128/256-byte windows and keep six reviewed false matches separately: an instruction match
crossing a return, two Inventory type31 LEAs from -1, a GUI virtual slot, BodyPart type101 and
WaterZone type91. Nearest-export labels and unwind fragments are annotations, not full CFG proof.

| Reviewed type lookups | Game | Engine | Script | Script_Game |
| --- | ---: | ---: | ---: | ---: |
| Clock 32 | 14 | 0 | 41 | 0 |
| GameScript 100 | 5 | 0 | 0 | 0 |
| SectorPersistence 88 | 6 | 0 | 0 | 0 |

Clock imports have 12 call sites under nine nearest-export labels in Script and three under two
in Script_Game. The scans are bounded evidence, not a claim that indirect/dynamic calls cannot exist.

### World owner and construction

- `gCWorld::CreateWorldMCP` (0x997fe0) resolves `World_MCP` through SceneAdmin, stores it at
  world +0x48, and can create it in the system layer if the system sector permits it. A missing
  system sector produces an error; arbitrary owner names do not replace this lookup.
- The same method checks Clock (0x998117), GameScript (0x998578) and Persistence (0x99860e),
  constructing/attaching missing sets. It also constructs other environment/system peers.
  Presence changes are therefore world lifecycle operations, not independent metadata edits.
- The fresh owner survey is byte-identical to step 1. All 15 sets remain on five World_MCP
  entities, with three complete peer signatures. The registry evidence binds each source layer
  to exactly one of the five worlds; global uniqueness of the name across all mounted worlds
  is not required and would incorrectly refuse the stock corpus.

### Clock

- Clock vtable +0xc8 is `OnNotifyPropertyValueChangedExitEx` (0x8d35d0), the method invoked by
  project and Native save readers. With the flag false it rebuilds game date/time from Year/Day
  and `(Hour * 60 + Minute) * 60 + Second`, calls `bCClock::Set`/`Adjust` using Factor, 86400
  seconds/day and 365 days/year, then rebuilds and unpauses the played-time clock. Native
  property setters enter the notification path; raw runtime field writes are not equivalent.
- Processing-range callbacks register/unregister the processor. OnProcess samples both clocks,
  writes the authored counters/date/time fields, and updates WeatherAdmin only when the owner
  equals the current world's MCP. Session Pause/Resume pause/unpause the game clock.
- Timestamp access and NPC/navigation timing divide internal seconds by Factor. Quest overtime
  has a fatal-error path if no world Clock is found. Clock also supplies played-time save
  metadata, script world time, status-effect times and the session's optional initial time.
  Factor/counter/date changes cannot be treated as purely visual lighting changes.

### GameScript

- Seven native wrappers dispatch their corresponding proxy with null self/other and parameter 0.
  Processing-range entry/exit register/unregister the processor; OnProcess dispatches only when
  the game session mode is 1. OnPostRead/OnSaveGameEntityPostRead forward to the base.
- EndPrefetch dispatches OnGameInit and conditionally OnGameStart when its mode +0x28 is zero.
  Session Stop dispatches OnGameEnd; Pause/Resume dispatch OnGamePauseStart/OnGamePauseEnd.
  The exported PauseProcess wrapper is present; the bounded lookup scan does not establish a
  separate native PauseProcess caller. No universal callback-order claim is made.
- All seven stock names are registered exactly in the 1238-name Script table. OnGameInit,
  OnGameProcess and OnGameStart resolve to 0xe0ac0, 0xe0c10 and 0xe0d50. The four End/Pause
  names share ICF-folded code at 0xbf4f0; the nearest export alias does not rename their scripts.
- Direct imports pin GUI initialization and input reset in OnGameInit, chapter initialization
  in OnGameStart and frame-delta use in OnGameProcess. Further scripts/transitive effects are
  not fully reviewed. Merely choosing another registered name does not preserve these roles.

### SectorPersistence and the existing registry route

The fresh `check-savegame-compatibility.py` report repeats byte-for-byte and rechecks the existing
startup/save restoration gates. Fresh Activate uses EnabledOnStartup; persisted entries apply
only behind the restoration gate, absent entries retain prior state, and OnWrite rebuilds the
array from runtime sectors. Clock Native payloads can likewise override mounted authored time;
changing LRENT does not migrate an existing save.

The existing registry operations remain the route for names, entry presence/values, rename,
unregister/transfer and registration. Generic set replacement must not bypass world membership,
SEC/startup separation, dependency guards or final-save baseline checks.

The current registry audit is byte-identical to the previous sector-activation corpus report:
776 documents, no coverage gaps, 349 exact no-op encodes, six accepted dry-save plans and two
guard refusals. Unregistering the story sector refuses for nine incoming GUIDs; deleting World_MCP
refuses because a registered sector's persisted state would change. All five system layers bind
uniquely to their worlds. The stock missing SEC Testlevel_Plane_Sascha_01 remains diagnostic,
and 14 entries differ from EnabledOnStartup (12 plane / 2 World). No dry plan was applied.

Evidence: `build/tests/gameplay-system-owners-development/step2/`; consumer and persistence-native
reports repeat exactly, and the fresh owners report matches step 1. Rust implementation was
unchanged during this consumer review; the existing persistence audit was rebuilt in release.

## Accepted step 3 policy (2026-11-02)

The user chose "Только начальное время Clock". This is an existing Clock replacement on a
reviewed, world-bound World_MCP owner, with these rules:

- R1 Layer only, existing Clock v74/eight-field schema only; single set replacement, no generic
  add/remove, template owner or mixed set edit.
- R2 Only initial Hour 0..23, Minute 0..59 and Second 0..59 may change; integral wire values only.
- R3 SecondsPlayed, DaysPlayed, Year, Day and Factor stay byte-exact. Their observed stock values
  (zeros for the first four, Factor 12) are evidence, not additional editable domains or a new
  baseline-value restriction. Class data, wrappers and property metadata stay exact.
- R4 Require the World_MCP name, one of the three reviewed unchanged peer signatures, and unique
  binding of its source system layer to a world through the mounted registry. No whole-world
  or actor construction is authorized by this replacement profile.
- R5 GameScript and generic SectorPersistence set edits remain disabled. Existing dedicated
  registry sector operations and world creation keep their separate policies.
- R6 Final save rechecks planned set/peer frames, string meanings, owner/ancestor envelope and
  hierarchy, and the final registry's world/source binding before backup/write.
- R7 This changes authored initial time. Runtime behaviour and compatibility with existing saves
  remain unverified; Native saved Clock state may replace the authored values.

The choice authorizes implementation of this profile. Value checks, owner/registry guards,
atomic refusal fixtures and mounted operation evidence are tracked separately; the parent task
stays open until they are complete.

### Step 3a: initial-time value rules

`system_owner::check_clock_values(before, after, strings)` validates the Clock schema, the final
time tuple (Hour 0..23, Minute/Second 0..59), exact property name/type/version indices and frozen
values. It returns changed fields only. It does not normalize counters/Year/Day/Factor or restrict
their unchanged values to the stock zeros/12. Value validation alone enables no structural edits;
wrapper, world-owner/registry and final-save checks are connected separately in step 3b.

Two unit tests cover boundary tuples, six out-of-range probes, all five frozen values, preserved
non-stock signed counter/date bits and finite Factor, duplicate Hour name indices and wrong classes.
`examples/clock_value_domain GAME` checks all 3092 exact documents and the five Clock owners:
five no-ops, 15 accepted time tuples and 55 expected refusals. The report repeats byte-identically.
All 110 library tests pass (one existing ignored); targeted Clippy has the same 29 library warnings
and no new diagnostics. Evidence: `build/tests/gameplay-system-owners-development/step3/3a/`.

### Step 3b: Clock replacement and final-save world guard (2026-11-02)

- `property_sets::clock::SavePolicy` connects the existing-set layer-only profile. It applies
  R2/R3, retains wrappers/header bytes, accepts exactly the three reviewed peer signatures,
  and records complete planned frames/string meanings. Presence, template and mixed edits refuse.
  Even exact no-ops require the reviewed owner and full mounted reference scope.
- Binding requires a named World_MCP and a unique source registration in a selected SysDyn
  system sector of one world. The SysDyn role follows the existing native case-sensitive name
  rule in `registry/creation.rs`; duplicate system sectors and shared source registrations refuse.
  World_MCP uniqueness is evaluated within that world, allowing stock same-name entities in
  different worlds. Owner/ancestor envelope and hierarchy are captured separately.
- `registry::ClockRegistry` caches the plan-time mounted registry baselines and mountlist. Before
  backup/write it reopens the VFS, checks baselines/mounts/spelling, composes every registry document
  change (including staged virtual sources and revealed packed copies), and rebuilds the final
  registry. World/data/local-list/sector/source registration, selection/flags and MCP identity must
  retain the planned binding. Duplicate outputs for a virtual source refuse. Reference SaveGuard
  also rechecks planned frames, string meanings and owner/ancestor envelope before this assessment.
- Retained SectorPersistence is inspected by its strict registry-backed schema rather than the
  transfer walker. The exception is scoped to an unchanged peer around a Clock-only edit;
  independent persistence donors/replacements remain refused.
- Four integration tests cover all three signatures, per-field/combined time edits, unchanged
  no-ops and unchanged bounds; numeric/frozen/wrapper/presence/template/mixed/context/name/peer/
  shared-world/duplicate-MCP refusals. Actual installed-tree and staged fixture saves parse and
  restore exactly. Mounted stale-sector changes refuse; composed world-list detachment refuses
  with no output/backup, while a comment-only list change commits/restores atomically with Clock.
- 357 tests pass: 110 library, 105 property_sets and 142 registry (one existing library test
  ignored). Clippy has the same 29 library diagnostics. Evidence:
  `build/tests/gameplay-system-owners-development/step3/3b/`.

Fixtures use isolated temporary game trees. No installed-game edits or runtime result.

### Step 3c: atomic final-save permutations (2026-11-02)

`property_sets/clock_save_tests.rs` exercises direct policy validation and real guarded writes
in installed-tree and staged forms. The four tests prove 117 refusals before any output or backup:

- 36 late owner/frame/string/value/envelope permutations in both forms (72 refusals), including
  allowed but unplanned time values, frozen values, metadata aliases, peer/wrapper changes,
  hierarchy, owner name, flags, bounds and creator.
- 15 composed registry/MCP changes in both forms (30), including registration flags, local lists,
  world redirection, shared sources, extra SysDyn sectors, duplicate MCP and detached/missing
  sectors; one duplicate staged virtual source also refuses.
- Seven external disk/mount changes in both forms (14). Cached planning still accepts the old
  graph, while fresh final-save checks refuse changed/removed/added registry sources, a changed
  mountlist or changed source bytes. Each refusal retains the exact post-mutation filesystem.

The new extra-SysDyn-sector case initially escaped the guard: new document names were lowercased
before registry construction, losing the native case-sensitive SysDyn role. Staging now retains
original source spelling, reference keys normalize separately, and Clock composes a spelling map
for new documents. Existing source spelling stays captured. Both save forms now reject the case.

Six positive cycles (Clock alone, Clock plus a registry comment, Clock plus a new independent
world with its own same-named MCP, each in both forms) save, parse/read back and restore exactly.
Unused appended strings are accepted. Fixtures use temporary trees only; all data and new files
are restored or removed. 361 tests pass (114 lib, 105 property_sets, 142 registry; one existing
ignored); Clippy retains 29 library warnings. Evidence:
`build/tests/gameplay-system-owners-development/step3/3c/`.

The full mounted operation census and profile closure are recorded below.

### Step 3d: mounted-operation findings

The initial operation run accepted exact no-ops but found that changed replacements on the main
World MCP refused its nonempty `eCSpeedTreeBBMesh_PS` class data. The three signature fixtures
had used empty data for that peer. `clock::validate_retained_peer` now validates the peer's
properties separately and retains its opaque raw class data at unchanged string indices; planner
and final-save checks compare the entire peer frame exactly. This does not decode the payload
or enable generic donor transfer. SectorPersistence still uses its existing strict schema.

A dedicated fixture confirms generic billboard donors remain refused, installed/staged Clock
saves read back and restore exactly, and a late raw-data replacement refuses atomically in both
forms. The updated 362 tests pass (115 library, 105 property_sets, 142 registry; one existing
ignored); Clippy has the same 29 library diagnostics and no new example diagnostics. Initial
failure evidence: `build/tests/gameplay-system-owners-development/step3/3d/operations-initial.err`.

Review of the spelling correction also found that removing an override retained its old spelling
when a PAK copy became visible. A new actual-save regression reproduced acceptance when
`SysDyn_Test.sec` revealed `sysdyn_test.sec` with identical bytes. Final composition now takes
the spelling from the revealed VFS entry. Losing the system role refuses before backup/write;
revealing an identical sector with the retained SysDyn name saves and restores both documents
exactly. Reproduction: `clock-3d-revealed-initial.log` under the same evidence directory.

Final `gameplay_clock_check GAME STAGE` results: 3092 exact documents; all five world-bound
Clock owners accept exact no-ops, combined and separate Hour/Minute/Second replacements, and
minimum/maximum tuples. For changed-field probes restoring only value payloads recovers the
whole original document exactly. Five real layer staged saves parse/read back and restore per
run. The 108 expected refusals cover six invalid time probes, five frozen fields, missing scope,
mixed edits, removal, disabled GameScript/Persistence generic replacement/removal and three
layer plus three template addition attempts per system class. Persistence donor construction
remains the first refusal for its generic replace/add routes.

Two runs of the final release binary produce identical 3532-byte reports (SHA256
`98f93caace2fc8b5950d09d98b555f1aa47c767138f1758a4caa85107c824707`). Native wire,
consumer and owner reports equal prior baselines. Fresh value reports repeat exactly; domains
equal step 3a after accounting for the renamed scope marker (`edit_profile_enabled:false` became
`value_checks_only:true` when step 3b enabled the separate planner). Final 363 tests pass
(116 library, 105 property_sets, 142 registry; one existing ignored); Clippy retains 29 library
warnings, no new example diagnostics. Evidence and verification hashes:
`build/tests/gameplay-system-owners-development/step3/3d/verification.json`.

Task 2.2i is complete as the user-approved authored initial-time profile. No installed-game
files were changed, and no runtime or existing-save result is claimed.
