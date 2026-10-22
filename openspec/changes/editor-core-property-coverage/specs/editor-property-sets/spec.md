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
An enum type without a confirmed definition SHALL keep raw values and SHALL NOT offer named
variants or accept new values outside the corpus.

#### Scenario: Unknown eEPhysicRangeType number
- **WHEN** a caller sets an `eEPhysicRangeType` value that is not a confirmed variant
- **THEN** the value is refused

### Requirement: Bounds stay valid
A set operation SHALL keep the entity and ancestor bounds consistent and SHALL refuse to remove the
last bounds source unless a reviewed rule covers it.

#### Scenario: Removing the only mesh set
- **WHEN** a remove targets the only set that provides an entity's bounds
- **THEN** the operation is refused
