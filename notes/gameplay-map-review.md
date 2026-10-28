# gCMapInfo_PS / gCMap_PS review (OpenSpec 2.2f)

Steam Risen x64 Rev.2045. Step 1 pins the native wire and a strict read-only schema; step 2
reviews consumers/owners; step 3 chooses an edit policy with the user. No edit profile yet.

## Step 1: native wire and strict schema (2026-10-28)

`tools/check-gameplay-map.py --game .. --out build/tests/gameplay-map-development/step1/native-a.json`
pins Game/Engine/SharedBase identity, vtables, wire, registration order and every field accessor
(63 sites). The report repeats byte-for-byte.

- `gCMapInfo_PS`: type 103, class version 1. OnWrite `0x9a0900` writes only u16 1; OnRead
  `0x9a08e0` reads it into a discarded temporary. Properties MapImage (+0x20, eCGuiBitmapProxy2),
  ToolTip (+0x28, eCLocString), CalcRotation (+0x40, bool).
- `gCMap_PS`: type 68, class version 2. OnWrite `0x9a0230` writes only u16 2. OnRead `0x9a0170`
  reads the version; only v1 then reads a legacy list (long count, ulong, count x bCString/
  bCVector/bool) into temporaries, all discarded. v2 and other versions read nothing more.
  Properties Marker (+0x20), Title (+0x30), Image (+0x48), DefaultMarkerImage (+0x50),
  MapTopLeft (+0x58), MapBottomRight (+0x60), CanUse (+0x68, script proxy), Priority (+0x78).
  Priority is registered/stored as `long` but the accessors type it `unsigned long`.
- Both inherit eCEntityPropertySet's save slots: relevance 0 (no savegame data, absent from
  `savegame-sets-rev2045.json`) and IsReferencedByTemplate true. Project data is the only state.
- `gCMapEntry` (Marker element): inherits bCObjectBase's u16 201 class-data codec (same as
  gCSkillRange in Dialog); properties Entity (+0x08, eCEntityStringProxy = entity NAME, not a
  GUID) and Overlay (+0x18, eCGuiBitmapProxy2).

### Mounted corpus

`examples/gameplay_set_survey GAME <class>` reads 3092 mounted files with exact document round
trips. Single envelope and list per class; the strict schema accepts every set.

| Class | Sets | Layer / template | Typed no-ops | Owners |
| --- | ---: | --- | ---: | --- |
| gCMapInfo_PS | 177 | 173 / 4 | 531 | 7 NPC (player/head markers), 170 AI-helper free points |
| gCMap_PS | 12 | 1 / 11 | 96 | 12 map items (gCItem_PS + mesh/collision/interaction) |

- MapInfo values: MapImage `map_overlay_target_default` 170, `map_marker_player` 4,
  `map_marker_head` 3; ToolTip empty 173 / `HUD2_Written_ToolTip_Player` 4; CalcRotation true 4.
- Map: each Marker list has exactly one gCMapEntry {Entity `PC_Hero`, Overlay ""}: these are the
  12 name refs of the inventory. Title/Image are per-map loc keys/bitmaps; CanUse absent in 5,
  otherwise a `CanUse_Map_*` script; Priority 10/15/20/30. One Testlevel_Plane layer instance.
- Pre-schema and post-schema reports differ only in the `schema` counts (177/12 valid); both
  repeat byte-for-byte. Evidence: `build/tests/gameplay-map-development/step1/`.

### Library and tests

`property_sets::map::{check_map_info_schema, check_map_schema}` check the exact header, class
version/data, list/type/version and decode typed values, including each gCMapEntry header
(201/201, class data `c9 00`) and its two fields. Names, loc keys, bitmaps and scripts are not
resolved; marker lists of any length decode. `profile()` stays None for both classes. Three unit
tests cover acceptance with unchanged bytes, empty/two-element marker lists and 18 refusals.

Open for step 2: GUI/script consumers of markers, CanUse and Priority; how `PC_Hero` resolves at
runtime; MapInfo owner kinds (NPC vs AI helper) and CalcRotation meaning.
