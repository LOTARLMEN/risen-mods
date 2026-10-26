# Damage / Door property-set review

Status (2026-10-26): constrained offline Damage/Door donor profiles enabled, with mounted
final-save guards. This is part of task 2.2 of `editor-core-property-coverage`; the full task
stays open. No game data was installed or runtime test claimed.

## Reproduce

From the repository root, with the Rust release example built:

```powershell
python -I tools/check-gameplay-damage-door.py --game .. --out build/tests/gameplay-damage-door-development/native.json
python -I tools/check-gameplay-damage-door-consumers.py --game .. --out build/tests/gameplay-damage-door-development/consumers.json
.\rust\target\release\examples\damage_door_survey.exe .. gCDamage_PS > build/tests/gameplay-damage-door-development/damage-survey.json
.\rust\target\release\examples\damage_door_survey.exe .. gCDoor_PS > build/tests/gameplay-damage-door-development/door-survey.json
.\rust\target\release\examples\gameplay_damage_door_check.exe .. > build/tests/gameplay-damage-door-development/operations.json
```

Both Python tools pin the installed DLL SHA256s before checking bytes. Evidence is under
`build/tests/gameplay-damage-door-development/`; disassembly files are local evidence,
not an additional source of runtime success.

## Wire and native contracts

| Class | Native version / type | Class data | Save relevance |
|---|---|---|---|
| `gCDamage_PS` | 78 / 41 | u16 version only | 0, inherited; no saved-set profile |
| `gCDoor_PS` | 1 / 57 | u16 version only | 2, existing Object save profile |

Damage `OnRead` is Game+0x808170 and `OnWrite` +0x808150. For wire versions below 78,
`OnRead` sets the runtime multiplier at +0x48 to 1. It does not add an authored property.
Door reads/writes at +0x8d0ce0/+0x8d0cc0. Both use inherited `ReadSaveGame`/`WriteSaveGame`
and `HandleDeprecatedProperty`; no new custom save codec was introduced.

The native proof verifies 26 concrete vtable slots, 8 field accessors and 7 property
registration offsets. Damage registration order / offsets:

| Property | Native offset | Serialized type |
|---|---|---|
| DamageType | +0x20 (container; value +0x28) | `bTPropertyContainer<enum gEDamageType>` |
| Agressor | +0x30 | `eCEntityProxy` |
| DamageBonus | +0x40 | `long` |
| DamageAmount | +0x44 | `long` |
| DamageMultiplier | +0x48 | `float` |
| DamageScript | +0x50 | `eCScriptProxyScript` |

`Agressor` is the native spelling. `HitBone` has an accessor at +0x4c but is **not** a
registered/serialized property. Post-initialization sets Amount=10, Bonus=0,
Multiplier=1 and HitBone=-1; these defaults are not substituted into input bytes.

Door registers only `Status`, a `gEDoorStatus` container at +0x20 (value +0x28).
`SetIsOpen(true)` writes 0, false writes 1. Its nav-path entity proxy at +0x30 is
runtime state exposed through Get/SetNavPathEntityProxy, not authored class data.

Both inherit the five reviewed non-geometric callbacks (visual/physics relevance,
processing entry, bounds, world-matrix update). Door also overrides `IsEntityListener`
(vtable +0x130) and `OnListenEntityEvent` (+0x290). Event 3 registers the Door with
`gCNavigationAdmin::RegisterDoorPS`, event 4 deregisters it, after checking the geometry
entity and event sender. Presence changes therefore require navigation/lifecycle policy.

## Read-only schema and corpus

`property_sets::damage_door::{check_damage_schema,check_door_schema}` checks complete
object/property headers, property order/names/types/versions, the matching u16 class
payload and typed value encodings. Historical/unknown enum numbers remain readable raw;
schema acceptance does not authorize donors, numeric edits or resolve entity/script targets.
Legacy absence of DamageMultiplier stays absent.

| Shape | Sets | Layer / template |
|---|---|---|
| Damage v78, six current fields | 2970 | included below |
| Damage v77, five fields without multiplier | 60 | included below |
| All Damage | 3030 | 2474 / 556 |
| Door v1, Status only | 205 | 176 / 29 |

All 3092 effective mounted LRENT/TPLE documents round-trip byte-identically on each survey;
18120 Damage and 205 Door typed no-ops preserve field bytes and string tables. The surveys
re-read each mounted input before advancing to check it was not modified.

All stock Agressor proxies are null; Bonus=0; current multipliers=1. DamageAmount ranges
from 0 to 200, DamageType has observed numbers 0..6. DamageScript is null on 2699 sets;
331 sets use 15 distinct script strings. These observations are not a universal edit domain.
Damage owners include actors, weapons, projectiles and five system-owner sets, so a simple
"requires Item" or "requires NPC" policy would misclassify stock owners.

All Door Status values are Closed (1); all 205 owners retain StateGraph, CollisionShape
and Illuminated. Mover occurs on 190, RigidBody 185, NavHelper 178, Interaction 69,
Lock 35, NavOffset 34 and Animation 19. Every layer owner is save relevant; template
flags are recorded in the JSON. Presence policy cannot assume every door has Interaction.

## Bounded native consumer review

The consumer tool scans constant EDX/LEA IDs followed by either vtable +0x198 **or the
imported `eCEntity::GetPropertySet` API**. Both 16/64-byte windows yield identical sites.
It also enumerates IAT calls to PSDamage/PSDoor and their native classes. Computed IDs,
inlined field/cached-pointer access and arbitrary dataflow are outside this scan; this
is not exhaustive control-flow or owner proof. Runtime `.pdata` ranges and nearest
export labels are recorded separately: nearby export names may label unrelated code.

| Class | Game lookups | Script lookups / first-guarded functions | Script_Game IAT calls / export labels |
|---|---|---|---|
| Damage | 10 (4 virtual, 6 imported API) | 17 / 14 | 81 / 45 (11 imports) |
| Door | 2 (1 virtual, 1 imported API) | 3 / 3 | 6 / 6 (1 import) |

Damage Game consumers include melee hits, floor/fall damage, item damage display,
inventory comparisons and World_MCP creation. Every reviewed result is tested before
use: `gCInventoryStack::Compare` saves the first in RDI and checks it only after the
second lookup. World_MCP creates missing Damage. The UI indexes a damage-type label
table using raw +0x28 without a local bounds check; raw readability must not enable
arbitrary numeric donors. The Script wrappers test their first lookup; three repeated
lookups in DoDamage/GetAgressor follow that initial guard, rather than having a new test.
Missing Damage reads as zero (including multiplier), None/false or an ignored setter.
Therefore removing it can silently change combat even where it does not crash.

Native `DoDamage(target)` first checks target and DamageScript validity, computes
`(Amount + Bonus) * Multiplier`, converts to integer and dispatches the script, with
optional target notification. Its two-entity overload stores Agressor first. These are
runtime dependencies, not evidence that arbitrary scripts or overflow values are safe.

Door `DetectDoorAsInteractObject` checks the path entity and then children for Door,
testing each result. Script's missing Door status reads as 0 (Open), and writing it
does nothing. Script_Game writes Door status in OnDoorOpen/OnDoorClose and four quest
callbacks (chapter 2, Greg's hints, the main gate stomper and Brent's map). Removing Door
can therefore break navigation and quests even though these lookups do not dereference null.

## Schema/consumer verification — 2026-10-24

Four new Rust tests cover exact typed no-ops, legacy absence, unknown raw enums and
refusal of missing/duplicate/reordered/mistyped fields, changed headers/versions, bad
class-data lengths and malformed value lengths. Full workspace: 423 passed, one existing
ignored. Regular workspace Clippy and the new survey are checked separately; the broader
`--all-targets` invocation encounters the pre-existing denied `approx_constant` in
`tests/curved_ground.rs:44`.

## Constrained donor policy — 2026-10-26

Damage accepts only current v78 donors. The 60 v77 sets can be inspected or replaced by
compatible current donors; they never become donors themselves and unchanged reading does
not insert the multiplier. Agressor must be null, Bonus zero and Multiplier exactly one.
Amount is bounded to the observed authored envelope 0..200: the reviewed native arithmetic
then cannot overflow through these authored operands. This is an initial edit envelope,
not a claim that every script interprets damage the same way. Type is restricted to the
observed known values 0..6; known Physics=7 remains readable but outside this donor policy.
Unknown numbers never enlarge general enum domains.

Replacements preserve the recipient's Type and DamageScript identity, allowing amount
changes without substituting a melee/projectile/monster script. An unchanged script is
retained as an existing binding, not resolved or certified by an invented script resolver.
Actor/projectile/weapon peers may be retained unchanged only for Damage-only edits;
system-owner changes (clock, game scripts, persistence, weather/physics scene) refuse.
Damage's relevance0 does not require or manufacture Item's save/geometry envelope.

Door accepts only native Open/Closed. A physical door replacement must preserve Status;
changing only that bit cannot establish matching graph/geometry/navigation state. Status
changes are enabled only for the neutral metadata owner below. Consequently the all-Closed
stock Door corpus has exact no-ops, not changed-status replacements. Runtime path proxies
remain unserialized and are never transferred.

Presence transitions for either class require an unnamed owner with no incoming GUID/name
dependencies, scriptless strictly valid Interaction and only Mesh/Illuminated/Billboard/
Decal/Strip visual peers. No actor, Item, projectile, collision, rigid body, graph, navigation,
effect/audio or system peer is allowed. Damage must be Type=None, Amount=0 and script=null;
Door must be Closed. Door additions require the same already-authored relevance2 save
envelope as Dialog without changing the geometry flag. Removals never clear flags.
The owner must also be a direct child of an empty entity root without children of its own;
ordinary TPLE roots/owners cannot redirect through ref_template. Native Door discovery
examines a path entity's children, whereas hierarchy edges are not GUID dependencies in
the reference index. This condition is checked both at plan time and on the final graph.

The extended native checker verifies Door event3's geometry/sender guards and registration
call, plus RegisterDoorPS's pointer-list append (Game+0x8fcba0/+0x8fcbe6). Registration itself
does not demand a StateGraph/collider. This narrow proof does not authorize stripping or
changing a physical door; navigation processing and runtime authoring still need game tests.

Every actual edit needs a mounted reference snapshot. The final composed transaction
revalidates presence, current schema/values, preserved Damage bindings or planned Door
Status, neutral-owner conditions, names, isolation and Door-addition save flags. It compares
full retained set frames, including wrapper version/class/magic, and preserves existing
string meanings. Outer class/version consistency is also checked on the edited set.
Standalone outputs use their virtual source in the final graph. Failed conditions stop
before backups or writes, including merged incoming links.

Fixture tests cover both LRENT and TPLE add/remove save cycles, preserved bounds/poses/
geometry/save flags, relevance0 without an Item envelope, script/type/runtime refusals,
legacy replacement, metadata Door status changes and physical/named/scripted refusals.
Final-save tests mutate values, scripts, names, flags, classes, peer wrappers, outer headers
and string meanings; incoming-link merges are atomic. Stock operation counts and final
workspace verification are recorded in the session checkpoint below. Safe stock add/remove
cycles and runtime success must not be inferred from fixture success.

## Final verification — 2026-10-26

- Workspace: 429 passed, one existing ignored; six new tests include multi-case final-save
  transactions. Regular workspace and the new example pass Clippy with no new warnings in
  changed code (29 existing library and three existing CLI warnings remain).
- Release `gameplay_damage_door_check` attempts all 3030 Damage and 205 Door owners; all
  3092 mounted documents reconstruct exactly and are re-read unchanged at the end.
- 2970 Damage plus 205 Door exact self-donor no-ops, 292 actual amount replacements
  (194 LRENT / 98 TPLE), and all 60 legacy upgrades (35 / 25) pass. Upgrade checks keep
  Amount, Type and script meanings and every unrelated byte; their class-version changes
  are counted separately from changed amounts.
- All 3235 stock removals refuse. No stock neutral addition candidates exist. Stock Door
  has no distinct status donor; changed-status and full add/remove save cycles are fixture
  evidence only. No stock add/remove cycle or physical Door state change is claimed.
- Native schema/lifecycle report repeats byte-identically; consumer checks pass again.
  OpenSpec strict validation and whitespace checks pass. Reports/logs remain under
  `build/tests/gameplay-damage-door-development/`.

Continue task 2.2 with CharacterMovement, combat, skills, party/routine and system-owner
reviews. Broader Damage scripts/arithmetic and physical Door graph/geometry/navigation
transitions remain outside the enabled edit envelope. No installation or runtime test.
