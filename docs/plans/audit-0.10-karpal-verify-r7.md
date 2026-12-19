# Review contract — R7 final cumulative karpal-verify audit

## Scope and convergence

Independent final review of PR #194 over exact range:

- Base: `2453b82d0eac9125e8d84b4a8eeaed97ad152477` (`origin/develop`)
- Final HEAD: `233f67df5f6e31fc908cf74276c4fbc65b8b2766`
- Full cumulative diff, not merely U36 or the last merge.

Return **CONVERGED** only with **zero P1 and zero P2**. P3 advisories must be recorded separately. Any confirmed P1/P2 is NOT CONVERGED and requires a new remediation round. Do not merge PR #194.

This is report-only: no checkout edits, commits, pushes, PR comments/reviews, external SMT/Lean/Kani provers or fabricated checking authority. File-reading fixtures and shims are permitted. Use `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline for Cargo.

## Prior dispositions to read

- R5 review: https://github.com/Industrial-Algebra/Karpal/pull/194#pullrequestreview-6381000404
- R5 complete fix record: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7830076415
- R6 triage: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7830405031
- U32/U33 dispositions: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7859314464
- U34 disposition: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7860595454
- U35 disposition: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7861425682
- U36 redesign decision: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7862506636
- R6 complete fix record: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7873095825

All 39 R5 and seven R6 findings have landed fixes. Do not re-raise a disposed finding without a new reproduction on final HEAD.

## Required independent checks

1. **Certificate/receipt soundness.** Recheck private observation/rejection/authority precedence, execution transplants, direct issuance, report preflight/routing, Amari requested-position promotion and wrong-statement/zero-execution behavior. No public-field or metadata-only path may certify or promote.
2. **Backend emission and identity.** Recheck admitted Lean identifiers, SMT sorts/collisions/inert metadata, Kani Rust 2024 symbols/direction controls/opaque refusal, source/position/module identity and exact artifact positions. U32 direction-control and SMT directive-injection controls must remain safe.
3. **Transcript and JSON.** Recheck strict bounded parsing, original physical-line routing, depth/work bounds, decoded-value transcript policy (keys excluded, no partial malformed policy, no duplicate error), diagnostics freshness and direct-certificate precedence.
4. **Attribution.** Recheck canonical theorem/row identity, swapped/substituted maps, observed and unobserved binding transplants, missing execution evidence, unobserved dry stdout/stderr with or without a public digest, construction sidecars, missing-result witnesses, raw diagnostic preservation, statement/receipt precedence and valid-prefix certification.
5. **Deterministic work.** Reproduce plain/wide/Kani allocation bounds at n=128/512/2048, separate candidate/frontier/adjacency counters, deep/shallow copies and ready-set rescans, allocator calibration, reserved-name scopes and exact Kani bytes. No wall-clock claims.
6. **Fixture/test integrity.** Look for `from_observed_fields` or invented `CheckingInvocation` used to attest false executions, resealed changed runs, predictable-directory deletion, fixture reads that print success after failure, non-Unix cfg failures, and tests whose controls cannot distinguish a mutant. Genuine negative outcomes must remain negative.
7. **Evidence/API accuracy.** Run `docs/plans/u36-mutations/check_u36_evidence.py` and `negative_probes.py`; verify the canonical manifest references rather than duplicates evidence, three additive `JsonTranscriptPolicy` rows, 147/147 unchanged declarations, exact `parse_smt_status` base/final mappings and 63 named kills with U35 20/9/1 split. Historical U31 byte oracle must remain intact. Generated Markdown is not machine authority.
8. **Final matrix.** Run the package default/amari/alloc/doc tests, runner suites three times, workspace tests, both no-default Clippy configurations plus explicit alloc-only Clippy, all-feature Clippy, fmt and no-default build. Compare totals to the R6 record and investigate every mismatch.

## Evidence to retain

Use a fresh evidence directory outside the checkout. Retain commands, exits, focused reproductions and a concise final verdict with exact file/line references for any finding. Do not paste large logs into the report. State whether each prior R6 finding was replayed or covered by a current focused control, and name any finding not independently reproduced.

Convergence is evidence-based: green tests alone are insufficient if a new counterexample survives. If no P1/P2 remains, return `CONVERGED — 0 P1 / 0 P2` and list the checks performed.
