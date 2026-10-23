# Spec Delta

## Purpose

Add, remove and replace property sets on layer and template entities with native class IDs,
reviewed layouts and dependency checks, leaving unrelated bytes unchanged.

## ADDED Requirements

### Requirement: Only reviewed set classes are editable
Set operations SHALL accept only classes whose layout and peers are reviewed; any other class SHALL be
refused and the document SHALL stay unchanged.

#### Scenario: Unreviewed physics peer
- **WHEN** a replace touches an entity whose sets include an unreviewed physics peer
- **THEN** the operation is refused and names that class

### Requirement: Unconfirmed enums have no default domain
An enum type without a confirmed definition SHALL preserve existing values byte-for-byte,
SHALL NOT offer named variants or accept a changed numeric value through a default domain,
and SHALL NOT inherit another enum's domain from a renamed or deprecated native field.

#### Scenario: Legacy NPC enum
- **WHEN** a test document declares `gEPlayerCrime` while the current NPC accessor declares `gECrime`
- **THEN** reading and unchanged writing preserve the old type and payload, and a numeric change
  without an explicitly supplied verified domain is refused

#### Scenario: Unknown eEPhysicRangeType number
- **WHEN** a caller sets an `eEPhysicRangeType` value that is not a confirmed variant
- **THEN** the value is refused

### Requirement: Bounds stay valid
A set operation SHALL keep the entity and ancestor bounds consistent and SHALL refuse to remove the
last bounds source unless a reviewed rule covers it.

#### Scenario: Removing the only mesh set
- **WHEN** a remove targets the only set that provides an entity's bounds
- **THEN** the operation is refused
