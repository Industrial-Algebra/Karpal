# Plan — karpal-verify unit U15: export-derived plan bindings (crate 10, R4 fixes for P1 #1, #2; P2 #20)

Unit of `audit-0.10-karpal-verify-plan.md`. Fixes R4 findings 1, 2, 20 (report https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759245180, triage https://github.com/Industrial-Algebra/Karpal/pull/194#issuecomment-7759356667) and the `CHANGELOG.md` lines they imply. Base: `7ec4feb` (wave A merged; code identical to the R4 tree plus U18/U19/U20/U23). Runs alone: U16 (report consumption) and U17 (transcript grammar) start from the tip that contains this unit, because both consume the binding it defines.

## Oracle (binding)

1. The reviewer's process probe, replayed against **your** HEAD from a scratch `git worktree add --detach /tmp/u15-scratch <your HEAD>`: `bash /tmp/verify-r4-astra-evidence/probe.sh` (prints `results.XXXXXX`; the lines below are in `results.XXXXXX/process.log` and `probe.log`). Baseline at `98abe9b` (`/tmp/verify-r4-astra-evidence/results.Ul2aK3/`, re-confirmed at `results.HKKNGm/`):
   - `rebound_statement Unsat trusted=true cert_false=true code=Some(0) … observed=Some("83f8edd1…")` — a true plan relabelled with the false goal's digest checks the true bytes and certifies the false goal (R4 #1).
   - `extra_input Unsat trusted=true cert_false=true code=Some(0) …` — the false plan with the true script path appended to its arguments runs the true bytes and certifies false (R4 #2).
   - `relabel success=true counts(ok/fail/unrun)=1/0/0 failed=[] module_cert=true rowcerts=[(true, true)]` — the aggregate accepts relabelled plans, Lean included (R4 #1).
   - `lake` (`process.log`/`pause.log` context): a `LakeBuild` plan returns `plan does not pass its input file` and leaks its snapshot (R4 #20).
   - `ordinary Sat trusted=false cert_false=false …` is a control and must stay exactly so.
2. The reviewer's `more.py` has no mutant for this unit. Your own list is below.

The probe calls `.with_statement_digest(...)`/`.with_artifact_digest(...)`/`.with_theorem_digests(...)`, which this unit removes. **Adapt call sites only, never scenarios**: save the adapted copy as `/tmp/verify-r4-astra-evidence/probe/u15-r4-adapted.rs` and state every adaptation in the report. After this unit the adapted probe must print:
- `rebound_statement` → the rebinding cannot be expressed; the hand-built replacement plan is unbound, so the line reads `Failure trusted=false cert_false=false code=None … stderr="…unbound…"` or an equivalent untrusted failure (quote the exact line).
- `extra_input` (the reviewer's ORIGINAL scenario: the true script path appended to the false plan's arguments, no substitution) → `Failure trusted=false cert_false=false code=None … stderr="unexpected file argument N: <path>"` (quote it; `N` is the zero-based index of the offending argument).
- `relabel success=false` with the relabelled row counted as a failure (quote the full line).
- `ordinary` unchanged.
- `lake`: `InvocationPlan::lean` with `LeanDriver::LakeBuild` returns `Err(InvocationError::UnsupportedDriver { .. })` at construction, before any file is written.

## Operator directives (binding)

- **A binding is derived from what was written, never asserted by a caller.** The only thing that can say "these bytes certify that statement at that position for that backend" is the artifact writer that produced the bytes from the bundle. No public constructor, builder, setter or public field lets a caller create or alter one.
- **The checked input is the last argument, and it is the only argument that names it.** A plan bound by the writers passes its input as the final argument (SMT script, Kani harness, Lean module). The runner rewrites exactly that slot and refuses a plan where any other argument denotes the same file — by path or by content — or where the input is not last.
- **Position, not membership.** A module plan certifies obligation `i` only through digest `i` of its ordered list. A single-statement plan certifies only the obligation at its own position.
- **Unbound means unbound.** A plan without a binding still runs (runner mechanics, deadline and policy tests rely on it) but certifies nothing, everywhere.
- Breaking API changes are acceptable and get a `CHANGELOG.md` line. Never weaken an assertion, never disable a test, never add a fixture that skips silently.

## Starting point (read at `7ec4feb`; verify each line before relying on it)

- `karpal-verify/src/command.rs:163–210`: `InvocationPlan` has public `obligation_id`, `statement_digest`, `artifact_digest`, `theorem_digests` with public builders `with_obligation_id`, `with_statement_digest`, `with_artifact_digest`, `with_theorem_digests`; `:236–336`: the constructors push the input path as the **last** argument for SMT, Lean Direct, Lean LakeEnv (`relative_module`) and Kani; `:296–320`: `LakeBuild` pushes `["build", <target>]` and never the module.
- `karpal-verify/src/artifact.rs:352–440` (`write_bundle_artifacts`) and `:483–560` (`dry_run_bundle_artifacts`): plans are built with `.with_obligation_id(id).with_artifact_digest(sha256_hex(script))` and `.with_statement_digest(obligation_digest(obligation))` where `script` is the value just written and `bundle.obligations().get(id)` is the obligation at the export's index; the Lean plan carries `.with_theorem_digests(all obligation digests in bundle order)`. `LakeEnv` plans list `[module, lakefile.lean, lean-toolchain]` as `input_files`.
- `karpal-verify/src/runner.rs:206–265` (`certificate_for`): matches `plan.statement_digest == obligation.digest()`, else for Lean **membership** in `plan.theorem_digests` (`:211–228`), then requires `plan.artifact_digest == artifact_digest_at_execution`, then `is_trusted_success()`.
- `karpal-verify/src/runner.rs:563–650` (`LocalProcessRunner::run`): reads `input_files[0]`, compares with `plan.artifact_digest` if present, snapshots, and rewrites **every** argument for which `argument_names_input(arg, input, working_directory)` is true (`:623–633`), failing only when none was replaced.
- `karpal-verify/src/report.rs:62–79` (`ObligationReport::succeeded`) and `:536–565` (`evaluate_slot`): call `certificate_for(obligation)`; `:75` treats "neither digest set" as a waiver. **This unit only adapts these call sites; their semantics are U16's.**
- Struct-literal constructions of `InvocationPlan` outside the crate: `karpal-schubert-types/src/verification.rs:80–95`; inside: `karpal-verify/src/amari.rs:578–590`, `src/report.rs:930–945`, `:1080–1090`, `:1170–1180`, `src/session.rs:555–562` (reads `plan.artifact_digest`), and the tests `identity_binding.rs`, `deadlines.rs`, `report_summaries.rs`, `plan_binding.rs`, `transcript_authority.rs`, `artifact_identity.rs`, `runner_policy.rs`, `json_validity.rs`, `common/sh.rs`, `backend_serialization.rs`.
- `karpal-verify/src/command.rs`: `InvocationError` is a public enum; grep the workspace for exhaustive `match` on it before adding a variant.

## Design (binding)

### 1. `PlanBinding` (`command.rs`)

```rust
/// What an exported artifact binds an [`InvocationPlan`] to. Only the artifact
/// writers construct one, from the bytes they wrote and the bundle they wrote
/// them for; callers cannot create or alter one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanBinding {
    backend: CommandKind,              // == plan.kind, checked on use
    position: Option<usize>,           // Some(i): single-statement plan for obligation i; None: module plan
    statement_digests: Vec<String>,    // one digest, or one per theorem in bundle order
    input_digests: Vec<String>,        // SHA-256 of each input file's exported bytes, input_files order
}
```
Public accessors only: `backend()`, `position()`, `statement_digests()`, `input_digests()`. Crate-private constructors `PlanBinding::for_statement(backend, position, statement_digest, input_digests)` and `PlanBinding::for_module(input_digests, theorem_digests)` (position `None`, backend `Lean`). A `compile_fail` doc test pins that a struct literal `PlanBinding { .. }` does not compile outside the crate.

### 2. `InvocationPlan` (`command.rs`)

- Remove `statement_digest`, `artifact_digest`, `theorem_digests` and `with_statement_digest`, `with_artifact_digest`, `with_theorem_digests` (breaking; CHANGELOG).
- Add `pub binding: Option<PlanBinding>` and a crate-private `fn bound(self, binding: PlanBinding) -> Self`. `None` means unbound: the plan runs as a bare command and certifies nothing.
- `obligation_id` stays (reports and `ArtifactBatch::plan(kind, id)` use it); the writers set it to the same index as `binding.position`.
- `InvocationPlan::lean` with `LeanDriver::LakeBuild` returns `Err(InvocationError::UnsupportedDriver { driver: "LakeBuild", reason })` where `reason` says the runner cannot bind a project build to one module and names `LakeEnv`/`Direct` as the supported drivers (R4 #20). Add the variant; fix any exhaustive match the grep found.

### 3. Writers (`artifact.rs`)

Both writers build the binding from the **same values they wrote**: for SMT/Kani, `PlanBinding::for_statement(kind, id, obligation_digest(&bundle.obligations()[id]), vec![sha256_hex(script)])` (an export with more scripts than obligations is impossible after `bundle.validate()`; if the index is absent, return `ArtifactError::Invalid`); for Lean, `PlanBinding::for_module(input_digests, theorem_digests)` with `input_digests` = SHA-256 of `[module source, lakefile bytes, toolchain bytes]` for `LakeEnv` (read the two project files; a missing or unreadable one is `ArtifactError::Invalid` — a plan cannot be bound to bytes that do not exist) and `[module source]` for `Direct`. `dry_run_bundle_artifacts` binds from the bytes it would write (same digests).

### 4. `certificate_for` (`runner.rs`)

New signature (breaking; CHANGELOG): `pub fn certificate_for(&self, position: usize, obligation: &Obligation) -> Result<Option<Certificate>, TrustError>`.
1. `let Some(binding) = &self.plan.binding else { return Err(TrustError::Unbound) }` — new variant `TrustError::Unbound` (breaking; fix exhaustive matches).
2. `binding.backend != self.plan.kind` → `Err(TrustError::Mismatch { expected: "<binding backend>", found: "<plan kind>" })` (a bound plan whose `kind` was edited by a struct update is refused).
3. `expected = obligation.digest()?`; single-statement plans: `binding.position == Some(position) && binding.statement_digests == [expected]`; module plans: `binding.position.is_none() && binding.statement_digests.get(position) == Some(&expected)`; otherwise `Err(TrustError::Mismatch { expected, found })` with `found` describing what the binding holds (position and/or digest). **Never membership.**
4. `binding.input_digests.first()` must equal `artifact_digest_at_execution`, else `Err(TrustError::ArtifactMismatch { .. })` (as today).
5. `is_trusted_success()` false → `Ok(None)`; else the certificate as today (module plans use `position` as the theorem index in the witness).

### 5. Checked input (`runner.rs`, `LocalProcessRunner::run`)

For a **bound** plan, before anything is read or spawned:
- (a) `plan.input_files.len() == binding.input_digests.len()`, else `Failure` with stderr `input set differs from the binding: N files, M digests`.
- (b) `plan.args.last()` names `input_files[0]` (`argument_names_input`), else `Failure` with stderr `the input is not the last argument`.
- (c) no **other** argument names `input_files[0]` (`argument_names_input`), else `Failure` with stderr `ambiguous input: argument {i} also names the checked input`.
- (d) no other argument names an existing **regular file** at all (`fs::metadata(..)`; absolute, or relative to `working_directory` when set; never open anything else): a bound plan passes exactly one file, its checked input — a different script passed as an extra argument would otherwise reach the tool beside the snapshot (the reviewer's `extra_input`). Failure with stderr `unexpected file argument {i}: {path}`.
- (e) every `input_files[i]`, `i >= 1`, is read (regular file) and hashed; a mismatch is `Failure` with stderr `project input changed after export: {path}`.
Then the existing flow for `input_files[0]` (read, compare with `binding.input_digests[0]` — message unchanged: `artifact changed after export: {expected} != {digest}` — snapshot, rewrite **only** `args[last]`). For an **unbound** plan keep today's behaviour exactly (find any argument naming the input, rewrite all such, refuse if none).

### 6. Call-site adaptation (`report.rs`, `amari.rs`, `session.rs`, `karpal-schubert-types`)

Mechanical only: `certificate_for(position, obligation)` with the position the call site already holds (`self.obligation_id`, `id`); `report.rs:75` becomes `if result.plan.binding.is_some() { … is_ok() } else { false }` (the unbound waiver closes here so nothing between U15 and U16 promotes an unbound row); the new `TrustError::Unbound` arm in `evaluate_slot` is `Err(crate::TrustError::Unbound) => wrong_subject_result(&result.plan, "unbound")`; struct literals gain `binding: None` and lose the three removed fields; `session.rs` reads `plan.binding.as_ref().and_then(|b| b.input_digests().first().cloned())` where it read `artifact_digest`. Do not change any other semantics — that is U16's unit.

### 7. CHANGELOG

One contiguous block of `karpal-verify —` bullets immediately after the U20 block in `### Changed (0.10 audit)`, in this order: the binding (what it is, who builds it, that `with_statement_digest`/`with_artifact_digest`/`with_theorem_digests` and the three fields are gone); `certificate_for`'s new signature, position rule and `TrustError::Unbound`; the last-argument input rule and its three refusals; `LakeBuild` refused at construction and `InvocationError::UnsupportedDriver`; `TrustError::Unbound`/`InvocationError::UnsupportedDriver` as enum additions (struct-literal/exhaustive-match breaks).

## File list

`karpal-verify/src/command.rs`, `karpal-verify/src/artifact.rs`, `karpal-verify/src/runner.rs` (only `certificate_for`, `TrustError`, and the input section of `LocalProcessRunner::run`), `karpal-verify/src/report.rs` (call-site adaptation only), `karpal-verify/src/amari.rs` (struct literals only), `karpal-verify/src/session.rs` (the one read), `karpal-schubert-types/src/verification.rs` (struct literal only), the test files named in *Starting point*, `CHANGELOG.md`, and `/tmp/verify-r4-astra-evidence/probe/u15-r4-adapted.rs`. If a file outside this list breaks, do **not** edit it — report the failure verbatim and stop.

## Mutants (each must die by test; a compile failure is not a kill)

Apply each as a type-correct edit in a scratch copy, never in the committed tree; restore and confirm `git status --clean` between mutants; classify from `name --- FAILED` lines plus the absence of compile errors.

1. `binding_public_constructor` — make `PlanBinding::for_statement` `pub`.
2. `certificate_ignores_position` — in the module branch match by membership (`statement_digests.iter().any(..)`) instead of `get(position)`.
3. `unbound_waived` — return `Ok(None)` instead of `Err(TrustError::Unbound)` for an unbound plan.
4. `artifact_digest_unchecked` — drop the `artifact_digest_at_execution == input_digests[0]` comparison.
5. `extra_argument_accepted` — drop check (c).
5b. `extra_file_argument_accepted` — drop check (d).
6. `displaced_input_accepted` — drop check (b) and rewrite any argument naming the input.
7. `project_inputs_unchecked` — drop check (e).
8. `lake_build_accepted` — `LakeBuild` builds a plan again.
9. `binding_backend_ignored` — drop step 2 of §4.

## Tests (names are the contract; each test asserts exact values, never only `is_ok`/`is_err`)

In `karpal-verify/tests/plan_binding.rs` (existing tests that use the removed API are **adapted**, never deleted):
- `a_binding_cannot_be_built_by_a_caller` — the `compile_fail` doc test on `PlanBinding` (also run from here as a doc-test assertion is impossible; keep the doc test and assert here that a struct-literal plan has `binding == None`).
- `the_binding_records_the_written_bytes_and_the_position` — after `write_bundle_artifacts` on a two-row bundle: each SMT and Kani plan's binding is `backend == plan.kind`, `position == Some(i)`, `statement_digests == [obligations[i].digest()]`, `input_digests == [sha256(file bytes read back from disk)]`; the Lean plan's is `position == None`, `statement_digests == [digest(alpha), digest(beta)]` in bundle order, `input_digests[0] == sha256(module bytes)`, `input_digests.len() == 1` (Direct) or `3` (LakeEnv). Same for `dry_run_bundle_artifacts`.
- `a_hand_built_plan_certifies_nothing` — for each `CommandKind`, a struct-literal plan (unbound) run under a trusted transcript: `certificate_for(0, &obligation) == Err(TrustError::Unbound)`; and `ObligationReport::succeeded()` is `false` for it (U15's one semantic line, `report.rs:75`).
- `certificate_for_matches_the_position_not_membership` — bound module plan from a two-row bundle: `certificate_for(1, &alpha) == Err(Mismatch { .. })` (alpha is at 0), `certificate_for(2, &alpha) == Err(Mismatch { .. })` (no such theorem), `certificate_for(0, &alpha)` is `Ok(Some(_))` with witness ending in `:0`; bound SMT plan for row 1: `certificate_for(0, &beta) == Err(Mismatch)` although the digest matches.
- `a_bound_plan_whose_kind_was_edited_is_refused` — `InvocationPlan { kind: Lean, ..bound_smt_plan.clone() }` → `Err(Mismatch)` naming both kinds.
- `an_extra_argument_naming_the_input_is_refused` — bound SMT plan plus a **copy** of the script at another path appended to `args`: `Failure`, `exit_code == None`, stderr exactly `ambiguous input: argument 3 also names the checked input` (count the constructor's arguments to get the index right; state it), and the fixture was never spawned (use `common/sh.rs`'s observing runner or an output file the fixture would write).
- `a_different_script_passed_as_an_extra_argument_is_refused` — a false bound plan with a copy of a DIFFERENT (true) script appended to `args`: `Failure`, `exit_code == None`, stderr exactly `unexpected file argument {i}: {path}`, never spawned.
- `a_displaced_input_is_refused` — `args` rotated so the input is first: `Failure`, stderr `the input is not the last argument`, never spawned.
- `project_inputs_are_hashed_against_the_binding` — LakeEnv bundle, then modify `lakefile.lean` on disk: `Failure`, stderr `project input changed after export: <path>`; restore the file and the same plan runs.
- `lake_build_is_refused_at_construction` — `Err(InvocationError::UnsupportedDriver { driver: "LakeBuild", .. })` and no file is created.

## Completion gates (one per tool call, exactly as written; `<attempt>` = `u15-<N>`, advanced on every retry)

```sh
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-schubert-types > "$G/test-schubert.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-schubert.log" | tail -5; echo "test-schubert.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -5; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-schubert-types --lib --all-features -- -D warnings > "$G/clippy-schubert.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-schubert.log" | head -10; echo "clippy-schubert.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; head -20 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u15-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
```

Read every gate's own `exit=` line; a rolled-up `&&` chain is not evidence. Pin `RUSTUP_TOOLCHAIN` inline on every line.

## Report

Final SHA; `git ls-remote origin refs/heads/verify-u15` (both push URLs must report it); every gate's `exit=` line; the adapted probe's `rebound_statement`, `extra_input`, `relabel`, `ordinary` and `lake` lines from a fresh scratch worktree; the mutant table (name → verdict → killing test, from `--- FAILED` lines); the CHANGELOG block's line range; every ambiguity you resolved and how, including any out-of-list file that broke (verbatim) and whether you edited it (you must not without the orchestrator's approval in the session).
