# Plan r2 — karpal-verify unit U29: SMT/Kani binding and statement emission (R5 #17–19, #24–25)

Unit of `audit-0.10-karpal-verify-r5-fix-round.md`. Base: current `chore/audit-karpal-verify` after U28 merges. Worktree `/home/lucien/worktrees/Karpal/verify-u29`, branch `verify-u29`.

**Revision note / dependency.** Independent contract review found semantic SMT-identity, fixture-inventory, identifier, premise-oracle, mutation and artifact-evidence defects in r1. This r2 corrects them. Most files are disjoint from U28/U30, but U29 also changes Kani cells in `tests/export_golden.rs` and `tests/golden/verification_report.{json,md}`, and needs integrated testing against U28's new Lean typed refusals. Therefore U29 implementation starts AFTER U28 merges; do not race the shared golden files.

## Oracle (binding)

From `/tmp/verify-r5-astra-evidence/r5.rs`, `/tmp/verify-r5-orchestrator-evidence/round5.IqRwB6/`, and `/tmp/u29-contract-review.RbXVjk/`:

- #17: `k|k` renders as `|k_k|` and `k_k` as `k_k`: different strings, SAME SMT symbol. Conversely `a-b` → `|a-b|` and `a+b` → `|a+b|` are distinct symbols. The validated `f(k|k) = k_k`, `f(0)=0` example must not capture the global.
- #18: implication/equality changes meaning; nested equality emits invalid chained comparisons. Additional left/right witnesses are `eq(and(false,true),false)` and `eq(false,and(true,false))`: each is true with the correct operand grouping and false if that operand wrapper is removed.
- #19: premise/no-premise Kani source is identical despite distinct digests. False-premise execution must PRUNE successfully, not panic; a true premise must reach the assertion; premise-free false must fail at assertion.
- #24: `match` is only the start: `_`, punctuation-only names and prelude variants `None`/`Some`/`Ok`/`Err` also generate invalid Rust bindings. `true`/`false` declarations are already `ReservedName` and stay that way; lexical keywords remain valid obligation/harness names.
- #25: opaque symbols emit unconditional panics or invalid format strings. Refuse them typedly and skip only the affected Kani artifact rows; never renumber supported rows or discard SMT/Lean evidence.

## Design (binding)

### 1. SMT — semantic symbol-payload collision preflight

Add a canonical payload helper matching the existing renderer: replace every `|` with `_`, then compare THAT payload, not the final quoted string. Examples:

- `a-b` versus `a+b` → distinct, ACCEPT.
- `k|k` versus `k_k` → same payload, REFUSE.
- `a-|` versus `a-_` → same payload, REFUSE.

Build the global set from every declared variable and every symbol name (defined or opaque). For EACH defined symbol separately, build its emitted parameter set. Refuse `UnsupportedExport { backend: "smt", .. }` when two distinct source names in that scope share a payload, or a distinct parameter payload collides with a global. Ignore opaque parameter names (they are not emitted). Harmless reuse of the same parameter name across DIFFERENT defined functions is allowed. Repeated identical declarations follow existing interning and are not new collisions.

`export_obligation`, `SmtLib2::export` and `SmtLib2::export_bundle` propagate the typed error. Both artifact writers propagate it as `ArtifactError::Invalid`; only Kani unsupported rows are skippable.

### 2. Kani — exact grouping for every propositional form

- `Eq` emits exactly `((<left>) == (<right>))` with each compound operand grouped and one outer equality pair.
- `Implies` emits exactly `((!(<left>)) || (<right>))`.
- Preserve explicit grouping for And/Or/Not/applications/checked arithmetic, including nested Or/Not/Implies controls. No precedence assumption is allowed.

Test both semantic witnesses and exact source strings: `eq(and(false,true),false)` and `eq(false,and(true,false))` distinguish left versus right operand-wrapper removal even after inner compounds are grouped. Outer-pair removal has an exact source-contract assertion even where a semantic control happens to coincide.

### 3. Kani — assumptions with source order and shared scope

After quantified-variable initialization and before `kani::assert`, emit each assumption in source order as `kani::assume(<term>);`, using the same harness `variable_names` and `KaniNames` environments as the conclusion. Premise/no-premise source must differ. Multiple distinct premises, a renamed variable and a defined predicate must demonstrate source order and BOTH environments.

The local test shim uses `rustc --edition=2024` and provides:

- `any<T: AnyKani>` with Bool and i64 implementations; the Bool value is selectable for false/true runs without editing generated source.
- `assume(false)` → print `PRUNED` and exit 0 (successful pruning), `assume(true)` → continue.
- `assert` → print `ASSERT_REACHED`, then assert the condition.

Required outcomes: premise false → exit 0 with `PRUNED` and no `ASSERT_REACHED`; premise true → exit 0 with `ASSERT_REACHED`; premise-free false → nonzero at assertion after `ASSERT_REACHED`. This replaces the r1 panic-based false-premise oracle. Adapt the R5 replay to assert typed refusals where required instead of unwrapping them.

### 4. Kani — one Rust 2024 identifier allocator and typed opaque refusal

Use one allocation rule for functions, parameters, harnesses and variables:

1. Sanitize as now.
2. If the base is `_`, a literal keyword, a strict/reserved Rust 2024 keyword, or a prelude variant (`None`, `Some`, `Ok`, `Err`), prefix it with `karpal_`.
3. Allocate with the existing collision suffix rule and use the SAME mapping at every reference.

Require `match` and an actual `karpal_match` declaration to become two distinct referenced values (for example `karpal_match` and `karpal_match_1`). Cover `_`, `!`/punctuation-only names, prelude variants, strict/reserved keywords, and every binding position. `true`/`false` declarations keep the validator's `ReservedName`; keyword HARNESS names are allocated and compiled. The local shim uses edition 2024, not 2021.

Before emission, reject every `body.is_none()` symbol with `UnsupportedExport { backend: "kani", .. }`. Do not emit panic-only opaque functions or claim `kani::any()` models an uninterpreted function. Defined symbols preserve dependency ordering, types and checked arithmetic. Preserve the W4 checked-literal compile control.

### 5. Artifact writers — per-row support, stable identity and error isolation

In BOTH writers, iterate over `bundle.obligations()` with original indices and call the shared single-obligation Kani builder:

- `Ok(harness)` → write/record/plan at that ORIGINAL index.
- `Err(UnsupportedExport { backend: "kani", .. })` → skip only that row's Kani record/plan.
- Any other error → `ArtifactError::Invalid` unchanged.

Public `export_kani_bundle` retains all-or-error behavior. Direct Kani export of `Real`/`Named` returns `UnsupportedExport { backend: "kani", .. }`, but after U28 both artifact writers reject those same otherwise-valid obligations earlier with `ArtifactError::Invalid(UnsupportedExport { backend: "lean", .. })`; there is no successful Real/Named batch in which Kani absence could be observed. Malformed bundle validation still precedes all support decisions. SMT collision errors propagate and are never mistaken for Kani skips. U28 Lean unsupported errors are checked in integrated testing, not used as an unreachable baseline mutant.

For every supported row assert binding position, statement digest, digest of bytes actually written, path index and dry/write equality. The single Lean module retains the complete ordered theorem digest vector. A reused output directory may contain stale files, but absent means no batch plan/record, not a filesystem cleanup claim.

## Tests (regressions RED first; existing valid controls green-before/green-after)

Create `karpal-verify/tests/smt_emission.rs`:

1. `smt_symbol_payloads_capture_quoted_simple_identity` — #17 `k|k`/`k_k` and `a-|`/`a-_` return `UnsupportedExport`; `a-b`/`a+b` are accepted as distinct.
2. `smt_collision_scopes_are_exact` — parameter/global, parameter/parameter and global/global collisions fail; harmless parameter reuse across definitions, ignored opaque parameters and repeated identical declarations remain accepted.
3. `ordinary_smt_export_is_unchanged` — declaration/negated-goal/check-sat control and artifact-writer propagation of a genuine SMT collision as `ArtifactError::Invalid`.

Create `karpal-verify/tests/kani_soundness.rs` with the edition-2024 selectable shim:

4. `nested_boolean_grouping_is_exact_and_semantic` — #18 plus left/right And witnesses and nested Or/Not/Implies. Assert exact outer/operand grouping AND the expected true/false shim outcomes; a valid true control succeeds.
5. `assumptions_prune_or_reach_assertion_in_order` — #19 with selectable false/true values, multiple distinct premises, renamed variable and defined predicate. Assert source order, both environment mappings and the PRUNED/ASSERT_REACHED/nonzero outcomes above. Premise/no-premise source and digests differ.
6. `rust_2024_identifier_allocation_is_total_and_injective` — `_`, punctuation-only, `None`/`Some`/`Ok`/`Err`, strict/reserved keywords and `match` + `karpal_match` in function/parameter/harness/variable positions. All emitted references compile and denote distinct values; `true`/`false` declarations stay `ReservedName`.
7. `opaque_symbols_are_refused_typedly` — zero-argument `k`, parameterized `f`, and `a{` return `UnsupportedExport`; no panic-only or invalid-format source is returned.
8. `defined_dependencies_checked_arithmetic_and_w4_still_compile` — U18 `const_ref`, `predicate`, `arith_var`, `arithmetic` and W4 controls. The W4 checked-literal case is NOT changed into a refusal.

Create `karpal-verify/tests/artifact_backend_support.rs`:

9. `unsupported_kani_rows_are_absent_without_renumbering` — mixed valid bundle with supported defined-Int-constant row AFTER an opaque unsupported row. Both writers succeed; supported row keeps Kani index 1 and every binding/digest/path assertion above; index 0 has no Kani plan/record; SMT and Lean rows remain.
10. `a_bundle_with_only_unsupported_kani_rows_has_no_kani_artifacts` — standard monoid with opaque `combine`: baseline 10 records/7 plans becomes 7 records/4 plans, no Kani output, while SMT/Lean bindings and the complete ordered Lean theorem vector remain intact.
11. `public_mixed_bundle_export_and_error_precedence_are_preserved` — public mixed `export_kani_bundle` returns `UnsupportedExport`; malformed bundle validation wins; direct Kani Real/Named export returns backend `kani`, while BOTH artifact writers return `ArtifactError::Invalid(UnsupportedExport { backend: "lean", .. })` for otherwise-valid Real/Named fixtures; SMT collisions remain `ArtifactError::Invalid` in both writers. Successful mixed-batch absence tests use only Int/Bool fixtures.
12. `dry_and_written_supported_bindings_are_identical` — direct comparison of every plan/record/binding/digest for supported rows and the complete Lean vector, including the supported row's bytes actually written.

Update existing tests without losing trust coverage:

- `src/kani.rs`: all three existing unit tests use opaque operations. Replace them with genuine DEFINED-ONLY positive harness/bundle/sanitization controls and add separate opaque-refusal assertions; preserve W4 elsewhere.
- `src/artifact.rs` unit expectations: monoid batch becomes 7 records/4 plans with no Kani, as reviewed.
- `src/gpu.rs` test-only expectations: public opaque `export_kani_bundle` returns `UnsupportedExport`; SMT/Lean assertions unchanged.
- `tests/scoping.rs`: its opaque `k` export expectation becomes typed refusal without weakening declaration/validation checks.
- `tests/kani_emission.rs`: U18 defined controls and W4 remain; add opaque refusal separately.
- `tests/export_golden.rs` and `tests/golden/verification_report.{json,md}` (AFTER U28): Kani cells for opaque rows change from dryrun with artifact paths to unrun; no other cell or assertion is loosened.
- `tests/{artifact_identity,backend_serialization,identity_binding,json_validity,plan_binding,report_summaries,runner_policy,transcript_authority}.rs` and `tests/scoping.rs`: preserve opaque-absence controls AND explicitly add supported defined-only or mixed fixtures carrying the same trust, digest, serialization, position and truncation assertions. Do not replace those trust tests with absence-only checks. Leave unaffected manually constructed cases alone. `identity_binding.rs:434–456` is already a supported Boolean goal; `paths.rs` is path-only and is OUT of scope.

## File list

In scope after U28 merges:

- `karpal-verify/src/{smt,kani,artifact}.rs`.
- `karpal-verify/src/gpu.rs` — test-only expectations described above.
- `karpal-verify/tests/{smt_emission,kani_soundness,artifact_backend_support}.rs` — new.
- `karpal-verify/tests/{kani_emission,scoping,artifact_identity,backend_serialization,identity_binding,json_validity,plan_binding,report_summaries,runner_policy,transcript_authority}.rs` — only the authorized opaque-absence and added supported/mixed coverage changes.
- `karpal-verify/tests/export_golden.rs` and `tests/golden/verification_report.{json,md}` — Kani-cell changes only, coordinated on top of U28.
- Other golden files only for actual SMT/Kani emission changes, with exact regeneration diff.

Out of scope: `tests/common/mod.rs` and `obligation.rs` (U30), `lean.rs` (U28), `paths.rs`, report/runner implementation, CHANGELOG and API map. Report any other failure rather than editing it.

## Mutants (matched controls green; named test failure required)

- `smt_raw_string_comparison_instead_of_payload` — #17 semantic identity test fails while `a-b`/`a+b` remains accepted.
- `smt_opaque_parameters_included`, `smt_cross_definition_parameter_reuse_rejected`, `smt_parameter_global_preflight_removed`, `smt_parameter_parameter_preflight_removed`, `smt_global_global_preflight_removed` — scope tests fail.
- `kani_eq_outer_parens_removed`, `kani_eq_left_parens_removed`, `kani_eq_right_parens_removed`, `kani_implies_grouping_removed`, `kani_nested_or_not_grouping_removed` — exact source tests fail; left/right semantic witnesses kill their respective operand mutants.
- `kani_assumptions_removed`, `kani_assumptions_reordered`, `kani_assumptions_wrong_env` — premise tests fail on source/order/scope, not merely exit status.
- `kani_keyword_guard_removed`, `kani_prelude_variant_not_allocated`, `kani_punctuation_binding_unchanged`, `kani_keyword_collision_suffix_removed` — edition-2024 identifier tests fail.
- `kani_opaque_refusal_removed` — typed-refusal test fails; a generated panic/compile failure alone is NOT the kill.
- `artifact_whole_bundle_error_restored`, `artifact_supported_rows_skipped`, `artifact_indices_renumbered`, `artifact_dry_run_not_aligned` — artifact tests 9–12 fail on original position and exact bindings.
- `artifact_real_named_error_backend_changed_to_kani`, `artifact_malformed_bundle_skipped`, `artifact_smt_error_swallowed`, `artifact_lean_vector_truncated` — error-isolation tests 10–12 fail; the Real/Named writer oracle is the post-U28 `ArtifactError::Invalid` with backend `lean`, not a successful batch with Kani absent. The Lean unsupported case is an integrated U28/U29 check, not a baseline-only claim.
- `w4_typed_literal_or_checked_arithmetic_removed` — a PRODUCTION mutation removing necessary typed-literal or checked-arithmetic emission makes the W4 compile control fail; do not weaken the test assertion itself.

Compile failures and anchor misses are separate classifications. Any survivor needs an in-domain witness or written path-by-path equivalence argument.

## Completion and orchestration

Regression tests require RED→GREEN; existing valid controls are green-before/green-after. Provider binaries are unavailable to fixture-only gates: do not invoke external SMT solvers, Lean, Kani or `tests/provider_execution.rs`'s live-provider paths.

Use fresh `target/gates/u29-<attempt>` labels and the NINE self-contained commands listed below, each returning the producer's own exit status and printing its own exit line:

bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify > "$G/test.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[|panicked" "$G/test.log" | tail -25; echo "test.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --features amari > "$G/test-amari.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-amari.log" | tail -10; echo "test-amari.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --no-default-features --features alloc --lib > "$G/test-alloc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-alloc.log" | tail -5; echo "test-alloc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test -p karpal-verify --doc > "$G/test-doc.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-doc.log" | tail -5; echo "test-doc.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --all-targets --all-features -- -D warnings > "$G/clippy.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy.log" | head -10; echo "clippy.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo clippy -p karpal-verify --lib --no-default-features -- -D warnings > "$G/clippy-nodef.log" 2>&1; rc=$?; grep -E "^(error|warning)" "$G/clippy-nodef.log" | head -10; echo "clippy-nodef.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo fmt --all --check > "$G/fmt.log" 2>&1; rc=$?; tail -5 "$G/fmt.log"; echo "fmt.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo test --workspace > "$G/test-workspace.log" 2>&1; rc=$?; grep -E "test result|FAILED|error\[" "$G/test-workspace.log" | awk "/test result/ {p+=\$4; f+=\$6} /FAILED|error\[/ {print} END {print \"workspace passed=\" p \" failed=\" f}"; echo "test-workspace.log exit=$rc"; exit $rc'
bash -c 'set +e; G=target/gates/u29-<attempt>; mkdir -p "$G"; RUSTUP_TOOLCHAIN=nightly-2026-12-11 cargo build --no-default-features -p karpal-verify > "$G/build-nodef.log" 2>&1; rc=$?; tail -5 "$G/build-nodef.log"; echo "build-nodef.log exit=$rc"; exit $rc'

The implementer moment runs NO git commands and leaves changes dirty. The orchestrator performs spec review, code-quality review, adapted R5 replay, independent mutations and integrated merge gates, and alone records final SHA/commit/merge.

## Report

Per finding and contract-review addition: RED→GREEN tests and exact source/behavior before/after; supported-fixture preservation; public export versus artifact-skip behavior; binding/digest comparisons; golden diff summary; mutation classifications; nine exit lines and totals; files touched; ambiguities. No external provers are run.
