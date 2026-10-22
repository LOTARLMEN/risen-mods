# Spec Delta

## Purpose

How the hero interacts with physical objects that our mods spawn, enable or release, and what of it
survives save/load and a new game.

## ADDED Requirements

### Requirement: Hero is supported by a falling object
When the hero stands or walks on a physical object that starts falling, the hero SHALL keep native
support and land with it, without hanging in the air, clipping through or being thrown off.

#### Scenario: Walking on a falling plank
- **WHEN** the hero walks along an elongated object and it starts to fall
- **THEN** the hero stays supported, moves relative to it and lands without clipping

### Requirement: Results are user-confirmed
A physics interaction SHALL be recorded as working only after the user confirms it in game.

#### Scenario: Automated check only
- **WHEN** a scene passed automated checks but the user has not played it
- **THEN** the result is recorded as "prepared, not confirmed"
