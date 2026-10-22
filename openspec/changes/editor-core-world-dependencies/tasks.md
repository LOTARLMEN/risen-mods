# Tasks

## 1. Savegame payloads vs. edit plan

- [ ] 1.1 Link saved property sets and saved SectorPersistence entries to `EditPlan` before/after
      (which saved values an edit makes stale or orphaned). Check: tests + 7 local saves, source SHA256 unchanged.
- [ ] 1.2 Decode remaining saved class data/values that hold GUID/name refs; others stay opaque.
      Check: independent Python decode matches byte-for-byte.
- [ ] 1.3 Runtime resolution of saved parent/creator and saved-only/removed targets (load order,
      native resolution path from RE). Check: native evidence in notes + impact tests.

## 2. Runtime and scripts

- [ ] 2.1 In-game: a world from `create_world_with_persistence` starts (fresh game) without errors.
      Check: user-confirmed run, log markers.
- [ ] 2.2 Script names collected at runtime and raw infos/quests in `script_names` (now literals only).
- [ ] 2.3 Write the runtime/script/savegame policy: what OfflineAuthoring and PreserveExistingProject
      promise; decide with the user whether savegame migration is in scope.

## 3. Reference coverage

- [ ] 3.1 Schemas for non-entity GUIDs (template/quest bCGuid, template proxies) and navigation refs
      still refused as "reference schema not reviewed".
- [ ] 3.2 Decide on a PAK-only reference graph: `revert_override` of `Game_Start_NPC_01` is refused
      because the PAK copy brings a ref to a missing GUID that the override did not have.
- [ ] 3.3 Widen donor/transfer profiles (layouts now refused) where native evidence exists.
