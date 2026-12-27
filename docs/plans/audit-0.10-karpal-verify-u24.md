# Plan r3 — karpal-verify unit U24: receipt integrity, execution authority and requested-subject promotion (R5 #1–2)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Base: current `chore/audit-karpal-verify` after U28/U29/U30 and **U26**, which establishes the checking-invocation invariant first. Worktree `/home/lucien/worktrees/Karpal/verify-u24`, branch `verify-u24`.

**Revision note.** R2 exposed three remaining flaws: Lean module certificates bypassed authority, authority could be attested before U26 existed, and public wrapper diagnostics could be cleared or mask a changed result. R3 requires authority at every execution-derived certificate, uses U26's concrete invariant, and makes wrapper rejection private and immutable. It also supplies an explicit old→new migration matrix.

## Oracle (binding)

- R5 #1: replacing a real result's binding/digest must produce `ExecutionChanged`, never a new certificate or promotion.
- R5 #2: external promotion must use requested position + requested obligation + intact checking authority, not name.
- Review additions: changed failures edited to DryRun must fail before status shortcuts; intact/unobserved/`ObservedOnly` Lean successes must not mint module certificates; an intact same-subject/different-argv foreign result must stay rejected even if public inspection fields are edited.

## Design (binding)

### 1. Inspection fields, private integrity receipt, authority and rejection

`ExecutionResultFields` contains the existing ten public inspection fields. `ExecutionResult` keeps them public and adds PRIVATE:

- `observation: Option<ObservedExecution>` — a complete structural snapshot of all ten fields.
- `authority: ExecutionAuthority` — `ObservedOnly` or `CheckingInvocation`.
- `rejection: Option<ExecutionRejection>` — `ForeignPlan` or `WrongSubject(String)`, private and immutable.

`ExecutionRejection` is administrative refusal metadata, not a public diagnostic field and not authority. It is visible only through `rejection_reason()`.

Constructors:

- SAFE `from_fields(fields)` → no observation, `ObservedOnly`, no rejection. It is for parser checks, dry/negative/serialization fixtures and caller data. It can never certify or promote, although the transcript-only `is_trusted_success` may be true.
- UNSAFE `from_observed_fields(fields, authority)` → complete structural receipt. `# Safety` requires all fields to faithfully represent the runner's actual observation/decision, including synthetic errors/capture transformations. `CheckingInvocation` additionally requires U26's exact internal invariant: original bound plan retained, exact role grammar validated, retained bytes staged, no truncation/expiry, and a genuine checking outcome. It is not a claim about arbitrary executables or future paths.
- `fields()`, `is_observed()`, `observation_matches()`, `authority()` and `rejection_reason()` are read-only. Exact field restoration restores equality; the receipt is an integrity snapshot, not irreversible taint.

`DryRunner` and synthetic foreign fixtures use `from_fields`; actual foreign returns preserve their original receipt and private rejection. U26's `LocalProcessRunner` seals all outcomes: refused/partial/failure/truncated outcomes are `ObservedOnly`; only outcomes satisfying U26's full invariant are `CheckingInvocation`. Unbound executions NEVER receive checking authority. Positive certification controls use actual file fixtures, not false attestations.

### 2. Trust predicates and certificate precedence

`is_trusted_success` retains the existing transcript/status/cache policy for parser tests, except an observed result whose public fields differ from its receipt returns false. Unobserved data can satisfy that predicate but cannot certify.

`certificate_for` applies this exact order:

0. private rejection is present → `TrustError::Rejected { reason }`, so direct certification cannot bypass a wrapper refusal;
1. no observation → `TrustError::Unobserved`;
2. any public/receipt mismatch → `TrustError::ExecutionChanged`;
3. missing binding → `TrustError::Unbound` (the real unbound fixture reaches this before authority);
4. authority is not `CheckingInvocation` → `TrustError::NotChecking`;
5. existing backend/position/statement/artifact/transcript checks.

Add the FOUR variants (`Rejected`, `Unobserved`, `ExecutionChanged`, `NotChecking`) and Display in `trust.rs`, with root and `karpal-std` re-exports. `Unbound` remains the existing variant. Runner/report additions are std-gated; `trust.rs` remains alloc-only.

### 3. Every execution-derived certificate, including Lean modules

Create one internal `checking_evidence_status(result)` used by `check_slot`, `module_check_inner`, `module_check`, attached `ModuleReport.certificate` and `ObligationReport::unrun`:

1. private `rejection_reason` → return that exact reason first;
2. observed mismatch → fail `execution changed` BEFORE DryRun/kind/binding/status;
3. observed DryRun → fail `status` (genuine local dry evidence is not produced);
4. unobserved DryRun → `SlotCheck::DryRun` and `unrun=true`;
5. unobserved non-dry → fail `unobserved`;
6. missing binding → fail `unbound`;
7. observed non-checking authority → fail `not checking`;
8. only then accept transcript success and existing subject/digest checks.

`module_check_inner` must call this helper before minting its direct `Certified` witness; it cannot rely on `is_trusted_success` alone. Both public module APIs and the attached `ModuleReport.certificate` therefore agree with `certificate_for` for unobserved, intact `ObservedOnly`, changed and genuine checking controls.

`evaluate_slot` preserves original fields/receipt and attaches private `WrongSubject`. `run_checked`/`run_all` distinguishes the ORIGINAL observed plan from current public-field integrity:

- the original observed plan (or the public plan when no observation exists) differs from the requested plan → attach private `ForeignPlan`, preserving original fields/receipt. This refusal persists even if altered public fields are later restored to receipt equality, and `certificate_for` returns `Rejected` directly as well as report rechecks.
- otherwise, an observed result has `!observation_matches()` → return the original result unchanged, so rechecking yields `ExecutionChanged`, not ForeignPlan.
- otherwise return the result unchanged. An UNOBSERVED foreign runner therefore takes the ForeignPlan path rather than being mistaken for a changed observation.

Genuine pre-run position refusals retain their reason. `check_slot` maps `Unobserved`, `NotChecking`, `ExecutionChanged`, `Unbound` and foreign/wrong-subject reasons to distinct failed rows, never `Certified`.

### 4. Amari external promotion

`ObligationReport::succeeded_for(position, obligation)` calls `check_slot` for SMT with the requested position and obligation; `succeeded()` delegates using its own row. Bare certificates and candidate `obligation`/name metadata are not evidence.

`three_tier_report` enumerates requested bundle positions:

- zero candidates → `external_success = None`;
- duplicate candidates → `Some(false)`;
- one candidate with no result or a failed/mismatched result → `Some(false)`;
- otherwise `candidate.succeeded_for(position, requested_obligation)` determines promotion.

Only `Some(true)` promotes. Reordering the REQUESTED bundle changes positions and must not transfer evidence; sorting external rows with stable IDs/digests preserves it. Wrong candidate NAME metadata is irrelevant when requested evidence is intact; same-digest wrong-position evidence relabelled to the requested ID still fails. Nonpromotion tests use Emergent rows and no statistical input.

## Old → new migration matrix (binding)

| Existing case | Old expected | New required |
|---|---|---|
| Pre-spawn rewritten artifact (`plan_binding:719–734`) | `ArtifactMismatch` | `NotChecking` because no checking invocation occurred. The downstream defensive digest comparison is exercised only through a private pure validator or explicitly classified unreachable under the public receipt invariant; never fabricate unsafe evidence for it |
| Local failed checks (`runner_policy:70–79,187–206`, `transcript_authority:578–584`) | `Ok(None)` for an untrusted transcript | `NotChecking` when no checking authority; independent actual-checking untrusted-transcript control retains `Ok(None)` |
| Synthetic truncation (`transcript_authority:1119–1181`) | `Ok(None)` from `from_fields` | `Unobserved`; a bound local truncated result is `NotChecking`, NOT `Ok(None)` after authority. Use a valid complete SMT Sat/Unknown checking outcome for the intended `Ok(None)` classification control |
| Synthetic foreign/wrong-subject replacement (`identity_binding:417–427`, `plan_binding:888–894`) | replacement status/stderr/requested plan | original fields preserved + private rejection reason; test the documented `foreign plan` / wrong-subject reason instead of replacement fields |
| `session.rs` success runner (`:521–557,584–587,609–613`) | synthetic success | genuine file-reading checking fixture; its test module is explicitly in scope |
| `runner_policy:335–364` transcript mutation | safe edits then certification | independent inputs for admitted/clean cases; post-observation edit is separately `ExecutionChanged` |
| Synthetic unbound result (`plan_binding:293–312`, `identity_binding:811–826`) | `Unbound` | synthetic `from_fields` gives `Unobserved`; a REAL unbound local invocation gives `Unbound` |
| Existing artifact/unbound/failed/untrusted reasons | legacy text | exact new mapping above, preserving independent parser/artifact controls; an earlier refusal is not evidence that a downstream parser check ran |

Negative/unbound/dry/serialization fixtures use `from_fields`. Trusted positive fixtures use actual local checking or a truthful external-runner unsafe attestation. Every unsafe block has a safety comment; no knowingly false test attestation is allowed.

## Tests

Create `karpal-verify/tests/execution_receipt.rs` with actual local file fixtures and owning-module tests for private mechanics:

1. `post_execution_binding_or_digest_changes_invalidate_receipt` — exact R5 #1; original true control still certifies.
2. `every_observation_field_is_receipt_bound` — every top-level and nested plan field, including backend_version; `is_observed`, `observation_matches`, `belongs_to`, exact error and report reason for each.
3. `safe_unobserved_results_can_test_transcripts_but_never_certify` — parser predicate may pass, certificate returns `Unobserved`; real unbound local execution returns `Unbound`.
4. `checking_authority_is_required_for_certification` — faithful `ObservedOnly` success fails `NotChecking`; actual U26 checking control succeeds; partial/refused/truncated outcomes are pinned separately.
5. `changed_observed_failure_cannot_become_dry` — SMT/Kani/Lean status edits fail `execution changed`; mixed successful-SMT controls and details remain; genuine dry is unrun.
6. `module_certificates_require_checking_authority` — both public module APIs and attached `ModuleReport.certificate`: unobserved, intact `ObservedOnly`, changed and genuine checking controls agree. Include independent module-authority-removal mutants.
7. `foreign_and_wrong_subject_reasons_survive_rechecks` — direct `certificate_for` AND report rechecks, `evaluate_slot`, `run_checked`, actual `run_all`; intact same-subject/different-argv stays `ForeignPlan`; initially altered foreign returns stay rejected after field restoration; changed same-plan yields `ExecutionChanged`; unobserved foreign controls take ForeignPlan; public-field edits cannot clear rejection.
8. `amari_promotion_uses_requested_position_and_obligation` — exact vectors: matching `[a,b]` verifies 2; reordered request `[b,a]` verifies 0; sorted external verifies 2; sparse `[None,Some(true)]`; duplicate ID 1 `[None,Some(false)]`; wrong-position relabel fails; wrong candidate name with intact evidence promotes.
9. `external_runner_public_api_witness_compiles` — downstream custom runner uses public fields and unsafe constructor correctly. Doc `compile_fail`: direct literal/update, private receipt/rejection access, unsafe constructor without `unsafe`.
10. `existing_transcript_and_serialization_regressions_remain` — parser/cache/status/truncation mutants still fail after receipt integrity passes; migration matrix cases are all covered.

## File list

Production:

- `karpal-verify/src/{runner,amari,report,session,trust}.rs`, `karpal-verify/src/lib.rs`, `karpal-std/src/lib.rs`.
- `karpal-schubert-types/src/verification.rs` — explicitly unbound constructor migration only.

Tests/migrations:

- `karpal-verify/tests/execution_receipt.rs` (new), the existing 13 literal-bearing files already inventoried, `session.rs`'s test module, and any final `rg` item explicitly reported before editing.
- Amari assertions are feature-gated; Unix fixtures appropriately gated.

Out of scope: U25 general report algebra, U26 implementation, U27 parser grammars, U28/U29/U30 implementation except forced migrations, CHANGELOG and API map.

## Mutants (matched controls green; named test failure required)

- `observation_not_required`, `observation_matches_ignored`, `certificate_skips_receipt`, `certificate_skips_authority` — tests 1–4 fail.
- One mismatch per top-level and nested plan field — test 2 detects each.
- `dry_shortcut_before_receipt`, `module_dry_shortcut_before_receipt`, `unrun_reads_public_status_only` — test 5 fails on all backends.
- `module_authority_not_checked`, `module_report_witness_bypasses_authority`, `observed_only_module_certified` — test 6 fails independently of row certification.
- `foreign_reason_replaced_by_unobserved`, `evaluate_slot_drops_receipt`, `run_all_drops_original`, `changed_result_mislabeled_foreign`, `foreign_rejection_clearable`, `certificate_skips_rejection`, `restored_foreign_plan_accepted` — test 7 fails on direct certification and rechecks.
- `safe_constructor_mints_observation`, `observed_only_marks_checking`, `unsafe_constructor_compares_subset` — tests 2–4 fail.
- `amari_join_by_name`, `amari_uses_candidate_obligation`, `amari_duplicate_position_first_wins`, `amari_sorted_external_changes_result`, `amari_reordered_request_shares_evidence`, `amari_zero_candidate_becomes_false` — test 8 fails with exact vectors.
- `direct_literal_compiles`, `private_receipt_access_compiles`, `unsafe_constructor_without_unsafe_compiles` — doc compile-fail cases fail to compile; downstream runner control compiles.

Compile failures and anchor misses are separate classifications. Any survivor needs an in-domain witness or path-by-path equivalence argument.

## Completion gates

Use fresh `target/gates/u24-<attempt>` labels, complete logs and producer-owned exit lines:

1. `cargo test -p karpal-verify`.
2. Runner suites `snapshots`, `deadlines`, `runner_policy` three times.
3. `cargo test -p karpal-verify --features amari`.
4. `cargo test -p karpal-verify --no-default-features --features alloc --lib`.
5. `cargo test -p karpal-verify --doc`.
6. `cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings`.
7. `cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings`.
8. `cargo fmt --all --check`.
9. `cargo test --workspace`.
10. `cargo clippy -p karpal-schubert-types --lib -- -D warnings`.
11. `cargo build --no-default-features -p karpal-verify`.

Regression tests require RED→GREEN; existing controls are green-before/green-after. Fixtures only. The implementer runs NO git commands and leaves dirty. The orchestrator performs spec/quality reviews, adapted replay, independent mutations and integrated gates, and alone records final SHA/commit/merge.

## Report

Per finding and review addition: RED→GREEN evidence; receipt/authority/rejection precedence; module-authority controls; exact migration matrix; compile-fail/public-runner evidence; mutation classifications; all 11 exits and totals; files touched; ambiguities. No external provers are run.
