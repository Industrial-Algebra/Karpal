# Plan — karpal-verify unit U14: deadlines, draining, path errors, summaries (crate 10, R3 fixes for P1 #12; P2 #23, #24, #25)

Unit of `audit-0.10-karpal-verify-plan.md` (revised plan: PR #194 triage 7720078465 §3). Fixes R3 findings 12, 23, 24, 25 and their CHANGELOG lines (finding 27), plus two test-hygiene leaks observed while gating (temp directories never removed).

Depends on: the U13 merge (`fff3eed`), which already carries U10–U13. It is the last unit of the R3 fix round; nothing runs in parallel with it. `src/runner.rs` is now free (U10's snapshot, U11's transcript recomputation and the probe's busy-retry are merged); this unit owns the wait/collect loop and the probe's deadline from here on.

## Oracle (binding)

- `/tmp/verify-r3-astra-evidence/probe/u14.rs` — copy into `karpal-verify/tests/` of a `git archive` of the branch, run with `R4=<scratch dir>`:
  `R4=$PWD/r4 RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --test u14 -- --nocapture`.
  Baseline at `fff3eed` (`/tmp/verify-r3-astra-evidence/probe/u14-base/u14.log`, 2026-12-16):
  - `deadline_probe`: deadline 300 ms → **`status=Unsat trusted_success=true elapsed=1.31s`** (a fixture sleeping 1.2 s on `--version`).
  - `inherited_pipe`: deadline 300 ms → **`status=Unsat trusted_success=true elapsed=3.02s`** (a grandchild holds the output pipe).
  - `volume`: 2 MiB of spaces then `unsat`, deadline 1 s → **`status=Failure stdout_len=0 stderr="deadline exceeded after 1s"`**.
  - `subsecond`: deadline 300 ms → **`stderr="deadline exceeded after 0s"`**.
  - `full dry`: **`failure_count=1 failed_backends=["kani:law", "lean:Demo"]`** with nothing executed.
  - `sat row`: an executed SMT `Failure` → **`failure_count=1 failed_backends=["kani:law", "lean:Demo"]`** (no `smt:` entry).
  After this unit: `deadline_probe` and `inherited_pipe` → `Failure`, `trusted_success=false`, `exit=None`, elapsed < 1 s, stderr starting `deadline exceeded after 300ms`; `volume` → finishes under its deadline with `exit=Some(0)` and `stdout_len >= 2097152`; `subsecond` → `deadline exceeded after 300ms`; `full dry` → `failure_count=0 failed_backends=[]` (and `unrun_count()` reads 1 — pinned by test 11, not printed by the probe, which must compile on both sides); `sat row` → `failed_backends=["smt:law"]`.
- `/tmp/verify-r3-astra-evidence/probe/r3.rs` (the `u13-base` copy, call sites already adapted) test `paths`: baseline `custom dir panic=true, command panic=true` → both `false` (the probe's own fixture error after those booleans is pre-existing and out of scope).

## Operator directives (binding)

- **A deadline bounds the whole execution.** The clock starts when `LocalProcessRunner::run` is entered: the version probe (including its busy-executable retry), the spawn, the wait and the output collection all draw on the same budget. Expiry kills the child and returns `Failure`; nothing after expiry may turn the run into a trusted success, and no subprocess work may outlive the run's result by more than the time it takes the kernel to reap the child.
- **Output is drained while the child runs**, both streams concurrently, into bounded storage; a bounded stream is reported, never silently cut.
- **A path the library cannot represent is a typed error at every entry point** — never a panic: layout validation, artifact writing, session reports, plan construction.
- **A summary says what happened:** executed failures, planned-but-unrun, and successes are three different counts; `failed_backends` names every executed backend that did not finish as a trusted success, in report order.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line each. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at `fff3eed`; verify each line before relying on it)

- `karpal-verify/src/runner.rs:424` `LocalProcessRunner::run`: `:510–511` runs `probe_backend_version` (a blocking `command.output()` per attempt, `:1123–1152`, plus the 1 s busy retry) **before** `let started = Instant::now()` at `:531`; the loop `:532–576` polls `try_wait` every ≤ 100 ms without reading the pipes; `:578` `child.wait_with_output()` reads both pipes only after the child exits — a child (or grandchild) that fills or holds the pipe blocks there with no deadline; `:546–547` formats the deadline with `as_secs()` ("after 0s" for 300 ms). On expiry `stdout`/`stderr` are returned empty.
- `karpal-verify/src/report.rs:200–235`: `success_count` counts `succeeded()`; `failure_count = obligation_count − success_count`, so a dry run (`result: None`) has `failure_count == obligation_count`; `failed_backends()` lists Kani and Lean results only (`kani:<name>`, `lean:<module>`), never the SMT `result`; `is_success = failure_count == 0 && failed_backends.is_empty()`. JSON (`to_json`, `:236+`) and markdown summaries carry `success_count`/`failure_count` only.
- `karpal-verify/src/artifact.rs:588–595` `check_root_utf8` checks `layout.root` only; called at `:329` (`dry_run_bundle_artifacts`) and `:460` (`write_bundle_artifacts`). A UTF-8 root with a non-UTF-8 `smt_dir` passes the check and then panics in plan construction.
- `karpal-verify/src/command.rs:346–350` `path_to_string` is `path.to_str().expect("verification command path must be UTF-8")`; it is called by `InvocationPlan::smt` (`:199`), `::lean` (`:220`), `::kani` (`:302`) and by `working_directory_for`'s consumer, so a non-UTF-8 script, module, harness or working directory panics — from `artifact.rs:348/373/401/474/498/525` and therefore from `VerificationSession::dry_run_report` (`session.rs:108–120`), which maps `ArtifactError`s into `io::Error` but cannot map a panic.
- `karpal-verify/tests/deadlines.rs` asserts `elapsed < 5 s` (`:48`) and `stderr.contains("deadline exceeded after 1s")` for a 1 s deadline (`:54`); it must keep passing unchanged.
- Hygiene: `karpal-verify/tests/common/sh.rs:31–32` (`ROOT.get_or_init(..)`) creates `/tmp/karpal-verify-<pid>/` per test process and never removes it (390 stale dirs on the gating machine after one round); `karpal-verify/tests/identity_binding.rs:64` creates `karpal-verify-u10-<name>-<pid>/` dirs and removes only some of them.

## Design (binding)

### 1. One deadline for the whole execution (`src/runner.rs`)

- `run` records `started = Instant::now()` as its **first** statement and derives `deadline_at = started + per_process`. Every bounded step takes the remaining time `deadline_at.saturating_duration_since(Instant::now())`.
- `probe_backend_version(executable, working_directory, remaining: Duration)` spawns each attempt and polls it with the same remaining budget; an attempt that has not exited when the budget is spent is killed and the probe returns `None` (the run then continues only if time remains, which it does not — the run returns the deadline `Failure`). The busy-executable retry (`BUSY_EXECUTABLE_*`) also stops at the deadline.
- The main wait keeps its polling shape but measures against `deadline_at`, not against a clock started after the probe.
- Output collection is part of the budget (§2): if the pipes are still open at `deadline_at` after the child exited, the run is the deadline `Failure`.
- On expiry: `child.kill()` + `child.wait()`, readers dropped/detached (§2), and the result is `status: Failure, exit_code: None, stdout/stderr: what was collected so far, backend_version: whatever the probe returned, smt_output/lean_output: None`, with `stderr` ending in `deadline exceeded after <D>` (`<D>` per §3). The existing empty-output behaviour on a *spawn* error is unchanged.
- `ExecutionResult::is_trusted_success` is unchanged; a deadline result is never a trusted success because its status is `Failure`.

### 2. Concurrent, bounded draining (`src/runner.rs`)

- Immediately after `spawn`, stdout and stderr are each moved into a reader thread that reads in 64 KiB chunks into a `Vec<u8>` until EOF, appending while `len() < OUTPUT_CAP` (`pub const OUTPUT_CAP: usize = 4 * 1024 * 1024`) and, past the cap, continuing to read and **discarding**, counting discarded bytes in `AtomicUsize`s (or returning the count at join).
- After the child exits (observed by the polling wait) the run joins both readers; a reader that has not finished by `deadline_at` means the deadline result of §1.
- `ExecutionResult` gains `pub output_truncated: bool` (breaking: every struct-literal construction updates; CHANGELOG line). It is `true` iff either stream discarded bytes. The bytes are **not** altered — no marker is injected into `stdout`/`stderr`, because both feeds are parsed by trust (`SmtOutput::non_response_lines`, `LeanOutput::malformed_lines`); a truncated SMT stdout therefore fails the strict grammar and stays untrusted, which is the intended fail-closed behaviour.
- If the deadline expires while a grandchild still holds a write end, the reader threads are detached (they end when the last write end closes); the run's result does not wait for them. Document this in the method doc.
- `stdout`/`stderr` continue to be produced by `String::from_utf8_lossy` over the collected bytes.

### 3. Accurate deadline text (`src/runner.rs`)

`fn format_deadline(d: Duration) -> String`: whole seconds → `"{s}s"`; whole milliseconds → `"{ms}ms"`; otherwise `format!("{d:?}")` (Rust's `Duration` Debug, e.g. `1.5s`, `300.5ms`). The message is `deadline exceeded after {D}`. `deadlines.rs`'s existing `after 1s` assertion keeps holding.

### 4. Typed path errors (`src/artifact.rs`, `src/command.rs`, `src/session.rs`)

- `ArtifactLayout::validate(&self) -> Result<(), ArtifactError>` checks `root`, `smt_dir`, `lean_dir`, `kani_dir`; `root` non-UTF-8 → `ArtifactError::NonUtf8Root` (unchanged), a non-UTF-8 subdirectory → new `ArtifactError::NonUtf8Dir { field: &'static str }` (Display: `"artifact {field} is not valid UTF-8"`). `dry_run_bundle_artifacts` and `write_bundle_artifacts` call `validate()` where they call `check_root_utf8` today; `check_root_utf8` is removed.
- `InvocationPlan::{smt, lean, kani}` return `Result<Self, InvocationError>`; new `pub enum InvocationError { NonUtf8Path { role: &'static str, path: PathBuf } }` (Display: `"verification {role} is not valid UTF-8: {path:?}"`) with roles `"script"`, `"module"`, `"harness"`, `"working directory"`. `path_to_string` becomes `fn path_to_string(path: &Path, role: &'static str) -> Result<String, InvocationError>`; no `expect` remains on a path.
- `artifact.rs`'s six plan-construction sites propagate through a new `ArtifactError::Invocation(InvocationError)`; `VerificationSession::dry_run_report`/`verify_report` map it into `io::Error` as they already map every `ArtifactError`. No `catch_unwind` is needed anywhere: a panic is a test failure.

### 5. Summaries distinguish executed, unrun and failed (`src/report.rs`)

- `ObligationReport::unrun(&self) -> bool` (`result.is_none()`); `VerificationReport::{executed_count, unrun_count}` added; `failure_count` = number of **executed** obligations whose SMT result is not a trusted success (a dry run has `failure_count == 0`, `unrun_count == obligation_count`); `success_count` unchanged.
- `failed_backends()` returns, in report order, `"smt:<obligation_name>"` for every executed SMT result that is not a trusted success, then `"kani:<obligation_name>"` for every executed Kani result that is not a trusted success, then `"lean:<module>"` as today — one list, every executed backend. `failed_backend_details() -> Vec<BackendFailure { backend: &'static str, obligation_id: Option<usize>, name: String }>` carries the position for consumers that need it.
- `is_success()` = `unrun_count == 0 && failure_count == 0 && failed_backends().is_empty()`.
- `to_json()` and the markdown summary add `unrun_count` (JSON: `"unrun_count":N`; markdown: `unrun=N`) next to `success_count`/`failure_count`. Goldens under `tests/golden/` are regenerated **only** by running the exporter, and the diff must consist of the added field.

### 6. Test hygiene

- `tests/common/sh.rs`: `data_file` keeps its per-process directory; add `pub fn cleanup()` that removes it, and every test that calls `data_file` calls `sh::cleanup()` on **every** exit path (a `Drop` guard type `sh::DataDir` returned alongside the path is acceptable).
- `tests/identity_binding.rs`: every `karpal-verify-u10-*` directory is removed at the end of its test, on every exit path.

### 7. CHANGELOG

One line each: the deadline covers probe + wait + collection (breaking: deadline results may carry partial output and `output_truncated`); `ExecutionResult::output_truncated` (breaking); deadline text subsecond-accurate; `InvocationPlan::{smt, lean, kani}` return `Result` and `InvocationError` is new (breaking); `ArtifactLayout::validate` + `ArtifactError::{NonUtf8Dir, Invocation}` (breaking: new enum variants); summaries (`unrun_count`, SMT in `failed_backends`, `is_success` false when nothing ran).

## File list

In scope: `karpal-verify/src/{runner,report,artifact,command,session}.rs`, `karpal-verify/src/lib.rs` (re-exports of `InvocationError`, `OUTPUT_CAP`, `BackendFailure` only), `karpal-verify/tests/{deadlines,runner_policy,identity_binding,paths (new),report_summaries (new),backend_serialization,transcript_authority,artifact_identity,plan_binding,json_validity}.rs` (the last six: `output_truncated` in struct literals and the `Result` plan constructors only), `karpal-verify/tests/common/{mod,sh}.rs`, `karpal-verify/tests/golden/verification_report.{json,md}` (regenerated per §5), `karpal-schubert-types/src/verification.rs` (**only** if it constructs `ExecutionResult`/`InvocationPlan` literals — report before editing), `CHANGELOG.md`.

Out of scope: `obligation.rs`, `smt.rs`, `lean.rs`, `kani.rs`, `trust.rs`, `gpu.rs`, `bundle.rs`, `karpal-verify-derive`. If a file outside the list breaks, do not edit it — report the file, line and error verbatim.

## Tests (by name; through the public API)

In `tests/deadlines.rs`:
1. `the_deadline_covers_a_sleeping_version_probe` — fixture sleeps 1.2 s on `--version`/`-version` then prints `unsat`; deadline 300 ms → `Failure`, `trusted_success() == false`, `exit_code == None`, stderr ends with `deadline exceeded after 300ms`, wall clock < 1 s.
2. `the_deadline_covers_output_collection` — fixture prints `unsat` and leaves `(sleep 1.5) &` holding stdout; deadline 300 ms → as in 1, wall clock < 1 s.
3. `a_large_output_does_not_stall_a_successful_run` — fixture writes 2 MiB of spaces then `unsat`; deadline 1 s → finishes, `exit_code == Some(0)`, `stdout.len() >= 2_097_152`, `output_truncated == false`, no deadline text.
4. `output_beyond_the_cap_is_drained_and_reported_truncated` — fixture writes `OUTPUT_CAP + 1 MiB` of spaces then exits 0; deadline 1 s → finishes, `exit_code == Some(0)`, `output_truncated == true`, `stdout.len() <= OUTPUT_CAP`, `stderr` carries no deadline text.
5. `subsecond_deadlines_are_reported_accurately` — `sleep 2` fixture: 300 ms → `after 300ms`; 1500 ms → `after 1.5s`; 1 s → `after 1s`.

In `tests/paths.rs` (new):
6. `a_non_utf8_root_is_a_typed_error_from_every_entry_point` — root ending in byte `FF`: `dry_run_bundle_artifacts` and `write_bundle_artifacts` → `Err(NonUtf8Root)`; `VerificationSession::new(.., bad_root, ..).dry_run_report()` → `Err(io::Error)` whose `to_string()` contains `not valid UTF-8`; nothing panics.
7. `a_non_utf8_subdirectory_is_a_typed_error` — `smt_dir` (then `lean_dir`, `kani_dir`) carrying byte `FF` → `Err(ArtifactError::NonUtf8Dir { field })` with the right `field` from both artifact functions, and an `Err` (no panic) from the session.
8. `plan_builders_reject_non_utf8_paths` — `InvocationPlan::{smt, lean, kani}` with a non-UTF-8 path → `Err(InvocationError::NonUtf8Path { role, .. })` with role `"script"`/`"module"`/`"harness"`; a UTF-8 file inside a non-UTF-8 directory → role `"working directory"`.
9. `artifact_plans_propagate_invocation_errors` — `write_bundle_artifacts` on a layout whose `kani_dir` is non-UTF-8 → `Err(ArtifactError::Invocation(_))`.

In `tests/report_summaries.rs` (new):
10. `a_failed_smt_execution_is_a_failed_backend` — one obligation, SMT `Failure` → `failure_count() == 1`, `failed_backends() == ["smt:law"]`, `failed_backend_details()[0].obligation_id == Some(0)`.
11. `a_dry_run_runs_nothing_and_fails_nothing` — `dry_run_report` of a one-obligation bundle → `unrun_count() == 1`, `executed_count() == 0`, `failure_count() == 0`, `failed_backends().is_empty()`, `is_success() == false`; `to_json()` contains `"unrun_count":1`; the markdown summary contains `unrun=1`.
12. `failures_are_listed_in_report_order` — three obligations (SMT fails on 0 and 2, Kani fails on 1) and a Lean module failure → `["smt:law0", "kani:law1", "smt:law2", "lean:Demo"]`.
13. `a_truncated_smt_stdout_is_not_trusted` — an `ExecutionResult` whose `stdout` was cut mid-response and `output_truncated == true` → `is_trusted_success() == false`.

Existing: `deadlines.rs::a_hanging_process_is_killed_at_the_deadline` (text `after 1s`) and every `runner_policy.rs`/`transcript_authority.rs` test unchanged in meaning.

## Mutants (each must die by test; a compile failure is not a kill)

`clock_starts_after_probe` (`started` moved below the probe), `probe_ignores_remaining` (probe polls without a bound), `collection_unbounded` (reader join not checked against `deadline_at`), `output_not_drained` (readers removed, `wait_with_output` restored), `cap_not_enforced` (append past `OUTPUT_CAP`), `truncated_flag_never_set`, `deadline_text_seconds_floor` (`as_secs()` restored), `failure_count_counts_unrun` (`obligation_count − success_count` restored), `failed_backends_omits_smt`, `is_success_ignores_unrun`, `layout_validates_root_only`, `plan_path_panics` (`expect` restored in `path_to_string`), `summaries_omit_unrun` (`unrun_count` not written).

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u14-<N>`, advanced on every retry)

bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u14-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo build --no-default-features -p karpal-verify > "$G/nodef-touched.log" 2>&1; rc=$?; grep -E "^error" "$G/nodef-touched.log" | head -5; echo "nodef-touched.log exit=$rc"; exit $rc'

The commit is made only after all eight echoed exit lines read `0`.

## Report

The report names, per finding (12, 23, 24, 25), the tests that pin it and the oracle line that flipped (paste the `U14 …` lines); states the mutation result as test-kills vs compile-kills vs survivors with the killing test for each; lists every call site updated for `output_truncated` and the `Result` plan constructors, and any file outside the File list that broke (verbatim error, not edited).
