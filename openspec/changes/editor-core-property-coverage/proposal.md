# Proposal

## Why

Editor core item 1.3. Typed values cover the whole corpus (2.5M values, no opaque/refused), but safe
property-set operations exist only for the first visual profile (mesh, illumination, billboard, decal,
strip). Gameplay, physics and navigation sets, 15 enum types and some bounds cases are still refused,
so an editor cannot change most real objects.

## What Changes

- Donor add/remove/replace for gameplay, physics and navigation property-set classes, each with
  native class IDs, reviewed layouts and its own dependency guards.
- Review the 15 enum types without reference schemas (719 corpus values) against native code.
  User decision 2026-10-23: their complete historical definitions are not established; preserve
  the old values exactly, add no default domains/aliases, and continue set-class work. Native
  deprecated-field handling is documented without relabelling old types as modern ones.
  The 17 unknown `eEPhysicRangeType` numbers also stay non-selectable.
- Allow removing the last bounds source and narrowing authored aggregate extents only with an exact rule.
- Close unverified layouts/schemas listed in `notes/typed-properties.md` and `notes/property-sets.md`.

Out of scope: non-entity GUID schemas (`editor-core-world-dependencies` 3.1), CLI `set` command
(`editor-cli-full-coverage`). Details: `notes/property-sets.md`, `notes/typed-properties.md`,
`notes/enum-catalog.md`.

## Capabilities

### New Capabilities
- `editor-property-sets`: safe add/remove/replace of entity property sets and their checks.

### Modified Capabilities

## Impact

`rust/risen-formats` (`property_sets.rs`, `value/`, `enums.rs`, enum generator), corpus round trips.

## Resume point — 2026-10-28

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

Continue task 2.2 with gCWaterZone_PS (2.2h) step 3 (edit policy with the user), then the remaining system-owner sets (2.2i) and legacy gCFocus_PS (2.2j). Preserve fail-closed actor/geometry dependencies; do not
claim unreviewed actor construction/removal or close 2.2 from replacement-only evidence.
Details: `notes/gameplay-character-movement-review.md`.
Physical Door graph/geometry transitions and broader Damage value/script policies remain
refused; fixture metadata cycles do not establish stock presence transitions or runtime
success. Physics/navigation/bounds remain open; the full objective is unchanged.
