# Tasks

## 1. Map

- [ ] 1.1 Table "test → what it proves" (guard, round trip, native evidence, fixture) for all Rust tests,
      examples and `tools/test-*.ps1`; mark duplicates and stage-only scripts.
- [ ] 1.2 Agree the reduction list with the user.

## 2. Reduce

- [ ] 2.1 Merge duplicates into table/parameterized tests. Check: same guards still fail on injected faults.
- [ ] 2.2 Remove agreed stage-only examples/scripts; update notes that reference them.
- [ ] 2.3 Fix `cargo clippy --tests` (FRAC_PI_4 error in `tests/curved_ground.rs`).
- [x] 2.4 Shared parallel census runner for `examples/gameplay_{base,lock,inventory}_check.rs`
      (user request 2026-10-24: keep the PC usable). Done 2026-10-24: `examples/census/mod.rs`
      (shared Check/Document/donor pick, documents on worker threads with own GameVfs, merge in
      document order, threads = cores - 4 or RISEN_CENSUS_THREADS, below-normal priority set by
      the process). Result-dependent additions stay sequential. Check: Lock and Inventory JSON
      byte-identical to sequential runs (32 s vs ~60 s, 170 s vs 521 s); base 1594 s vs ~37 min,
      identical operations. `gameplay_sets_check` (fast, other shape) unchanged.
- [ ] 2.5 Parallel addition pass: try candidates in parallel batches, count successes strictly in
      document order (identical JSON). The base census spends most of its remaining time there
      (160 successes after ~11000 refused candidates).
