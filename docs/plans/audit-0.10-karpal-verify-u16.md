# Plan — karpal-verify unit U16: report consumption checks every slot the same way (crate 10, R4 fixes for P1 #3, #4, #5; P2 #12, #14, #15)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 3, 4, 5, 12, 14, 15 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and the `CHANGELOG.md` lines they imply. Base: the tip that contains U15 (export-derived `PlanBinding`, `certificate_for(position, obligation)`); read `docs/plans/audit-0.10-karpal-verify-u15.md` §4 first — this unit consumes that API and adds none to it. Runs in parallel with U17 (`runner.rs` trust and parsers, `json.rs`) on disjoint files.

## Oracle (binding)

1. The reviewer's probe, replayed against **your** HEAD from a scratch `git worktree add --detach /tmp/u16-scratch <your HEAD>`: `bash /tmp/verify-r4-astra-evidence/probe.sh` (prints `results.XXXXXX`; lines in `probe.log`/`process.log`). Use the adapted probe `/tmp/verify-r4-astra-evidence/probe/u15-r4-adapted.rs` as your starting copy (copy it over `r4.rs` in a **local, uncommitted** edit of `probe.sh`'s source — never edit the evidence directory's originals; save yours as `/tmp/verify-r4-astra-evidence/probe/u16-r4-adapted.rs` and state every adaptation). Baseline at `98abe9b` (`results.Ul2aK3/`, re-confirmed `results.HKKNGm/`):
   - `kind success=true counts(ok/fail/unrun)=2/0/0 failed=[] module_cert=true rowcerts=[(true, true)]` — row 2's SMT result in row 1's Kani slot, an SMT result in the Lean slot: accepted (R4 #5).
   - `mismatched success=false counts(ok/fail/unrun)=0/1/0 failed=[] module_cert=true rowcerts=[(true, true)]` — a failed row lists no failed backend and serializes SMT `trusted:true` (R4 #5).
   - `no_position success=true …` — succeeds without the SMT plan's obligation id. **This stays `success=true` and that is now correct**: the position comes from the export-derived binding, not the caller's id (claim correction of R4 #5's third scenario; say so in the report).
   - `actual_unbound success=true counts(ok/fail/unrun)=1/0/0 failed=[] module_cert=false rowcerts=[(false, false)]` — an unbound local check promotes a false row and the external tier (R4 #3). `normal_unbound` (through `execute_report`) rejects the same plan.
   - `empty_unbound success=true counts(ok/fail/unrun)=0/0/0 failed=[] module_cert=true rowcerts=[]` — an unbound module certifies (R4 #4).
   - `reversed success=true counts(ok/fail/unrun)=2/0/0 failed=[] module_cert=true rowcerts=[(true, true), (true, true)]` — Lean batch `[alpha,beta]` with single-statement plans for `[beta,alpha]` succeeds with `beta → M.alpha` (R4 #12).
   - `empty_dry success=true counts(ok/fail/unrun)=0/0/0 failed=[] module_cert=false rowcerts=[]` — nothing ran and CI passes (R4 #14).
   - `partial_dry success=false counts(ok/fail/unrun)=0/1/1 failed=["smt:beta", "kani:beta"] module_cert=false rowcerts=[(false, false), (false, false)]` — missing plans reported as executed failures (R4 #15).
   - `relabel success=true counts(ok/fail/unrun)=1/0/0 failed=[] module_cert=true rowcerts=[(true, true)]`.
2. The reviewer's `more.py` mutant `assume_wrong_slot` (removes the row's kind guard in `succeeded()`; "all 269 tests still pass" at `98abe9b`): copy the edit into your mutation self-check under the name below.

After this unit the adapted probe prints (quote the exact lines):
- `kind success=false` — every mis-slotted result is a failure of the row where it was found, with reason `kind`; `failed` lists both rows' affected backends.
- `mismatched success=false counts(ok/fail/unrun)=0/1/0 failed=["smt:<row>", "kani:<row>", "lean:<row>"] …` — every wrong-subject slot of the row is listed, no suppression between a row's slots — and the serialized report shows `trusted:false` with its reason for each (`mismatched.json`/`.md` in the results dir). The module's shared Lean result is not listed again when rows already list a Lean failure; with zero rows it is (`lean:<module>`).
- `no_position` unchanged (`success=true`).
- `actual_unbound success=false` with `failed=["smt:<row>"]` (reason `unbound`); `normal_unbound` unchanged (`success=false`).
- `empty_unbound module_cert=false success=false`.
- `reversed success=false` with the relabelled rows failing (reason `statement`), `module_cert=false`.
- `empty_dry success=false`.
- `partial_dry success=false counts(ok/fail/unrun)=0/0/2 failed=[] module_cert=false`.
- `relabel success=false` (if U15 already made it so, say so; it must not regress).
- `cache`/`contradictory cache` are U17's (transcript trust); do not change their outcome here beyond listing what the trust decision says.

## Operator directives (binding)

- **One check per slot, used everywhere.** Whether a result may count for a row is decided once — kind, binding, position, statement, artifact, then status — and that decision feeds `succeeded()`, the failure list, the renderers and the aggregate. No consumer looks at the transcript without looking at the subject.
- **Nothing absent is a failure; nothing mis-slotted is a missing plan.** A row whose plan of a kind is absent is *unrun*. A plan found in a row it does not belong to is a *wrong-slot failure of the row where it was found*, and the row it does belong to is *unrun*.
- **The module is checked independently of the rows.** The module certificate requires a trusted transcript, a module binding, the **entire ordered theorem digest list equal to the bundle's**, and the observed artifact digest equal to the binding's — with zero rows as with many.
- **Something must run.** `is_success` is false when nothing executed; the docs and CHANGELOG say so and the tests pin it.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at your base; verify each line before relying on it)

- `karpal-verify/src/report.rs:62–79` (`ObligationReport::succeeded`): kind guard on the SMT slot only, caller's `obligation_id` as position, `certificate_for(..).is_ok()` only when a binding is present (U15 closed the unbound waiver here); `:243–282` (`failed_backend_details`): transcript-only (`!is_trusted_success()`), no subject check, no reason; `:291` (`is_success`): `unrun == 0 && failures == 0 && failed_backends.is_empty()` — true when nothing ran; `:536–565` (`evaluate_slot`): kind, caller id, then `certificate_for`; `:568–660` (`execute_report`): plans found through `ArtifactBatch::plan(kind, id)` by the row index; a plan of another row found there becomes `wrong_slot_plan(..)` — an executed failure; a missing plan becomes `(None, None)`; `:676–760`: the module block; `:805–835` (`certificate_for_module`): transcript and theorem count only; `:930–945`, `:1080–1090`, `:1170–1180`: test-side `ExecutionResult` literals.
- `karpal-verify/src/amari.rs:362–380`: the external tier is granted on `candidate.succeeded()`.
- `karpal-verify/src/artifact.rs`: `ArtifactBatch::plan(kind, id)` matches `plan.obligation_id == Some(id)`; `ArtifactBatch::records`.
- `karpal-verify/tests/report_summaries.rs`, `tests/plan_binding.rs`, `tests/json_validity.rs`, `tests/backend_serialization.rs`, `tests/transcript_authority.rs` (the `cache` test is U17's — do not touch it): the existing consumption tests; adapt them to the new evidence, never delete.

## Design (binding)

### 1. One slot check (`report.rs`)

```rust
/// Why an execution result does or does not count for the row it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotCheck {
    Absent,                      // no plan of this kind for this row: unrun
    DryRun,                      // executed by a dry runner: unrun
    WrongSlot(String),           // kind | position | statement | artifact — a failure of this row
    Unbound,                     // a failure of this row (reason "unbound")
    Failed,                      // status Failure after the subject checks: a failure
    Untrusted,                   // ran, subject right, transcript not trusted: a failure
    Certified(Certificate),      // the only evidence that counts
}
pub fn check_slot(result: Option<&ExecutionResult>, kind: CommandKind, position: Option<usize>, obligation: &Obligation) -> SlotCheck
```
Order, and nothing else: `None` → `Absent`; `status == DryRun` → `DryRun`; `plan.kind != kind` → `WrongSlot("kind")`; `plan.binding.is_none()` → `Unbound`; for SMT/Kani `binding.position() != position` (position is the row index), for Lean `binding.position().is_some()` → `WrongSlot("position")`; `certificate_for(row, obligation)`: `Err(Mismatch{..})` → `WrongSlot("statement")`, `Err(ArtifactMismatch{..})` → `WrongSlot("artifact")`, `Err(Invalid(e))` → `WrongSlot("invalid: {e}")`, `Err(Unbound)` → `Unbound`; `status == Failure` → `Failed`; `is_trusted_success()` false → `Untrusted`; otherwise `Certified(cert)` (the certificate from step 4 of U15 §4).

### 2. Row consumption

- `ObligationReport::succeeded()` is `matches!(self.smt_check(), SlotCheck::Certified(_))`; add `pub fn smt_check(&self) -> SlotCheck`, `kani_check`, `lean_check` (computed from the stored results, the row's index and its obligation — the report stores `obligation_id`, which **is** the position). `certificate`, `kani_certificate`, `lean_certificate` are `Some` exactly when the check is `Certified`.
- `failed_backend_details()`: for every row and every slot whose check is `WrongSlot(reason) | Unbound | Failed | Untrusted`, one `BackendFailure { backend, obligation_id, name, reason }` — `reason` is a new public `String` field (breaking struct change; CHANGELOG): the `WrongSlot` text, `unbound`, `failed`, or `untrusted`. `failed_backends()` stays `"{backend}:{name}"`.
- `execute_report`: find each row's plans as today, but a bound plan whose `binding.position()` is not this row is **not executed**: it is recorded as `WrongSlot("position")` for this row (a failure) with `artifact_digest_at_execution: None`, and the row it names is left `Absent` for that kind. A plan absent for a row is `Absent` → the row is unrun for that kind (`unrun_count` counts it; no failure). `wrong_slot_plan` is removed if nothing else uses it.
- Renderers (`to_json`, `to_markdown`, the per-obligation renderers): `trusted` is `true` only for `Certified` slots; each failure line carries its reason; a row that is unrun says so.

### 3. Module consumption

`certificate_for_module(result, module_name, artifact_path, bundle: &ObligationBundle) -> Result<Option<Certificate>, ModuleCheck>` is too much API — keep `Option<Certificate>` and add `pub fn module_check(result: Option<&ExecutionResult>, bundle: &ObligationBundle) -> SlotCheck` (same enum): `Absent`/`DryRun` as rows; `plan.kind != Lean` or `binding.position().is_some()` → `WrongSlot("position")` (a module slot holding a single-statement plan); `binding.is_none()` → `Unbound`; `binding.statement_digests() != bundle.obligations().iter().map(Obligation::digest).collect::<Result<Vec<_>,_>>()?` (entire ordered vector) → `WrongSlot("statement")`; `artifact_digest_at_execution != binding.input_digests()[0]` → `WrongSlot("artifact")`; `Failure` → `Failed`; untrusted → `Untrusted`; else `Certified(module certificate)` built as today. `ModuleReport::certificate` is `Some` exactly when `module_check` is `Certified`; add `pub fn module_check(&self) -> SlotCheck` on `VerificationReport`. The check runs whether or not the bundle has rows.

### 4. Aggregate

`VerificationReport::is_success()` = `self.executed_count() >= 1 && self.unrun_count() == 0 && self.failure_count() == 0 && !matches!(self.module_check(), WrongSlot(_) | Unbound | Failed | Untrusted)`. Its doc comment and `README`/book text under `karpal-verify/` that describe the formula say "at least one execution" (if `book/` mentions it, report the path — do not edit outside the File list). `amari.rs` keeps granting the external tier on `succeeded()`; with §2 that is now subject-checked — add no new logic there.

### 5. CHANGELOG

One contiguous block of `karpal-verify —` bullets immediately after the U15 block in `### Changed (0.10 audit)`: `SlotCheck` and `check_slot`/`module_check` (new); `ObligationReport::{smt_check, kani_check, lean_check}`, `VerificationReport::module_check` (new); `BackendFailure::reason` (breaking struct change); the row-routing rule (mis-slotted plans fail the row where found; missing plans are unrun); the module rule (binding, whole ordered digest list, observed artifact digest, zero rows included); `is_success` requires at least one execution.

## File list

`karpal-verify/src/report.rs`, `karpal-verify/src/amari.rs` (only if a signature forces it — say so), `karpal-verify/src/artifact.rs` (only `ArtifactBatch::plan` if §2 needs a binding-aware lookup), `karpal-verify/tests/report_summaries.rs`, `karpal-verify/tests/plan_binding.rs`, `karpal-verify/tests/json_validity.rs`, `karpal-verify/tests/backend_serialization.rs`, `CHANGELOG.md`, `/tmp/verify-r4-astra-evidence/probe/u16-r4-adapted.rs`. If a file outside this list breaks, do **not** edit it — report the failure verbatim and stop.

## Mutants (each must die by test; a compile failure is not a kill)

1. `assume_wrong_slot` (the reviewer's) — remove the kind guard in `succeeded()`.
2. `unbound_promotes_row` — `Unbound` counts as `Certified` for the SMT slot.
3. `position_from_caller_id` — use `plan.obligation_id` instead of `binding.position()`.
4. `module_rows_only` — skip `module_check` when the bundle has no rows.
5. `module_membership` — compare the module's digest list by membership instead of ordered equality.
6. `missing_plan_is_failure` — `Absent` becomes `Failed`.
7. `misplaced_plan_executed` — a plan whose binding names another row is executed for this row.
8. `nothing_ran_passes` — drop the `executed_count() >= 1` conjunct.
9. `failure_without_reason` — `failed_backend_details` skips the reason (empty string) for `WrongSlot`.
10. `renderer_trusts_transcript` — `to_json` reports `trusted:true` from `is_trusted_success()` instead of the check.

## Tests (names are the contract; exact values, never only `is_ok`/`is_err`)

In `karpal-verify/tests/report_summaries.rs` (or `plan_binding.rs` where a bound plan from real artifacts is needed):
- `a_result_in_the_wrong_backend_slot_fails_that_row` — two-row batch via `write_bundle_artifacts`; put row 1's SMT result in row 0's `kani_result` and an SMT result in `lean_result`; `succeeded()` false for row 0, `failed_backend_details()` contains `{backend:"kani", obligation_id:Some(0), reason:"kind"}` and `{backend:"lean", obligation_id:Some(0), reason:"kind"}`; `to_json()` shows `"trusted":false` for both; `is_success()` false.
- `an_unbound_result_fails_its_row_in_public_consumption` — assign an unbound local check (trusted transcript, same position) to a false row's SMT slot of a dry report: `succeeded()` false, reason `unbound`, `amari` external tier not granted (assert through `karpal-verify/src/amari.rs`'s public function if one exposes the tier; otherwise state why not and pin `succeeded()` only).
- `a_misplaced_plan_fails_the_row_where_it_is_found_and_leaves_its_own_row_unrun` — `execute_report` with a batch whose SMT plan for row 1 carries `binding.position == Some(0)`: the plan is never run (observing runner), row 1 has `reason:"position"`, row 0 is unrun for SMT, counts `0/1/1`.
- `a_missing_plan_is_unrun_not_failed` — remove beta's SMT and Kani plans from a two-row batch, `DryRunner`: counts `0/0/2`, `failed_backend_details().is_empty()`, `is_success()` false.
- `an_unbound_module_yields_no_certificate_with_or_without_rows` — empty bundle, module plan with `binding: None`, clean Lean transcript: `module_check() == Unbound`, `ModuleReport::certificate.is_none()`, `is_success()` false; same with two rows.
- `the_module_binding_must_list_the_bundle_in_order` — `execute_report` on a Lean batch exported from `[alpha, beta]` combined with single-statement plans for `[beta, alpha]`: `module_check() == WrongSlot("statement")`, no row certifies, `is_success()` false.
- `an_empty_report_is_not_a_success` — `dry_run_report` on the empty bundle: `is_success()` false, `executed_count() == 0`.
- `every_failure_carries_its_reason` — for each of `kind`, `position`, `statement`, `artifact`, `unbound`, `failed`, `untrusted`: construct the case, assert the exact `BackendFailure`.
- `renderers_report_only_certified_slots_as_trusted` — a failed SMT slot serializes `trusted:false` and its reason in both renderers.

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u16-<N>`, advanced on every retry)

```sh
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -5; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; head -20 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u16-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
```

Read every gate's own `exit=` line; a rolled-up `&&` chain is not evidence. Pin `RUSTUP_TOOLCHAIN` inline on every line.

## Report

Final SHA; `git ls-remote origin refs/heads/verify-u16` (both push URLs must report it); every gate's `exit=` line; the adapted probe's `kind`, `mismatched`, `no_position`, `actual_unbound`, `normal_unbound`, `empty_unbound`, `reversed`, `empty_dry`, `partial_dry`, `relabel` lines from a fresh scratch worktree; the mutant table (name → verdict → killing test, from `--- FAILED` lines); the CHANGELOG block's line range; every ambiguity you resolved and how, including any out-of-list file that broke (verbatim) and whether you edited it (you must not without the orchestrator's approval in the session).
