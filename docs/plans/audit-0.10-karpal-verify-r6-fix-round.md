# R6 fix-round plan — karpal-verify 0.10 audit

R6 at `e19af7f` returned 2 P1 / 5 P2. All seven findings were independently replayed by the orchestrator and triaged in PR #194 comment `7830405031`. The acceptance target remains **zero P1 and zero P2** before R7.

## Units

1. **U32 — backend literal/comment safety (R6 #1, #6).** Inert single-line SMT metadata and direction-safe Rust/Kani strings/comments, with full promotion and edition-2024 shim oracles.
2. **U33 — transcript and direct-certificate authority (R6 #2, #3).** Apply error/admission policy to all decoded JSON string values and align direct certificate issuance with position/module identity checks while preserving receipt precedence.
3. **U34 — report attribution integrity (R6 #4).** Revalidate public theorem mappings against canonical export evidence before use; swaps/substitution must fail closed, never silently reassign a diagnostic.
4. **U35 — deterministic allocation bounds (R6 #5).** Eliminate repeated adjacency/name-set copying in validation and Kani emission; add counted-work regressions, not timing thresholds.
5. **U36 — final reconciliation (R6 #7 plus follow-ups).** Correct `parse_smt_status` behavioral mapping, alloc-only clippy and U31 typo, and record every U32–U35 public API/CHANGELOG/mutation change.

## Discipline

- Each unit: approved contract where applicable, test-first RED→GREEN, independent spec and code-quality review, independent mutations with matched controls, orchestrator gates, `--no-ff` merge and pushes to both remotes.
- Named test failures are kills; compile failures and anchor misses are separate. Survivors need an in-domain witness or equivalence proof.
- No external SMT/Lean/Kani provers. Use file-reading fixtures and the edition-2024 Kani shim only. Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every cargo invocation.
- Implementers run no git commands and leave dirty worktrees. The orchestrator owns commits, merges, pushes and final SHAs.
- Final integrated matrix: default, Amari, three repeated runner suites, alloc-only lib, doctests, both clippy scopes, Schubert clippy, workspace tests, formatting, no-default build, deep-child/work-bound/transcript-grammar checks.
- R7 is dispatched only after U36, final gates, a complete R6 fix-round comment and updated dispositions are on the PR thread. PR #194 remains for the operator.
