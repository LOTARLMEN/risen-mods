# Spec Delta

## Purpose

Edit and create templates (TPLE) with validation and install them together with their localization
through the shared document transaction.

## ADDED Requirements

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
