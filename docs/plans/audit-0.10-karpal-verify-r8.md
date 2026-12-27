# Review contract — R8 cumulative karpal-verify audit

## Scope and convergence

Independent cumulative review of PR #194 over the exact range:

- Base: `2453b82d0eac9125e8d84b4a8eeaed97ad152477` (`origin/develop`)
- Final HEAD: ``d0dc926baccdca739b49e41c5ab0750e9667af38``
- Full cumulative diff, not merely the last merge.

Return **CONVERGED** only with **zero P1 and zero P2** from both reviewers. P3 advisories are recorded separately. Any confirmed P1/P2 is NOT CONVERGED. Do not merge PR #194.

This is report-only: no checkout edits, commits, pushes, PR comments or reviews, external SMT/Lean/Kani provers, or fabricated checking authority. File-reading fixtures and shims are permitted. Use `RUSTUP_TOOLCHAIN=nightly-2026-12-11` inline for Cargo; never invoke `rustup`.

## Known open findings at dispatch

R8 is dispatched with **seven known open findings, 3 P1 and 4 P2**, recorded in `docs/plans/audit-0.10-karpal-verify-r7-fix-round.md` and `docs/plans/audit-0.10-karpal-verify-u39.md`: U39 closed at achieved scope and did not meet its unit gate. **R8 therefore cannot return CONVERGED on this tree.** Its purpose is to produce the complete list.

| # | Sev | Site |
|---|---|---|
| R1 | P1 | `tests/invocation_authority.rs:299–307, 2346–2365` — one-shot first-probe failure masked by production retry |
| R2 | P1 | `tests/invocation_authority.rs:2176, 2227`; `tests/plan_binding.rs:625, 662` — probe-marker assertion weakened (regression against base) |
| R3 | P1 | `tests/identity_binding.rs:1419` — grouped reads check only the second |
| R4 | P2 | `src/runner.rs:5203, 5239–5255` — reused probe marker; failed `touch` undetected |
| R5 | P2 | `tests/execution_receipt.rs:49`; `tests/report_summaries.rs:366`; `tests/report_attribution.rs:89`; `tests/invocation_authority.rs:2069` — failure helper after the prologue |
| R6 | P2 | `tests/invocation_authority.rs:2069` — version-fallback fixture neither enumerated nor guarded |
| R7 | P2 | `tests/invocation_authority.rs:2354, 2588, 2613, 2636`; `tests/deadlines.rs:367, 391`; `tests/execution_receipt.rs:847, 878, 2390` — padded `wc -l` rejected; unconditional `pipefail` |

For each: confirm still present at final HEAD, or report it fixed with evidence. Do not spend the review re-deriving them.

## The valuable output

A **complete, deduplicated list of every P1/P2 at final HEAD in the fixture-integrity class**: a command's failure going unnoticed by a test that then passes. The last four remediation rounds each closed the sites named by the previous verdict and the next sweep found new ones, so the carrying unit needs the whole list at once. Cover, in integration and in-crate tests:

- every external command the fixtures invoke (the dynamic inventory from the U39 round 18 is in `/tmp/u39-r18-tree/logs-u39-18/FINDINGS.md`, outside the checkout): immediate non-zero status; non-zero status after correct output; non-zero status equal to the fixture's own intended exit code; a first-invocation-only failure, including where production retries a second version flag; padded or differently formatted valid output; output redirected to a full disk;
- shell builtins that read or write (`read`, `printf`, `echo`);
- the exit-97 discipline in every fixture with an intentional non-zero exit, including probe-only fixtures, and the placement of the helper;
- writes that a failed command could redirect outside the owned fixture;
- any script option assumed without a guard.

Each finding: exact file:line, the reproduction, the expected and observed outcome, and whether it is new or one of R1–R7. Group findings that share one root cause.

## Prior dispositions to read

- R7 triage: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7873354721
- U37 disposition: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7873837931
- U38 disposition: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7878239353
- U39 disposition: https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7958005818
- R7 fix-round record: `docs/plans/audit-0.10-karpal-verify-r7-fix-round.md` and https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7958988594
- Earlier: R5 and R6 records linked in the R7 contract, `docs/plans/audit-0.10-karpal-verify-r7.md`.

Do not re-raise a disposed finding without a new reproduction on final HEAD.

## Required independent checks

1. **Certificate/receipt soundness.** As in the R7 contract: private observation, rejection and authority precedence; execution transplants; direct issuance; report preflight and routing; Amari requested-position promotion; wrong-statement and zero-execution behavior.
2. **Backend emission and identity.** Admitted Lean identifiers; SMT sorts, including the U37 named-sort allocation and its disjointness from `Bool`, `Int`, `Real`; inert metadata; Kani symbols and direction controls; source, position and module identity, including the U38 rule that context-free legacy helpers fail closed and that snapshot aliases match an eight-hex-character digest prefix.
3. **Transcript and JSON.** Strict bounded parsing, physical-line routing, depth and work bounds, decoded-value transcript policy, diagnostics freshness, direct-certificate precedence.
4. **Attribution.** Canonical theorem and row identity; swapped or substituted maps; binding transplants; missing execution evidence; raw diagnostic preservation; statement and receipt precedence.
5. **Deterministic work.** Allocation bounds at n=128/512/2048; separate counters; allocator calibration; reserved-name scopes; exact Kani bytes. No wall-clock claims.
6. **Fixture and test integrity.** The full list in "The valuable output".
7. **Evidence and API accuracy.** Run `docs/plans/u36-mutations/check_u36_evidence.py` and `negative_probes.py`; confirm the manifest references rather than duplicates evidence; schema `u36-evidence/2`; 98 named kills across U32–U39 with zero compile failures or survivors; 147/147 and 124/124 declarations unchanged; the generated documents match the renderer byte for byte; the CHANGELOG entries for U37, U38 and U39 are true of the code, including the U38 legacy-helper behavior change.
8. **Final matrix.** Package default, `amari`, alloc and doc tests; runner suites three times; workspace tests; both no-default Clippy configurations plus explicit alloc-only Clippy; all-feature Clippy; fmt; no-default build; non-Unix and non-Linux Unix projections. Compare totals to the R7 fix-round record and investigate every mismatch.

## Evidence to retain

A fresh evidence directory outside the checkout. Retain commands, exits, focused reproductions and a concise final verdict with exact file:line references. Do not paste large logs into the report. State which prior findings were replayed and name any finding not independently reproduced.

Convergence is evidence-based: green tests alone are insufficient if a counterexample survives.
