# Plan r2 — U34: report attribution integrity (R6 #4)

Unit of `audit-0.10-karpal-verify-r6-fix-round.md`, after U33. Base: current `chore/audit-karpal-verify` with U33 merged. Worktree `/home/lucien/worktrees/Karpal/verify-u34`, branch `verify-u34`.

R2 separates certificate/receipt validity from attribution validity, covers mutable row identities/witnesses, and fixes exact failure/suppression oracles.

## Oracle (binding)

Execute a genuine two-theorem Lean module with `alpha` at line 5 and `beta` at line 10, then emit `M.lean:5:1: warning: theorem «M».«alpha» failed`. Initially alpha’s diagnostic is attributed to alpha and success is true. After `report.lean_module.as_mut().unwrap().theorems.swap(0, 1)`, current code renders alpha’s diagnostic as beta’s while retaining success. Execution receipt and transcript are unchanged.

A swapped, substituted, reordered, truncated or otherwise inconsistent public theorem map or row identity must never silently redirect current diagnostics. Fail closed with typed `theorem mapping` refusals while preserving independent higher-priority receipt/statement behavior.

## Design (binding)

### 1. Canonical mapping and row identity validation

Before any mapping-dependent row diagnostic, theorem-failure or row-witness attribution is consumed:

- Recompute canonical Lean export from the report’s ordered full obligations and checked module name. Anchor attribution to the bound ordered statement digests and canonical source digest, not merely equality between two publicly mutable structures. A coordinated obligation/map/row replacement that makes canonical equality true while module `statement` fails must still suppress unverifiable attribution.
- Compare the complete ordered `LeanTheorem` list by every derived field, including theorem name, obligation name, `property`, `origin_summary` and both physical span endpoints. `LeanTheorem` has no witness field; derive expected witnesses from the checked module/name.
- Validate positional row correspondence: row ID equals its canonical position, row obligation name equals canonical obligation name, and displayed `lean_theorem_ref` equals the derived canonical witness. Mutable-ID fallback must not redirect a diagnostic to a same-named or substituted row.
- Validate only when those checks are needed for attribution, using one fresh validation shared within each operation/render and no persistent cache. Public mutations are visible immediately.

### 2. Independent precedence and valid-prefix behavior

Attribution validity does NOT replace existing receipt/statement/certificate rules:

- Preserve existing higher-priority refusal precedence and valid-prefix certification. If `report.obligations` is truncated to one row, row 0 may remain Certified while the module fails `statement`; do not relabel that as `theorem mapping`.
- If both the map and stdout change, `execution changed` retains precedence and alpha is not reassigned. A genuine map must still render changed transcripts and U27 error diagnostics. If the map is inconsistent or cannot be verified, never attribute through it even on failed/untrusted/changed executions.
- Mapping/row-identity refusal is a Lean-row/module-identity failure only when existing higher-priority checks otherwise permit mapping evaluation. Preserve absent-module stored fallback and present-module-without-result U25 behavior.

### 3. Exact isolated-swap outcome

For the original two-row R6 swap:

- `(executed, success, failure, unrun, is_success) = (2, 0, 2, 0, false)`.
- Exactly two ordered row Lean `theorem mapping` details, with no duplicate independent module detail for the same originating mapping failure.
- Failed/untrusted Lean renderings with null certificates, empty row diagnostic arrays and empty module theorem-failure list, plus corresponding Markdown counts.
- Raw module diagnostics remain independent of the map and stay visible. Do not suppress raw transcript text merely because row attribution is refused.

Genuine maps remain successful. Same-length field-only substitutions for obligation name, property, origin summary and both span endpoints must each fail closed rather than pass a length-only comparison.

## Tests (write first)

Create `karpal-verify/tests/report_attribution.rs` with `#![cfg(feature = "std")]`:

1. `swapped_theorem_map_fails_closed_without_reattribution` — exact R6 case with all counts, two ordered details, null certificates, empty row diagnostics/module theorem-failures, raw module diagnostics and JSON/Markdown refusal. Restore the map and verify success/freshness again.
2. `row_identity_and_witness_substitution_fails` — with canonical vector equality true, duplicate beta ID to 0, rename alpha’s obligation name to beta, and replace alpha’s `lean_theorem_ref` with beta’s witness. Each must fail closed without displaying the wrong attribution or success, with exact `module_check()` and `lean_check_for()` refusal assertions.
3. `field_and_span_substitutions_fail` — same-length obligation name, property, origin summary, declaration start/end substitutions all fail closed; genuine controls pass. Include an independent theorem-name-only substitution and a truncated map, distinct from truncated obligations.
4. `receipt_statement_and_transcript_precedence_is_preserved` — truncated obligations retain valid-prefix row certification with module `statement` refusal; coordinated obligation/map/row replacement that satisfies canonical equality while module `statement` fails still suppresses unverifiable attribution; swapped map + changed stdout retains `execution changed` and no reattribution; genuine map renders changed transcripts and U27 error diagnostics. Include failed/untrusted/changed executions with inconsistent maps.
5. `mapping_validation_is_per_operation` — swap, evaluate, restore, evaluate again, then substitute a different map and evaluate, proving no persistent cache hides public mutations. Include absent-module stored fallback and present-module-without-result behavior.

Use file-reading fixtures only; no external provers. Record exact R6 RED→GREEN and genuine controls.

## File list

- `karpal-verify/src/report.rs` — canonical mapping/row-identity validation and attribution gating only; preserve receipt and outcome algebra.
- `karpal-verify/tests/report_attribution.rs` — new.

Out of scope: U32/U33 text/authority, U35 allocation work, U36 API/CHANGELOG.

## Mutants (matched controls green)

- `theorem_map_validation_removed` — exact R6 swapped success/reattribution returns.
- `theorem_map_only_length_checked` — same-length substituted map is accepted incorrectly.
- `theorem_map_spans_not_checked` — modified physical span is accepted incorrectly.
- `row_identity_guard_bypassed` — duplicated beta ID/mutable-name fallback reattributes alpha under beta.
- `row_witness_guard_bypassed` — substituted `lean_theorem_ref` displays beta while success is retained.
- `mapping_validation_cached` — restore/mutate sequence shows stale result instead of fresh revalidation.
- `row_diagnostic_guard_bypassed` — swapped map reappears in a row’s diagnostic array despite the typed refusal.
- `module_theorem_failure_guard_bypassed` — swapped map reappears in the module theorem-failure list even when row diagnostic arrays remain empty; raw module diagnostics remain independently visible.

Compile failures and anchor misses are separate; any survivor needs an in-domain witness or equivalence argument.

## Completion gates

Use fresh `target/gates/u34-<attempt>` logs and producer-owned exits:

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
12. `cargo test -p karpal-verify --test report_attribution`.

Implementer runs NO git commands and leaves dirty. Orchestrator owns independent reviews, mutations, integrated merge gates and final commit/merge/push.

## Report

Exact original/swapped/substituted outcomes, failure propagation, precedence, freshness and valid controls, mutation classifications, all exits/totals, files touched and ambiguities. No external provers.
