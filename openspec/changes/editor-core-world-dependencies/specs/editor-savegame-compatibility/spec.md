# Spec Delta

## Purpose

Judge an edit plan against existing savegames without writing them: which saved blocks, sets and
entity references the edit makes stale, orphaned or ambiguous.

## ADDED Requirements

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
