# karpal-verify R5 fix-round orchestration plan — U24–U31

## Source of truth and current state

- Review target: `ad9b993f69d783e2849f32290c2e121f291ae63c`; integration branch: `chore/audit-karpal-verify` (PR #194, draft).
- R5 report: https://github.com/Industrial-Algebra/Karpal/pull/194#pullrequestreview-6381000404 (`openai-codex/gpt-6.3-astra`, thinking high): **19 P1 / 20 P2 / 0 P3 — NOT CONVERGED**.
- Verified triage: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7790087087. Every finding has a byte-verified inline disposition reply. No finding was rejected.
- Reviewer evidence: `/tmp/verify-r5-astra-evidence/` (read-only originals).
- Orchestrator replay: `/tmp/verify-r5-orchestrator-evidence/` (fresh `ad9b993` worktree and outputs). All 39 findings reproduced. Main/focused/U21 logs matched after temp-path normalization; remaining differences were only thread ids and timings. Mutation totals matched exactly.
- R5 review contract: `docs/plans/audit-0.10-karpal-verify-r5.md` (`ad134a0`). This plan is documentation after the reviewed target and does not change the code under review.

This plan assigns work; it is not an implementer contract. Author `docs/plans/audit-0.10-karpal-verify-u{24..31}.md` with exact files, public API, tests and oracles before each generation dispatch. U24–U29 require an independent contract review because they change trust architecture, invocation staging, parsers or target-language semantics. U31 is mechanical but must run last.

## Hard rules for every unit

1. Branch `verify-u<N>` from the current `chore/audit-karpal-verify`; use `/home/lucien/worktrees/Karpal/verify-u<N>`. Never commit or push to `develop`/`main`. The operator alone merges PR #194.
2. Write regression tests first from the cited R5 probe and watch them fail for the stated reason. Implement the narrow root-cause fix, then watch the same oracle flip on the exact merged SHA. Do not substitute an easier scenario.
3. Prefer fail-closed typed refusal over an incomplete target-language transcription. Backends that cannot state an obligation refuse. Identity is position, never name. Breaking API changes are allowed but every one is deferred to U31's final ledger.
4. Use fixtures/shims only: no external SMT solver, Lean, Kani or other platform prover. Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline on every cargo command. Never invoke `rustup`.
5. Use a fresh gate label per attempt (`u<N>-orch-1`, `u<N>-orch-2`, …). Each gate writes a complete log, returns the producer's own exit status and prints its own `exit=` line. Read that line. No reused logs or filtered-pipeline statuses.
6. Run an independent adversarial mutation inventory per new/changed guard and the code it judges. Matched controls must be green; only a named test failure is a test-kill. Compile failures and anchor misses are separate. A survivor needs an in-domain distinguishing test or a path-by-path equivalence proof; timing equivalence claims must include scheduling windows.
7. Merge each accepted unit into `chore/audit-karpal-verify` with `--no-ff`, replay its oracle and integrated gates on the merge SHA, then push both remotes. Do not auto-merge any PR.
8. Preserve known scope boundaries: U8 marker documentation remains pending; pre-existing `karpal-diagram` / `karpal-schubert-types` test-target clippy failures belong to those crates' audits. Do not edit unrelated sibling tests to silence them.

## Unit ladder

### Wave A — independent semantics units (parallel worktrees)

#### U28 — Lean names, precedence and sorts

- **Findings**: R5 #14–16, #22–23.
- **Primary surface**: `karpal-verify/src/lean.rs`, Lean export tests and focused emitted-source fixtures.
- **Required outcome**:
  - One module-wide injective allocator covers generated definitions, aliases and theorem names, with every binder/reserved name included. `a-b` / `a+b`, explicit duplicate aliases and binder-shaped aliases cannot collapse or capture.
  - Implication and every other connective preserve grouping (`False ∧ (False → False)`, never `False ∧ False → False`).
  - Closed integer arithmetic retains `Int` semantics, including subtraction; Bool data literals are `true`/`false`, distinct from Prop `True`/`False`, with explicit proposition-boundary conversion or typed refusal.
  - Distinct valid obligation names cannot emit duplicate theorem declarations; witness metadata uses the allocated theorem name.
- **Oracle**: R5 P `main.log:35–78` and F `main.log:8–16`; emitted-source comparisons for #14–16/#22–23; false-before/refused-or-meaning-preserving-after for each.
- **Mutation inventory**: alias sanitization directions, explicit-alias conflicts, binder reservation, theorem-name reuse, every connective's precedence, open/closed Int literals, Neg/Sub, Bool definition bodies and proposition conversion.

#### U29 — SMT/Kani binding and statement emission

- **Findings**: R5 #17–19, #24–25.
- **Primary surface**: `karpal-verify/src/smt.rs`, `karpal-verify/src/kani.rs`, exporter tests and Rust shim fixtures.
- **Required outcome**:
  - SMT globals and binders use injective names across quoted/simple spellings; `k|k` cannot capture `k_k`. Refuse an unrepresentable collision typedly.
  - Kani boolean equality and implication are fully parenthesized for arbitrary nesting; chained comparisons cannot be emitted.
  - Premises are emitted with correct scope before the conclusion, or the obligation is refused with `UnsupportedExport`. Premise/no-premise artifacts cannot be identical.
  - Rust keywords and invalid identifiers are allocated safely or refused. Opaque/uninterpreted symbols are modeled consistently or refused; no unconditional panic or unescaped diagnostic format string is emitted.
- **Oracle**: R5 P `main.log:79–97`; `precedence` remains a valid control only where the source is correct, `chain`/`keyword`/`brace` compile-failure cases flip, false premise shim no longer panics for a supported claim.
- **Mutation inventory**: quoting collisions, both equality operands, nested implication/equality, assumption ordering/scope, keyword classes, opaque names containing braces and all refusal paths.

#### U30 — Signature construction and strict oracle evaluation

- **Findings**: R5 #20–21.
- **Primary surface**: `karpal-verify/src/obligation.rs`, `karpal-verify/tests/common/mod.rs`, law/signature tests.
- **Required outcome**:
  - Direct `_in` constructors and bundle constructors share checked role/signature construction; conflicting arities fail at the public fallible boundary, not only during later validation.
  - The reference evaluator evaluates every application/arithmetic child before propagating an unknown, preserving the strict error result while proving later children were visited. If this is intentionally connective-only, narrow the public claim and tests explicitly instead of leaving “every child” ambiguous.
- **Oracle**: R5 R `probe.log` monoid conflict; P `main.log:98` callback trace must include both `first` and `second` while the law still errors.
- **Mutation inventory**: each role pair/arity, direct versus bundle route, early return per child position and application versus arithmetic.

### Wave B — checking-invocation authority and receipt foundation (U26 → U24)

#### U24 — Sealed execution receipt and requested-subject promotion

- **Depends on**: U26. Contract review established that checking authority must be real before it is sealed; merge U26 first, then U24 before U25.
- **Findings**: R5 #1–2.
- **Primary surface**: `karpal-verify/src/runner.rs`, `karpal-verify/src/amari.rs`, execution/trust tests, amari evidence-tier tests.
- **Required outcome**:
  - A local execution produces a sealed receipt binding the original plan/binding, observed input/artifact digests and transcript authority. Safe post-execution replacement of public plan/binding/digest fields cannot change the subject of an actual execution.
  - Distinguish runner-observed evidence from caller-supplied report fixtures without making legitimate controlled transcript testing impossible. Unbound/caller-asserted results cannot become local certification.
  - Amari promotion enumerates the requested bundle and checks each candidate against the requested position and obligation, never only against its own same-name subject. An unmodified true report cannot promote a same-name false obligation; row reordering cannot transfer evidence.
- **Oracle**: R5 F `main.log:1–6`: binding-only and binding+observed-digest transplants remain uncertified; true/false same-index promotion stays Emergent while the genuine matching bound report can promote.
- **Mutation inventory**: every public replacement route (plan, binding, observed digest, transcript/status), same-name/different-digest, same-digest/different-position, reordered rows and unbound controls. Add compile-fail coverage for newly inaccessible mutation paths.
- **Contract-review focus**: the receipt is new trust architecture. The contract must state exactly which constructors can mint it, how report fixtures are represented, and how U25 consumes it without reintroducing caller-supplied independent assertions.

### Wave C — consumers (after U26 and U24)

#### U25 — Total report consumption, counts and rendering

- **Depends on**: U24.
- **Findings**: R5 #3–6, #26–29, #39.
- **Primary surface**: `karpal-verify/src/report.rs`, report/session tests, JSON/Markdown goldens.
- **Required outcome**:
  - No bare certificate is Lean execution evidence; Lean row/module checks require the checked module result and requested position. Module identity comes from the checked artifact/binding, not a mutable label.
  - Every supplied plan is checked for sealed backend, position and requested statement before `run_checked`; wrong-kind plans cannot disappear and wrong-statement plans execute zero times.
  - Failed row checks cannot be omitted from success, failure details, counters or serialization. Module failures are deduplicated only against a Lean row that already represents that same failure.
  - Executed/failed/unrun are disjoint row outcomes derived from one decision; all counters, `is_success`, JSON and Markdown use it. Diagnostics are regenerated from current transcript evidence (or immutable receipt content).
  - Every Markdown data cell escapes separators, code delimiters and line breaks, including `a|b`.
- **Oracle**: R5 P `main.log:16–32`, `18–20`, `22–30`, `29–30`; F `pipe.md`. Each previously successful false/misrouted report fails for the stated reason; genuine absent slots remain unrun.
- **Mutation inventory**: each routing kind/position, missing versus wrong slot, bare certificate, mutable module label, one failure per backend, mixed-row failure combinations, stale diagnostic cache, Markdown delimiter variants and pre-run guard ordering.
- **Contract-review focus**: define the single row/module outcome algebra first. Do not stack another heuristic on the current duplicate-kind and SMT-only counting paths.

#### U26 — Owned invocation/project, path and deadline totality

- **Depends on**: Wave A; merge before U24 and U27 (shared `runner.rs`). Ordering correction from independent contract review: U26 establishes the invocation invariant and does not consume U24 receipt types.
- **Findings**: R5 #7–9, #30–33, #35, #38.
- **Primary surface**: `karpal-verify/src/runner.rs`, `karpal-verify/src/command.rs`, artifact/session layout code and runner tests.
- **Required outcome**:
  - Replace absence-at-metadata-time with a positive per-backend invocation grammar that distinguishes executable, option and input roles. Probe-created second inputs and absolute LakeEnv executables are handled by role, not filename heuristics. Non-checking Lean version-only plans cannot certify.
  - LakeEnv uses the actual artifact layout root and executes the bound project files in an owned staged project/cwd. Nested `lean_dir` layouts and project changes during `--version` cannot switch evidence bytes.
  - Resolve an absolute representable temp directory before snapshot creation; relative TMPDIR cannot relocate a snapshot across cwd changes. Expose the non-UTF-8 refusal as a typed runner cause or correct the public error-boundary claim.
  - Bound transcript processing and recheck the original deadline after classification/parsing and before any success. Add a deterministic test for the completed-stream → scheduling gap → wait window; withdraw the false equivalence claim for `expiry_after_completion`.
- **Oracle**: R5 P `local.log:1–4,8–11`; F `main.log:7` and `relative.log`; R `pause.log`; M `finished_pipe_after_exit_check` original 0 / mutant 101 after adding the new pin to the fixed implementation.
- **Mutation inventory**: each argv role, file created at each probe phase, executable-as-regular-file, version-only flag, every project input/cwd/root combination, relative/non-UTF-8 TMPDIR, deadline after every processing stage and both completed-stream timing directions.
- **Contract-review focus**: owned project staging is new mechanism. Specify exact staged layout, input digest mapping, path representation and cleanup; do not merely add more filename checks.

### Wave D — transcript grammars

#### U27 — Strict, bounded Lean/SMT transcript parsing

- **Depends on**: U24 and U26 (shared `runner.rs`).
- **Findings**: R5 #10–13.
- **Primary surface**: `karpal-verify/src/json.rs`, `karpal-verify/src/runner.rs`, transcript/JSON tests.
- **Required outcome**:
  - Parse JSON values strictly: number grammar, JSON whitespace only, scoped duplicate rejection and complete-record consumption. `pos:-` and nonbreaking whitespace cannot pass.
  - Decode a permitted initial U+FEFF explicitly or reject the record; a BOM cannot hide a top-level error.
  - Iterative traversal or a conservative typed depth bound prevents stack abort at 16,384 nested arrays and below the output cap. Unknown/depth-limited records are untrusted, never process-fatal.
  - Reject CR/LF in SMT reason blocks before trimming; one-line `timeout` remains accepted and `sat` remains rejected.
- **Oracle**: R5 P `main.log:1–9`, `deep.log` (the fixed public parser must return a bounded untrusted result rather than abort 134), plus local malformed-record controls.
- **Mutation inventory**: every number production, whitespace class, duplicate scope, BOM position, object/array depth boundary, reason-block newline before/inside/after values and CRLF controls.
- **Contract-review focus**: state the accepted grammar and depth resource bound at the definition site; do not exchange recursive stack overflow for silent acceptance of malformed records.

### Wave E — final evidence and migration ledger

#### U31 — Corrected mutation evidence and final API/CHANGELOG reconciliation

- **Depends on**: U24–U30 all merged. **Must be final.**
- **Findings**: R5 #34, #36–37, plus every new public break from U24–U30.
- **Primary surface**: mutation harnesses/ledger, `docs/plans/audit-0.10-karpal-verify-u23-map.md` (or its explicitly versioned successor), `CHANGELOG.md`, retained verification evidence.
- **Required outcome**:
  - Retain runnable corrected U17/U19/U20 harnesses and the U21 timing-window pin. Reconcile U22's historical claims: U17 8 test-kills + 1 compile failure + 1 survivor; U19 7 test-kills + 1 compile failure; U20 8 test-kills + 1 survivor + 1 anchor miss (two textual hits), with the corrected `extra.py` cases recorded separately. Never count compile/anchor failures as test-kills.
  - Regenerate the public API oracle against the FINAL cumulative `origin/develop..HEAD` diff, including multiline signatures and enum variants. The old 181-line map and obsolete `statement_digest` entries cannot be reused. Mechanically demonstrate zero unmapped changes.
  - Document `Term`'s new `Drop` as a source break (E0509) with borrowing/replacement migration, and document every additional U24–U30 break, including sealed receipt/report construction changes and typed refusals.
- **Oracle**: M exact totals and focused mutants; A final `api` versus map; A `move.sh` base 0 / target 101 remains explained by an explicit CHANGELOG migration entry.
- **Mutation/check inventory**: map extraction coverage, removed/added public items, every enum variant, final changelog destination links and runnable corrected evidence scripts.

## Integrated merge gate (every unit merge and the final fix-round HEAD)

Run under `RUSTUP_TOOLCHAIN=nightly-2026-12-11`, with fresh labels and each log's own `exit=` line:

1. `cargo test -p karpal-verify` (R5 baseline: 314 passed / 0 failed).
2. Runner suites `snapshots`, `deadlines`, `runner_policy` three times (R5 baseline: 84 / 0).
3. `cargo test -p karpal-verify --features amari` (R5 baseline: 322 / 0).
4. `cargo test -p karpal-verify --doc` (R5 baseline: 7 / 0).
5. `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`.
6. `cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings`.
7. `cargo fmt --all --check`.
8. `cargo test --workspace` (R5 baseline: 2,097 / 0).
9. Schubert library-only clippy gate used by `waveC-merge-gates.sh` (do not expand it into the known pre-existing test-target lint scope).

Also run the alloc-only library test (R5 baseline: 46 / 0) when `obligation.rs` or feature-gated code changes, and `cargo build --no-default-features -p karpal-verify` for the no-std gate. Reconcile counts with targets actually run; new tests must increase the relevant totals rather than silently replace coverage.

## Completion record before R6

Post one R5 fix-round comment in the R4 format: every finding → unit/final SHA → pinning test → before/after oracle; mutation results and every orchestrator-found defect included. Update every R5 inline disposition reply with the landed SHA. Re-run the complete integrated matrix on the final merge HEAD, then write the R6 contract over `origin/develop..<final-code-HEAD>`. Dispatch R6 only after the PR thread contains both the fix-round comment and updated dispositions.
