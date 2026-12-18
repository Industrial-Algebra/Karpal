# R6 review contract — karpal-verify 0.10 audit final convergence review

## Revision and scope

- Base: `origin/develop` = `2453b82d0eac9125e8d84b4a8eeaed97ad152477`.
- Final code HEAD under review: **`e19af7f641ad9a814f1403cdcaf01769425fbdda`**.
- Review exactly `origin/develop..e19af7f`, including `karpal-verify`, `karpal-schubert-types`, CHANGELOG and retained evidence scripts. No edits, commits, merges or PR comments by the reviewer.
- R5 review: PR #194 review `6381000404` (19 P1 / 20 P2). R5 triage `7790087087`. Complete 39-finding fix-round record `7830076415` and every inline fix disposition are on the PR thread.

## Required review posture

This is a fresh adversarial convergence review, not a checklist of prior claims. Read the actual final source and public diff, then try to falsify certification, promotion, trust, termination and evidence integrity. Do not merely re-report an already-fixed R5 issue without first checking its final behavior. Independently reproduce every new P1/P2 with file:line, exact fixture and before/after output. No external SMT/Lean/Kani provers; file-reading fixtures/shims only. Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on cargo commands and never invoke `rustup`.

Convergence requires **zero P1 and zero P2**. A clean result must state independent evidence, not just green tests.

## Focus areas

1. **Receipt and invocation authority (U24/U26):** private observation and `CheckingInvocation`; safe versus unsafe external attestation; public plan/binding/digest/transcript mutation; `certificate_for` precedence (rejection → observation → execution changed → unbound → not checking); per-driver argument/selector/executable grammar; LakeEnv owned probe/check staging and relative operand; path/layout containment and deadline/final-decision behavior. Attempt certification with transplanted, reordered, changed or caller-fabricated evidence.
2. **Report consumption and promotion (U24/U25):** requested-position Amari promotion, bare/detached metadata, module identity from bound source, preflight before runner, wrong/kind/position/statement handling, row-targeted versus global additional refusals, origin dedup, `RowOutcome` counters and `is_success`, stored versus current diagnostics, JSON/Markdown reason and escaping. Look for any path from false evidence to a certificate or a failed check disappearing from counters/details/rendering.
3. **Strict transcript grammars (U27):** iterative JSON depth/error precedence, duplicate keys and actual comparison work, original-line `{`/BOM/`[` framing, SMT raw reason blocks, admission/error counting, physical spans, standalone provenance, Lean identifier first/rest ranges (ASCII alpha/alnum plus explicit ranges), quote/module-aware attribution, memory/time bounds and final deadline precedence. Seek false certification, stack aborts, quadratic work or wrong-theorem attribution.
4. **Backend emission (U28/U29):** non-lossy Lean identifiers and allocated theorem/definition names, explicit alias validity, Int/Bool/Real/Named handling, SMT semantic collisions, Kani opaque-symbol refusal, Rust identifier allocation, equality/implication grouping and ordered assumptions. Verify unsupported artifact rows preserve positions and other backends while direct exporters fail closed.
5. **Validation and evidence/API documentation (U30/U31):** immediate `_in` validation and error precedence; test-only strict evaluator scope; corrected historical mutation classifications (named vs abort vs compile vs anchor); retained replay reproducibility/isolation; 295 raw/276 production/19 fixture occurrence-keyed map plus 64 non-regex entries and destination accuracy; Term Drop E0509 and migration; all U24–U30 CHANGELOG claims against current source.
6. **Feature and robustness matrix:** `no_std`/alloc discipline, bounded allocation and recursion, public-field mutation freshness, no hidden external process/prover execution, deterministic ordering and no accidental API omissions. Check actual root exports and public struct-literal breaks, not only `pub fn` signatures.

## Evidence to rerun selectively or fully as needed

- Final integrated matrix: 453 default, 462 Amari, 2,236 workspace, 96 repeated runner, 50 alloc, 12 doctests, both clippy scopes, Schubert clippy, formatting and no-default build.
- Unit mutation ledgers: U30 23/23; U28 43 kills/0 survivors; U29 27/0; U26 29/29; U24 36/0; U25 28 kills + 1 expected compile + 0 survivors; U27 35/0/0.
- U31 corrected historical replay: U17 9 named + 1 survivor; U19 3 named + 5 filtered SIGABRT; U20 9 named + 1 survivor of ten; U21 8 named + 1 survivor; focused corrections and 28 negative evidence probes.
- API checker and extractor, Term owned/borrowed compile oracle, deep-child/work-bound controls. Rerun any whose result you rely on; do not cite them solely because this contract lists them.

## Report format

Return one of:

- **CONVERGED — 0 P1 / 0 P2**, with independent probes, commands, revisions and any residual P3/documentation notes; or
- **NOT CONVERGED**, listing each P1/P2 with severity, file:line, exact counterexample, expected versus actual, and smallest reproducing test/fixture.

Include all verification performed, ambiguities and their resolution. Do not classify pre-existing baseline failures as new without reproducing them at base and final. Do not trust plan documents over live source; flag any disagreement between them.
