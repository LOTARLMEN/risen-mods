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
