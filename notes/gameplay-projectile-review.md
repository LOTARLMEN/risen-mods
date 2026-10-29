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
