# Spec Delta

## Purpose

Rotate and scale placed entities while keeping children, bounds and embedded physics/navigation poses
consistent and within what the native engine supports.

## ADDED Requirements

### Requirement: Rotation keeps the hierarchy consistent
Rotating an entity SHALL update its children, bounds and embedded rigid/navigation poses in the same
document transaction.
Relative angles SHALL use degrees around the selected entity's origin. The operation SHALL support
world axes and the entity's axes. Apply roll about +Z, then pitch about +X, then yaw about +Y.
Preserve the selected position, descendant local matrices and unexplained stored layer extents.

#### Scenario: Rotate a parent
- **WHEN** a parent entity is rotated 90 degrees around world Y
- **THEN** its children keep their local transforms and their world poses follow the parent

#### Scenario: Rotate about the axes of a tilted entity
- **WHEN** a caller uses local axes on an entity with a finite, non-sheared basis and positive scales
- **THEN** the rotation uses that entity's orientation and preserves its world axis lengths

### Requirement: Scaling keeps the hierarchy consistent
Scale factors SHALL be finite, positive and relative to the selected entity's X, Y and Z basis rows.
Scaling SHALL preserve its world position, descendant local matrices and unexplained stored layer
extents. Refresh affected bounds and embedded rigid/navigation poses in the same edit.

#### Scenario: Positive uniform scale on a primitive collider
- **WHEN** a positive uniform scale is applied to an entity with a supported primitive collider
- **THEN** the entity keeps its origin and serialized collider payload, and its world bounds follow the new scale

### Requirement: Unsupported scale is refused
Check the resulting world basis of each affected collider, including disabled shapes.
A collider basis SHALL have positive uniform scale without shear. The triangle collider scale
SHALL be within 0.0001 of one. Unsupported collider data or basis SHALL cause refusal and leave
the document unchanged.

#### Scenario: Non-unit scale on a triangle collider
- **WHEN** scaling a parent gives a descendant triangle collider a world scale outside the unit tolerance
- **THEN** the operation is refused and the layer bytes are unchanged

#### Scenario: Replace the matrix of a triangle collider
- **WHEN** a caller supplies a world matrix that doubles the scale of a triangle collider
- **THEN** the operation is refused with the same byte preservation as relative scaling

### Requirement: Transforms protect compiled navigation geometry
A transform that makes compiled navigation geometry stale SHALL require a consistent layer and
cache transaction or refuse the save before creating a backup. This includes affected descendants.

#### Scenario: A negative zone moves without a cache update
- **WHEN** a direct or parent transform moves a cached polygon and only the layer would be saved
- **THEN** the save is refused and both files remain unchanged

### Requirement: Scaling accounts for owner-dependent collider bounds
Scaling a nonvisual collider SHALL preserve bounds consistent with the verified engine behavior
or refuse the operation if the result cannot be established.

#### Scenario: A collider contributes a scale-dependent local box
- **WHEN** the owner scale changes the verified local contribution
- **THEN** the resulting bounds account for that contribution or the layer remains unchanged on refusal

### Requirement: Unknown rigid-body layouts remain intact
Transforms that require a pose update in an unsupported rigid-body layout SHALL refuse the entire edit.

#### Scenario: A descendant has an unknown motion layout
- **WHEN** a parent rotation would rewrite a descendant's unsupported motion data
- **THEN** the rotation is refused and all original layer bytes are preserved
