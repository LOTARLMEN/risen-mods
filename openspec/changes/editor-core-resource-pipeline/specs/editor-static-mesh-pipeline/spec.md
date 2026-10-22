# Spec Delta

## Purpose

Read, write, cook, import and install static meshes and their collision without losing any data of
the original resources.

## ADDED Requirements

### Requirement: Lossless round trip
Reading and writing an unmodified XMSH SHALL produce byte-identical output for every corpus mesh.

#### Scenario: Corpus mesh
- **WHEN** any stock XMSH is parsed and written back without edits
- **THEN** the bytes equal the original

### Requirement: Caches match resources
An install SHALL leave `compiled_meshes.bin` and `compiled_collision_meshes.bin` consistent with the
installed resources, or SHALL write nothing.

#### Scenario: Cooking fails
- **WHEN** cooking a collision mesh fails during install
- **THEN** no resource or cache file in the game folder is changed
