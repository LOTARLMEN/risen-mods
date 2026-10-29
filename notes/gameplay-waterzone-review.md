# gCWaterZone_PS review (OpenSpec 2.2h)

Steam Risen x64 Rev.2045. Step 1 pins the native wire and a strict read-only schema; step 2
reviews consumers/owners; step 3 chooses an edit policy with the user. No edit profile yet.

## Step 1: native wire and strict schema (2026-10-29)

`tools/check-gameplay-waterzone.py --game .. --out build/tests/gameplay-waterzone-development/step1/native.json`
pins Game/Engine/SharedBase identity, vtables, wire, registration order, member offsets,
defaults and the sub-zone payload (41 sites). The report repeats byte-for-byte.

- `gCWaterZone_PS`: type 91, class version 79. OnWrite `0x9452d0` stores 1 in member +0x58 and
  writes it as a u16; OnRead `0x945300` reads that u16 back into +0x58 without checking it. All
  37 corpus sets carry class data `01 00`. Own IsReferencedByTemplate returns false; save slots
  are inherited from eCEntityPropertySet (relevance 0, absent from `savegame-sets-rev2045.json`).
- Properties in StaticConstructor order (categories "Water"/"WaterEffect") with offsets:
  SubZones +0x20 (`bTObjArray<gCWaterSubZone_PS>`), UseWadeMovement +0x30, EffectMaterial +0x38
  (bCString), DepthRange +0x40, OnContact +0x48 (script proxy), EmitterTemplate +0x60
  (eCTemplateEntityProxy, no Access export: SetEmitterTemplate `add rcx,60h`), Emitter +0x68
  (eCEntityProxy, SetEmitter `add rcx,68h`).
- PostInitializeProperties defaults: UseWadeMovement true, EffectMaterial "water", DepthRange 200.
- GetEmitter `0x945380` resolves Emitter and calls CreateEmitter `0x945550` when it does not
  resolve (see `notes/project-references.md`: Emitter is an editor cache respawned from
  EmitterTemplate; it is already in `Index::runtime_tolerates_missing`).
- `gCWaterSubZone_PS` (bCObjectBase GetVersion 201) registers FaceNormal +0x08, CoveringPoint
  +0x18 (`bTValArray<bCVector>`), SquareRadius +0x30, RadiusOffset +0x34, MinX +0x40, MaxX +0x44,
  MinZ +0x48, MaxZ +0x4c. Its own OnWrite `0x947ba0` writes GetVersion() as u16, then the members
  in that order, CoveringPoint as u8 1 + u32 count + vectors. OnRead `0x947b00` skips everything
  below version 2; the bTValArray reader `0x6baee0` reads the u8 and then always a u32 count, so
  the shortened "u8 0 without count" form that `value::structured` also accepts is not
  native-readable here. The value decoder's neutral `WaterFields` names map to: vector0
  FaceNormal, points CoveringPoint, scalar SquareRadius, vector1 RadiusOffset, vector2
  [MinX, MaxX, MinZ, MaxZ].

### Mounted corpus

`examples/gameplay_set_survey GAME gCWaterZone_PS`: 3092 mounted files with exact document
round trips; 37 sets, all in layers (no templates), 259 typed no-ops, one header, one layout
(the 7 registered properties), class data `01 00` everywhere.

- EffectMaterial water 16 / lava 15 / fog 6; UseWadeMovement true 31 / false 6; DepthRange 200
  in 36, 3000 in 1; OnContact `OnTouchLava` 15, absent 22.
- EmitterTemplate empty 16, one GUID 15 times and another 6 times (counts match lava/fog;
  pairing and targets are reviewed in step 2); Emitter empty 16, 21 distinct GUIDs.
- SubZones: one set has an empty array (u8 1 + count 0); every sub-zone has version 201 and a
  CoveringPoint u8 1 (schema-checked); the first sub-zone's FaceNormal is (0, 1, 0) in 33 sets
  and nearly vertical in 3 (later elements are not itemised by the survey; step 2 counts them).
- Peers: eCMesh_PS and eCIlluminated_PS on all 37 owners.
- Pre-schema and post-schema reports differ only in the `schema` count (37 valid); both repeat
  byte-for-byte. Evidence: `build/tests/gameplay-waterzone-development/step1/`.

### Library and tests

`property_sets::water_zone::check_water_zone_schema` checks the exact header, class version 79,
class data `01 00`, the single observed list, the raw SubZones wire (array u8 1 + count, each
sub-zone version 201 with CoveringPoint u8 1, no trailing bytes) and decodes typed values into
`WaterZoneData` with native sub-zone names. Material, script and proxy targets are not
resolved. `profile()` stays None. Two unit tests: decode without changing bytes (including an
empty array) and 17 + 1 refusals (headers, class data, list, empty-array forms, sub-zone
version 1/200, CoveringPoint u8 0 with and without count).

## Step 2: consumers, dependencies and owners (2026-10-29)

`tools/check-gameplay-waterzone-consumers.py --game .. --out build/tests/gameplay-waterzone-development/step2/consumers.json`
pins 56 sites in Game/Script/Script_Game plus caller/lookup censuses; the report repeats
byte-for-byte. Bounded scans, not a full CFG.

- Registration: OnListenEntityEvent registers the set in gCNavigationAdmin's water zone list on
  entity event 3 and deregisters on 4 (own entity with geometry); IsEntityListener true.
  GetBoundary is a fixed unit box (not the sub-zones). OnTouch/OnUntouch/OnIntersect are the
  inherited eCEntityPropertySet ones: OnContact is not a physics-touch script.
- `gCNavigationAdmin::DetectWaterContact` `0x8fce90` (callers: RunAdvancedNavigation,
  gCCharacterMovement_PS::GetMovementModeAtPosition, an unexported camera function, and
  Script.dll Entity::HasWaterContact) walks every registered zone and every sub-zone (stride
  0x58): MinX <= x <= MaxX and MinZ <= z <= MaxZ, 2D squared distance from RadiusOffset <=
  SquareRadius, depth = GetUnderWaterDepth with -DepthRange < depth < 0, then
  Test3DPointInCoveringZone. The first hit stores depth (navigation +0x1cc) and the zone entity
  (navigation +0x1b8, LastWaterContact) and runs OnContact (if valid) with the navigating
  entity as self/other and the integer depth. GetUnderWaterDepth uses FaceNormal only when its
  y > 0.95, otherwise Up.
- The contact zone (navigation +0x1b8) is read by type 91 in exactly two Game.dll places:
  CheckChangedMovementStates switches to movement mode 11 (wade) only if UseWadeMovement is
  exactly 1; gCCombatMoveMelee::HitWater passes EffectMaterial to StartHitEffect.
- Script.dll (4 type-91 lookups): GetWaterEffect builds `eff_env_` + EffectMaterial + `_` +
  action + `_` + size + `_01` (Script_Game OnEnterWater/OnLeaveWater_Player, `enter`/`small`
  etc.); GetWaterEffectMaterial; GetWaterEmitter/DestroyWaterEmitter call GetEmitter (which
  respawns via CreateEmitter: EmitterTemplate spawned into the current world, Emitter rebound).
  `OnTouchLava` is registered and puts the contacting entity into ZS_RagDollDead.
- Sub-zone caches: `FillProperties` (FaceNormal from the points, centroid RadiusOffset, max 2D
  squared radius, MinX..MaxZ) has a single caller, CreateNewWaterSubZone, which itself has no
  caller (editor-only). Runtime never recomputes: the stored caches are what DetectWaterContact
  uses. No own GetDependencies/OnPostRead export: EmitterTemplate is not a reported dependency.
- `Invalidate@gCWaterSubZone_PS` is identical-code-folded with unrelated functions; its other
  callers are not water consumers.

`examples/water_zone_owner_survey GAME` (repeats byte-for-byte; `step2/owners.json`):

| Material | Sets | OnContact | Wade | EmitterTemplate | `eff_env_<m>_*` in library |
| --- | ---: | --- | --- | --- | --- |
| water | 15 + 1 | none | true | VFX_EMT_Water_Col_01 (1 set: none) | enter/leave big/medium/small, surf |
| lava | 15 | OnTouchLava | true | none | enter/leave big/medium/small |
| fog | 6 | none | false | VFX_EMT_Col_Player_Fog_01 | none (stock names unresolved) |

- Owners: 37 layer entities in 10 level-mesh layers (16 in Levelmesh_Water_Oceanmesh), all
  with exactly eCMesh_PS + eCIlluminated_PS. DepthRange 200 except the ocean (3000).
- Emitter: 16 empty, 21 set and all 21 missing (editor cache, respawned at runtime).
- 77 sub-zones, 4..21 covering points (42 with 4); FaceNormal.y 1.0 in 75, 0.9993 in 1, 0 in 1
  (that one falls back to Up). In all 77 the stored MinX..MaxZ equal the exact point extents and
  RadiusOffset/SquareRadius match the point mean / max 2D squared distance within 1e-3:
  the caches are consistent with FillProperties on the stock data.
- One set (Dungeon_Blue_02_Rivermesh_01) has no sub-zones: it never produces water contact.

## Step 3: narrow replacement profile (accepted 2026-10-29)

Rules R1-R7 are listed in the OpenSpec task 2.2h step 3.

### 3a: domains and value rules

- `tools/check-gameplay-waterzone-domain.py --game .. --stock build/tests/gameplay-waterzone-development/step3/value-domain.json --out .../domain.json`:
  the only stock OnContact name, OnTouchLava, is registered exactly in the Script_Game Script
  table (1238 names, no case-fold twin); `water_zone::ALLOWED_CONTACT_SCRIPTS`,
  `ALLOWED_MATERIALS` {fog, lava, water} and the names of `EMITTER_TEMPLATES` equal the stock
  values of the mounted corpus. Report repeats byte-for-byte.
- `examples/water_zone_value_domain GAME`: the two R5 GUIDs resolve to
  `VFX/Emitter/VFX_EMT_Col_Player_Fog_01.tple` and `VFX/WaterEmitter/VFX_EMT_Water_Col_01.tple`;
  no stock value is outside the R2-R5 domains (DepthRange 200 x36, 3000 x1).
- `water_zone::check_water_zone_values(before, after, strings, template_resolves)`: schema for
  both, byte-exact property metadata, per changed field: UseWadeMovement (canonical through the
  typed decode), DepthRange > 0 (finite through the typed decode), EffectMaterial exact stock
  material, OnContact absent or OnTouchLava, EmitterTemplate empty or a stock GUID with extra 0
  that the caller's mounted resolver finds; SubZones/Emitter frozen. Unchanged stock values
  (non-stock template, missing Emitter) are retained. Two unit tests: all fields, every
  material, clearing/restoring, retained values; 19 refusals plus an unresolved stock template.
