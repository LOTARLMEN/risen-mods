# Spec Delta

## Purpose

Give agents and the user command-line access to every checked core operation, with dry runs and
machine-readable results, without duplicating format logic in the CLI.

## ADDED Requirements

### Requirement: Changing commands report results as JSON
Every changing command SHALL accept `--json` and SHALL print created/changed GUIDs, old/new values,
written files and the backup id.

#### Scenario: Move with JSON
- **WHEN** `risen move <guid> ... --json` succeeds
- **THEN** the output is one JSON object with the entity GUID, old and new position, files and backup id

### Requirement: Commands use the checked core API
A CLI command SHALL perform edits only through `risen-formats` checked operations and SHALL show the
core's refusal unchanged.

#### Scenario: Delete with incoming references
- **WHEN** `risen delete` targets an entity with unresolved incoming references
- **THEN** the command fails with the core refusal and writes nothing
