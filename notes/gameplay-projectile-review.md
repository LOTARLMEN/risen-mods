# gCProjectile2_PS review (OpenSpec 2.2g)

Steam Risen x64 Rev.2045. Step 1 pins the native wire and a strict read-only schema; step 2
reviews consumers/owners; step 3 implements the narrow replacement policy (R1-R7) accepted by the
user. Step 3b enables the Replace-only profile.

## Step 1: native wire and strict schema (2026-10-29)

`tools/check-gameplay-projectile.py --game .. --out build/tests/gameplay-projectile-development/step1/native-a.json`
pins Game/Engine/SharedBase identity, vtables, wire, registration order and every field accessor
(38 sites). The report repeats byte-for-byte.

- `gCProjectile2_PS`: type 70, class version 1. OnRead `0x953de0` and OnWrite `0x953dd0` are
  `mov al,1; ret`: the project payload has no class data at all (all 40 corpus sets: empty).
  Own IsReferencedByTemplate returns true; save slots are inherited from eCEntityPropertySet
  (relevance 0, absent from `savegame-sets-rev2045.json`), so project data is the only state.
- Properties in StaticConstructor order with accessor offsets: StartVelocity +0x20,
  PivotOffset +0x24, PivotStuckOffset +0x28, FlightPathType +0x30
  (`bTPropertyContainer<gEFlightPathType>`, Ballistic 0 / Seeking 1), FlightPathBallistic +0x40,
  FlightPathSeeking +0x58, EnableSweepTest +0x70, SweepTestRadius +0x74, ShootEffect +0x78
  (bCString), ShootScript +0x80, OnIntersectScript +0x90, OnHitScript +0xa0 (script proxies),
  DistanceToImpact +0xb0 (registered "Not for editing"), EnableSpining +0xb4, SpiningSpeed +0xb8.
- Embedded `gCFlightPathBallistic` (VelocityLoss +0x08, DeactivationVelocity +0x0c, Gravity
  +0x10) and `gCFlightPathSeeking` (TargetEntity +0x08, eCEntityProxy) use bCObjectBase's
  GetVersion 201; their own OnRead/OnWrite (and gCFlightPathBase's) carry nothing, so the
  embedded objects have empty class data. gCFlightPathBase registers no properties.

### Mounted corpus

`examples/gameplay_set_survey GAME gCProjectile2_PS`: 3092 mounted files with exact document
round trips; 40 sets (18 layer / 22 template), 564 typed no-ops, one header, empty class data.

| Layout | Sets | Difference from the current list |
| --- | ---: | --- |
| Current | 28 | all 15 properties |
| WithoutSpining | 2 | no EnableSpining/SpiningSpeed (Fireball S0 template line) |
| WithoutDistanceToImpact | 9 | also no DistanceToImpact (testlevels and older items) |
| WithoutSweepTest | 1 | also no EnableSweepTest/SweepTestRadius (`Obj_EVT_Projectile_FireBall_01`) |

- Values: FlightPathType Ballistic 39 / Seeking 1; every Seeking TargetEntity proxy is empty;
  VelocityLoss 0.0 in 38, 0.1 in 2. ShootScript `OnShoot_Base` 38, `Fireball_Shoot` 1, absent 1;
  OnIntersectScript 4 names + 1 absent; OnHitScript 13 names; ShootEffect empty in 13, otherwise
  `eff_projectile_*` release effects; DistanceToImpact always 0.
- Owners: 27 with gCItem_PS (arrows/bolts/spell projectiles), 13 other (event/test objects);
  peers Damage 39, Interaction 35, Effect 30, Mesh/Illuminated 29, Strip 20, collision/rigid body 19.
- Pre-schema and post-schema reports differ only in the `schema` count (40 valid); both repeat
  byte-for-byte. Evidence: `build/tests/gameplay-projectile-development/step1/`.

### Library and tests

`property_sets::projectile::check_projectile_schema` checks the exact header, class version,
empty class data and one of the four observed lists, decodes typed values including the enum
domain {0, 1} and both embedded flight path objects (header 201/201, empty class data, exact
field list). Script/effect names and the seeking target are not resolved. `profile()` stays
None. Two unit tests cover all four layouts with unchanged bytes and 13 + 12 refusals.

## Step 2: consumers and owners (2026-10-29)

`tools/check-gameplay-projectile-consumers.py` (32 sites, repeat identical; bounded scans):

- Lookups of type 70: Game/Engine/Script_Game 0, Script.dll 60, all in PSProjectile wrappers
  (22 re-lookups without a local null test). Game.dll drives the set only through its own
  virtuals (OnProcess, enter/exit range) and the Script.dll wrappers; no direct Game callers.
- Shoot `0x954170`: FlightPathType value (+0x38) 0 selects Ballistic (+0x40), 1 Seeking
  (+0x58); any other value returns without shooting. Velocity = forward * StartVelocity;
  start moved by PivotOffset; ShootScript runs through the proxy; ShootEffect starts by name
  only when nonempty; a negative PivotOffset re-traces the gap with CheckFlightPath.
- ProcessSubStep: EnableSweepTest picks CheckFlightPathSweep (radius SweepTestRadius) or the
  ray CheckFlightPath. CheckFlightPath decrements DistanceToImpact by each step and
  FindPointOfImpact resets it: runtime state, registered "Not for editing", always 0 in stock.
- Ray filter `0x953b90`: OnIntersectScript decides a hit; absent/unregistered (IsScriptValid
  false) accepts. CallHitScript: a valid OnHitScript is tail-called; otherwise the projectile
  stops at the impact point and deactivates. AttachToBone uses PivotStuckOffset; OnProcess
  rotates by SpiningSpeed * frame time when EnableSpining, else looks along the velocity.
- PostInitializeProperties defaults StartVelocity 20, SweepTestRadius 30, EnableSpining false.
  Seeking PostInitializeProperties clears TargetEntity: an authored target is discarded; the
  seeking move tolerates a missing target. GetDependencies is empty: ShootEffect and the
  scripts are not reported as dependencies.
- Script_Game: 31 functions import PSProjectile; runtime setters only StartVelocity,
  BallisticVelocityLoss, BallisticGravity and DistanceToImpact (on shot instances).
- Stock script names vs the ScriptInit table (1238): all registered except `Fireball_Shoot`,
  `Fireball_OnIntersect`, `Fireball_OnHit`.

`examples/projectile_owner_survey GAME` (repeat identical): 40 owners, 7 peer signatures.

- 27 gCItem_PS owners (arrows/bolts, 17 layer + 10 template; 19 with mesh/collision/rigid
  body/strip/effect/interaction), 12 non-item templates (magic Fireball/Frost/Missile S0-S2,
  Titan projectiles/laser, all with gCDamage_PS) and one test layer missile.
- The only Seeking owner is `Obj_EVT_Projectile_FireBall_01`: WithoutSweepTest layout and the
  three unregistered scripts, so it shoots with default hit handling only; a legacy event
  template. ShootEffect resolves in the mounted library for every nonempty name except the
  test-layer `eff_projectile_Release_MagicMissile_01`.
- Evidence: `build/tests/gameplay-projectile-development/step2/`. Ammo/spell linkage to the
  projectile templates (which items/spells spawn which template) is not resolved here.

## Step 3a: value domains and rules (2026-10-29)

`tools/check-gameplay-projectile-domain.py --game .. --stock <value-domain.json> --out ...`
(`--print-rust` prints the constants): per role the allowed names are the stock names that the
Script_Game ScriptInit Script table registers, exact case: ShootScript `OnShoot_Base`;
OnIntersectScript `OnIntersect_Arrow/_Base/_Magic`; OnHitScript the 12 registered stock names.
Refused stock names are exactly `Fireball_Shoot/_OnIntersect/_OnHit` (legacy event template).
No registered name collides with another after case folding.

`projectile::check_projectile_values(before, after, strings, library)`:

- R1: both sides decode in the same layout; WithoutSweepTest refuses even a no-op; property
  name/type/version stay byte-exact (a duplicate string binding refuses).
- R2: StartVelocity and SweepTestRadius > 0; every float/vector is finite because the typed
  decode refuses nonfinite values; bools canonical. FlightPathBallistic may change only its
  three floats: re-encoding the old object with the new floats must reproduce the new bytes.
- R3: a changed ShootEffect is empty or a key of the mounted effect library
  (`EffectLibrary::contains`: lowercase ASCII key, no trimming or extension stripping).
- R4: a changed script is absent or in the role's `ALLOWED_*_SCRIPTS`.
- R5: FlightPathType, FlightPathSeeking and DistanceToImpact refuse any byte change.
- Unchanged stock values (the unresolved test-layer ShootEffect, the Fireball scripts) are kept.

`examples/projectile_value_domain GAME`: 818 effect keys, 40 sets; outside the domains only the
legacy `Obj_EVT_Projectile_FireBall_01` (WithoutSweepTest, FlightPathType 1, 3 Fireball scripts)
and `eff_projectile_Release_MagicMissile_01`. Both reports repeat identically. Evidence:
`build/tests/gameplay-projectile-development/step3/`.

## Step 3b: replacement profile and guards (2026-10-29)

Replace-only profile: a single `Edit::Replace` of an existing set; add/remove/mixed edits refuse.
`projectile::SavePolicy` reruns `check_projectile_values` with the mounted effect library,
requires byte-exact wrappers and an owner whose other sets form one of the 7 stock signatures
(`PEER_SIGNATURES`). The SaveGuard binds the owner/ancestor envelope and at final save rechecks
frames, string meanings, values and envelope with a freshly loaded `compiled_effects.bin`.
Tests: `tests/property_sets/projectile.rs` (layer/template, staged and installed save/restore).

## Step 3c: final-save late refusals (2026-10-29)

Unit fixture `projectile_final_save_refuses_late_owner_changes_and_reloads_the_mounted_library`:
31 late document changes (generic owner/frame/string/hierarchy changes and Projectile2 values,
including R2-allowed but unplanned ones) refuse both `SavePolicy::validate` and a real guarded
write; the file stays unchanged and no backup is created. Replacing or deleting
`compiled_effects.bin` after planning refuses installed and staged saves, although the cached
plan-time library still contains the key. The planned state saves and restores byte-exact.

## Step 3d: mounted census and closure (2026-10-29)

`examples/gameplay_projectile_check GAME [STAGE]` (repeat identical, 2491 bytes): 3092 exact
sources; all 40 owners accept exact no-ops; 39 accept a changed replacement (StartVelocity, both
pivots, EnableSweepTest, Ballistic Gravity, ShootEffect, OnHitScript) and restoring only those
payloads recovers every byte; the legacy `Obj_EVT_Projectile_FireBall_01` template refuses.
Unknown-effect, unregistered-script, FlightPathType and removal probes refuse for every owner;
three additions refuse. A layer and a template save to a stage and restore. Native step 1/2
reports are unchanged. 2.2g closes as an offline profile: no runtime flight, hit-script or
old-save compatibility result is claimed.
