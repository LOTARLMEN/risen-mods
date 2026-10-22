# editor-savegame-compatibility Specification

## Purpose
Judge an edit plan against existing savegames without writing them: which saved blocks, sets and
entity references the edit makes stale, orphaned or ambiguous.

## Requirements

### Requirement: Saved state is compared with the edit plan
The savegame impact report SHALL relate decoded saved property sets and saved SectorPersistence
entries to the plan's before/after layers and registrations, and SHALL mark every saved value it
cannot relate as uncertain instead of omitting it.

#### Scenario: Edit removes an entity that a save still holds
- **WHEN** a plan deletes an entity whose GUID has a saved record with property sets
- **THEN** the report lists that record and its sets as orphaned by the plan

#### Scenario: Undecoded class data
- **WHEN** a saved set contains class data without a reviewed profile
- **THEN** the report keeps it opaque and lists it as uncertain

### Requirement: Savegames are read-only
The core SHALL NOT modify savegame files; source files keep their SHA256 after any report.

#### Scenario: Impact run on real saves
- **WHEN** the impact report runs over local savegames
- **THEN** every savegame file has the same SHA256 as before the run

### Requirement: No savegame migration; impacts are reported
Savegame migration SHALL be out of scope (user decision 2026-10-22). Neither compatibility policy
SHALL claim that existing saves stay loadable after a change to existing project documents; the
report SHALL state `savegame_migration_performed = false` and list the saved state the plan makes
stale, orphaned or uncertain, so the user decides before applying.

#### Scenario: Strict policy and an existing document change
- **WHEN** a plan changes an existing registry or template document under PreserveExistingProject
- **THEN** saving is refused and the message says that no save migration is available

#### Scenario: Offline authoring with saved state affected
- **WHEN** a plan under OfflineAuthoring orphans saved records of a given save
- **THEN** the plan may be applied, the report lists those records, and the save file is unchanged
