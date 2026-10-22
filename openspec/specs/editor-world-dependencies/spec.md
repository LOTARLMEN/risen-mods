# editor-world-dependencies Specification

## Purpose
Track the dependencies of world edits that live outside LRENT/TPLE entity refs: scripts, non-entity
GUIDs, navigation refs and runtime startup of newly created worlds.

## Requirements

### Requirement: Unreviewed reference schemas are refused
An operation SHALL refuse to rewrite or drop a GUID/name reference whose schema has not been
reviewed against native code, and the refusal SHALL name the owner, field and schema.

#### Scenario: Template GUID without a schema
- **WHEN** an edit touches a valid bCGuid that points to a template or quest
- **THEN** the operation is refused with "reference schema not reviewed" and the documents stay unchanged

#### Scenario: Reviewed template proxy
- **WHEN** a project-resolved property-set edit carries an eCTemplateEntityProxy to a unique project template
- **THEN** the edit is accepted without remapping the GUID, and saving refuses if that template is removed or duplicated meanwhile

### Requirement: Script name dependencies are reported
The compatibility report SHALL list project names referenced by scripts (literals and string tables)
that an edit removes, makes ambiguous or captures; strict policy SHALL refuse such edits.

#### Scenario: Removing a world that scripts name
- **WHEN** a plan unregisters a world whose name appears in script data
- **THEN** OfflineAuthoring reports the 1→0 change and PreserveExistingProject refuses the save

### Requirement: New worlds start in the game
A world created by `create_world_with_persistence` SHALL be marked as runtime-verified only after a
user-confirmed in-game start.

#### Scenario: Unverified world
- **WHEN** a world has passed only automated checks
- **THEN** documentation and reports call it "not verified in game"
