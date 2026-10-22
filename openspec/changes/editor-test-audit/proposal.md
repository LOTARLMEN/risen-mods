# Proposal

## Why

Editor core item 1.6 (user request 2026-10-21): there may be too many tests and many duplicate each
other. Now ~325+ Rust tests in 35 files (~12k lines), 31 example checks in `risen-formats/examples`
and 17 `tools/test-*.ps1`. Slow and duplicated checks make every core change more expensive.

## What Changes

- Map "test → what it proves" for Rust tests, examples and `tools/test-*.ps1`.
- Agree the reduction with the user, then merge duplicates into table/parameterized tests and remove
  one-off stage example scripts.
- Keep coverage of guards, round trips and native evidence.

Pure test/tooling change: no requirement changes (`skip_specs: true`).

## Capabilities

### New Capabilities

### Modified Capabilities

## Impact

`rust/risen-formats/tests`, `rust/risen-formats/examples`, `tools/test-*.ps1`.
