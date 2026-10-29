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

## Step 2: consumers and owners (2026-10-28)

`tools/check-gameplay-map-consumers.py` (29 sites, repeat identical) with bounded scans:

- Lookups: MapInfo 7 (Game.dll: quest-log/map GUI and gCMap_PS helpers), Map 36 (Game.dll 11 in
  the map/quest GUI, Script.dll 25 in 13 PSMap wrappers). One pattern hit in
  `gCCharacterMovement_PS::SetEffectsByMode` (0x8e3d2c, `edx = mode + 0x44` with mode 8) is a
  type-76 Effect lookup and excluded. 11 unchecked results are wrapper re-lookups after a tested
  one; the map GUI uses its Map result unchecked (0x873ca3 -> `GetInfo`, 0x874057 -> Image
  +0x48): an entity opened as a map must keep gCMap_PS. Bounded evidence, not full CFG.
- Script_Game: 4 functions, 13 calls. `MapFilter_Local_Priority`/`MapFilter_Local_LogInfo` use
  CanUse/ContainsEntity/ContainsQuest; `LogFilter_Loaction_Don` reads Priority; `CON_MapEdit`
  calls PSMap InsertEntity/RemoveEntity, so Marker lists change at runtime. With save relevance 0
  the persistence of such runtime edits is unproven (not checked in game).
- Marker entities are resolved by name at use (`eCEntityStringProxy::GetEntity`, index checked
  against the Marker count +0x28). CalcMarkerData takes that entity's MapInfo and reads
  CalcRotation (+0x40); position is `(pos - TopLeft) / (BottomRight - TopLeft)` with no zero-
  extent guard. CanUse: absent/invalid script proxy => true, otherwise script result > 0.

`examples/map_owner_survey GAME` (repeat identical, decodes through the step 1 schemas):

- MapInfo 177: 170 `gCAIHelper_FreePoint_PS` quest-target points (169 layer, 163 of them World,
  plus template `Hlp_Story`) with `map_overlay_target_default`; 4 `PC_Hero` (World, Testlevel,
  Testlevel_Plane, template) with `map_marker_player`, the tooltip and CalcRotation true; test NPCs
  Wombat x2 / Hombat with `map_marker_head`.
- `PC_Hero` names 4 entities, each with MapInfo and one per world/template: the runtime name is
  unambiguous inside a loaded world even though the corpus-wide name index is ambiguous.
- Map 12 (11 `It_Map_*` templates + Testlevel_Plane instance): every height (BottomRight.y -
  TopLeft.y) is negative, every width positive, all square except `It_Map_World_OW2`
  (112689 x 90151); no zero extent. CanUse script on 7, absent on 5; Priority 10/15/20/30.

Step 3 policy (accepted 2026-10-28, rules R1–R6 in the OpenSpec tasks): replacement of values in
existing sets only; no presence edits.

## Step 3a: value domains

- Localisation (`tools/check-gameplay-map-domain.py`, 13 pinned sites): eCLocAdmin2::ProcessPrefixes
  registers each `data/ini/loc.ini` section (`prefix`, `csv`, `bin`) with FFC CFXTableMap
  (RegisterPrefixPath, Import). eCLocString::ExistsID/GetText go to CFXLocString -> CFXLocTable ->
  CFXTableMap::HasKey: empty key false; FindTable splits at `:` and selects a table by lowercase
  prefix; without a colon the prefix is empty and every table's FindRowIndex is tried, which
  lowercases the key (bCUnicodeString::ToLower) before its hash lookup. loc.ini lists 17 compiled
  tables, all prefixes unique and nonempty. `loc::LocCatalogue` mirrors this for ASCII keys
  without `:`; the prefix form and non-ASCII folding are refused, text cells are not reviewed.
- CanUse: the Script_Game Script table (1238 names) has exactly 6 `CanUse*` entries, all
  `CanUse_Map_*`; QueryScript compares exactly. `map::ALLOWED_CAN_USE` is generated from it
  (`--print-rust`). Other scripts are refused: CanUse runs the script on use, side effects unreviewed.
- `map_value_domain` (mounted): 24214 ASCII keys; every stock MapImage, ToolTip
  (`HUD2_Written_ToolTip_Player` x4), Title (6 keys over 12 sets), CanUse (7), bounds and Priority
  is inside the R2–R3 domains. Bitmap names (MapImage/Image/markers) are still not resolved;
  MapImage is limited to the three stock names, Image/DefaultMarkerImage/Marker are frozen.

## Step 3b–3d: profile, final save and mounted census (2026-10-28/29)

- Replace-only profile (`map::SavePolicy`, rules R1–R6 in tasks.md 2.2f): value rules above, Marker/
  Image/DefaultMarkerImage/metadata/wrappers byte-exact, MapInfo owners with gCNPC_PS or
  gCAIHelper_FreePoint_PS and the 20 reviewed peer classes, Map owners with gCItem_PS and 7 peers.
  The final save reloads the localisation catalogue and refuses a transaction that writes
  `data/compiled/strings`.
- Mounted finding (3d): every stock Marker is {PC_Hero}, which has 4 owners in the corpus, so the
  generic donor name-dependency check refused even exact no-op Map replacements. The 3b/3c fixtures
  had used empty marker lists. Marker names are now skipped by the dependency step for gCMap_PS
  only; SavePolicy keeps Marker byte-exact, so no changed name can pass. The 3c fixture keeps a
  {PC_Hero} marker that does not resolve and fails without this rule.
- `gameplay_map_check GAME [STAGE]`: 3092 exact sources; 177 MapInfo (173 layer / 4 template) and
  12 Map (1 layer / 11 template) owners all accept exact no-ops and changed all-field replacements
  (MapInfo 3 fields, Map Title/bounds/CanUse/Priority); restoring only those payloads gives the
  original bytes. Per owner 2 MapInfo / 6 Map value probes and removal refuse; 3 additions per class
  refuse. Real staged save/restore for layer and template of both classes. Two runs identical
  (4180 bytes, SHA256 6d69512741f86f5efe1dbb33568600916f6a02b1bb7f90877478d286451cc253);
  native checker reports unchanged. Evidence `build/tests/gameplay-map-development/step3/`.
- Open: bitmap resources are not resolved; runtime marker persistence, in-game map display and
  old-save compatibility are untested.
