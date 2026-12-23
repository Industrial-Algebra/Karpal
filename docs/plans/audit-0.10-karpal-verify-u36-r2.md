# Plan r2 — U36: canonical JSON evidence and generated Markdown (R6 #7)

Supersedes `audit-0.10-karpal-verify-u36.md` for implementation. Base: `f7655d58881dccbb23a3dfe0c9fd48242eca3352`. Fresh worktree `/home/lucien/worktrees/Karpal/verify-u36-r2`, branch `verify-u36-r2`.

## Reason for redesign

The first U36 implementation did not converge: its checker attempted to reject arbitrary contradictory Markdown prose, producing repeated formatting/parser findings. U32–U35 are independently converged and merged; this is solely an evidence-representation failure. Do not resume or merge `verify-u36`.

**R2 rule: JSON is the only machine-checked authority. Markdown is generated output, never parsed as evidence.** CHANGELOG prose is human/reviewer-checked only. No arbitrary Markdown mutation or CommonMark parser arms race.

## Preserved binding oracles

1. Base `2453b82d0eac9125e8d84b4a8eeaed97ad152477`: `parse_smt_status("sat\nunsat")` → `Some(Unsat)` and `parse_smt_status("unsupported")` → `None`.
2. Final code HEAD `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`: the same inputs → `Some(Sat)` and `Some(Unknown)`. Signature unchanged; behavior changed.
3. Historical U31 extraction remains **295 raw / 276 production / 19 fixture**, byte-identical retained JSON SHA `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02`. Correct only historical P245/P251 to behavior-only breaking and update its classification totals; preserve all occurrence rows and base/head.
4. U31 plan's owned-move E0509 occurs at final/current HEAD, not base; borrowed control runs with exactly three `x` lines.
5. Incremental `4312216c1cf855edad54e21ec7da8353e7b9418e..1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` extraction has **3 raw / 3 production / 0 fixture**, all additive U33 `json::JsonTranscriptPolicy` rows (type, `admission`, `error_marker`), retained byte-identical JSON SHA `e9f332a14e731bf0e3f2f0c9ae13a3f6b679607506c6868fdd4c7610770c1e38`.
6. Complete-declaration oracle compares **147 / 147** public function headers across the seven changed production files, zero changed, and detects a continuation-line-only mutation that the `pub`-line regex cannot see.
7. Alloc-only Clippy and the full final test matrix are green. No production source or test behavior changes.

## Canonical evidence model

Create `docs/plans/u36-mutations/evidence.json` as the **single canonical manifest and top-level evidence index**. It uses fixed identifiers, enums, exact ranges/mappings and SHA-256-pinned relative paths to referenced evidence; it does not duplicate per-case evidence into a second mutable JSON document.

The manifest references:

- historical and incremental extraction records, their exact ranges/counts and retained SHA-256 pins;
- the complete-declaration oracle record and its 147/147 zero-change result plus continuation-mutation control;
- both exact parse-status input/output mappings and their structured migration identifier;
- fixed U32–U35 behavior/migration record identifiers and destinations;
- portable source ledgers under `docs/plans/u36-mutations/source-results/{u32,u33,u34,u35}.json`, copied byte-for-byte from the accepted orchestrator ledgers;
- the historical U31 oracle and historical U19 record.

Referenced artifacts are authoritative for their own detailed contents. The checker follows manifest references and validates actual source verdicts, required mappings, controls, evidence, case identities, category membership and totals against the immutable inventory below. It must not merely compare two mutable summaries or parse hardcoded Markdown strings. Expected aggregates are **63 named kills / 0 compile failures / 0 survivors** and U35 **20 operation-only / 9 allocation / 1 output-oracle**, recomputed from referenced evidence.

## Immutable evidence inventory (binding completeness oracle)

Completeness is defined independently of the new canonical JSON. The accepted source ledgers and their required inventories are:

- U32 `/tmp/verify-u32-mutations-v2/results.json`, SHA-256 `bf786a2daab9ce71a93afb23376e819248130b1944142216ad22e081305f8d08`: `smt_comment_sanitizer_removed`, `smt_comment_only_newline_sanitized`, `smt_property_field_bypassed`, `smt_origin_crate_field_bypassed`, `smt_origin_item_field_bypassed`, `kani_direction_escape_removed`, `kani_comment_sanitizer_removed`, `kani_assertion_message_lost`, `rust_string_ordinary_escaping_regressed`.
- U33 `/tmp/verify-u33-mutations-v1/results.json`, SHA-256 `573c5f3c3401a1edfaee5e6b726a07edab6cd916d7a1b8b2139666520a1a0e8a`: `json_policy_admission_ignored`, `json_policy_ignores_nested_or_escaped_values`, `json_policy_counts_every_value_separately`, `json_already_error_duplicated`, `json_keys_counted_as_values`, `json_malformed_partial_policy_committed`, `direct_position_checks_only_unequal_some_ids`, `direct_lean_positions_not_required_none`, `direct_module_path_not_checked`, `module_mismatch_details_generic`, `identity_checked_before_receipt`.
- U34 `/tmp/verify-u34-mutations-v1/results.json`, SHA-256 `c036b16188c5cc3ef255e97ed9453edfa426aab3d654a4c4f3f0c24b0da5f6e1`: `theorem_map_validation_removed`, `theorem_map_only_length_checked`, `theorem_map_spans_not_checked`, `row_identity_guard_bypassed`, `row_witness_guard_bypassed`, `mapping_validation_cached`, `row_diagnostic_guard_bypassed`, `module_theorem_failure_guard_bypassed`, `observed_binding_anchor_bypassed`, `execution_digest_contradiction_ignored`, `missing_digest_guard_removed`, `dry_public_digest_allows_attribution`, `missing_result_witness_fallback`.
- U35 `/tmp/verify-u35-mutations-v1/results.json`, SHA-256 `5ebd42ec2a84f702a4c3d20c916ec6746b697fe447bcbd9cbffa96a5be4e4609`: all 30 case identities in that immutable ledger. Required mappings are exactly `cycle_adjacency_deep_string_clone → classic:deep`, `cycle_adjacency_shallow_reference_clone → classic:shallow_refs`, `definition_ready_set_rescanned → classic:scan_set`, `kani_reserved_set_cloned_per_definition → classic:zero_only`, `kani_reserved_set_cloned_only_for_nonempty_parameters → classic:param_only`, `kani_output_changed → kani_output_changed`. Matched controls are exactly `orchestrator full matrix 14/14 exit 0`, `allocation_work 6 passed / 1 ignored`, `library work controls 3 passed`.

`evidence.json` must reference every immutable source ledger and required record identifier without duplicating per-case evidence. Each source snapshot must be byte-identical to its pinned ledger. The checker and generator read every case identity from those referenced snapshots, not from a second manifest copy. U32–U34 matched controls are the green lib/focused controls in their source ledgers.

Required behavior/migration record identifiers are fixed: **B01** inert SMT metadata and direction-safe Kani text; **B02** streaming decoded-value JSON policy and direct position/module identity after receipt precedence; **B03** canonical theorem/row attribution anchored to original evidence, no persistent cache, dry/transcript separation and valid-prefix precedence; **B04** borrowed deterministic validation/Kani scopes with exact output/error behavior and counted-work bounds; **B05** the two exact parse-status behavior mappings and migration. Additive API identity is exactly A01 `JsonTranscriptPolicy`, A02 `admission`, A03 `error_marker`, with I03 its six derives and no root re-export.

## Generator and checker

Create:

- `docs/plans/u36-mutations/render_evidence.py` — reads the manifest and its referenced artifacts and deterministically generates `audit-0.10-karpal-verify-u36-api-map.md` and `audit-0.10-karpal-verify-u36-mutation-ledger.md`.
- `docs/plans/u36-mutations/check_u36_evidence.py` — validates manifest schema/types, fixed identifiers, enums and exact structured values against the immutable inventory above, then follows references to validate source snapshots, retained extraction JSON and declaration/behavior evidence with recomputed totals. It regenerates both Markdown files into a temporary directory and requires byte-identical output. Explanatory prose is never machine-interpreted. Both generated documents must present every required record from their respective immutable inventories, sourced through the manifest references; independent reviewers check presentation completeness separately from byte stability. Stale-output probes mean only generated-byte mismatch, not prose interpretation.
- `docs/plans/u36-mutations/negative_probes.py` — mutates canonical JSON, source-result JSON and generator output mismatches. Wrong verdicts, categories, counts, mappings, missing snapshots, unexpected API rows and stale generated files must fail closed. It must not mutate or parse Markdown prose.

Keep/adapt the fresh-clone `extract_api.py`, `behavior_oracle.py` and `declaration_oracle.py`. Do not retain `check_u36_map.py` or any Markdown parser/checker from R1.

## Documentation edits

- `docs/plans/audit-0.10-karpal-verify-u23-map.md`: P245/P251 correction and classification totals only.
- `docs/plans/audit-0.10-karpal-verify-u31.md`: base/HEAD typo only.
- `CHANGELOG.md`: concise U32–U35 behavior/migration entries and explicit parse-status behavior mappings. This is reviewed prose, not machine-parsed authority.
- Generated U36 API map and mutation ledger, byte-produced from canonical JSON.

U34 wording is “no persistent cache; validation shared within each operation.”

## Acceptance, historical scope and gates

Historical U31 scope is exactly `2453b82d0eac9125e8d84b4a8eeaed97ad152477..4312216c1cf855edad54e21ec7da8353e7b9418e`; incremental U36 scope is exactly `4312216c1cf855edad54e21ec7da8353e7b9418e..1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`; `1fac76f` is the final code HEAD. R6 #7 acceptance explicitly requires both exact parser mappings, P245/P251 reclassification from `not-a-change` to behavior-only breaking in the historical map, the U31 typo correction and the CHANGELOG migration entry.

Independent spec and quality reviews validate the canonical model, immutable inventory completeness, source evidence, generated-document presentation, generator byte stability and all oracles. Findings must identify a violation of this contract; requests to make arbitrary Markdown authoritative are out of scope. Do not add Markdown parsing back.

Fresh `target/gates/u36-r2-<attempt>` producer-owned logs run:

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
12. Historical `docs/plans/u31-mutations/check_u23_map.py`, `extract_api.py`, `term_move_check.py` and `negative_probes.py` with their pinned base/head and byte oracle.
13. New `extract_api.py`, `behavior_oracle.py`, `declaration_oracle.py`, `check_u36_evidence.py` and JSON/generator `negative_probes.py`.
14. Separately reported alloc-only Clippy: `cargo clippy -p karpal-verify --lib --no-default-features --features alloc -- -D warnings`. Gate 7 intentionally remains the no-default/no-alloc configuration; gate 14 enables `alloc` with `std` disabled and must cover the former `trust.rs:186 obligation_digest` warning.

If canonical JSON evidence itself cannot be validated without another parser loop, stop rather than adding a new prose checker.

Implementer runs NO git commands in the governing worktree and leaves it dirty; isolated fresh-clone scripts may do git reads. Orchestrator owns independent reviews, integrated merge gates, commit/merge/push, R6 fix-round record and R7 contract/dispatch. If canonical JSON evidence itself cannot be validated without another parser loop, stop rather than adding a new prose checker.
