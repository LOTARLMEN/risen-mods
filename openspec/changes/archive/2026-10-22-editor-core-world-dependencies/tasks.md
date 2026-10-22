# Tasks

## 1. Savegame payloads vs. edit plan

- [x] 1.1 Link saved property sets and saved SectorPersistence entries to `EditPlan` before/after
      (which saved values an edit makes stale or orphaned). Check: tests + 7 local saves, source SHA256 unchanged.
      Evidence: `savegame_impact_with_payloads`; 346 workspace tests, 28 reports / 7 saves,
      718716 sets / 1533972 properties / 8080 sector entries cross-checked against independently decoded payloads;
      source SHA256 and mounted baseline unchanged. `build/tests/savegame-payload-impact-development/result.json`.
- [x] 1.2 Decode remaining saved class data/values that hold GUID/name refs; others stay opaque.
      Check: independent Python decode matches byte-for-byte.
      Evidence: `SavedSet::references` and per-set EditPlan `reference_scan`; native wire profiles,
      349 workspace tests / 141 final targeted checks. Independent Python matches 363139 fields
      across 179679 sets / 7 saves with byte-identical re-encoding and unchanged source SHA256.
      `build/tests/savegame-reference-development/result.json`; unreviewed values stay opaque, no runtime resolution.
- [x] 1.3 Runtime resolution of saved parent/creator and saved-only/removed targets (load order,
      native resolution path from RE). Check: native evidence in notes + impact tests.
      Evidence: `savegame_impact_with_load_order` replays removed kills, SaveGameRelevant sectors in
      SysDyn-first main-list order, SEC layer order, exact saved keys and per-record native branches
      before/after; 15 load-order sites in `check-savegame-compatibility.py`, 350 workspace tests.
      7 saves / 28 reports / 34728 records: no unread blocks or uncertain records, both spawns attached,
      one `MissingSelf` in 4 saves (`Game_Start_NPC_01` #7, GUID absent from mounted data; see 3.2).
      `build/tests/savegame-load-order-development/result.json`. Still unverified statically (listed in
      `LOAD_MODEL_ASSUMPTIONS`): layer context presence, ID-map scope, SetID registration for later
      records, VFS vs SEC filename spelling; only an in-game load can confirm them (task 1.4).
- [x] 1.4 Confirm in game the load-model conditions left open by 1.3: every visited layer has an
      entity context, which entities the ID map holds at read time (incl. unselected sectors),
      SetID makes a spawned GUID visible to later records, and which spelling (VFS or SEC)
      `GetFileName` returns for the saved key. Check: load a save with the live bridge/trace
      observing these points, compare with `savegame_impact_with_load_order`; update
      `LOAD_MODEL_ASSUMPTIONS` and notes. Can share the game run with 2.1.
      No existing hook covers save loading (none in mods/shared), so it is split:
  - [x] 1.4.1 Trace hook (dev, off by default; world_trace or a new dev mod): vtable slots
        gCDynamicLayer+0x190 and eCEntityDynamicContext+0x120 with expected-bytes/PE checks
        (rules in `risen-re-patch`). Log per layer: GetFileName, context present, block found;
        per record: header IDs and GetEntity(self/parent/creator) before the call, spawned GUID
        findable after. Fake-API check + build.
        Evidence: dev mod `mods/save-trace` → `save_trace.dll` (not in `build.bat deploy`/package,
        `[Trace] Enabled=0` default), output `bin/mods/save_trace.log`. Per record via a third hook:
        Engine IAT `g_GetHashValue<bCPropertyID>` filtered by return address (+0x69bf79 self, +0x69c01c
        parent) → 65-byte header on the native stack; after = self GUID re-resolved at next record/block end.
        Also lists the saved block keys per load (new load = new map or >3 s gap). `tools/check-save-trace.bat`:
        65 fake-API checks + `check-save-trace.py` (PE identities, 17 code sites, IAT/2 vtable slots, 10 exports).
        Build exit 0. Run 1 found that Game.dll creates layer contexts with its own copy of the
        context vtable (RTTI eCEntityDynamicContext, Game+0xf2fcb8, slot +0x120 → thunk +0x782465 →
        IAT → Engine); that slot is hooked too (18 sites, 3 slots in the check).
  - [x] 1.4.2 Deploy, user loads Risen_Save_0004 (2 spawns) and Risen_Save_0000 (MissingSelf);
        preserve log; close game.
        Evidence: user loaded both saves twice (2026-10-22). `build/tests/save-trace-ingame/` = run 1
        (layers only): 123/123 saved keys equal `GetFileName` exactly; the 3 layers without a key are
        SysDynTemp + 2 RisenMods test layers. `build/tests/save-trace-ingame-2/` = run 2: per load,
        126 layers, all with context, 123 blocks read; 4370 records (0004) / 5068 (0000), no unwind.
        0004: 2 spawns (layers 7, 9) with parent+creator found, self absent before, findable after.
        Both loads: one flag=1 record with self absent (layer 35, {C8E7624E-...}), 123 roots with
        null parent/creator, 41 records with null creator. Saves' SHA256 unchanged; trace off
        (`Enabled=0`), DLL still in bin/mods. Shutdown first-chance SharedBase+0x7caa9 is pre-existing
        (also 2026-10-19, before this mod).
  - [x] 1.4.3 Compare log with `--savegame-load-impacts` record by record; resolve the four
        assumptions in code/notes; uninstall or disable the trace.
        Evidence: new `compatibility_check --savegame-load-dump` (noop plan, per layer/record) +
        `tools/check-save-trace-ingame.py`: 0 mismatches, 4370 (0004) + 5068 (0000) records.
        Confirmed: context on all 126 layers (extra one = runtime-only SysDynTemp, absent from
        data, skipped by name); GetFileName = SEC spelling + `.lrent` = saved key (123 blocks);
        all predicted Project parents / Template creators findable, MissingSelf not; both spawns
        findable after SetID. Still unverified (World has no such case): ID map for unselected
        SaveGameRelevant sectors, VFS-vs-SEC spelling mismatch. `LOAD_MODEL_ASSUMPTIONS` and
        `notes/savegame-impacts.md` updated; 350 workspace tests. Saves' SHA256 unchanged.
        `save_trace` dll/ini/log moved out of bin/mods to `build/tests/save-trace-compare/removed-from-bin/`.

## 2. Runtime and scripts

- [x] 2.1 In-game: a world from `create_world_with_persistence` starts (fresh game) without errors.
      Check: user-confirmed run, log markers.
      Finding 2026-10-22: the game finds a world only through `Projects.prj` (gCProject, GENOMFLE:
      `Worlds` bTRefPtrArray<gCWorld*> of names, `ActiveWorld`, `IsPersistable`; 5 stock worlds;
      unknown name -> "Could not find world", see TODO dev-world RE). `create_world*` does not
      touch it and `ProjectFile` cannot read it. The created world also has no hero/camera/ground.
  - [x] 2.1.1 `Projects.prj`: lossless read/write (round trip of the mounted file) and native RE of
        how gCProject resolves a world name to its `.wrl` (path/basename lookup). Notes + tests.
        Evidence: `project_list::ProjectList` (read/write/world_names/lists/with_world), names in class
        data (u16 200, i32 count, string refs). OnRead 0x98fad0: name + static ".wrl" (init 0x48a090)
        -> eCArchiveManager::GetFile by file name, missing = silent skip, ImportWorld 0x98fec0 dedups
        by base name. Mounted 272-byte file round-trips, all 5 names resolve to one `.wrl`
        (`compatibility_check --project-list`, `build/tests/project-list-development/`); 4 fixtures,
        354 workspace tests, no new Clippy warnings. Notes: `notes/world-creation.md`.
  - [x] 2.1.2 `create_world*` also registers the world in `Projects.prj` in the same Documents
        transaction (loose override, backup/restore, baseline guards); tests + isolated install.
        Evidence: opt-in `EditPlan::list_world(&vfs, name)` after create (bound mounted baseline,
        new name must reach one `<name>.wrl` world document, merge/then checks, apply-time recheck);
        Documents scope allows exactly `data/common/projects/projects.prj`. 3 registry tests, 357
        workspace tests; `persistence_donor_check`: real Projects.prj in the isolated tree, 3
        install/readback/restore exact, dry save on the full mounted snapshot passed, game files
        unchanged (`build/tests/project-list-development/persistence-isolated.json`).
  - [x] 2.1.3 Install a test world in the game (dry-run, backup), start it with `test_start`
        `[Test] World=`, user run + log markers, then `document-restore`.
        Evidence: new example `world_install GAME NAME [--apply]` (World SysDyn as persistence donor,
        `list_world`, full mounted save guards, readback). `EditorFresh01`: 7 new files incl. loose
        Projects.prj, backup `document-edits/CF948997-7606-42B9-9A3D-B62D106E8400`. User: Test button
        loads it, sky/sunset visible, camera moves, no errors; `live status` = world `editorfresh01`,
        hero null. Only exception: stock exit-time SharedBase+0x7caa9. Restored (folder and loose .prj
        gone), test_start.ini back to Testlevel_Plane. Found: release `risen.exe` was stale (before
        2.1.2) and refused Projects.prj on restore - rebuild the CLI after library scope changes.
        `build/tests/world-install-20261022-1402/`.
  - [x] 2.1.4 Decided with the user 2026-10-22: the empty world is enough for 2.1 (criterion is
        startup only); a playable world is task 2.4.
- [x] 2.2 Script names collected at runtime and raw infos/quests in `script_names` (now literals only).
  - [x] 2.2.1 Raw infos/quests: are `data/raw/infos`, `data/raw/quests` read at runtime or editor-only
        (compiled_*.bin already indexed)? Index names they hold if loaded; otherwise record why not.
        Evidence: not read at runtime, nothing to index. `gCInfoSystem::Load` 0x8aede0 -> `LoadInfos(false)`
        (compiled_infos.bin; raw `.xinf` ImportRaw only for the flag set by export `ReloadRawInfos`);
        `gCQuestManager::ReadQuests` 0x961650 always loads compiled_quests.bin. Raw entry points
        (ReloadRawInfos, LoadRawQuest, gCQuest::LoadRaw, ImportOldQuestsFromInis/-importquests) have no
        calls/rip-relative refs/pointers in Game.dll and no importer in bin, bin/scripts, bin/mods.
        Mounted VFS has 0 files under data/raw. Notes: `notes/project-compatibility.md`.
  - [x] 2.2.2 Static RE of Script_Game.dll: name lookups by entity name fed by built strings
        (format strings, concatenation); list the patterns (prefix + number etc.) with call sites.
        Evidence: all lookup imports classified per call site (`build/tests/script-name-sites-development/`).
        Only built family: `Format("Obj_FinalBattle_Ring_%02i%02i")` (TitanShowPlates, 4 sites) and
        `"Obj_FinalBattle_Ring_0{1,2,3}%02i"` (ZS_Titan_FinishingAttack_01, 3) -> GetEntity; data has 36 plates
        0101..0312. Data-driven names, not script literals: template `PSCastInfo::CastInfo` -> GetEntity
        (teleport runes -> `Hlp_Story_Teleporter_*`; plain bCString, not indexed anywhere) and roaming anchors
        grouped by equal name (`GetRoamingPointsByName(anchor.GetName())`). Cameras/area properties are not
        entity names; console commands take user input. Notes: `notes/project-compatibility.md`.
  - [x] 2.2.3 In-game trace: dev hook on the native name lookup logs requested names during play;
        compare with the literal index and the 2.2.2 patterns.
        Evidence: dev mod `mods/name-trace` (IAT hooks Script.dll/Game.dll -> eCSceneAdmin *ByName,
        Script_Game -> GetRoamingPointsByName/Get/SetSectorStatus; off by default, not in deploy) and example
        `name_trace_check`. 2 user runs (save in World, ~10 min, quest talk; teleport rune used):
        64 distinct names: 54 literal; 8 `Anchor_Roam_*`/`Anchor_Patrol_*` via the roaming same-name group
        (as predicted); `PC_Camera`, `World_MCP` are hard-coded in Game.dll/Engine.dll (new source: native
        modules are not in ScriptNames). Rune lookup `Hlp_Story_Teleporter_TempleDon` from Script_Game+0x127a6a
        (InventoryUse_Player_Teleport, CastInfo path confirmed). Ring family not reached (final battle).
        Run 1 ended in an AutoLoot crash (not name_trace; TODO Stage 5.13). name_trace moved out of bin.
        `build/tests/name-trace-ingame-{1,2}/`.
  - [x] 2.2.4 `script_names`: pattern entries with provenance, used by the compatibility report on
        rename/delete; tests. From 2.2.2: pattern `Obj_FinalBattle_Ring_` + 4 digits; template
        `PSCastInfo::CastInfo` string as an entity-name reference; roaming-anchor same-name groups; Game.dll/Engine.dll literals (`PC_Camera`, `World_MCP`, ...) as a source.
        Evidence: `script_refs::RULES` (Pattern / TemplateProperty / SameNameGroup), each active only while its
        Script_Game.dll evidence string is present; `NativeModule` sources Engine/Game/Script.dll (literals >= 6
        chars, shorter ones are table bytes and caused a false `DRE 0->1`); `references::Node.classes`;
        `ScriptNameImpact.rules`. 3 new tests, 360 workspace tests. Mounted game: 877 names, delete in World reports
        `Anchor_Roam_Selim 6->5` (group), ring plate and rune target with their rules; strict create-world clean;
        both 2.2.3 traces fully explained (54 literal, 2 native, 8 group, 0 unexplained).
        `build/tests/script-patterns-development/`, notes `notes/project-compatibility.md`.
- [x] 2.4 Playable fresh world + save/load on it: hero/camera/ground/sky (and startup scripts if
      needed) moved in with `transfer_sector` from the stripped Testlevel_Plane, then save -> load of
      the created world checks its SysDyn persistence. Do before or together with 2.3.
  - [x] 2.4.1 Recon of Testlevel_Plane content. Evidence: `Testlevel_Plane_Intern_01` = PC_Hero (1064,400,86) +
        PC_Camera; `_Nav` = Nav_Zone_Pos; `_Meshes_01` holds only the layer root (`DRE` = root name of every layer);
        sky/light/physics scene are World_MCP sets in SysDyn, same property values as the World donor; no ground
        entity/mesh/property found (Titan, nav zone at y=0) - ground source to be seen in game.
        Correction: the `_Meshes_01` SEC also registers `Testlevelmesh_Plane_01.lrent` = ground (see 2.4.2b).
  - [x] 2.4.2 `world_install --transfer SECTOR` (repeatable, from Testlevel_Plane, local selection None: the new
        world has no local list). Dry-run `EditorPlay01` + Intern_01 + Nav passed full mounted save guards:
        7 new files + loose Testlevel_Plane.wrldatasc and its SysDyn (persistence entries moved).
        `build/tests/playable-world-development/dry-run.json`; installed (backup
        `document-edits/236255A0-321E-4B96-9508-E1BFAFE3EC52`), restored exactly after the test.
  - [x] 2.4.2a New files keep native name case: `create_world*` wrote `sysdyn_{guid}.sec/.lrent` (and
        `editorplay01*`, sector names in the world list) in lower case. `gCWorld::GetSystemSector` 0x998c80 finds the
        system sector by `bCString::Contains(gCSector::ms_strDynamicEntitySector, 0)` -> `Find(.., ignoreCase=false)`
        on `GetFileBaseName` = case-sensitive; no match -> null -> `GetSystemLayer`+0x19 AV while unloading the world
        for a savegame load (crash 2026-10-22 19:17, `build/tests/crash-20261022-191749`). Fix: physical names of new
        documents keep the requested spelling (`SysDyn_{GUID}`, world/sector names); a check that the SysDyn file
        base name contains the native marker; then repeat 2.4.3/2.4.4.
        Done 2026-10-22: registry documents keep their native path (`Document.spelling`, `Index::spelling`);
        `EditPlan.spellings` carries it through edit/merge/then and new files are written with it; list/SEC
        entries use the spelled stem (transfer/register/rename). `create_world_with_persistence` refuses a plan
        whose SysDyn file base name lost `SysDyn`. Test `new_files_and_transferred_list_entries_keep_native_spelling`
        (fixture `Dörf (Nord)` now keeps its case), 361 tests; mounted dry-run writes `EditorPlay01/EditorPlay01.wrl`,
        `SysDyn_{GUID}.sec/.lrent` (`build/tests/playable-world-development/dry-run-case.json`).
  - [x] 2.4.2b Ground: the moved Testlevel_Plane sectors give no walkable ground. User: hero spawned and stood at
        y=400 (data height), camera follows; after a jump he hangs in the fall pose at y=400 forever (teleport in
        place does not reset), quicksave/quickload do nothing, menu save works. Add a ground source (flat mesh with
        collision from World, or an own collider plane) and check whether stock Testlevel_Plane behaves the same.
        Done 2026-10-22: stock Testlevel_Plane has ground (hero at y=-1); it is `Testlevelplane_01` (eCMesh_PS +
        eCCollisionShape_PS) in the second layer `Testlevelmesh_Plane_01.lrent` of SEC `_Meshes_01` -> transfer that
        sector too, no own plane needed.
  - [x] 2.4.3 In game, first run done 2026-10-22 (see 2.4.2a/b), repeat after the fixes (Test button, `test_start.ini [Test] World=EditorPlay01`): hero stands, camera follows,
        `live status` hero position; log markers. Then document-restore + INI back.
        Done 2026-10-22 (Intern_01 + Nav + Meshes_01, backup `document-edits/930151A9-...`): hero walks, jumps and
        lands, live status y=-1 in EditorPlay01; only the stock exit crash in the log. Restored, INI back.
        Look not checked: overexposed sky, black ground, hero as a silhouette.
  - [x] 2.4.4 Save -> load in the created world: SysDyn persistence block read back (save_trace or
        `--savegame-load-dump` on that save); never save for the user - the user saves.
        Done 2026-10-22: user saved via menu (slot 0005, overwrote the old crashing save) and loaded it fine;
        load dump: 5 sectors, 6 layers (SysDyn first), 10 records, 0 unread blocks/issues.
        Evidence `build/tests/playable-world-ingame/`.
- [x] 2.5 Look of the created world: EditorPlay01 showed an overexposed sky, black ground and the hero as a
      silhouette (user screenshot 2026-10-22). Compare with stock Testlevel_Plane by a game frame (same time of
      day); if only the created world differs, check the World_MCP sky/light sets copied from World vs
      Testlevel_Plane's own SysDyn. Stock enables only SysDyn, Meshes_01, Intern_01, Nav; boss/NPC sectors
      (Final_Battle, AllWorldNPCs, ...) are disabled in its list.
      Done 2026-10-22: the cause was not the values - the created World_MCP had ONLY gCSectorPersistence_PS
      (the persistence donor profile copied nothing else), so no sun/hemisphere/sky/clock. Plane and World
      environment values are nearly equal (diff in `build/tests/created-world-look-development/diff.txt`).
      New `create_world_with_environment` + `persistence::ENVIRONMENT_SETS` (7 environment sets, donor order,
      no scripts/routines/damage/billboard mesh); `create_world_with_persistence` unchanged. Test
      `environment_world_copies_only_reviewed_environment_sets_in_donor_order`, 365 tests.
      `world_install --environment` (backup `document-edits/BD04F2F4-...`): user confirmed lit ground, lit hero,
      normal sky; frame `editorplay01-lit.png`; only the stock exit exception. Restored, INI back.
      Stock Plane frame not needed: the missing sets explain the difference on their own.
- [x] 2.3 Write the runtime/script/savegame policy: what OfflineAuthoring and PreserveExistingProject
      promise; decide with the user whether savegame migration is in scope.
      Done 2026-10-22: user decision - no savegame migration, impacts are reported only. Policy table and the
      in-game evidence in `notes/project-compatibility.md` ("Что обещает ядро"); requirement "No savegame
      migration; impacts are reported" in spec `editor-savegame-compatibility`.

## 3. Reference coverage

- [x] 3.1 Schemas for non-entity GUIDs (template/quest bCGuid, template proxies) and navigation refs
      still refused as "reference schema not reviewed".
  - [x] 3.1a Template proxies and bCGuid. Survey (`examples/guid_schema_survey.rs`,
        `build/tests/reference-schemas-development/survey.txt`): mounted projects+templates have 0 coverage gaps,
        so no valid plain bCGuid exists in the data (refusal kept, now only theoretical). Typed
        `eCTemplateEntityProxy` fields: gCCastInfo_PS CastAmmo/CastFail/CastItem, gCItem_PS.ItemInventory,
        gCLock_PS.Key, gCRecipe_PS ResultItem + CraftIngredients/ItemTemplate, gCWaterZone_PS.EmitterTemplate.
        Done 2026-10-22: property-set rebind accepts them when the target is a unique project template
        (native eCTemplateEntityProxy::GetEntity resolves templates only); no self-remap, donor-self refused,
        no project resolver refused; `Report.validated_template_references` -> save guard
        (`save_guard_with_templates`) rechecks them. Test `template_proxies_resolve_against_project_templates_and_guard_the_save`,
        362 tests. Not reachable on real data yet: only 5 visual classes have edit profiles
        (gameplay classes come with `editor-core-property-coverage`).
  - [x] 3.1b Navigation targets missing in vanilla data (survey 2026-10-22): gCNavigation_PS
        LastUseableNavigationZoneProxy 2141+443 (lrent+tple), Routines working/relaxing/sleeping ~1955 each + 419 each
        in tple, gCNegZone_PS/gCPrefPath_PS ZoneEntityProxy 103/64, gCWaterZone_PS.Emitter 21, gCNavPath_PS zones 4+4.
        Native RE: are they runtime-created/rebuilt (navigation zones, routine points) or stale? Decide how edits
        treat them (today: kept only if unchanged and already missing).
        Done 2026-10-22: `examples/nav_ref_survey.rs` - 9893 of 10058 missing targets sit in 7 navigation fields and
        are mostly one sentinel GUID per field shared by thousands of NPCs/templates (LastUseable x2580, each routine
        point ~x2360, NegZone x104, PrefPath x65); ~50 single stale targets + 21 per-zone emitters remain.
        Native: every LastUseable read null-checks GetEntity and SetLastUseableNavPosition 0x934f80 rewrites it while
        navigating (UpdateZoneIDs 0x935850 etc.); gCWaterZone_PS::CreateEmitter 0x945550 respawns Emitter from
        EmitterTemplate when it does not resolve; NegZone/PrefPath CreatePSObject copy the zone ID for comparison only;
        routine points not traced statically (vanilla NPCs run with the sentinel). Decision:
        `references::Index::runtime_tolerates_missing` - in these 7 Entity fields an already-missing target (same owner
        GUID, field, target, extra) also travels through transfers/new registrations; newly missing targets, new GUIDs
        and all other fields (incl. gCNavPath_PS) still refuse. Test
        `transfers_carry_already_missing_runtime_navigation_targets_but_not_other_fields`, 363 tests; notes
        `notes/project-references.md`; `build/tests/navigation-refs-development/survey.txt`.
- [x] 3.2 Decide on a PAK-only reference graph: `revert_override` of `Game_Start_NPC_01` is refused
      because the PAK copy brings a ref to a missing GUID that the override did not have.
      Done 2026-10-22: no PAK-only graph. `examples/override_diff.rs`: the override is our test residue of
      2026-10-14 (TODO 5.21d/f) - stock NPC `Beach_Seaman_Dead` {C8E7624E-...} removed (= the save `MissingSelf`
      of 1.3), `Nav_Path_Low` added; the extra missing GUID is the 3.1b `working_point` sentinel. Rule in
      `EditPlan` save check: a reference from a revealed packed copy in a `runtime_tolerates_missing` field may
      stay missing when its target was missing before and after the plan; other fields/new losses refuse.
      Dry-save of the full snapshot: revert passes for 17/21 overrides incl. Game_Start_NPC_01 (4 registered
      RisenMods files refuse as before), game files unchanged. Extended test
      `reverting_checks_the_revealed_copy_and_the_save_guard`, 363 tests.
      `build/tests/pak-only-refs-development/`, notes `project-registry.md`, `savegame-impacts.md`.
      Applying the revert in the game (restores vanilla Game_Start) is left to the user's decision.
- [x] 3.3 Widen donor/transfer profiles (layouts now refused) where native evidence exists.
      Done 2026-10-22: survey `examples/transfer_profile_survey.rs` - the copy walker refused 401 of 50406
      mounted entities (portal room 341, occluder 39, vegetation 15, sector persistence 5, SpeedTree BB 1,
      truncated particle 1). Native: rooms/occluders register with the global eCPortalAdmin in their PS
      ctor/dtor (not per layer) and rebuild geometry from the mesh on OnUpdatedWorldMatrix; portal cells hold
      GUID proxies only; vegetation Create builds its own grid. New `StrWalk::for_transfer` (used only by
      `transfer_subtree`) walks portal room/occluder/vegetation through their reference layouts; copies
      (import/spawn/check_movable) still refuse them. Persistence, SpeedTree BB (only on World's World_MCP)
      and the truncated particle stay refused: 6 entities. 395 in-memory corpus transfers keep resolved bytes,
      destinations round-trip. Test `transfers_carry_reviewed_level_classes_but_copies_still_refuse`,
      364 tests. Empty-layer donor metadata (`OriginImportName`, 2 world-create refusals) left as is: no
      native evidence collected for it. `build/tests/transfer-profiles-development/`.
