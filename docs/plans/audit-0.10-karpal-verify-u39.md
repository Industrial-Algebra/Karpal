# U39 — Fixture safety and integrity (R7 #3–#6)

## Contract

Repair the test harness without weakening production oracles. All changes are test-first: replay the R7 failure, record the new regression RED, then make it GREEN while matched controls remain green.

1. **Owned fixture roots only (R7 #3).** The predictable roots in `text_injection.rs`, `identity_binding.rs`, `invocation_authority.rs`, and `snapshots.rs` must not delete pre-existing or unowned directories. Atomically claim unique roots, use an ownership marker where cleanup is required, and clean only directories owned by the current fixture. A pre-existing sentinel must survive setup and cleanup.
2. **Failed reads are failures (R7 #4).** A fake `cat` exiting 43 must not leave certificate/snapshot tests green after five failed reads. Require successful artifact reads before any positive assertion or outcome; propagate/read-test errors explicitly. Do not convert failed reads into empty evidence.
3. **Genuine certificate plan (R7 #5).** `runner::tests::successful_smt_result_can_yield_certificate` must execute the writer-issued genuine 377-byte associativity SMT script, not a 15-byte `(assert false)\n` payload. Build the plan using the real exporter/writer and assert the exact script identity before execution.
4. **Portable cfg projection (R7 #6).** `the_version_probe_cannot_change_the_executed_bytes` must either retain all Unix permission/setup requirements under `#[cfg(unix)]` or use a portable fixture. A non-Unix cfg projection must not compile a test whose setup was projected out.

## Constraints

- Pin `RUSTUP_TOOLCHAIN=nightly-2026-12-11` on every Cargo command; never invoke `rustup`.
- No ambient SMT/Lean/Kani calls. Route all prover attempts through file-reading fixtures or guards; an ambient attempt is a fixture failure.
- Do not delete pre-existing/unowned directories, ignore failed reads, fabricate checking invocations, or reseal changed executions.
- Preserve unrelated untracked files. Implementer runs no git commands and leaves the worktree dirty.
- Independent spec and quality reviews, adversarial mutants, orchestrator gates, orchestrator-owned commit/merge/push, and byte-verified dispositions are required.

## Required evidence

- Four sentinel-survival regressions and their matched controls.
- Fake-`cat` exit-43 replay proving all failed reads now fail the relevant tests.
- Exact 377-byte genuine associativity-script assertion and successful certificate execution.
- Non-Unix cfg projection or equivalent compile check.
- Named mutation ledger for root deletion, ignored read failure, substituted certificate bytes, and cfg/setup bypass; aborts/compile failures reported separately from kills.
- Full verification matrix and exact final counts.

## Observational exceptions

These are the only recorded places where a fixture's input or production behavior cannot be observed through the public runner result, together with the paired in-range control that is detected exactly:

- **Deadline observation limits.** Production deadline precedence is unchanged. The exit status is not observable through the runner in four distinct situations, each at a verified production location:
  1. **Termination mid-hold.** At the deadline the runner kills the child in the main wait loop (`src/runner.rs:2078-2095` for an exit observed after the deadline, `2100-2118` for a still-running child) or kills a sleeping version probe (`src/runner.rs:4247-4265`); a script stopped mid-hold has no observable post-hold exit status through the runner, and `deadline_failure` reports `exit_code: None`.
  2. **Late observation.** A process that exits on its own inside the last polling interval before the deadline is observed after `Instant::now() >= deadline_at` in the same wait loop (`src/runner.rs:2076-2096`, poll step `2120`) and reported as a deadline failure with `exit_code: None` without propagating the status it exited with. This polling-margin limitation applies to every budget, including 600 ms.
  3. **Pipe expiry.** When the main script exits while a descendant keeps the pipes open until the deadline, `stdout_capture.wait`/`stderr_capture.wait` (`src/runner.rs:2144-2145`) expire and the branch at `src/runner.rs:2146-2161` returns a deadline failure with `exit_code: None`; the main script's exit status is not observable through the runner.
  4. **Discarded probe streams.** `probe_backend_version` spawns probes with stderr `Stdio::null()` (`src/runner.rs:4238`) and drops captured stdout on expiry (`src/runner.rs:4250-4263`, `4274-4276`); successful output is trimmed to its first non-empty line (`src/runner.rs:4277-4282`). The version fixture `the_version_probe_cannot_change_the_executed_bytes` checks retained text (`backend_version` and the retained script bytes) rather than raw probe bytes.

  Every non-subsecond timeout execution now uses a 600 ms budget (or the existing 1 s budget where larger) with matching elapsed bounds. This is a measured improvement, not a guarantee: an immediate post-marker, pre-hold nonzero exit is observed as its exit code under those stated conditions. Phenomenon 2 applies to every budget, not just the 300 ms iteration: a process that exits inside the last polling margin (the 50 ms probe / 100 ms main polling intervals) before any deadline is reported as a deadline failure with `exit_code: None`. The three subsecond iterations of `subsecond_deadlines_are_reported_accurately` keep 300 ms, 1.5 s and 1 s because those values are the reporting under test. The two sleeping-probe fixtures cannot report a probe's own exit status as the runner result's exit code because the probe is a separate invocation whose failure falls through; their probe streams are discarded (phenomenon 4). Measured detection rates for immediate pre-hold newline, space and stderr mutations over eight serial runs per timeout execution under their stated conditions (serial measurements, not guarantees):

  | Timeout execution | newline | space | stderr | exit 43 as `Some(43)` |
  |---|---:|---:|---:|---:|
  | `deadlines::a_hanging_process_is_killed_at_the_deadline` (1 s) | 8/8 | 8/8 | 8/8 | 8/8 |
  | `deadlines::the_deadline_covers_a_sleeping_version_probe` (600 ms) | 0/8 | 0/8 | 0/8 | 0/8 (probe exit status not the runner result) |
  | `deadlines::the_deadline_covers_output_collection` (1 s) | 8/8 | 8/8 | 8/8 | 8/8 |
  | `deadlines::subsecond_deadlines_are_reported_accurately` 300 ms iteration | 8/8 | 8/8 | 8/8 | 8/8 (structural limit above) |
  | `deadlines::subsecond_deadlines_are_reported_accurately` 1500 ms iteration | 8/8 | 8/8 | 8/8 | 8/8 |
  | `deadlines::subsecond_deadlines_are_reported_accurately` 1 s iteration | 8/8 | 8/8 | 8/8 | 8/8 |
  | `deadlines::strict_transcript_failures_do_not_bypass_deadline_precedence` expired (600 ms) | 8/8 | 8/8 | 8/8 | 8/8 |
  | `snapshots::completion_observed_after_the_deadline_is_a_failure` (600 ms) | 8/8 | 8/8 | 8/8 | 8/8 |
  | `invocation_authority::every_exit_cleans_only_owned_paths` checker timeout (600 ms) | 8/8 | 8/8 | 8/8 | 8/8 |
  | `invocation_authority::every_exit_cleans_only_owned_paths` probe expiry (600 ms) | 0/8 | 0/8 | 0/8 | 0/8 (probe exit status not the runner result) |

  Every undetected newline/space/stderr case is the two sleeping-probe sites, tied to phenomenon 4 (probe stderr is discarded and stdout is lost on expiry). With the old 150 ms checker budget, an immediate post-marker exit 43 passed the test as a deadline failure (`exit_code: None`) 8/8 serial runs; with the 600 ms budget it was reported as `Some(43)` 8/8 under those stated conditions. The old 300 ms deadlines observed immediate exit 43 as `Some(43)` 8/8 in the replay; the old 200 ms snapshot site detected it 8/8 (its old assertion checked stderr before `exit_code`), and all these sites were raised to 600 ms as a measured improvement, not a guarantee. With marker creation delayed (`delay.sh`), an injected marker delay of 490 ms was still detected as exit 43 at the 600 ms checker site, while injected marker delays of 500 to 530 ms were not detected and passed as deadline failures. Those 490 ms and 500 to 530 ms figures are injected marker delays, not measured exit timestamps: per `timing.sh` the checker has not even spawned until about 50 ms into the budget, before its additional delay. The final polling interval is relative to the last actual poll: the main wait loop checks `try_wait` and then sleeps `remaining.min(100 ms)` (`src/runner.rs:2120`), so an exit during that final sleep after the last actual poll is only observed on the next `try_wait` after the deadline; this is the polling-margin limitation of phenomenon 2, which applies to every budget. Paired in-range controls: an early nonzero pre-hold exit before the hold is observed exactly with the new budgets, and altered newline/space/stderr before the deadline are asserted exactly and detected 8/8 at every main-process timeout site. Sites are marked with the four observational-exception pointers in `tests/deadlines.rs`, `tests/snapshots.rs`, and `tests/invocation_authority.rs`.
- **Bytes beyond the output cap.** `OUTPUT_CAP` bounds the retained stdout/stderr buffers; bytes past the cap are drained and discarded and flagged only via `output_truncated`, so their content is not observable. Paired in-range control: output at or below the cap (including exactly `OUTPUT_CAP`) is asserted byte-for-byte, and truncation is asserted from the flagged outcome.
- **Version-probe output that production trims.** `probe_backend_version` trims the probe's stdout and keeps only its first non-empty line, so surrounding whitespace and later lines are unobservable, and probe stderr is discarded (`src/runner.rs:4238`). Paired in-range control: the retained first-line version (`Some("fixture")`/`Some("v1")`, and `None` for an empty/silent or failing probe) is asserted exactly; the version fixture `the_version_probe_cannot_change_the_executed_bytes` checks that retained text and the retained script bytes, not the raw probe stdout bytes.
- **Capture race before suspension.** In `snapshots::completion_observed_after_the_deadline_is_a_failure`, output written by the fixture immediately before the process is stopped may not be captured, because SIGSTOP suspends the capture threads and the deadline path samples the buffers without waiting. A change to that output is missed under pinned concurrent load (16 of 60 in the spec reviewer's measurement) and noticed unpinned (60 of 60) and serial (24 of 24). A settling delay was tried and removed because it could stop the test binary indefinitely and then pass; a real fix needs confirmed suspension before the fixture completes plus a bounded independent resume safeguard, which is deferred. This limit is not claimed to be unreachable or harmless.
- **Deliberately overridden captures.** Fault-injection unit tests replace a child stream through `RunHooks::{stdout,stderr}_capture_override`, so the real child output is not observable in those runs; the injected failure and the resulting observed-only authority are asserted instead. Paired in-range control: non-overridden runs assert exact stdout/stderr bytes and a read failure in the real capture path is asserted to produce a read error and observed-only authority.

Companion controls that ran the same script to completion were attempted in R10 and removed by operator decision: the environment-variable hold control mutated process-wide test environment (unsound in parallel test binaries), and the deadline run could reuse a companion run's markers/PID files as stale evidence. Any future attempt must satisfy: no process-environment mutation; fresh evidence for every deadline run (never markers or PID files left by another run); and a deadline budget long enough to distinguish an early exit from a timeout.

## Closure at achieved scope (operator decision, R18)

U39 closed after eighteen remediation rounds without reaching zero P1/P2 from both reviewers. Rounds R16, R17 and R18 each closed the sites named by the previous verdicts and the next reviews found new P1s in the same class, a fixture command failing unnoticed, often introduced by the fix itself. The operator chose to merge the R18 tree with the open findings recorded here as residuals, carried into the R8 contract as a dedicated unit. **This unit did not meet its own zero-P1/P2 gate.** The reviewers' last verdicts on this exact tree stand: quality `NOT APPROVED — 2 P1, 2 P2` (evidence `/tmp/uqfinal7.FLmCkknj`), spec `NOT SPEC COMPLIANT — 1 P1, 2 P2` (evidence `/tmp/spec7b.s4eWObzv`, partial run `/tmp/spec7.yO1HoENC`).

### Residuals carried forward

Line numbers refer to the merged tree. All are test-harness defects; none changes production behavior.

| # | Sev | Class | Site | Defect | Reproduction | Suggested fix |
|---|---|---|---|---|---|---|
| R1 | P1 | one-shot failure masked by production retry | `tests/invocation_authority.rs:299–307, 2346–2365` | A failed `ls`/`wc`/`basename`/`touch` on the first version probe passes: production retries `-version` after `--version` fails, and the later success replaces the failed observation | `observed.sh` | the fixture retains failure evidence across probe attempts and the test asserts its absence |
| R2 | P1 | weakened probe-marker assertion, **a regression against base introduced in R18** | `tests/invocation_authority.rs:2176, 2227`; `tests/plan_binding.rs:625, 662` | Early returns added for both version arguments bypass the probe-marker write, so the assertion can miss an unauthorized probe: the checker creates both markers | `markers.sh` | restore separate probe and check marker writes; verify their controls |
| R3 | P1 | builtin `read` status unchecked | `tests/identity_binding.rs:1419` | The grouped `{ IFS= read -r from; IFS= read -r to; } || exit $?` checks only the second read; a first read that assigns the correct bytes and then returns 43 is ignored | `builtin.py` | check each read independently before using either path; correct the inventory's claim that builtin read statuses are handled |
| R4 | P2 | retained-evidence survivor | `src/runner.rs:5203, 5239–5255` (`runner::tests::final_decision_after_expiry_is_a_failure`) | Reuses its seam plan and probe marker for the real-clock case; the second probe's failed `touch` is not detected even when both version attempts fail, and `real.backend_version` changes from `Some("fixture 1")` to `None` | `replay.sh`, `obs.sh` | a fresh probe marker for the real-clock execution and an assertion on the retained version, or an independent fixture |
| R5 | P2 | exit-97 helper placed after the prologue | `tests/execution_receipt.rs:49`; `tests/report_summaries.rs:366`; `tests/report_attribution.rs:89`; `tests/invocation_authority.rs:2069` | Output commands before the helper can fail on a full disk and return 0, 0 and 1 instead of 97 | `prologue.sh` | put the helper first; guard the output commands |
| R6 | P2 | intentional non-zero fixture not enumerated or guarded | `tests/invocation_authority.rs:2069` (`silent_success_and_negative_version_fallback_are_nonfatal`) | The probe deliberately exits 1 on `--version`; its two `printf` commands can fail after writing correct bytes and still exit 0 | `fallback.py` | guard both output commands; enumerate as a probe-only intentional non-zero fixture (fourteen in total) |
| R7 | P2 | portability assumptions, **introduced in R17/R18** | `tests/invocation_authority.rs:2354, 2588, 2613, 2636`; `tests/deadlines.rs:367, 391`; `tests/execution_receipt.rs:847, 878, 2390` | The strict numeric check rejects space-padded `wc -l` output (BSD style); unconditional `pipefail` assumes a shell that supports it | `observed.sh` | tolerate valid padding; simplify the duplicated polling and counting; make `pipefail` conditional |

R2 deserves priority in the carrying unit: relative to base `b4f40b8` it weakens an assertion that held before U39. R7 was modelled, not reproduced on a shell lacking `pipefail`.

### Achieved and independently confirmed on this tree

- The four contract items: owned fixture roots through `OwnedFixtureDir` with sentinel survival (markers 996/996 native, 964/964 non-Linux Unix, 183/183 non-Unix); failed-read propagation for the 1,110 `cat` sites, 135 Python sites, `grep`, `cp`, `ls`, `wc`, `basename`, `head`, `tr` and `sed` in the sweep modes; the writer-issued certificate of exactly 377 bytes (sha256 `e1c034862e1612b0ded1eba9c050d1d066af98538b196200fc367cb1d9e0dbbb`); non-Unix and non-Linux Unix projections with Clippy over all targets and full suites.
- Reviewer sweeps on this tree: quality 14/14 matrix commands; spec 7,134 of 7,175 sweep jobs detected with 41 survivors, 40 of them the documented exceptions reproduced serially and one the residual R4.
- Orchestrator on this tree: native gates 26/26, projection gates 8/8 (1,868 tests, zero prover runs), failed-read gate 101 and 101 against a floor of 101, mutation ledger 24/24 with zero compile failures or aborts. Suites: default 570/0/1, `amari` 579/0/1, all features 579/0/1, workspace 2353/0/13; odd `TMPDIR` shapes 301/301 binaries.
- The orchestrator's gates were fully green on the R16, R17 and R18 trees while reviewers failed each of them. That gate set does not exercise the failed-read class beyond the coarse `cat` mode; only the reviewers' per-read sweeps do. Any successor must run a per-read sweep, not rely on these gates.

### Constraints on the carrying unit

- A fixture command that fails once must be noticed even when a later attempt succeeds: persist failure evidence in the fixture and assert its absence, rather than relying on an exit code that a retry can replace.
- Every fixture with an intentional non-zero exit needs the failure helper defined before any other command, and probe-only intentional exits count.
- Shell builtins that read (`read`) are read sites.
- No new shell option without a guard (`pipefail`), and parsed command output must accept the padding other platforms produce.
- No stop/continue protocol between processes without confirmed suspension before the fixture completes and a bounded independent resume; see the capture-race limit above.
- A dynamic inventory by instrumented run is sound for commands that execute; it is not exhaustive over retries or unexecuted branches, and it cannot see builtins.
