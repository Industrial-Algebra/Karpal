# Plan — U36: final R6 evidence/API reconciliation (R6 #7)

Unit of `audit-0.10-karpal-verify-r6-fix-round.md`, after U35. Base: `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`. Worktree `/home/lucien/worktrees/Karpal/verify-u36`, branch `verify-u36`.

This is a documentation/evidence-only unit. U32–U35 production behavior is fixed; do not change it. R7 is blocked until this unit, its independent reviews and the final integrated matrix are complete.

## Binding oracles

1. `parse_smt_status("sat\nunsat")` is `Some(Unsat)` at `2453b82d0eac9125e8d84b4a8eeaed97ad152477` and `Some(Sat)` at the final code HEAD.
2. `parse_smt_status("unsupported")` is `None` at base and `Some(Unknown)` at final HEAD. The signature is unchanged but the behavior is not; the existing historical U23/U31 rows P245/P251 must not say `not-a-change`.
3. The U31 plan's owned-move sentence incorrectly says E0509 occurs "at base"; it must say final/current HEAD. Base `2453b82` compiles the owned move, final HEAD rejects it, and the borrowed control runs.
4. Alloc-only Clippy, including the former `obligation_digest` warning at `trust.rs`, is green. U33's cfg-only fix must not be rewritten.
5. Every U32–U35 public API, behavior/migration and mutation record is accounted for. Historical U17–U21 abort/compile classifications and the U31 byte oracle remain unchanged.

## Required evidence

### 1. Correct the historical map without breaking its oracle

In `docs/plans/audit-0.10-karpal-verify-u23-map.md`, change only the P245/P251 classification/explanation needed for R6 #7. Record the two exact base/final input/output pairs. Preserve its historical base/head, all occurrence-keyed rows, counts and the U31 retained `api-records.json` byte oracle.

Fix the one-word base/HEAD typo in `docs/plans/audit-0.10-karpal-verify-u31.md`.

### 2. Add a final incremental API/evidence map

Create `docs/plans/audit-0.10-karpal-verify-u36-api-map.md` covering `4312216c1cf855edad54e21ec7da8353e7b9418e..1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` and linking the historical U31 map plus R6 #7 correction.

Use a fresh-clone extractor under `docs/plans/u36-mutations/` to enumerate every exact `^[+-]\s*pub ` line in `karpal-verify/src` and `karpal-verify/tests`, occurrence-keyed by file/side. Report raw, production and fixture counts and every row. Separately inventory multiline public signatures, enum variants/payloads, trait impls and root re-exports; zero production rows must be demonstrated, not assumed. Include behavior-only changes that do not add a `pub` line:

- U32 inert SMT metadata and direction-safe Kani strings/comments.
- U33 streaming JSON transcript policy and direct-certificate identity/precedence.
- U34 canonical attribution, original-evidence anchoring, dry/transcript separation and precedence.
- U35 borrowed deterministic validation/Kani scopes, exact output/error preservation and counted-work bounds.

Document migrations: none for internal/private helpers; existing public signatures remain unless the extractor proves otherwise. `parse_smt_status` is the explicit behavior-only migration: callers requiring base's last-status-wins behavior or rejection of `unsupported` must adjust to current `parse_smt_output` semantics rather than relying on the old incidental behavior.

### 3. Consolidate mutation evidence

Create `docs/plans/audit-0.10-karpal-verify-u36-mutation-ledger.md` with these exact unit ledgers and classifications:

- U32 `/tmp/verify-u32-mutations-v2/results.json`: **9 kills / 0 compile failures / 0 survivors**.
- U33 `/tmp/verify-u33-mutations-v1/results.json`: **11 kills / 0 compile failures / 0 survivors**.
- U34 `/tmp/verify-u34-mutations-v1/results.json`: **13 kills / 0 compile failures / 0 survivors**.
- U35 `/tmp/verify-u35-mutations-v1/results.json`: **30 named kills / 0 compile failures / 0 survivors**.

Total: **63 named kills / 0 compile failures / 0 survivors**. Preserve the U35 distinction between operation-only shallow-copy/rescan kills and allocation kills; do not claim allocation failures where none are required. Historical U17–U21 remain U31's corrected evidence, not re-counted as R6 kills.

### 4. CHANGELOG

Update the Unreleased `karpal-verify` material with concise U32–U35 behavior/migration entries and an explicit `parse_smt_status` behavior entry containing both exact input/output mappings. Do not claim a new public parser signature or external-prover execution.

## Files allowed

- `CHANGELOG.md`
- `docs/plans/audit-0.10-karpal-verify-u23-map.md` (P245/P251 only)
- `docs/plans/audit-0.10-karpal-verify-u31.md` (base/HEAD typo only)
- new `docs/plans/audit-0.10-karpal-verify-u36-api-map.md`
- new `docs/plans/audit-0.10-karpal-verify-u36-mutation-ledger.md`
- new `docs/plans/u36-mutations/` extraction and behavior/evidence probes

No production source or test behavior changes.

## Tests and mutations

This unit has no production mutant. Negative evidence probes must fail on wrong classifications, wrong base/final mappings, missing U32–U35 records, altered historical U31 byte oracle and any unexpected production API row. Compile failures and probe errors are not named kills.

Run the historical U31 checker and byte-identical extractor to prove preservation. Run the new incremental extractor and behavior oracle in fresh clones. Confirm alloc-only Clippy and all final integrated gates.

## Completion gates

Fresh `target/gates/u36-<attempt>` producer-owned logs:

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
12. Historical/new evidence and negative probes, including exact parse-status base/final behavior and alloc-only Clippy.

Implementer runs NO git commands in the governing worktree and leaves it dirty; fresh-clone scripts may perform their own isolated git reads. Orchestrator owns independent reviews, integrated merge gates, commit/merge/push, R6 fix-round record and R7 contract/dispatch.
