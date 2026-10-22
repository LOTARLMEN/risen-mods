# Spec Delta

## Purpose

Visual viewer and editor of Risen worlds that uses the same core operations as the CLI, so the GUI
cannot write data the CLI would refuse.

## ADDED Requirements

### Requirement: GUI edits go through the core
Every change made in the GUI SHALL be saved through the same checked `risen-formats` operations and
transaction as the CLI.

#### Scenario: Refused edit in the GUI
- **WHEN** the user makes an edit that the core refuses
- **THEN** the GUI shows the refusal and the files stay unchanged
