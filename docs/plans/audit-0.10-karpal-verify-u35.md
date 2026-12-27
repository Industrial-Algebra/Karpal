# Plan r2 — U35: deterministic validation and Kani allocation bounds (R6 #5)

Unit of `audit-0.10-karpal-verify-r6-fix-round.md`, after U34. Base: current `chore/audit-karpal-verify` with U34 merged. Worktree `/home/lucien/worktrees/Karpal/verify-u35`, branch `verify-u35`.

R2 adds separate rescan/copy counters, exact R6 fixtures, true process isolation, parameterized workloads and exact ordering/error witnesses.

## Oracle (binding)

R6’s exact probe exports **plain** constants `v0..v{n-1}` with body `true`, goal `law`, property `p`, conclusion `true`; afterward it adds a defined constant `wide` whose body is `And(app(v0), …)`. A wide conclusion does not exercise the adjacency bug. The n=2048 plain export is 66,618 bytes. Construction is excluded from measurement.

Measured regressions:

| n | Bound | Plain validation | Wide validation | Kani export |
|---:|---:|---:|---:|---:|
| 128 | 33,792 | 1,601 PASS | 18,664 PASS | 21,162 PASS |
| 512 | 164,864 | 6,394 PASS | 271,146 FAIL | 300,095 FAIL |
| 2048 | 787,456 | 25,575 PASS | 4,230,179 FAIL | 4,634,757 FAIL |

At n=2048 there are also 2,098,176 candidate inspections without per-check allocation and 4,196,352 shallow-copied adjacency entries requiring only 2,049 allocations. Allocation counts alone cannot detect those paths.

## Design (binding)

### 1. Borrowed/deterministic validation structures

- Traverse definition dependencies using borrowed adjacency lists; do not clone an entire adjacency list for each child.
- Maintain a deterministic ready set/frontier for definition ordering instead of rescanning all remaining candidates from zero for every emitted definition. Preserve topological order and cycle/missing-dependency errors exactly.
- Avoid repeated full-set copies in name/scope construction where a borrowed parent scope is sufficient. Preserve declaration/symbol validation and error precedence.

### 2. Borrowed Kani name scopes

- Build the reserved-name set once and pass it by reference. Local parameter/variable allocation must not clone the global reserved set for each definition, including zero-parameter constants.
- Preserve injective Rust 2024 identifier allocation, ordered definitions/assumptions, exact generated source and existing collision behavior. Output for ordinary obligations must be byte-identical.

### 3. Separate allocation and operation instrumentation

- **Allocation counter:** thread-local, measurement-enabled counting with consistent `alloc`/`alloc_zeroed`/`realloc` accounting, exercised in an isolated single-purpose child process. A mutex is not sufficient because unrelated harness threads can allocate. Parent and child retain logs; construction is excluded.
- **Operation counters:** instrument candidate inspections and adjacency entries copied/visited inside the library's unit tests (`cfg(test)` counters are not available to integration tests). Use thread-local/invocation-local instrumentation so parallel tests cannot contaminate results.
- Allocation ceiling for plain validation, wide validation and Kani export at each n: `allocations <= 32*n*ceil(log2(n+1)) + 1024`.
- Candidate-inspection ceiling: `candidate_inspections <= 32*n*ceil(log2(n+1)) + 1024`.
- Adjacency copied/visited ceiling: `adjacency_entries <= 8*n*ceil(log2(n+1)) + 1024`; a fully borrowed traversal should have zero copied entries, and every required edge is visited only as needed.

These are finite regression ceilings for the measured R6 shapes, not general complexity proofs or timing thresholds. Measure all sizes even on RED.

### 4. Exact output/error semantics

- `definitions_in_order()` ignores undeclared references, while `validate()` reports `UndeclaredSymbol`; pin both.
- Dynamic declaration-priority tie `[a→b, b, c]` emits `[b,a,c]`, not FIFO `[b,c,a]`.
- Cycle names are sorted and exclude blocked noncycle dependents.
- Retain a pre-change byte oracle for Kani source, including ordered assumptions and sanitized-name collisions, not merely repeatability or length. Ordinary output is byte-identical.

## Tests (write first)

Create `karpal-verify/tests/allocation_work.rs` with `#![cfg(feature = "std")]`, and library unit tests in `obligation.rs` for operation counters:

1. `validation_and_kani_work_is_bounded_by_n_log_n` — exact plain/wide shapes at all three n values in isolated single-purpose child processes, allocation formula, candidate-inspection and adjacency-entry bounds, deterministic source result and n=2048 plain export length 66,618.
2. `parameterized_definition_work_is_bounded` — scaled parameterized definitions and a mutant retaining `reserved.clone()` only for nonempty parameter lists must exceed/fail the work oracle; zero-parameter constants cannot hide this shortcut.
3. `definition_order_and_error_semantics_are_unchanged` — undeclared references ignored by `definitions_in_order` but rejected by `validate` as `UndeclaredSymbol`; dynamic `[a→b,b,c]` priority emits `[b,a,c]`; sorted cycle names exclude blocked noncycle dependents; missing/self/multi-node cycle errors match.
4. `kani_reserved_scope_is_shared_and_output_stable` — zero-parameter and parameterized definitions, keywords/prelude/collision allocation, ordered assumptions and pre-change byte oracle are unchanged.

Record RED→GREEN against original quadratic behavior, including all three sizes on RED. No wall-clock threshold and no external prover.

## File list

- `karpal-verify/src/obligation.rs` — borrowed adjacency/ready-set ordering and operation instrumentation.
- `karpal-verify/src/kani.rs` — borrowed reserved-name scope.
- `karpal-verify/tests/allocation_work.rs` — isolated counted-work tests.
- Existing validation/Kani tests only as needed for exact output/error controls.

Out of scope: U32/U33/U34 behavior, U36 API/CHANGELOG.

## Mutants (matched controls green)

- `cycle_adjacency_deep_string_clone` — the original deep `Vec<String>` clone fails both the adjacency-entry and allocation counters.
- `cycle_adjacency_shallow_reference_clone` — a shallow `Vec<&str>` clone independently fails the adjacency-entry counter even though it allocates only about n+1 times; no allocation-count failure is required for this representation.
- `definition_ready_set_rescanned` — candidate-inspection counter exceeds the bound without relying on allocation count.
- `kani_reserved_set_cloned_per_definition` — including zero-parameter constants, counted-work regression fails.
- `kani_reserved_set_cloned_only_for_nonempty_parameters` — scaled parameterized workload rejects the shortcut.
- `kani_output_changed` — pre-change source or assumption/definition order differs.

Compile failures and anchor misses are separate; any survivor needs an in-domain witness or equivalence argument. Do not use a wall-clock threshold.

## Completion gates

Use fresh `target/gates/u35-<attempt>` logs and producer-owned exits:

1. `cargo test -p karpal-verify`.
2. Runner suites `snapshots`, `deadlines`, `runner_policy` three times.
3. `cargo test -p karpal-verify --features amari`.
4. `cargo test -p karpal-verify --no-default-features --features alloc --lib`.
5. `cargo test -p karpal-verify --doc`.
6. `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`.
7. `cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings`.
8. `cargo fmt --all --check`.
9. `cargo test --workspace`.
10. `cargo clippy -p karpal-schubert-types --lib -- -D warnings`.
11. `cargo build --no-default-features -p karpal-verify`.
12. `cargo test -p karpal-verify --test allocation_work`.

Implementer runs NO git commands and leaves dirty. Orchestrator owns independent reviews, mutations, integrated merge gates and final commit/merge/push.

## Report

Per-path counted allocations and operation counters at each n, formula results, process isolation evidence, output/error stability, mutation classifications, all exits/totals, files touched and ambiguities. No external provers and no timing claims.
