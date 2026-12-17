# Spec Delta

## Purpose

Edit and create templates (TPLE) with validation and install them together with their localization
through the shared document transaction.

## ADDED Requirements

### Requirement: Existing template edits are checked and atomic
An ordinary mounted template SHALL support changes to its registered name, existing typed properties
and reviewed property sets in one document transaction. Preserve the file-root record, both GUIDs,
the hierarchy, modification dates and old string slots. Retain the mounted path. Recheck the source
and its dependencies before writing. A request that makes no change SHALL leave the files untouched.

#### Scenario: Rename and change a typed property together
- **WHEN** a caller supplies a unique supported name and a valid typed replacement on a reviewed property set
- **THEN** the same template contains both changes and one backup restores its previous bytes

#### Scenario: Rename would capture an existing reference
- **WHEN** the proposed name is already in use or the rename changes an authored name reference
- **THEN** the transaction is refused before writing files or creating a backup

### Requirement: Template creation from a donor
Creating a template from a donor SHALL produce a new GUID and name, keep the donor's unknown bytes,
and install template and localization rows in one transaction with one backup.

#### Scenario: Install fails halfway
- **WHEN** writing the localization fails after the template was staged
- **THEN** neither file is changed in the game folder

### Requirement: Multi-template operations are explicit
Copy/spawn of a multi-template SHALL either pass the same checks as a single template or be refused
with a message that names the limitation.

#### Scenario: Unsupported multi-template
- **WHEN** a caller spawns a multi-template that is not supported
- **THEN** the operation is refused and nothing is written
