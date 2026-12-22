# U36/U40 — consolidated mutation ledger

Unit of `docs/plans/audit-0.10-karpal-verify-u36-r2.md` (R6 #7), extended by `docs/plans/audit-0.10-karpal-verify-u40.md` to schema `u36-evidence/2` with U37–U39. The sole canonical manifest is `docs/plans/u36-mutations/evidence.json`; the seven portable source snapshots are cited there by SHA-256 and are byte-identical to the accepted orchestrator ledgers. Case identities, verdicts, controls, required mappings, per-case evidence, category membership and totals below are recomputed from those snapshots by `render_evidence.py` and validated by `check_u36_evidence.py`.

## Exact unit ledgers

| Unit | Accepted source | Portable snapshot | SHA-256 | Named kills | Compile failures | Survivors | Notes |
|---|---|---|---|---:|---:|---:|---|
| U32 | `/tmp/verify-u32-mutations-v2/results.json` | `docs/plans/u36-mutations/source-results/u32.json` | `bf786a2daab9ce71a93afb23376e819248130b1944142216ad22e081305f8d08` | 9 | 0 | 0 | All 9 listed below; 3 matched controls green; behavior B01 (backend literal and comment safety (U32)). |
| U33 | `/tmp/verify-u33-mutations-v1/results.json` | `docs/plans/u36-mutations/source-results/u33.json` | `573c5f3c3401a1edfaee5e6b726a07edab6cd916d7a1b8b2139666520a1a0e8a` | 11 | 0 | 0 | All 11 listed below; 4 matched controls green; behavior B02 (streaming JSON transcript policy and direct-certificate identity (U33)). |
| U34 | `/tmp/verify-u34-mutations-v1/results.json` | `docs/plans/u36-mutations/source-results/u34.json` | `c036b16188c5cc3ef255e97ed9453edfa426aab3d654a4c4f3f0c24b0da5f6e1` | 13 | 0 | 0 | All 13 listed below; 3 matched controls green; behavior B03 (report attribution integrity (U34)). |
| U35 | `/tmp/verify-u35-mutations-v1/results.json` | `docs/plans/u36-mutations/source-results/u35.json` | `5ebd42ec2a84f702a4c3d20c916ec6746b697fe447bcbd9cbffa96a5be4e4609` | 30 | 0 | 0 | 30 named kills; 0 compile failures; 0 survivors; 6 required mutants mapped; 3 matched controls; behavior B04 (deterministic validation and Kani allocation work bounds (U35)). |
| U37 | `/tmp/verify-u37-mutations-v1/results.json` | `docs/plans/u36-mutations/source-results/u37.json` | `507dbaa907f511cb2b15cb0fee029eec8976c7dcdb69290daa7526840e78ace9` | 5 | 0 | 0 | All 5 listed below; 2 matched controls green; behavior B06 (SMT named-sort semantics (U37)). |
| U38 | `/tmp/verify-u38-mutations-v1/results.json` | `docs/plans/u36-mutations/source-results/u38.json` | `71d74821dda8673bccbc29e12605898a0db1eb8cf838c313d2066d985a84d2b4` | 6 | 0 | 0 | All 6 listed below; 2 matched controls green; behavior B07 (source-aware Lean diagnostic attribution (U38)). |
| U39 | `/tmp/verify-u39-mutations-v7/results.json` | `docs/plans/u36-mutations/source-results/u39.json` | `ad0bb9a4aba7d9f2ec8282ceca935c3791000c6a6ee8ccfcb6e0c09b0750b8de` | 24 | 0 | 0 | 24 named kills; 0 compile failures; 0 survivors; 6 matched controls; behavior B08 (fixture safety and integrity at achieved scope (U39), residuals R1-R7 in audit-0.10-karpal-verify-u39.md). |
| **Total** | — | — | — | **98** | **0** | **0** | **98 named kills / 0 compile failures / 0 survivors** |

Compile failures and probe errors are not named kills; none are counted here. Recomputed across U32–U35 and U37–U39: 98 named kills, 0 compile failures and 0 survivors.

## U32 — 9 kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u32-mutations-v2/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u32.json` (SHA-256 `bf786a2daab9ce71a93afb23376e819248130b1944142216ad22e081305f8d08`). Matched controls green: `control-text`, `control-amari`, `control-kani` (all rc 0).

| Mutant | rc | Classification |
|---|---:|---|
| `smt_comment_sanitizer_removed` | 101 | named kill |
| `smt_comment_only_newline_sanitized` | 101 | named kill |
| `smt_property_field_bypassed` | 101 | named kill |
| `smt_origin_crate_field_bypassed` | 101 | named kill |
| `smt_origin_item_field_bypassed` | 101 | named kill |
| `kani_direction_escape_removed` | 101 | named kill |
| `kani_comment_sanitizer_removed` | 101 | named kill |
| `kani_assertion_message_lost` | 101 | named kill |
| `rust_string_ordinary_escaping_regressed` | 101 | named kill |

## U33 — 11 kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u33-mutations-v1/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u33.json` (SHA-256 `573c5f3c3401a1edfaee5e6b726a07edab6cd916d7a1b8b2139666520a1a0e8a`). Matched controls green: `control-json`, `control-runner`, `control-report`, `control-lib` (all rc 0).

| Mutant | rc | Classification |
|---|---:|---|
| `json_policy_admission_ignored` | 101 | named kill |
| `json_policy_ignores_nested_or_escaped_values` | 101 | named kill |
| `json_policy_counts_every_value_separately` | 101 | named kill |
| `json_already_error_duplicated` | 101 | named kill |
| `json_keys_counted_as_values` | 101 | named kill |
| `json_malformed_partial_policy_committed` | 101 | named kill |
| `direct_position_checks_only_unequal_some_ids` | 101 | named kill |
| `direct_lean_positions_not_required_none` | 101 | named kill |
| `direct_module_path_not_checked` | 101 | named kill |
| `module_mismatch_details_generic` | 101 | named kill |
| `identity_checked_before_receipt` | 101 | named kill |

## U34 — 13 kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u34-mutations-v1/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u34.json` (SHA-256 `c036b16188c5cc3ef255e97ed9453edfa426aab3d654a4c4f3f0c24b0da5f6e1`). Matched controls green: `control-attribution`, `control-consumption`, `control-lib` (all rc 0).

| Mutant | rc | Classification |
|---|---:|---|
| `theorem_map_validation_removed` | 101 | named kill |
| `theorem_map_only_length_checked` | 101 | named kill |
| `theorem_map_spans_not_checked` | 101 | named kill |
| `row_identity_guard_bypassed` | 101 | named kill |
| `row_witness_guard_bypassed` | 101 | named kill |
| `mapping_validation_cached` | 101 | named kill |
| `row_diagnostic_guard_bypassed` | 101 | named kill |
| `module_theorem_failure_guard_bypassed` | 101 | named kill |
| `observed_binding_anchor_bypassed` | 101 | named kill |
| `execution_digest_contradiction_ignored` | 101 | named kill |
| `missing_digest_guard_removed` | 101 | named kill |
| `dry_public_digest_allows_attribution` | 101 | named kill |
| `missing_result_witness_fallback` | 101 | named kill |

## U37 — 5 kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u37-mutations-v1/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u37.json` (SHA-256 `507dbaa907f511cb2b15cb0fee029eec8976c7dcdb69290daa7526840e78ace9`). Matched controls green: `control-smt`, `control-lib` (all rc 0).

| Mutant | rc | Classification |
|---|---:|---|
| `named_sort_rendered_as_builtin` | 101 | named kill |
| `named_sort_declaration_removed` | 101 | named kill |
| `named_sort_declarations_duplicated` | 101 | named kill |
| `named_sort_declaration_order_nondeterministic` | 101 | named kill |
| `builtin_script_changed` | 101 | named kill |

## U38 — 6 kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u38-mutations-v1/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u38.json` (SHA-256 `71d74821dda8673bccbc29e12605898a0db1eb8cf838c313d2066d985a84d2b4`). Matched controls green: `controls-before`, `controls-after` (all rc 0).

| Mutant | rc | Classification |
|---|---:|---|
| `foreign_file_line_fallback_accepted` | 101 | named kill |
| `snapshot_prefix_accepted_without_digest` | 101 | named kill |
| `wrong_snapshot_digest_accepted` | 101 | named kill |
| `unknown_file_line_fallback_accepted` | 101 | named kill |
| `raw_foreign_diagnostics_suppressed` | 101 | named kill |
| `valid_module_path_rejected` | 101 | named kill |

## U35 — 30 named kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u35-mutations-v1/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u35.json` (SHA-256 `5ebd42ec2a84f702a4c3d20c916ec6746b697fe447bcbd9cbffa96a5be4e4609`). Matched controls: `orchestrator full matrix 14/14 exit 0`, `allocation_work 6 passed / 1 ignored`, `library work controls 3 passed`.

### Required-mutant mapping (all six present)

| Required mutant | Case | Evidence |
|---|---|---|
| `cycle_adjacency_deep_string_clone` | `classic:deep` | `o=101, a=101` |
| `cycle_adjacency_shallow_reference_clone` | `classic:shallow_refs` | `o=101, a=0` |
| `definition_ready_set_rescanned` | `classic:scan_set` | `o=101, a=0` |
| `kani_reserved_set_cloned_per_definition` | `classic:zero_only` | `a=101` |
| `kani_reserved_set_cloned_only_for_nonempty_parameters` | `classic:param_only` | `a=101` |
| `kani_output_changed` | `kani_output_changed` | `allocation_work=101` |

### All U35 cases

| Case | Verdict | Evidence | Category |
|---|---|---|---|
| `classic:shallow` | kill | `o=101, a=0` | operation-only |
| `classic:shallow_refs` | kill | `o=101, a=0` | operation-only |
| `classic:deep` | kill | `o=101, a=101` | allocation |
| `classic:clone` | kill | `o=101` | operation-only |
| `classic:scan` | kill | `o=101, a=0` | operation-only |
| `classic:scan_keep` | kill | `o=101, a=0` | operation-only |
| `classic:scan_set` | kill | `o=101, a=0` | operation-only |
| `classic:no_alloc` | kill | `a=101` | allocation |
| `classic:no_reserved` | kill | `a=101` | allocation |
| `classic:no_candidate` | kill | `o=101` | operation-only |
| `classic:no_dfs_visit` | kill | `o=101` | operation-only |
| `classic:no_decrement` | kill | `o=101` | operation-only |
| `classic:no_clone` | kill | `o=101` | operation-only |
| `classic:no_emit_read` | kill | `o=101` | operation-only |
| `classic:param_only` | kill | `a=101` | allocation |
| `classic:zero_only` | kill | `a=101` | allocation |
| `classic:base` | kill | `a=101` | allocation |
| `extra:dead_alloc` | kill | `a=101` | allocation |
| `extra:dead_alloc_zeroed` | kill | `a=101` | allocation |
| `extra:dead_realloc` | kill | `a=101` | allocation |
| `extra:dead_pop` | kill | `o=101` | operation-only |
| `extra:dead_remove` | kill | `o=101` | operation-only |
| `extra:dead_take` | kill | `o=101` | operation-only |
| `extra:dead_contains` | kill | `o=101` | operation-only |
| `extra:dead_iter` | kill | `o=101` | operation-only |
| `extra:dead_sum` | kill | `o=101` | operation-only |
| `extra:scan_contains` | kill | `o=101, a=0` | operation-only |
| `extra:scan_iter` | kill | `o=101, a=0` | operation-only |
| `extra:dead_remaining` | kill | `o=101` | operation-only |
| `kani_output_changed` | kill | `allocation_work=101` | output-oracle |

### Distinction: operation-only shallow-copy/rescan kills versus allocation kills

- **Operation-only kills (20), with no allocation failure required:** `classic:shallow` (o=101, a=0), `classic:shallow_refs` (o=101, a=0), `classic:clone` (o=101), `classic:scan` (o=101, a=0), `classic:scan_keep` (o=101, a=0), `classic:scan_set` (o=101, a=0), `classic:no_candidate` (o=101), `classic:no_dfs_visit` (o=101), `classic:no_decrement` (o=101), `classic:no_clone` (o=101), `classic:no_emit_read` (o=101), `extra:dead_pop` (o=101), `extra:dead_remove` (o=101), `extra:dead_take` (o=101), `extra:dead_contains` (o=101), `extra:dead_iter` (o=101), `extra:dead_sum` (o=101), `extra:scan_contains` (o=101, a=0), `extra:scan_iter` (o=101, a=0), `extra:dead_remaining` (o=101). These are killed by operation/candidate/adjacency counters or deterministic behavior without claiming allocation failures.
- **Allocation kills (9):** `classic:deep` (o=101, a=101), `classic:no_alloc` (a=101), `classic:no_reserved` (a=101), `classic:param_only` (a=101), `classic:zero_only` (a=101), `classic:base` (a=101), `extra:dead_alloc` (a=101), `extra:dead_alloc_zeroed` (a=101), `extra:dead_realloc` (a=101). Shallow-copy/rescan representation kills are not required to fail allocation.
- **Output/byte-oracle kills (1):** `kani_output_changed` (allocation_work=101), killed for changed source/output, not counted as an allocation-counter failure.

The 20 operation-only + 9 allocation + 1 output-oracle = **30 named kills**; compile failures **0**, survivors **0**.

## U39 — 24 named kills / 0 compile failures / 0 survivors

Source `/tmp/verify-u39-mutations-v7/results.json`; portable snapshot `docs/plans/u36-mutations/source-results/u39.json` (SHA-256 `ad0bb9a4aba7d9f2ec8282ceca935c3791000c6a6ee8ccfcb6e0c09b0750b8de`). Matched controls green: `before-control-guard`, `before-control-regression`, `before-control-certificate`, `after-control-guard`, `after-control-regression`, `after-control-certificate` (all rc 0).

U39 closed at achieved scope by operator decision and **did not meet its zero-P1/P2 gate**; the failed-read class carries recorded residuals R1–R7 in `docs/plans/audit-0.10-karpal-verify-u39.md`. This snapshot records the accepted mutation ledger only and does not soften that outcome.

| Mutant | Class | Path | rc | Classification |
|---|---|---|---:|---|
| `delete_before_create_removes_unowned_root` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `existing_marker_overwritten` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `fail_closed_policy_ignored` | cfg-setup-bypass | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `root_link_target_not_verified` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `path_identity_not_reverified_after_clearing` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `marker_not_reverified_before_removal` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `marker_token_not_checked_in_entry` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `node_identity_not_checked_in_entry` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `path_identity_verification_removed` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `marker_verification_removed` | root-deletion | `karpal-verify/tests/common/fixture.rs` | 101 | named kill |
| `ignored_read_failure_exit_not_asserted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `stdout_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `stderr_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `status_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `smt_status_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `kani_status_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `lean_status_equality_removed` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `report_rows_after_first_unchecked` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `required_smt_row_absence_accepted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `expected_trust_not_asserted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `stored_smt_parse_mismatch_accepted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `stored_lean_parse_mismatch_accepted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `process_failure_exit_not_asserted` | ignored-read-failure | `karpal-verify/tests/common/execution.rs` | 101 | named kill |
| `substituted_certificate_bytes_accepted` | substituted-certificate-bytes | `karpal-verify/src/runner.rs` | 101 | named kill |

## Totals and historical boundary

- **U32 9 + U33 11 + U34 13 + U35 30 + U37 5 + U38 6 + U39 24 = 98 named kills / 0 compile failures / 0 survivors.**
- Historical U31 extraction `docs/plans/u31-mutations/api-records.json` SHA-256 `e2bcbc853b7f7627f98d62edc71574d8a53db4ed6fb9134a94833ab2cc474e02` is preserved byte-identically (base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` → head `4312216c1cf855edad54e21ec7da8353e7b9418e`; raw 295 / production 276 / fixture 19); P245/P251 are corrected from `not-a-change` to behavior-only `breaking` and production totals become addition 138, breaking 128, not-a-change 10.
- Historical U19 record: corrected 3 named + 5 aborts + 0 compile + 0 survivors + 0 anchor misses of 8 (`SIGABRT (signal 6)`). Owned-move oracle: base `2453b82d0eac9125e8d84b4a8eeaed97ad152477` rc 0; final code HEAD `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` rc 101 `E0509`; borrowed-field control at `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` rc 0 with stdout exactly `['x', 'x', 'x']`.
- Incremental U36 extraction `docs/plans/u36-mutations/api-records.json` SHA-256 `e9f332a14e731bf0e3f2f0c9ae13a3f6b679607506c6868fdd4c7610770c1e38` (base `4312216c1cf855edad54e21ec7da8353e7b9418e` → final code HEAD `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2`) has raw 3 / production 3 / fixture 0, all additive A01–A03 `json::JsonTranscriptPolicy` rows; no production source or test behavior changes are made by U36.
- Incremental U40 extraction `docs/plans/u36-mutations/api-records-u40.json` SHA-256 `4c73f6bd2c1c3d4d3f24a24f681c7354778028e8cfc3cb5efe0d1671669e24be` (base `1fac76f21098c0d5ca2c0cceb94a5f1dbb7dddc2` → head `a64521baa96f1ab6cc89c1454ab5da2ae3c9548d`) has raw 79 / production 0 / fixture 79, with 0 production additions and no changed public production lines; U40 complete-declaration oracle checked 124/124 headers with 0 changed across the eight changed production files.
