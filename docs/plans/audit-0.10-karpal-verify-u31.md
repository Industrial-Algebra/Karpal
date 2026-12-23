# Plan r2 — karpal-verify unit U31: final mutation evidence, cumulative API map and CHANGELOG (R5 #34, #36–37)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`, and the LAST implementation unit before R6. Base: `4312216c1cf855edad54e21ec7da8353e7b9418e` after U27. Worktree `/home/lucien/worktrees/Karpal/verify-u31`, branch `verify-u31`.

R2 incorporates independent contract review: aborts are distinct from named test kills, the historical oracle is pinned to `ad9b993`, API extraction has separate raw/source scopes, git-dependent replay belongs to the orchestrator, and U31 is documentation-only.

## Oracle (binding)

- #34: U17 reports 8 named test failures, E0282 and one survivor; U19 has 3 named failures, 4 aborts and E0046; U20 defines ten, not eleven, with 8 named failures, one survivor and a two-hit `ring_right_in` anchor miss. U21 has 7 named failures and two survivors, and its former paired-equivalence claim is retracted. Retain runnable corrections with named-test/abort/compile/anchor classifications kept separate.
- #36: the U23 map stops at 181 lines and retains obsolete `statement_digest` builders. At base, the crate-wide raw `pub`-line diff has 295 lines (238 additions + 57 removals); the production-source-only scope has 276 (219 additions + 57 removals), with 19 test/fixture lines classified separately. Regenerate against the complete final diff, including multiline signatures, enum variants/payloads, trait implementations and re-export members.
- #37: the identical owned-move example `if let Term::Var(name) = Term::var("x") { println!("{name}") }` compiles at `2453b82d0eac9125e8d84b4a8eeaed97ad152477` (exit 0) and fails E0509 at final/current HEAD (exit 101). A borrowed-field control compiles and runs at HEAD. Mark the `Drop` source break and document borrowing, cloning the borrowed field, or `std::mem::take` on a mutable field; do not imply a new production API or require cloning the whole term.
- Every U24–U30 public API change has a current CHANGELOG entry and map row. The existing CHANGELOG stops at U21, so this is substantive reconciliation, not a count-only edit.

## Pinned historical mutation oracle

All four historical replays and focused corrections use `ad9b993f69d783e2849f32290c2e121f291ae63c`, not the earlier unit implementation revisions. Verify these expectations independently rather than assuming them:

| Unit | Historical result | Corrected retained result |
|---|---|---|
| U17 | 8 named, E0282, 1 survivor | 9 named, 1 survivor |
| U19 | 3 named, 4 aborts, E0046 | 3 named, 5 aborts |
| U20 | 8 named, 1 survivor, 1 anchor miss | 9 named, 1 survivor **of ten** |
| U21 | 7 named, 2 survivors | 8 named, 1 survivor after the timing pin |

Required focused corrections and controls:

- U17 `lean_json_substring_fields`: corrected type annotation; control 0 / mutant 101 with named failure `lean_json_lines_are_complete_top_level_records`.
- U19 whole-`Drop` deletion: control 0 / mutant SIGABRT, separately classified from named failures; retain matched, individually filtered abort controls and signal evidence. Corrected total is **3 named + 5 aborts**, not eight named kills.
- U20 `ring_right_in`: find exactly two anchors and change only the last; control 0 / mutant 101 with named failure `ring_right_inverse_uses_the_negation_symbol`. Explicitly withdraw the nonexistent eleventh case.
- U21 `finished_pipe_after_exit_check`: control 0 / mutant 101 with that exact named failure. Retract the old paired-equivalence claim: its historical scheduling-window witness differs from the permanent U26 deadline pin.

Every remaining survivor needs an in-domain equivalence argument, not an assertion of identical output:

- U17 `reason_nested_allowed`.
- U20 `oracle_skips_argument_sort`: truth/acceptance equivalence, not identical diagnostics.
- U21 `try_wait_accepts_late`: acceptance equivalence, not identical timing or bytes; distinguish the historical witness from U26's permanent pin.

## Design (binding)

### 1. Runnable corrected evidence

Create `docs/plans/audit-0.10-karpal-verify-u31-mutation-ledger.md` and `docs/plans/u31-mutations/` with the original U17/U19/U20/U21 harnesses retained as inert historical inputs plus corrected, path-relative replay/focused drivers.

- Entry points resolve all repository/script/log paths relative to themselves, create fresh non-overwriting temp targets/logs, check revision identity, and have no dependence on `/tmp/verify-*` or a preexisting `mut-u21`.
- Scripts pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11`, run no external provers, fail on bad controls, missing tests, unexpected classifications, bad revision or failed restoration, and preserve per-mutant output.
- The ledger records mutant name, exact edit, target test, named failure or abort signal, compile classification, anchor classification, and survivor/equivalence proof. A named kill requires green control + named test failure (`test result: FAILED`); aborts, compile failures and anchor misses are separate columns.
- The orchestrator executes every git-dependent clone/replay/extraction. The implementer runs NO git commands. Any script-side git operation is confined to fresh disposable clones; the governing worktree is never restored/cleaned by a script.

### 2. Final cumulative API map and differential checker

Regenerate `docs/plans/audit-0.10-karpal-verify-u23-map.md` against `2453b82d0eac9125e8d84b4a8eeaed97ad152477..4312216c1cf855edad54e21ec7da8353e7b9418e` with both extraction scopes explicit:

- crate-wide raw `pub`-line diff: **295 = 238 additions + 57 removals**;
- production-source-only: **276 = 219 additions + 57 removals**;
- the other **19** are test/fixture lines, classified separately rather than called public API.

Retain a machine-reproducible extraction command and SHAs. Key rows by **file/side/occurrence**, not text (there are repeated identical field lines). Map every extracted line exactly once to a current CHANGELOG destination or a justified `not-a-change` classification. Do not present obsolete `statement_digest`/`with_statement_digest` entries as current API.

Separately check an inventory of multiline signatures whose `pub fn` line never changed, enum variants/payloads, trait implementations and multiline re-export members. Preserve U23's non-regex groups and include `*_with_prelude`, `Certificate::from_obligation`, `impl Hash for Term`, `impl Drop for Term`, and actual root exports. `ExecutionRejection` is `pub(crate)` and `ObservedExecution` private: explain their externally visible effects without calling them exported API. `CheckingInvocation` is an `ExecutionAuthority` variant. Include `PlanBinding`/`binding`, `UnsupportedDriver`, `NonUtf8Path`, `TrustError` variants, JSON error/work types and variants, `LeanOutput::standalone_theorem_hits`, module-aware Lean output methods and report refusal fields.

Add a checker under `docs/plans/u31-mutations/` proving exact line/row coverage, occurrence-key uniqueness and an empty unmatched set. It must also resolve every mapped destination, including every non-regex inventory entry, to an existing `[Unreleased]` CHANGELOG bullet or an explicitly documented non-change reason; unique keys and zero unmatched diff lines alone are insufficient. Run it from the retained entry point with producer-owned exit output.

### 3. Required CHANGELOG migration groups

Update `CHANGELOG.md` under `[Unreleased]`, with user-facing migration guidance and audit unit cross-references:

- **Term/Drop (breaking):** the exact E0509 owned-move example and borrowed-field/`mem::take` migrations above.
- **U24:** private `ExecutionResult` construction break; `ExecutionResultFields`/safe `from_fields` versus truthful unsafe external attestation; actual `certificate_for` refusal precedence (rejection → observation → execution changed → unbound → not checking); requested-position Amari promotion.
- **U25:** `ModuleReport` and `VerificationReport` literal breaks, removed/replaced fields identified as breaking; detached versus module-aware checks; `RowOutcome`; failures/counts; schema-v1 status/outcome/reason/diagnostics changes; global/stored refusal rendering.
- **U26:** R5 #33/V16 correction — snapshot path refusal is string-only, while typed `ArtifactError::NonUtf8Path` is for record conversion. Include `InvalidLayout`, `UnsupportedArguments`, role grammar, `lean_in_project`, binding accessors, owned project staging and deadline behavior.
- **U27:** depth 64/error variants and work helpers; BOM/root-array and SMT raw-newline rejection; module-aware attribution and `standalone_theorem_hits`.
- **U28:** automatic-alias removal, quoted identities/witnesses, Int/Bool behavior and Real/Named-sort refusals.
- **U29:** SMT collision rejection; Kani opaque-symbol typed refusal, Rust identifier allocation, equality/implication grouping, and ordered assumption emission; direct all-or-error versus skipped unsupported artifact rows while preserving artifact positions/IDs.
- **U30:** immediate `_in` validation and changed error precedence. Strict child traversal is explicitly **test-only**, not a new public runtime contract.
- Correct obsolete root re-export claims (including the law-marker bullet versus actual `lib.rs` exports) and stale cache/execution-only claims contradicted by final code.

### 4. Documentation-only allowlist

U31 may change only:

- `CHANGELOG.md`;
- `docs/plans/audit-0.10-karpal-verify-u23-map.md`;
- `docs/plans/audit-0.10-karpal-verify-u31-mutation-ledger.md`;
- `docs/plans/u31-mutations/**` (scripts, inert historical inputs and compile fixtures).

Unexpected production changes stop U31 and require a separate unit and refreshed oracle. There is no alternate production-HEAD escape hatch.

## Tests and evidence

1. Orchestrator runs every retained historical replay/focused correction and saves exit lines, per-mutant logs and exact totals/classifications.
2. Compile the identical owned-`Term` move at `2453b82d` (0) and final/current HEAD (101/E0509); compile and run the borrowed-field control at HEAD. Record both sides; the intentional E0509 is not a suite failure.
3. Run the API differential checker and record both extraction scopes, occurrence keys and empty unmatched set.
4. Implementer gates with fresh `target/gates/u31-<attempt>` logs and producer-owned exits: `cargo test --workspace`, `cargo test -p karpal-verify`, `cargo test -p karpal-verify --doc`, `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`, and `cargo build --no-default-features -p karpal-verify`.
5. Orchestrator additionally runs the full integrated R5 matrix: default, Amari, three repeated runner suites, alloc-only lib, both no-default/all-feature clippy scopes, Schubert lib clippy, no-default build, docs and workspace tests. Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every cargo command.
6. Independent spec review compares the map to the actual diff and reruns the corrected evidence; code-quality review checks reproducibility, path safety, no hidden provers and CHANGELOG accuracy.

## Adversarial gate and completion

The adversarial gate is the corrected historical replay, API-map differential coverage and both sides of the owned/borrowed `Term` compile oracle. Do not invent mutation kills for markdown edits.

The implementer runs NO git commands and leaves the worktree dirty. The orchestrator owns git-dependent replays, independent reviews, final gates, commit, `--no-ff` merge, pushes and R5 #34/#36–37 replies. Report exact named/abort/compile/anchor totals, every survivor/equivalence proof, final map/counts, every new CHANGELOG group, compile-probe outcomes, files touched, gate exits/totals and ambiguities. U31 must complete before the R5 fix-round record and R6 contract are finalized.
