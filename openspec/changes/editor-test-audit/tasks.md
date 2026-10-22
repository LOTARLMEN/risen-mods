# Tasks

## 1. Map

- [ ] 1.1 Table "test → what it proves" (guard, round trip, native evidence, fixture) for all Rust tests,
      examples and `tools/test-*.ps1`; mark duplicates and stage-only scripts.
- [ ] 1.2 Agree the reduction list with the user.

## 2. Reduce

- [ ] 2.1 Merge duplicates into table/parameterized tests. Check: same guards still fail on injected faults.
- [ ] 2.2 Remove agreed stage-only examples/scripts; update notes that reference them.
- [ ] 2.3 Fix `cargo clippy --tests` (FRAC_PI_4 error in `tests/curved_ground.rs`).
