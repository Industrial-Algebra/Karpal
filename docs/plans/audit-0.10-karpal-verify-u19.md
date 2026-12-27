# Plan — karpal-verify unit U19: stack-safe terms and an honest node budget (crate 10, R4 fixes for P1 #10; P2 #26)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 10 and 26 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and their CHANGELOG lines. Base: `de5465c` (code identical to `98abe9b`). Runs in parallel with U18 (`lean.rs`, `kani.rs`, `export.rs`), U20 (`trust.rs`, `gpu.rs`, tests) and U23 (`CHANGELOG.md` — this unit hands its CHANGELOG lines to the orchestrator, see §5) on disjoint files.

## Oracle (binding)

The reviewer's probe, replayed against **your** HEAD: from a scratch `git worktree add --detach /tmp/u19-scratch <your HEAD>` run `bash /tmp/verify-r4-astra-evidence/probe.sh` (it prints its `results.XXXXXX` directory first; `ulimit -c 0` is set inside). Labels below are in `probe.log` there. Baseline at `98abe9b` (`/tmp/verify-r4-astra-evidence/results.Ul2aK3/`):

- `deep 134` — `dry_run_report` on a 4,096-deep obligation aborts on a 2 MiB thread (`deep.log`).
- `65536 leaves in 32768 equalities: Err(TermBudgetExceeded { nodes: 98304 })` — the budget is documented as a leaf budget but counts more than leaves.
- `empty_ands Ok(()) digest=Ok("13fc772c…")` — 65,537 empty conjunctions, zero leaves, no budget hit.
- `over Err(TermBudgetExceeded { nodes: 65537 })`, `full` accepted (flat boundary).

After this unit: `deep` exits 0 and prints a report with `unrun_count=1` (or the equivalent the probe prints for a one-row dry run); `empty_ands` is `Err(TermBudgetExceeded { nodes: 65537 })`; the 32,768-equality line is still rejected, now by the stated rule (every node counts: 98,304 nodes); `full`/`over` unchanged at the flat boundary.

## Operator directives (binding)

- **Depth is not a fault.** A term within the node budget validates, digests, clones, drops, prints and reports on any thread stack the caller provides; nothing in the library recurses on term structure.
- **The budget counts what it says.** Every term node counts — leaves, applications, connectives (empty ones included), quantifiers, arithmetic — and the error names the count at rejection.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at `98abe9b`; verify each line before relying on it)

- `karpal-verify/src/obligation.rs`: `Term` derives `Clone`, `Debug`, `PartialEq`, `Eq`, `Hash` (recursive); `Drop` is the derived recursive drop. `Obligation` derives `Clone` and is cloned per report row in `src/report.rs:662–665` (`ObligationReport { obligation: obligation.clone(), … }`), which is where the 2 MiB thread aborts (R4 #10). `validate`, `canonical` and `digest` traverse iteratively (U1b) with `TERM_NODE_BUDGET = 65_536`; the counter at `:666–669`/`:1550–1579` counts leaves and application nodes but not connective nodes, and an empty `And([])`/`Or([])` contributes nothing (R4 #26).
- `PartialEq`/`Eq`/`Hash`/`Ord` derived impls are recursive too: `obligations()[i] == obligations()[j]` or hashing a deep term overflows the same way. Treat them in this unit.

## Design (binding)

### 1. Iterative `Clone`, `Drop`, `Debug`, `PartialEq`, `Eq`, `Hash` for `Term` (`obligation.rs`)

Manual implementations with an explicit stack (no recursion on `Term` anywhere in `src/`): `clone` rebuilds children bottom-up from a worklist; `drop` moves children onto a worklist and drains it; `Debug` writes with an explicit frame stack (output **identical** to the derived formatting, so `format!("{term:?}")` is unchanged — pin that with a test on a nested term); `eq` compares with an explicit pair stack; `hash` feeds a pre-order walk into the hasher in an order independent of the stack layout (state the order in a comment; it need not match the derived order, but it must be deterministic and consistent with `eq`). If `Ord`/`PartialOrd` exist on `Term`, same treatment. Everything else that descends into a `Term` in `src/` (exporters' renderers are single-pass since U12 — verify; `format_term`-style helpers in `src/`) must be iterative; list every descent you found and its status in the report.

### 2. The node budget counts every node (`obligation.rs`)

`TERM_NODE_BUDGET = 65_536` is the maximum number of **term nodes** in one obligation (across declarations' bodies, assumptions and the conclusion, as today's traversal defines the scope — state which). Every constructor of `Term` counts one node, including `And(vec![])`, `Or(vec![])`, and every other node. The error is `ObligationError::TermBudgetExceeded { nodes }` with the count observed at rejection. The docs of `validate`, `canonical`, `digest` and the constant say "every term node".

### 3. Report construction is safe at any valid depth (`report.rs` — only if needed)

With §1 in place `ObligationReport`'s clone is safe; if any other recursive path remains in `src/report.rs` or `src/artifact.rs` (e.g. a `format!("{obligation:?}")` on the error path), make it iterative or remove it. `dry_run_report` on a 60,000-deep obligation on a 2 MiB thread returns `Ok`.

### 4. Tests (by name; through the public API)

In `karpal-verify/tests/term_depth.rs` (new):
1. `a_deep_term_clones_drops_and_compares_on_a_small_stack` — 60,000 nested additions built iteratively; on a 2 MiB thread: `validate()` is `Ok`, `digest()` is `Ok`, `clone()`, `==`, hashing, and dropping both copies all complete.
2. `a_deep_obligation_reaches_a_dry_run_report` — same depth; `dry_run_report` on a 2 MiB thread is `Ok` with `unrun_count() == 1`.
3. `every_term_node_counts_toward_the_budget` — a nested term with exactly 65,536 total nodes validates and digests; one more node → `Err(TermBudgetExceeded { nodes: 65537 })`; the flat boundary test (`full`/`over` shape) still holds.
4. `empty_connectives_count_toward_the_budget` — 65,536 nested `And([..])` wrappers around `Bool(true)` validate; 65,537 → `Err(TermBudgetExceeded { nodes: 65537 })`; a bare `And(vec![])` is one node.
5. `debug_formatting_of_terms_is_unchanged` — `format!("{t:?}")` for a nested term with every `Term` variant equals the literal the derived impl produced at `98abe9b` (write the literal from `git show 98abe9b:karpal-verify/src/obligation.rs`'s derive; the probe `hash.log`/`canonical` outputs may be used to cross-check).
6. `deep_debug_formatting_is_stack_safe` — `format!("{t:?}")` of the 60,000-deep term on a 2 MiB thread completes.

### 5. CHANGELOG

Write your lines under `[Unreleased]` → `### Changed (0.10 audit)` as `karpal-verify — …` bullets: the node budget counts every term node (breaking for callers relying on empty connectives being free); `Term`'s `Clone`/`Drop`/`Debug`/`PartialEq`/`Eq`/`Hash` are iterative (depth-safe). **U23 is editing the same section in parallel** — to avoid a conflict, keep your lines in ONE contiguous block placed immediately after the last existing `karpal-verify —` bullet of that section, and tell the orchestrator in your report.

## File list

In scope: `karpal-verify/src/obligation.rs`, `karpal-verify/src/report.rs` and `karpal-verify/src/artifact.rs` (only a remaining recursive descent over a `Term`), `karpal-verify/tests/term_depth.rs` (new), `CHANGELOG.md` (your block only).

Out of scope: everything else. If a file outside the list breaks, do not edit it — report the file, line and error verbatim.

## Mutants (each must die by test; a compile failure is not a kill)

`clone_recursive` (the manual `Clone` delegates to a recursive helper), `drop_recursive` (children dropped directly), `debug_recursive`, `eq_recursive`, `budget_skips_connectives` (connective nodes uncounted), `budget_skips_empty_connectives` (empty `And`/`Or` uncounted), `budget_off_by_one` (`>` → `>=`).

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u19-<N>`, advanced on every retry)

bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u19-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'

The commit is made only after all eight echoed exit lines read `0`.

## Report

Name, per finding (10, 26), the tests that pin it and the oracle line that flipped (paste the `probe.log` lines before/after); list every recursive descent over `Term` you found in `src/` and its status; state the mutation result as test-kills vs compile-kills vs survivors with the killing test for each; the eight exit lines with the workspace count; the final SHA and the `ls-remote` confirmation; your CHANGELOG block's line range; any file outside the File list that broke (verbatim).
