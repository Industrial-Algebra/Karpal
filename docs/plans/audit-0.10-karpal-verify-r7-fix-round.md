# R7 fix-round plan — karpal-verify 0.10 audit

R7 (contract `42a80237`) at HEAD `233f67df` returned **1 P1 / 5 P2**. All six findings were independently replayed by the orchestrator and triaged in PR #194 comment `7873354721`, which set R8's convergence criterion at **zero P1 and zero P2**. U39 closed at achieved scope with recorded residuals (below) and **did not meet its own unit gate of zero P1 and zero P2 before merge**. R8 has not been dispatched and no R8 contract exists yet; PR #194 comment `7958005818` schedules R8 after U40. The R8 contract, to be written after U40, must state the seven residuals below as known open findings and make them the first work of the carrying unit, not leave them for R8 to discover.

## Units

1. **U37 — SMT named-sort semantics (R7 #1).** Allocate an injective deterministic SMT identifier for every `Sort::Named` value, disjoint from built-in `Bool`/`Int`/`Real`, and emit one deterministic declaration per distinct named sort in first-use order. Unit `12854b77d99df29fba382bcec0889ea6f2ef2961`; merge `c16a6be2faa37631723632d1d505b66a7a6439a7`. Final verdict: spec compliant; quality review zero P1/P2.
2. **U38 — source-aware Lean diagnostic attribution (R7 #2).** Physical-line attribution requires an accepted source identity (the checked module's direct path or a digest-matching snapshot alias); foreign files, unknown-file line-only fallback and digest-less/wrong-digest aliases are refused while raw diagnostics and policy counts remain. Unit `d6cc3697dfaa74ff59755d31bfc2952f060c8b1c`; merge `00cd4a5d320e236b880027b886bed3ae54782ed4`. Final verdict: both independent reviews returned zero findings.
3. **U39 — fixture safety and integrity (R7 #3–#6).** Owned fixture roots with sentinel survival, failed-read propagation, the writer-issued 377-byte certificate plan and portable Unix cfg projections. Unit `6d4ff7da805415fab09ca92b10525767f25a1c84`; merge `a64521baa96f1ab6cc89c1454ab5da2ae3c9548d`. Final verdict: **closed at achieved scope by operator decision; did not meet the zero-P1/P2 gate** (R18 tree recorded with seven residuals R1–R7).
4. **U40 — final reconciliation (R7 evidence/R7 record, CHANGELOG and manifest extension).** This unit; contract commit `20fafdd`, unit and merge commits recorded in the PR disposition. Final verdict after three review rounds: **spec compliant, zero findings; code quality zero P1 and zero P2**, with one P3 advisory left open: `docs/plans/u36-mutations/check_u36_evidence.py` states the B07 structured values twice, once in the expected constant and again as literal diagnostics, so the two can drift. It is to be folded into the next unit that touches the evidence tooling; it was not fixed after the final review, so that no unreviewed edit rides along.

### U39 closure — stated plainly

U39 closed after eighteen remediation rounds **without reaching zero P1/P2 from both reviewers**. The operator chose to merge the R18 tree with the open findings recorded as residuals, carried into the R8 contract as a dedicated unit. **U39 did not meet its own zero-P1/P2 gate.** The reviewers' last verdicts on the merged tree stand: quality `NOT APPROVED — 2 P1, 2 P2` (evidence `/tmp/uqfinal7.FLmCkknj`), spec `NOT SPEC COMPLIANT — 1 P1, 2 P2` (evidence `/tmp/spec7b.s4eWObzv`, partial run `/tmp/spec7.yO1HoENC`). The failed-read class carries these recorded residuals; this record does not claim that every failed read fails its test.

### Residuals carried forward (first work of the R8 carrying unit)

Line numbers refer to the merged tree at `a64521b`. All are test-harness defects; none changes production behavior.

| # | Sev | Regression against base | Site | Defect |
|---|---|---|---|---|
| R1 | P1 | — | `tests/invocation_authority.rs:299–307, 2346–2365` | A failed `ls`/`wc`/`basename`/`touch` on the first version probe passes: production retries `-version` after `--version` fails, and the later success replaces the failed observation (`observed.sh`). |
| R2 | P1 | **YES — regression against base `b4f40b8`, introduced in R18** | `tests/invocation_authority.rs:2176, 2227`; `tests/plan_binding.rs:625, 662` | Early returns added for both version arguments bypass the probe-marker write, so the assertion can miss an unauthorized probe: the checker creates both markers (`markers.sh`). |
| R3 | P1 | — | `tests/identity_binding.rs:1419` | The two read commands are grouped in one block and only the block's status is checked, so a first read that assigns the correct bytes and then returns 43 is ignored (`builtin.py`). |
| R4 | P2 | — | `src/runner.rs:5203, 5239–5255` (`runner::tests::final_decision_after_expiry_is_a_failure`) | Reuses its seam plan and probe marker for the real-clock case; the second probe's failed `touch` is not detected even when both version attempts fail, and `real.backend_version` changes from `Some("fixture 1")` to `None` (`replay.sh`, `obs.sh`). |
| R5 | P2 | — | `tests/execution_receipt.rs:49`; `tests/report_summaries.rs:366`; `tests/report_attribution.rs:89`; `tests/invocation_authority.rs:2069` | The exit-97 helper is placed after the prologue; output commands before the helper can fail on a full disk and return 0, 0 and 1 instead of 97 (`prologue.sh`). |
| R6 | P2 | — | `tests/invocation_authority.rs:2069` (`silent_success_and_negative_version_fallback_are_nonfatal`) | The probe deliberately exits 1 on `--version`; its two `printf` commands can fail after writing correct bytes and still exit 0 (`fallback.py`). |
| R7 | P2 | **YES — introduced in R17/R18, regression against base** | `tests/invocation_authority.rs:2354, 2588, 2613, 2636`; `tests/deadlines.rs:367, 391`; `tests/execution_receipt.rs:847, 878, 2390` | The strict numeric check rejects space-padded `wc -l` output (BSD style); unconditional `pipefail` assumes a shell that supports it (`observed.sh`). |

R2 has priority in the R8 carrying unit: relative to base `b4f40b8` it weakens an assertion that held before U39. R7 was modelled, not reproduced on a shell lacking `pipefail`. All seven residuals — R2 explicitly first — are the first work of the R8 carrying unit; U39's achieved and independently confirmed scope and the constraints on the carrying unit remain as recorded in `docs/plans/audit-0.10-karpal-verify-u39.md`.

## Discipline

- Each unit: approved contract where applicable, test-first RED→GREEN, independent spec and code-quality review, independent mutations with matched controls, orchestrator gates, `--no-ff` merge and pushes to both remotes.
- Named test failures are kills; compile failures, aborts and anchor misses are separate. Survivors need an in-domain witness or equivalence proof. Accepted ledgers: U37 five kills / two controls, U38 six kills / two controls, U39 twenty-four kills / six controls; all with zero compile failures, aborts, anchor misses or survivors (manifest `docs/plans/u36-mutations/evidence.json`, schema `u36-evidence/2`; 98 named kills total across U32–U39 with zero compile failures and zero survivors).
- No external SMT/Lean/Kani provers. Use file-reading fixtures and the edition-2024 Kani shim only. Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every cargo invocation.
- Implementers run no git commands and leave dirty worktrees. The orchestrator owns commits, merges, pushes, gates and final SHAs.
- U40 is documentation and evidence only: the fix-round record, canonical manifest/checker/probe extension, regenerated API map and mutation ledger, CHANGELOG entries for U37–U39, and no Rust source, test, build or workflow changes.

## Final integrated matrix at `a64521b`

Read from the integrated logs at `a64521b`: `/tmp/u39-gates-integrated.log`, `/tmp/u39-projgates-integrated.log`, and per-gate logs under `/home/lucien/working/industrial-algebra/Karpal/target/gates/u39-integrated/` and `/home/lucien/working/industrial-algebra/Karpal/target/gates/u39-integrated-proj/`. Totals were recomputed from each log's `test result:` lines rather than copied from the contract.

| Gate / suite | Passed | Failed | Ignored | Log source |
|---|---:|---:|---:|---|
| Default `cargo test -p karpal-verify` | 570 | 0 | 1 | `u39-integrated/01-default.log` |
| `amari` | 579 | 0 | 1 | `u39-integrated/03-amari.log` |
| All features | 579 | 0 | 1 | `u39-integrated/03b-all-features.log` |
| Workspace `cargo test --workspace` | 2353 | 0 | 13 | `u39-integrated/09-workspace.log` |
| Alloc-only lib | 53 | 0 | 0 | `u39-integrated/04-alloc.log` |
| Doctests | 12 | 0 | 0 | `u39-integrated/05-doc.log` |
| Runner suites, run 1 | 36 | 0 | 0 | `u39-integrated/02-runner-1.log` |
| Runner suites, run 2 | 36 | 0 | 0 | `u39-integrated/02-runner-2.log` |
| Runner suites, run 3 | 36 | 0 | 0 | `u39-integrated/02-runner-3.log` |
| Awkward `TMPDIR` | 84 | 0 | 0 | `u39-integrated/26-awkward-tmpdir.log` |
| Projection: non-Linux Unix default | 568 | 0 | 1 | `u39-integrated-proj/nonlinux-test-default.log` |
| Projection: non-Linux Unix all features | 577 | 0 | 1 | `u39-integrated-proj/nonlinux-test-all.log` |
| Projection: non-Unix default | 358 | 0 | 1 | `u39-integrated-proj/nonunix-test-default.log` |
| Projection: non-Unix all features | 365 | 0 | 1 | `u39-integrated-proj/nonunix-test-all.log` |

- **Gate exits:** 26 native gate sections (27 `.exit` files, because the fresh-target `19-golden-fresh` gate records default and all-features separately) all exit 0; all 8 projection gate exits (`nonunix`/`nonlinux` default/all-features clippy and test) exit 0.
- **External provers:** zero external SMT/Lean/Kani prover runs. `/tmp/u39-projgates-integrated.log` records `nonunix blocked_prover_runs=0 availability_probes=4` and `nonlinux blocked_prover_runs=0 availability_probes=4`; the native suite logs contain no external prover invocation and use file-reading fixtures/shims.
- Other recorded green gates (not part of the summary totals above): deep-child 1/0/0, work-bound 1/0/0, allocation-work 6/0/1, alloc test compilation 0 failures, golden fresh default 4/0/0 and all-features 5/0/0.
