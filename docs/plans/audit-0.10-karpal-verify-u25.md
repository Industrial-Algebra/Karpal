# Plan r2 — karpal-verify unit U25: total report consumption and outcome algebra (R5 #3–6, #26–29, #39)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Base: current `chore/audit-karpal-verify` after U26 and U24 (receipt integrity/authority are prerequisites). Worktree `/home/lucien/worktrees/Karpal/verify-u25`, branch `verify-u25`.

**Revision note.** Independent review rejected r1's incomplete routing, detached Lean evidence, path-stem identity, partial algebra and vague serialization. R2 defines total enumeration, source-bound identity, contextual checks, exact outcomes and deterministic encoding. U24's receipt/authority/private-rejection behavior is preserved.

## Oracle (binding)

- #3: bare SMT certificate metadata becomes Lean evidence without a module or after a module error.
- #4: a failed Lean row passes and serializes as absent.
- #5: changed Kani/module kinds disappear from checks.
- #6: a module label changed M→Other issues a witness for Other over M.lean; copying identical bytes to Other.lean must not change identity either.
- #26: wrong-statement plans execute before rejection; expected zero calls.
- #27: unrelated failure suppresses an independent module failure.
- #28: SMT/Kani/Lean counters disagree.
- #29: rendered diagnostics go stale after transcript mutation.
- #39: `a|b` changes table shape; backslashes/backticks can also truncate code spans.

After U25, every plan has a total routing/failure outcome, every execution-derived witness has current subject/identity authority, and counters/renderers share one exact algebra.

## Design (binding)

### 1. Total enumeration and preflight routing

Enumerate ALL supplied plans; do not use first-match `.plan()` as a trust decision. For each plan, determine:

1. **Sealed backend** from the binding (or `Unbound` fallback), and claimed destination from public `obligation_id` when present. A sealed position is used for FAILURE ATTRIBUTION ONLY when public ID is absent; it never authorizes execution without a claimed destination. Normal Lean modules have `obligation_id=None`; Lean `Some(_)` is malformed position. Unbound-without-ID is a module-global `Unbound` failure with no execution.
2. **Claimed row validity**: missing/out-of-range IDs produce a failed `position` detail without invocation. Valid siblings still execute; colliding/duplicate plans each get their own failed detail instead of disappearing. Duplicate-before-valid refuses the invalid first plan but still runs the valid sibling; two valid duplicates allow the first and refuse the second as `duplicate plan`, and the row fails regardless of the valid execution.
3. **Preflight identity**: current `plan.kind` must equal sealed backend; sealed backend must match claimed slot. SMT/Kani require `binding.position == Some(claimed_row)` and EXACTLY ONE statement digest equal to the requested obligation digest. Lean requires `position=None`, the complete ordered bundle digest vector and module identity (§2).
4. **Failure placement and storage**: wrong-kind/position/statement/shape/unbound fails the claimed row (or a module-global detail for an out-of-range ID), never another row and never silently absent. A row-0 plan relabelled row 1 fails ROW 1 and leaves row 0 absent. A valid slot plus ANY refused duplicate fails its row despite the valid execution; an out-of-range SMT/Kani refusal independently blocks aggregate success while retaining its actual backend. Store additional refusals in `VerificationReport.additional_failures`, appended in original plan order after per-row failures and before the independent module failure.

Use sealed role and original position for routing, not file extension, vector index or first record. Lean module selection requires the exact bound module path/name, not merely `ArtifactKind::Lean` (there are four such records). Missing, conflicting and duplicate bound-module records each have explicit `module name` failure outcomes. U26 owns driver/selector/input-cardinality mechanics; U25 owns claimed-row routing and report failure placement.

Every refused plan gets zero invocations with per-plan logs. Every valid sibling is exercised, including nonzero-position and kind-transition controls.

### 2. Source-bound Lean module identity and contextual rows

Add private `module: Option<String>` to `PlanBinding` with a read-only accessor. Preserve `for_module` and `for_module_with_driver` through delegation/default `None`, and add a writer-specific name-bearing `for_module_with_identity` that delegates to them (the direct `runner.rs` constructor tests need no migration). Artifact writers bind the exported module name to the source bytes/digest. `module_check` and `module_certificate` require that name to match the actual exported source and `ModuleReport.module_name`; a conflicting record, report label, input path or final operand is `WrongSlot("module name")`, never a new witness.

Do not derive identity from a path stem. Copying M.lean to Other.lean and editing input/final operand cannot change the bound module identity. Initial certificate construction and both module APIs use the binding's module and validate the artifact path against it. The original genuine M control still certifies; rejected cases mint no live witness.

`ObligationReport::lean_check` has no independent authority from detached metadata. Standalone row JSON/accessors must not certify Lean from `lean_certificate`; standalone `unrun()` is true only for no result or genuine DryRun, not for wrong metadata. A contextual `VerificationReport::lean_check_for(row)` uses the CURRENT module result, complete ordered subject and explicit row position. `check_slot(..., Lean, None, ...)` is `WrongSlot("position")`, never row 0.

Contextual decisions are deterministic: a row whose digest matches a valid prefix may be Certified even when the complete module vector fails independently; a mismatched row is `WrongSlot("statement")`. Shared execution failure deduplicates against the independent module detail. Missing result plus attached metadata is `bare certificate`; genuine DryRun plus valid metadata remains DryRun; wrong metadata is `bare certificate`. Valid module evidence with substituted metadata is `bare certificate`. For #4's wrong-digest metadata, preserve the original `statement` reason rather than replacing it with `bare certificate`. Receipt integrity precedes metadata: changed execution is `execution changed`, never `bare certificate`, `module name` or `position` merely because stale metadata exists.

When U24 changes receipts, root exports and constructor migrations include `amari.rs`, `karpal-schubert-types/src/verification.rs`, root re-exports and U24 tests as necessary.

### 3. Exact post-U24 row outcomes

Use post-U24 slot decisions:

- **Unrun**: every applicable decision is genuinely Absent/DryRun, with no wrong metadata or failed check.
- **Certified**: at least one actual Certified slot and no failed/wrong/unbound/untrusted decision.
- **Failed**: at least one failed/wrong/unbound/untrusted decision OR a non-dry failed execution. Failure dominates dry/absence and bare metadata.

`executed_count = Certified + Failed`; `success_count = Certified`; `failure_count = Failed`; `unrun_count` is separate. No row is counted twice. Optional backend-only success/failure is classified by its own slots, not an SMT-only proxy. U24's deliberately SMT-specific `succeeded_for`/`succeeded` promotion contract is unchanged.

`is_success` requires at least one Certified row, no Failed rows, no Unrun rows and no independent module failure. Exact required tuples `(executed, success, failure, unrun, is_success)`:

- sole failed row → `(1,0,1,0,false)`;
- certified row with independent module failure → `(1,1,0,0,false)`;
- genuinely dry singleton → `(0,0,0,1,false)`.

A module-global vector failure need not project to a row failure; it still blocks aggregate success and appears in details. Bare metadata and failed Lean checks are classified explicitly even with no module result.

### 4. Failure details and deduplication by origin

List every failed row slot in report order (SMT, Kani, Lean), then the independent module failure UNLESS a Lean row already represents the SAME originating module failure. Unrelated SMT failures and equal reason strings do not deduplicate. A global-vector-only failure with a valid row prefix is always included.

For the adapted genuine-execution #27 probe require exactly:

`[("smt", Some(0), "a", "execution changed"), ("lean", None, "M", "statement")]`.

Add a shared Lean execution-failure case with no redundant module detail and equal-text independent failures with both retained. `failed_backends()` uses the same ordered list.

### 5. Diagnostics retention and exact serialization

Retain the original `LeanTheorem` mapping (allocated names, raw obligation names, witnesses and physical header/proof spans) in `ModuleReport`, with constructor migrations, and validate that mapping against the export used by the binding rather than silently accepting a substituted public `ArtifactBatch.lean_export`. Recompute current diagnostic counts/messages from the current transcript and use the retained mapping only for attribution, not to override receipt integrity. Add/change/remove/cache-only edits have separate row/module/theorem targets. `session.rs` diagnostics sidecars are explicitly construction-time snapshots, not claimed live views.

JSON schema version 1 preserves existing raw statuses (`sat`, `unsat`, `unknown`, `success`, `failure`, `dryrun`, and absent `unrun`) and ADDS `outcome` (`certified`, `failed`, `unrun`, `dryrun`) rather than replacing them. Required values: `executed_count`, `success_count`, `failure_count`, `unrun_count`, `is_success`, per-row SMT/Kani/Lean `{status,outcome,trusted,reason}`, module `{name,status,reason}` and exact `failed_backend_details` array order plus `lean_diagnostics` count/messages and legacy module fields. `reason` is null for certified, dry and otherwise absent-reason slots; failed-without-result has raw `status=failure`, `outcome=failed` and an explicit reason. Missing, dry and failed-without-result are distinct. Any field replacement/removal is listed as breaking in U31. Standalone detached rows never certify Lean.

Markdown keeps the existing ten columns and REPURPOSES/RENAMES column eight from `Lean certificate` to `Lean backend`, carrying per-row status/trusted/reason but NO certificate text. Column five is `Lean diagnostics` and stays that way; the separate module backend line remains outside the table. Module identity/reason and summary totals match JSON. Equal-summary controls differing only in failed backend or reason must differ in that exact cell, not merely in a count.

Use ordinary Markdown TEXT, not backtick code spans (HTML entities inside code spans are not decoded). Escape `&` first, then use `&#92;` for backslash, `&#124;` for pipe and `&#96;` for backtick, so the parser recovers those exact characters. Also encode Markdown-active `*`, `_`, `[`, `]`, `#`, `-`, `+`, `!`, `~` as `&#42;`, `&#95;`, `&#91;`, `&#93;`, `&#35;`, `&#45;`, `&#43;`, `&#33;`, `&#126;`, encode `<`/`>` as `&lt;`/`&gt;`, and encode leading/trailing U+0020 as `&#32;`, preventing emphasis, links, headings, lists, images, blockquotes and space trimming. Convert actual CR/LF to the HTML `<br>` element as a documented NORMALIZED DISPLAY for line breaks, and escape literal `<` as `&lt;` so literal `<br>` remains distinguishable from an actual line break. No backtick delimiter strategy remains. Test decoded original content for all non-newline characters and an unchanged final-column sentinel, including `*law*`, `[law](x)`, ` law `, adjacent backslash/pipe combinations, consecutive backticks, CR/LF pairs, literal `<br>` and adversarial artifact/theorem/diagnostic/backend cells.

## Tests (write first; exact R5 and review cases)

Create `karpal-verify/tests/report_consumption.rs` with `#![cfg(feature = "std")]` and Unix/amari guards as needed:

1. `bare_lean_certificate_is_not_execution_evidence` — exact #3 with and without module and after module error; bare metadata is failed, not Absent or Certified.
2. `failed_lean_row_is_failed_in_every_representation` — exact #4 with exact JSON keys and Markdown Lean cell, not just different bytes.
3. `changed_plan_kind_is_a_failure_not_an_absent_slot` — exact #5 plus every kind transition and invocation counts.
4. `module_identity_follows_bound_source_not_path_or_label` — exact #6 plus renamed identical bytes, path-only/label-only/record metadata conflicts and genuine M control.
5. `wrong_statement_plan_executes_zero_times` — the exact R5 #26 correct-kind/correct-position/one-digest wrong-statement SMT and Kani plans, asserting zero calls and exact `statement` failure, plus Lean vector mismatch at a noninitial position. Include a positive matching control per production and per-plan call assertions.
6. `routing_is_total_and_preflight_executes_zero_refused_plans` — missing/out-of-range IDs, duplicates before valid siblings, two valid duplicates, unbound-without-ID, missing/reordered records, nonzero positions and row-0-relabelled-row-1 placement.
7. `unrelated_failure_does_not_suppress_module_failure` — exact #27 with the required execution-changed/statement pair, shared Lean failure dedup, equal-text independent failures and valid-prefix global failure.
8. `row_outcomes_are_disjoint_and_consistent` — exact #28 plus the three required tuples, optional backends, genuine dry plus success/failure, and independent module-global failure.
9. `rendered_diagnostics_follow_current_transcript_and_mapping` — exact #29 plus add/change/remove/cache-only row/module/theorem targets and `execution changed` after receipt-bound transcript edits.
10. `markdown_cells_round_trip_deterministically` — exact #39 plus backslash/backtick/consecutive-delimiter/CRLF cases, decoded original content and unchanged final-column sentinel.
11. `receipt_and_authority_reasons_are_preserved` — U24 `Unobserved`, `NotChecking`, `ExecutionChanged`, `Unbound`, `Rejected` and foreign reasons reach details exactly; `Rejected` is a certificate error carrying its reason, not a separate detail string.

Update `report_summaries`, `backend_serialization`, `identity_binding`, `plan_binding`, `json_validity`, `runner_policy`, `transcript_authority`, `session_ci`, `export_golden` and golden JSON/Markdown only for the new total outcomes. Retain supported trust controls and absent/unrun distinctions.

## File list

- `karpal-verify/src/report.rs` and its tests.
- `karpal-verify/src/command.rs` and `karpal-verify/src/artifact.rs` — private module identity binding and constructor migration.
- `karpal-verify/src/amari.rs` and `karpal-schubert-types/src/verification.rs` — forced constructor migrations only.
- `karpal-verify/tests/report_consumption.rs` — new, std-gated.
- `karpal-verify/tests/execution_receipt.rs` — ONLY if U24's implementation requires migration for the new module-identity constructor, preserving all receipt controls.
- `karpal-verify/tests/{report_summaries,backend_serialization,identity_binding,plan_binding,json_validity,runner_policy,transcript_authority,session_ci,export_golden}.rs` and golden JSON/Markdown — exact outcome updates.

Out of scope: U24 receipt internals, U26 invocation mechanics, U27 parser grammar, U28/U29/U30 implementation except forced report migrations, `tests/common/mod.rs`, CHANGELOG and API map.

## Mutants (matched controls green; named test failure required)

- `preflight_after_run` and `preflight_skips_statement` — test 5 fails with exact `statement` reason and zero invocations.
- `preflight_skips_binding_backend`, `wrong_kind_routed_by_current_kind` — test 3 fails with exact wrong-kind reason and zero invocations.
- `missing_id_dropped`, `duplicate_dropped`, `reordered_record_selected` — test 6 fails with exact placement and zero invocations.
- `bare_lean_certificate_accepted`, `module_label_substituted`, `module_result_not_required`, `detached_lean_row_certified` — tests 1, 4 and standalone checks fail.
- `lean_row_deduped_as_absent`, `row_counted_success_and_failure`, `empty_report_success`, `module_global_failure_ignored` — tests 2 and 8 fail with exact tuples.
- `module_failure_deduped_on_any_row_failure`, `equal_reason_deduplicated` — test 7 fails with complete ordered details.
- `diagnostics_from_stored_cache`, `diagnostic_mapping_dropped` — test 9 fails.
- `markdown_pipes_not_entities`, `markdown_backticks_not_entities`, `markdown_newlines_not_normalized` — test 10 fails on decoded original content/normalized display.
- `metadata_theorem_map_substituted`, `module_record_missing`, `module_record_conflicting`, `module_record_duplicate` — tests 4, 6 and 9 fail independently of transcript mutation.
- `receipt_reason_rewritten` — test 11 fails with exact U24 reasons.
- `sidecar_called_live_view` — documentation-only check, classified separately.
- `ungated_integration_target` — no-default/alloc/std targeted checks fail appropriately.

Compile failures and anchor misses are separate classifications. Redundant guards (for example a binding backend already used to route) are classified by equivalence, not promised kills.

## Completion gates

Use fresh `target/gates/u25-<attempt>` labels, complete logs and producer-owned exit lines:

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

Also run targeted `cargo check -p karpal-verify --test report_consumption --no-default-features`, the same check with `--features alloc`, and with `--features std`. Removing the std gate is a compile-failure classification, not a named test kill. The `sidecar_called_live_view` item is a documentation claim, not a runtime mutant; classify it separately.

## Report

Per finding and review addition: exact routing/outcome tables; preflight invocation counts; source-bound identity; every JSON key/Markdown cell; mutation classifications; all 11 exits and totals; files touched; ambiguities. No external provers are run.
