# Spec Delta

## Purpose

Rotate and scale placed entities while keeping children, bounds and embedded physics/navigation poses
consistent and within what the native engine supports.

## ADDED Requirements

### Requirement: Rotation keeps the hierarchy consistent
Rotating an entity SHALL update its children, bounds and embedded rigid/navigation poses in the same
document transaction.

#### Scenario: Rotate a parent
- **WHEN** a parent entity is rotated 90 degrees around world Y
- **THEN** its children keep their local transforms and their world poses follow the parent

### Requirement: Unsupported scale is refused
Scaling SHALL be refused when the entity has a collider the native physics cannot scale that way,
and the document SHALL stay unchanged.

#### Scenario: Non-unit scale on a triangle collider
- **WHEN** a non-unit scale is applied to an entity with a triangle mesh collider
- **THEN** the operation is refused
