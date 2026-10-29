# gCProjectile2_PS review (OpenSpec 2.2g)

Steam Risen x64 Rev.2045. Step 1 pins the native wire and a strict read-only schema; step 2
reviews consumers/owners; step 3 chooses an edit policy with the user. No edit profile yet.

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
