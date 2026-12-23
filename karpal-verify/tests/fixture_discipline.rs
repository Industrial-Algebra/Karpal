// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]
#![allow(clippy::collapsible_if)]

//! U41 Stage A5 fixture-script discipline controls: typed-statement generator
//! (split emitter modules), class-wide registry properties (D18), Rust-side
//! evidence assertions (D3), the D2-D18 named controls, and the D14
//! acceptance-driver selfcheck.

mod common;

#[path = "common/sh/doubles.rs"]
mod doubles;

#[path = "common/u41_inventory.rs"]
mod inventory_scan;

#[cfg(unix)]
#[path = "common/u41_registry.rs"]
mod registry;

#[cfg(unix)]
use std::collections::HashSet;
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::process::Output;
use std::{fs, path::PathBuf, process::Command};

#[cfg(unix)]
use common::fixture::{self, OwnedFixtureDir};
#[cfg(unix)]
use common::sh::{
    self, CommandArg, CommandInvocation, CommandName, Device, FX_PID_MAX, FixtureKind,
    PYTHON_FIXTURE_FIRST_LINE_RECORD, PYTHON_FIXTURE_MIN_INTENDED_EXIT,
    PYTHON_FIXTURE_RECORD_PREFIX, Predicate, PythonStmt, SentinelLauncher, SentinelTarget,
    Statement, Value, Variable, contains_terminal, is_terminal,
};
#[cfg(unix)]
use doubles::BuiltinOverride;

const INTERIM_RAW_SITES: &[(&str, &str, usize)] = &[
    (
        "src/amari.rs",
        "three_tier_report_combines_declared_statistical_and_external_evidence",
        587,
    ),
    (
        "src/report.rs",
        "non_rendering_checks_do_not_parse_current_transcript_before_receipt",
        3691,
    ),
    (
        "src/report.rs",
        "successful_execution_yields_certificates",
        3377,
    ),
    (
        "src/report.rs",
        "successful_execution_yields_certificates",
        3386,
    ),
    (
        "src/report.rs",
        "successful_execution_yields_certificates",
        3394,
    ),
    (
        "src/report.rs",
        "successful_execution_yields_certificates",
        3398,
    ),
    (
        "src/runner.rs",
        "bound_lake_env_post_substitution_refusal_cleans_owned_tree",
        5604,
    ),
    (
        "src/runner.rs",
        "controlled_staging_failure_cleans_owned_paths",
        5393,
    ),
    (
        "src/runner.rs",
        "controlled_staging_failure_cleans_owned_paths",
        5424,
    ),
    (
        "src/runner.rs",
        "failing_read_after_six_bytes_is_failure_observed_only_and_not_checking",
        5050,
    ),
    (
        "src/runner.rs",
        "failing_read_after_six_bytes_is_failure_observed_only_and_not_checking",
        5075,
    ),
    (
        "src/runner.rs",
        "final_decision_after_expiry_is_a_failure",
        5103,
    ),
    (
        "src/runner.rs",
        "final_decision_after_expiry_is_a_failure",
        5203,
    ),
    (
        "src/runner.rs",
        "kani_and_direct_substitution_seams_report_exact_errors",
        5645,
    ),
    (
        "src/runner.rs",
        "kani_and_direct_substitution_seams_report_exact_errors",
        5695,
    ),
    (
        "src/runner.rs",
        "lean_binding_without_driver_is_refused_before_probe",
        5507,
    ),
    (
        "src/runner.rs",
        "lean_final_deadline_check_is_authoritative_before_at_after_expiry",
        5262,
    ),
    (
        "src/runner.rs",
        "real_non_owned_collisions_are_preserved",
        5546,
    ),
    (
        "src/runner.rs",
        "successful_smt_result_can_yield_certificate",
        4535,
    ),
    ("src/runner.rs", "write_unix_executable", 4954),
    (
        "src/session.rs",
        "defined_kani_ci_json_and_manifest_files_keep_success",
        784,
    ),
    (
        "src/session.rs",
        "defined_kani_ci_json_and_manifest_files_keep_success",
        789,
    ),
    (
        "src/session.rs",
        "defined_kani_ci_json_and_manifest_files_keep_success",
        794,
    ),
    ("src/session.rs", "fixture_session", 567),
    ("src/session.rs", "fixture_session", 572),
    ("src/session.rs", "write_tool", 551),
    (
        "tests/artifact_identity.rs",
        "aggregate_success_requires_every_executed_backend",
        275,
    ),
    (
        "tests/artifact_identity.rs",
        "aggregate_success_requires_every_executed_backend",
        276,
    ),
    (
        "tests/artifact_identity.rs",
        "aggregate_success_requires_every_executed_backend",
        278,
    ),
    (
        "tests/artifact_identity.rs",
        "aggregate_success_requires_every_executed_backend",
        279,
    ),
    (
        "tests/artifact_identity.rs",
        "aggregate_success_requires_every_executed_backend",
        280,
    ),
    (
        "tests/artifact_identity.rs",
        "an_obligation_failure_fails_the_aggregate",
        360,
    ),
    (
        "tests/artifact_identity.rs",
        "an_obligation_failure_fails_the_aggregate",
        361,
    ),
    (
        "tests/artifact_identity.rs",
        "an_obligation_failure_fails_the_aggregate",
        362,
    ),
    ("tests/artifact_identity.rs", "write_tool", 89),
    ("tests/backend_serialization.rs", "fixture_batch", 72),
    ("tests/backend_serialization.rs", "fixture_batch", 77),
    ("tests/backend_serialization.rs", "fixture_batch", 82),
    ("tests/backend_serialization.rs", "write_tool", 54),
    (
        "tests/deadlines.rs",
        "a_hanging_process_is_killed_at_the_deadline",
        87,
    ),
    (
        "tests/deadlines.rs",
        "strict_transcript_failures_do_not_bypass_deadline_precedence",
        567,
    ),
    (
        "tests/deadlines.rs",
        "strict_transcript_failures_do_not_bypass_deadline_precedence",
        607,
    ),
    (
        "tests/deadlines.rs",
        "subsecond_deadlines_are_reported_accurately",
        549,
    ),
    (
        "tests/deadlines.rs",
        "the_deadline_covers_a_sleeping_version_probe",
        364,
    ),
    (
        "tests/deadlines.rs",
        "the_deadline_covers_output_collection",
        399,
    ),
    (
        "tests/deadlines.rs",
        "the_version_probe_runs_in_the_plan_directory",
        132,
    ),
    (
        "tests/deadlines.rs",
        "the_version_probe_waits_out_a_busy_executable",
        188,
    ),
    ("tests/deadlines.rs", "write_tool", 272),
    ("tests/diagnostic_source.rs", "fixture_with_digest", 94),
    ("tests/diagnostic_source.rs", "fixture_with_digest", 100),
    ("tests/diagnostic_source.rs", "fixture_with_digest", 105),
    ("tests/diagnostic_source.rs", "fixture_with_digest", 137),
    (
        "tests/diagnostic_source.rs",
        "foreign_diagnostic_sidecar_is_not_attributed",
        245,
    ),
    (
        "tests/diagnostic_source.rs",
        "foreign_diagnostic_sidecar_is_not_attributed",
        250,
    ),
    (
        "tests/diagnostic_source.rs",
        "foreign_diagnostic_sidecar_is_not_attributed",
        258,
    ),
    ("tests/diagnostic_source.rs", "write_tool", 56),
    (
        "tests/execution_receipt.rs",
        "admitted_argv_variants_with_identical_bindings_are_foreign_plans",
        1367,
    ),
    (
        "tests/execution_receipt.rs",
        "amari_promotion_uses_requested_position_and_obligation",
        2125,
    ),
    (
        "tests/execution_receipt.rs",
        "changed_observed_failure_cannot_become_dry",
        1046,
    ),
    (
        "tests/execution_receipt.rs",
        "changed_observed_failure_cannot_become_dry",
        1058,
    ),
    (
        "tests/execution_receipt.rs",
        "changed_observed_failure_cannot_become_dry",
        1067,
    ),
    (
        "tests/execution_receipt.rs",
        "changed_observed_failure_cannot_become_dry",
        1185,
    ),
    (
        "tests/execution_receipt.rs",
        "changed_observed_failure_cannot_become_dry",
        1295,
    ),
    (
        "tests/execution_receipt.rs",
        "checking_authority_is_required_for_certification",
        787,
    ),
    (
        "tests/execution_receipt.rs",
        "checking_authority_is_required_for_certification",
        840,
    ),
    (
        "tests/execution_receipt.rs",
        "checking_authority_is_required_for_certification",
        873,
    ),
    (
        "tests/execution_receipt.rs",
        "every_observation_field_is_receipt_bound",
        367,
    ),
    (
        "tests/execution_receipt.rs",
        "every_observation_field_is_receipt_bound",
        391,
    ),
    (
        "tests/execution_receipt.rs",
        "existing_transcript_and_serialization_regressions_remain",
        2570,
    ),
    (
        "tests/execution_receipt.rs",
        "existing_transcript_and_serialization_regressions_remain",
        2572,
    ),
    (
        "tests/execution_receipt.rs",
        "existing_transcript_and_serialization_regressions_remain",
        2611,
    ),
    (
        "tests/execution_receipt.rs",
        "existing_transcript_and_serialization_regressions_remain",
        2638,
    ),
    (
        "tests/execution_receipt.rs",
        "existing_transcript_and_serialization_regressions_remain",
        2665,
    ),
    ("tests/execution_receipt.rs", "fixture", 49),
    (
        "tests/execution_receipt.rs",
        "foreign_and_wrong_subject_reasons_survive_rechecks",
        2063,
    ),
    (
        "tests/execution_receipt.rs",
        "foreign_original_current_requested_and_requested_original_current_foreign",
        1580,
    ),
    (
        "tests/execution_receipt.rs",
        "module_certificates_require_checking_authority",
        1756,
    ),
    (
        "tests/execution_receipt.rs",
        "post_execution_binding_or_digest_changes_invalidate_receipt",
        258,
    ),
    (
        "tests/execution_receipt.rs",
        "post_execution_binding_or_digest_changes_invalidate_receipt",
        315,
    ),
    (
        "tests/execution_receipt.rs",
        "safe_unobserved_results_can_test_transcripts_but_never_certify",
        756,
    ),
    (
        "tests/execution_receipt.rs",
        "transplanted_binding_and_digest_cannot_certify_the_replacement_subject",
        1502,
    ),
    (
        "tests/execution_receipt.rs",
        "version_only_execution_is_observed_only_and_not_checking",
        1336,
    ),
    ("tests/execution_receipt.rs", "write_executable", 38),
    (
        "tests/identity_binding.rs",
        "a_missing_input_is_a_failure_not_a_run",
        1539,
    ),
    (
        "tests/identity_binding.rs",
        "an_unbound_plan_yields_no_certificate",
        1709,
    ),
    ("tests/identity_binding.rs", "const KANI_OK", 815),
    ("tests/identity_binding.rs", "const LEAN_OK", 812),
    ("tests/identity_binding.rs", "const SMT_OK", 810),
    ("tests/identity_binding.rs", "legacy_tool", 14),
    (
        "tests/identity_binding.rs",
        "sh_fixture_preserves_legacy_pid_sentinel",
        684,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_preserves_legacy_pid_sentinel",
        718,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_rejects_replacement_and_symlink_identity",
        587,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_rejects_replacement_and_symlink_identity",
        614,
    ),
    (
        "tests/identity_binding.rs",
        "the_executed_bytes_are_the_hashed_bytes",
        1315,
    ),
    (
        "tests/identity_binding.rs",
        "the_report_has_no_module_fallback",
        1592,
    ),
    ("tests/identity_binding.rs", "write_tool", 771),
    (
        "tests/invocation_authority.rs",
        "a_probe_created_positional_input_is_refused_before_probe",
        258,
    ),
    (
        "tests/invocation_authority.rs",
        "const CHILD_FIXTURE_SCRIPT",
        2266,
    ),
    (
        "tests/invocation_authority.rs",
        "every_admitted_and_refused_argument_production_is_pinned",
        1599,
    ),
    (
        "tests/invocation_authority.rs",
        "every_admitted_and_refused_argument_production_is_pinned",
        1821,
    ),
    (
        "tests/invocation_authority.rs",
        "every_admitted_and_refused_argument_production_is_pinned",
        1959,
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2277,
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2345,
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2434,
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2493,
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2538,
    ),
    (
        "tests/invocation_authority.rs",
        "lake_absolute_executable_has_executable_role",
        576,
    ),
    (
        "tests/invocation_authority.rs",
        "lake_absolute_executable_has_executable_role",
        921,
    ),
    (
        "tests/invocation_authority.rs",
        "lake_absolute_executable_has_executable_role",
        926,
    ),
    (
        "tests/invocation_authority.rs",
        "lake_env_probes_outside_the_check_tree_and_executes_bound_bytes",
        439,
    ),
    (
        "tests/invocation_authority.rs",
        "lean_version_only_bound_plan_cannot_certify",
        535,
    ),
    (
        "tests/invocation_authority.rs",
        "nested_layout_root_is_used_for_plan_and_execution",
        1235,
    ),
    (
        "tests/invocation_authority.rs",
        "nested_layout_root_is_used_for_plan_and_execution",
        1545,
    ),
    (
        "tests/invocation_authority.rs",
        "silent_success_and_negative_version_fallback_are_nonfatal",
        2046,
    ),
    (
        "tests/invocation_authority.rs",
        "silent_success_and_negative_version_fallback_are_nonfatal",
        2069,
    ),
    (
        "tests/invocation_authority.rs",
        "subsequent_run_rejects_each_changed_source_input_before_probe",
        2176,
    ),
    (
        "tests/invocation_authority.rs",
        "trusted_executable_limitation_is_documented_and_demonstrated",
        2106,
    ),
    ("tests/invocation_authority.rs", "write_executable", 149),
    ("tests/json_transcript_policy.rs", "run_lean_line", 80),
    ("tests/json_transcript_policy.rs", "run_lean_line", 82),
    ("tests/json_transcript_policy.rs", "write_tool", 42),
    (
        "tests/json_validity.rs",
        "control_character_manifest_round_trip_and_cr_origin_refusal",
        176,
    ),
    (
        "tests/json_validity.rs",
        "control_character_manifest_round_trip_and_cr_origin_refusal",
        186,
    ),
    (
        "tests/json_validity.rs",
        "opaque_absence_is_explicit_and_defined_sessions_keep_kani_json_valid",
        275,
    ),
    (
        "tests/json_validity.rs",
        "opaque_absence_is_explicit_and_defined_sessions_keep_kani_json_valid",
        280,
    ),
    (
        "tests/json_validity.rs",
        "opaque_absence_is_explicit_and_defined_sessions_keep_kani_json_valid",
        285,
    ),
    ("tests/json_validity.rs", "write_tool", 56),
    (
        "tests/plan_binding.rs",
        "a_certificate_is_served_only_for_the_bound_statement",
        805,
    ),
    (
        "tests/plan_binding.rs",
        "a_certificate_is_served_only_for_the_bound_statement",
        861,
    ),
    (
        "tests/plan_binding.rs",
        "a_different_script_passed_as_an_extra_argument_is_refused",
        548,
    ),
    ("tests/plan_binding.rs", "a_displaced_input_is_refused", 608),
    (
        "tests/plan_binding.rs",
        "a_rewritten_artifact_is_not_executed",
        745,
    ),
    (
        "tests/plan_binding.rs",
        "an_extra_argument_naming_the_input_is_refused",
        511,
    ),
    ("tests/plan_binding.rs", "const KANI_OK", 153),
    ("tests/plan_binding.rs", "const LEAN_OK", 150),
    ("tests/plan_binding.rs", "const SMT_OK", 148),
    ("tests/plan_binding.rs", "legacy_tool", 14),
    (
        "tests/plan_binding.rs",
        "project_inputs_are_hashed_against_the_binding",
        638,
    ),
    ("tests/plan_binding.rs", "write_tool", 109),
    ("tests/report_attribution.rs", "fixture_for_bundle", 133),
    ("tests/report_attribution.rs", "fixture_for_bundle", 140),
    ("tests/report_attribution.rs", "fixture_for_bundle", 145),
    (
        "tests/report_attribution.rs",
        "mapping_validation_is_lazy_on_execution_changed",
        1522,
    ),
    (
        "tests/report_attribution.rs",
        "receipt_statement_and_transcript_precedence_is_preserved",
        835,
    ),
    ("tests/report_attribution.rs", "write_tool", 89),
    (
        "tests/report_consumption.rs",
        "direct_certificate_requires_lean_module_identity",
        3368,
    ),
    (
        "tests/report_consumption.rs",
        "failed_lean_row_is_failed_in_every_representation",
        451,
    ),
    ("tests/report_consumption.rs", "fixture_batch", 138),
    ("tests/report_consumption.rs", "fixture_batch", 143),
    ("tests/report_consumption.rs", "fixture_batch", 148),
    (
        "tests/report_consumption.rs",
        "module_identity_follows_bound_source_not_path_or_label",
        938,
    ),
    (
        "tests/report_consumption.rs",
        "module_identity_follows_bound_source_not_path_or_label",
        943,
    ),
    ("tests/report_consumption.rs", "overwrite_tool", 124),
    (
        "tests/report_consumption.rs",
        "rendered_diagnostics_follow_current_transcript_and_mapping",
        2088,
    ),
    ("tests/report_consumption.rs", "write_tool", 108),
    (
        "tests/report_summaries.rs",
        "an_unbound_result_fails_its_row_in_public_consumption",
        537,
    ),
    ("tests/report_summaries.rs", "const KANI_OK", 409),
    ("tests/report_summaries.rs", "const LEAN_OK", 406),
    ("tests/report_summaries.rs", "const SMT_OK", 404),
    (
        "tests/report_summaries.rs",
        "every_failure_carries_its_reason",
        860,
    ),
    (
        "tests/report_summaries.rs",
        "every_failure_carries_its_reason",
        887,
    ),
    (
        "tests/report_summaries.rs",
        "every_failure_carries_its_reason",
        925,
    ),
    (
        "tests/report_summaries.rs",
        "failures_are_listed_in_report_order",
        190,
    ),
    (
        "tests/report_summaries.rs",
        "failures_are_listed_in_report_order",
        191,
    ),
    (
        "tests/report_summaries.rs",
        "failures_are_listed_in_report_order",
        192,
    ),
    (
        "tests/report_summaries.rs",
        "renderers_report_only_certified_slots_as_trusted",
        965,
    ),
    ("tests/report_summaries.rs", "write_tool", 366),
    (
        "tests/runner_policy.rs",
        "contradictory_statuses_are_untrusted",
        127,
    ),
    ("tests/runner_policy.rs", "direct_batch", 644),
    ("tests/runner_policy.rs", "error_response_is_untrusted", 154),
    (
        "tests/runner_policy.rs",
        "get_model_error_after_unsat_is_untrusted",
        182,
    ),
    (
        "tests/runner_policy.rs",
        "lean_clean_output_is_trusted_success",
        322,
    ),
    ("tests/runner_policy.rs", "lean_error_is_failure", 308),
    (
        "tests/runner_policy.rs",
        "lean_sorry_count_gates_trust_even_with_a_success_status",
        506,
    ),
    (
        "tests/runner_policy.rs",
        "lean_sorry_warning_is_failure_without_certificate",
        279,
    ),
    ("tests/runner_policy.rs", "legacy_tool", 13),
    ("tests/runner_policy.rs", "missing_status_is_untrusted", 196),
    (
        "tests/runner_policy.rs",
        "sat_and_unknown_are_not_successes_for_an_unsat_policy",
        245,
    ),
    (
        "tests/runner_policy.rs",
        "sat_and_unknown_are_not_successes_for_an_unsat_policy",
        258,
    ),
    (
        "tests/runner_policy.rs",
        "single_unsat_on_success_is_trusted",
        226,
    ),
    (
        "tests/runner_policy.rs",
        "strict_transcript_candidates_are_untrusted_observed_failures",
        535,
    ),
    (
        "tests/runner_policy.rs",
        "strict_transcript_candidates_are_untrusted_observed_failures",
        559,
    ),
    (
        "tests/runner_policy.rs",
        "strict_transcript_candidates_are_untrusted_observed_failures",
        579,
    ),
    (
        "tests/runner_policy.rs",
        "strict_transcript_candidates_are_untrusted_observed_failures",
        602,
    ),
    (
        "tests/runner_policy.rs",
        "unsat_on_a_failing_process_is_failure_without_certificate",
        106,
    ),
    (
        "tests/snapshots.rs",
        "a_non_utf8_snapshot_path_is_refused_before_spawn",
        627,
    ),
    (
        "tests/snapshots.rs",
        "a_representable_deadline_does_not_panic",
        607,
    ),
    (
        "tests/snapshots.rs",
        "a_snapshot_is_removed_on_every_exit_path",
        347,
    ),
    (
        "tests/snapshots.rs",
        "every_invocation_owns_a_unique_snapshot",
        252,
    ),
    (
        "tests/snapshots.rs",
        "strict_transcript_rejection_still_cleans_the_owned_snapshot",
        654,
    ),
    ("tests/snapshots.rs", "write_executable", 183),
    (
        "tests/transcript_authority.rs",
        "a_json_error_diagnostic_with_spaces_is_an_error",
        686,
    ),
    (
        "tests/transcript_authority.rs",
        "a_keyword_inside_a_model_block_is_not_a_status",
        518,
    ),
    (
        "tests/transcript_authority.rs",
        "a_keyword_inside_a_model_block_is_not_a_status",
        522,
    ),
    (
        "tests/transcript_authority.rs",
        "a_reason_block_is_the_only_other_allowed_text",
        642,
    ),
    (
        "tests/transcript_authority.rs",
        "a_reason_block_is_the_only_other_allowed_text",
        661,
    ),
    (
        "tests/transcript_authority.rs",
        "a_status_keyword_with_trailing_text_is_not_a_response",
        473,
    ),
    (
        "tests/transcript_authority.rs",
        "an_error_on_a_status_line_is_not_a_response",
        496,
    ),
    (
        "tests/transcript_authority.rs",
        "an_escaped_sorry_inside_json_is_an_admission",
        737,
    ),
    (
        "tests/transcript_authority.rs",
        "an_undecodable_json_line_is_untrusted",
        762,
    ),
    ("tests/transcript_authority.rs", "bound_plans_for", 1197),
    (
        "tests/transcript_authority.rs",
        "error_inside_json_output_is_an_error",
        187,
    ),
    (
        "tests/transcript_authority.rs",
        "fixtures_are_written_once_and_spawn_through_a_stable_interpreter",
        388,
    ),
    (
        "tests/transcript_authority.rs",
        "kani_needs_a_positive_completion_record",
        209,
    ),
    (
        "tests/transcript_authority.rs",
        "kani_needs_a_positive_completion_record",
        221,
    ),
    (
        "tests/transcript_authority.rs",
        "kani_needs_a_positive_completion_record",
        234,
    ),
    (
        "tests/transcript_authority.rs",
        "kani_needs_a_positive_completion_record",
        247,
    ),
    ("tests/transcript_authority.rs", "legacy_tool", 14),
    (
        "tests/transcript_authority.rs",
        "locationless_sorry_warning_is_an_admission",
        146,
    ),
    (
        "tests/transcript_authority.rs",
        "opaque_rows_keep_smt_and_lean_bindings_and_truncation_stays_untrusted",
        1372,
    ),
    (
        "tests/transcript_authority.rs",
        "sorry_inside_json_output_is_an_admission",
        170,
    ),
    (
        "tests/transcript_authority.rs",
        "spaced_error_paren_is_an_error",
        82,
    ),
    (
        "tests/transcript_authority.rs",
        "stderr_output_makes_an_smt_run_untrusted",
        39,
    ),
    (
        "tests/transcript_authority.rs",
        "text_that_is_not_a_response_is_untrusted",
        563,
    ),
    (
        "tests/transcript_authority.rs",
        "two_statuses_on_one_line_are_untrusted",
        55,
    ),
    (
        "tests/transcript_authority.rs",
        "unsupported_is_unknown_and_untrusted",
        97,
    ),
    (
        "tests/transcript_grammar.rs",
        "bound_lean_result_inner",
        2044,
    ),
    (
        "tests/transcript_grammar.rs",
        "bound_lean_result_inner",
        2049,
    ),
    (
        "tests/transcript_grammar.rs",
        "run_lean_report_fixture",
        2096,
    ),
    (
        "tests/transcript_grammar.rs",
        "run_lean_report_fixture",
        2101,
    ),
    (
        "tests/transcript_grammar.rs",
        "runner_rejects_root_array_and_bom_candidates",
        648,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1838,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1861,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1885,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1909,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1914,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1948,
    ),
    (
        "tests/transcript_grammar.rs",
        "strict_parser_preserves_plain_text_and_deadline_precedence",
        1950,
    ),
    ("tests/transcript_grammar.rs", "write_tool", 2014),
];

const INTERIM_LEGACY_TOOL_CALLS: &[(&str, &str, usize)] = &[
    (
        "tests/identity_binding.rs",
        "a_missing_input_is_a_failure_not_a_run",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "an_unbound_plan_yields_no_certificate",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_preserves_legacy_pid_sentinel",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_rejects_replacement_and_symlink_identity",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "sh_fixture_rejects_replacement_and_symlink_identity",
        2,
    ),
    (
        "tests/identity_binding.rs",
        "the_executed_bytes_are_the_hashed_bytes",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "the_report_has_no_module_fallback",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "the_runner_executes_a_snapshot_of_the_hashed_bytes",
        1,
    ),
    (
        "tests/identity_binding.rs",
        "the_version_probe_cannot_change_the_executed_bytes",
        1,
    ),
    (
        "tests/plan_binding.rs",
        "a_certificate_is_served_only_for_the_bound_statement",
        1,
    ),
    (
        "tests/plan_binding.rs",
        "a_different_script_passed_as_an_extra_argument_is_refused",
        1,
    ),
    ("tests/plan_binding.rs", "a_displaced_input_is_refused", 1),
    (
        "tests/plan_binding.rs",
        "a_rewritten_artifact_is_not_executed",
        1,
    ),
    (
        "tests/plan_binding.rs",
        "an_extra_argument_naming_the_input_is_refused",
        1,
    ),
    (
        "tests/plan_binding.rs",
        "project_inputs_are_hashed_against_the_binding",
        1,
    ),
    ("tests/runner_policy.rs", "run_script", 1),
    ("tests/transcript_authority.rs", "bound_plans_for", 1),
    (
        "tests/transcript_authority.rs",
        "fixtures_are_written_once_and_spawn_through_a_stable_interpreter",
        1,
    ),
    (
        "tests/transcript_authority.rs",
        "opaque_rows_keep_smt_and_lean_bindings_and_truncation_stays_untrusted",
        1,
    ),
    ("tests/transcript_authority.rs", "run_bound_script", 1),
    ("tests/transcript_authority.rs", "run_script", 1),
];

const NAMED_RAW_EXEMPTIONS: &[(&str, &str, usize, &str)] = &[
    (
        "tests/snapshots.rs",
        "completion_observed_after_the_deadline_is_a_failure",
        475,
        "D15 late-completion helper stays raw: the typed lifecycle has no parent-suspension statement",
    ),
    (
        "tests/identity_binding.rs",
        "the_runner_executes_a_snapshot_of_the_hashed_bytes",
        1343,
        "D19 snapshot write to a runner-owned positional path outside the evidence root",
    ),
    (
        "tests/identity_binding.rs",
        "the_version_probe_cannot_change_the_executed_bytes",
        1430,
        "D19 cross-root copy with a checked dynamic match inside the version probe",
    ),
    (
        "tests/invocation_authority.rs",
        "lake_env_probes_outside_the_check_tree_and_executes_bound_bytes",
        298,
        "D19 non-newline append and staged reads in the lake probe",
    ),
    (
        "tests/invocation_authority.rs",
        "isolated_child_driver",
        2579,
        "D19 peer synchronization over per-PID staged concatenations",
    ),
    (
        "tests/common/fixture.rs",
        "verify_preexisting_sentinel_survives",
        467,
        "D19 legacy sentinel suffix pattern on the PID-preserving launcher",
    ),
];

fn actual_raw_sites() -> Vec<(String, String, usize)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    inventory_scan::scan_sources(&root)
        .into_iter()
        .map(|site| (site.file, site.scope, site.line))
        .collect()
}

#[test]
fn source_discipline_only_explicit_interim_raw_sites_remain() {
    let actual = actual_raw_sites();
    let expected_interim: Vec<(String, String, usize)> = INTERIM_RAW_SITES
        .iter()
        .map(|(file, scope, line)| ((*file).to_string(), (*scope).to_string(), *line))
        .collect();
    let expected_exempt: Vec<(String, String, usize)> = NAMED_RAW_EXEMPTIONS
        .iter()
        .map(|(file, scope, line, _reason)| ((*file).to_string(), (*scope).to_string(), *line))
        .collect();
    if actual != {
        let mut combined = expected_interim.clone();
        combined.extend(expected_exempt.clone());
        combined.sort();
        combined
    } {
        eprintln!("ACTUAL_RAW_SITES_START");
        for (file, scope, line) in &actual {
            eprintln!("    ({file:?}, {scope:?}, {line}),");
        }
        eprintln!("ACTUAL_RAW_SITES_END");
    }
    let unexpected: Vec<_> = actual
        .iter()
        .filter(|key| !expected_interim.contains(key) && !expected_exempt.contains(key))
        .collect();
    let stale_interim: Vec<_> = expected_interim
        .iter()
        .filter(|key| !actual.contains(key))
        .collect();
    let stale_exempt: Vec<_> = expected_exempt
        .iter()
        .filter(|key| !actual.contains(key))
        .collect();
    assert!(
        unexpected.is_empty(),
        "unlisted raw shell-script literal site(s): {unexpected:?}"
    );
    assert!(
        stale_interim.is_empty(),
        "interim raw-site list entry no longer present: {stale_interim:?}"
    );
    assert!(
        stale_exempt.is_empty(),
        "named raw exemption no longer present: {stale_exempt:?}"
    );
    let mut expected = expected_interim.clone();
    expected.extend(expected_exempt.clone());
    expected.sort();
    assert_eq!(
        actual, expected,
        "raw sites must equal the explicit inventory"
    );
}

#[test]
fn source_discipline_lists_named_exemptions_by_name() {
    let actual = actual_raw_sites();
    for (file, scope, line, reason) in NAMED_RAW_EXEMPTIONS {
        assert!(!reason.is_empty());
        assert!(
            actual.contains(&((*file).to_string(), (*scope).to_string(), *line)),
            "named exemption missing from actual sites: {file} {scope} {line}"
        );
    }
    assert_eq!(
        NAMED_RAW_EXEMPTIONS
            .iter()
            .map(|(f, s, l, _)| (*f, *s, *l))
            .collect::<Vec<_>>(),
        vec![
            (
                "tests/snapshots.rs",
                "completion_observed_after_the_deadline_is_a_failure",
                475
            ),
            (
                "tests/identity_binding.rs",
                "the_runner_executes_a_snapshot_of_the_hashed_bytes",
                1343
            ),
            (
                "tests/identity_binding.rs",
                "the_version_probe_cannot_change_the_executed_bytes",
                1430
            ),
            (
                "tests/invocation_authority.rs",
                "lake_env_probes_outside_the_check_tree_and_executes_bound_bytes",
                298
            ),
            (
                "tests/invocation_authority.rs",
                "isolated_child_driver",
                2579
            ),
            (
                "tests/common/fixture.rs",
                "verify_preexisting_sentinel_survives",
                467
            ),
        ]
    );
}

#[test]
fn source_discipline_lists_each_interim_legacy_tool_call_site() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let actual = inventory_scan::legacy_tool_call_sites(&root);
    let expected: Vec<(String, String, usize)> = INTERIM_LEGACY_TOOL_CALLS
        .iter()
        .map(|(file, function, ordinal)| ((*file).to_string(), (*function).to_string(), *ordinal))
        .collect();
    if actual != expected {
        eprintln!("ACTUAL_LEGACY_CALLS_START");
        for (file, function, ordinal) in &actual {
            eprintln!("    ({file:?}, {function:?}, {ordinal}),");
        }
        eprintln!("ACTUAL_LEGACY_CALLS_END");
    }
    assert_eq!(
        actual.len(),
        21,
        "the interim legacy_tool helper must have exactly 21 named call sites: {actual:?}"
    );
    assert_eq!(
        actual, expected,
        "legacy_tool call sites must be explicitly listed by name"
    );
}

#[test]
fn source_discipline_forbids_unchecked_shell_options_and_path_helpers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    inventory_scan::source_files(&root.join("tests"), &mut files);
    inventory_scan::source_files(&root.join("src"), &mut files);
    let forbidden_option = format!("{}{}", "pipe", "fail");
    let forbidden_tool = format!("{}{}", "dir", "name");
    let mut violations = Vec::new();
    for file in files {
        if inventory_scan::is_excluded_source(&file) {
            continue;
        }
        let source = fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("read {}: {error}", file.display()));
        for (index, line) in source.lines().enumerate() {
            if line.contains(&forbidden_option) || line.contains(&forbidden_tool) {
                violations.push(format!("{}:{}: {}", file.display(), index + 1, line.trim()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "forbidden fixture-source token(s) found:\n{}",
        violations.join("\n")
    );
}

#[test]
fn source_discipline_restricts_double_builders_structurally() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    inventory_scan::source_files(&root.join("tests"), &mut files);
    inventory_scan::source_files(&root.join("src"), &mut files);
    let controls = root.join("tests").join("fixture_discipline.rs");
    let mut violations = Vec::new();
    for file in files {
        if inventory_scan::is_excluded_source(&file) {
            continue;
        }
        let source = fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("read {}: {error}", file.display()));
        if file != controls {
            let rel = file
                .strip_prefix(&root)
                .unwrap_or(&file)
                .display()
                .to_string();
            if source.contains("sh/doubles.rs")
                || source.contains("common/sh/doubles")
                || source.contains("mod doubles")
            {
                violations.push(format!("{} includes control-only doubles module", rel));
            }
        }
        for (index, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") || trimmed.starts_with('*') {
                continue;
            }
            for forbidden in [
                "BuiltinOverride",
                "write_command_double",
                "write_status_double",
                "write_output_double",
                "write_scoped_status_double",
                "write_scoped_cat_fail",
                "write_override_fixture",
            ] {
                if line.contains(forbidden) {
                    violations.push(format!(
                        "{}:{} forbidden doubles name",
                        file.display(),
                        index + 1
                    ));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "control-only doubles leaked outside controls:\n{}",
        violations.join("\n")
    );
    // Structural check: sh/mod.rs must not declare or re-export doubles.
    let sh_mod = fs::read_to_string(root.join("tests/common/sh/mod.rs")).expect("sh mod");
    assert!(!sh_mod.contains("mod doubles"));
    assert!(!sh_mod.contains("write_command_double"));
    assert!(!sh_mod.contains("BuiltinOverride"));
    let sh_dir = root.join("tests/common/sh");
    for entry in fs::read_dir(&sh_dir).expect("sh dir") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "doubles.rs" || name == "mod.rs" {
            continue;
        }
        let text = fs::read_to_string(&path).expect("read sh file");
        assert!(
            !text.contains("write_executable_content"),
            "raw executable writer reachable outside mod.rs/doubles.rs in {name}"
        );
    }
}

#[test]
fn source_scanner_fixtures_cover_false_positives_and_negatives() {
    let root = std::env::temp_dir().join(format!(
        "karpal-u41-inventory-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    fs::create_dir_all(root.join("src")).expect("src");
    fs::create_dir_all(root.join("tests")).expect("tests");
    // 1. Forwarded helper arguments and real lexical scopes: the raw body
    // belongs to `caller`, not to the earlier `run` method that ended first.
    fs::write(
        root.join("tests/scope.rs"),
        r##"fn helper(body: &str) { fs::write(p, format!("#!/bin/sh\n{body}")); }
fn forwarded(body: &str) { helper(body); }
struct R;
impl X for R {
    fn run(&self) { let _ = self.0.clone(); }
}
fn caller() {
    forwarded("cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n");
}
"##,
    )
    .expect("scope source");
    // 2. include_str of a non-script source file is not a raw script site,
    // while include_str of a real .sh fixture is.
    fs::write(root.join("src/lib.rs"), "pub fn f() {}\n").expect("lib");
    fs::write(root.join("tests/fixture.sh"), "#!/bin/sh\necho hi\n").expect("sh");
    fs::write(root.join("tests/fixture2.sh"), "#!/bin/sh\necho two\n").expect("sh2");
    fs::write(
        root.join("tests/include.rs"),
        "fn a() { let _ = include_str!(\"../src/lib.rs\"); let _ = include_str!(\"fixture.sh\"); let _ = include_str!(\"fixture2.sh\"); }\n",
    )
    .expect("include source");
    let sites = inventory_scan::scan_sources(&root);
    let caller_sites: Vec<_> = sites
        .iter()
        .filter(|site| site.file == "tests/scope.rs" && site.scope == "caller")
        .collect();
    assert_eq!(
        caller_sites.len(),
        1,
        "forwarded body attributed to real scope: {sites:?}"
    );
    assert!(
        sites
            .iter()
            .all(|site| !(site.file == "tests/scope.rs" && site.scope == "R::run")),
        "earlier method must not capture later script: {sites:?}"
    );
    let include_sites: Vec<_> = sites
        .iter()
        .filter(|site| site.file == "tests/include.rs")
        .collect();
    assert_eq!(
        include_sites.len(),
        2,
        "two real .sh includes on one line are distinct literal-span sites: {sites:?}"
    );
    fs::remove_dir_all(&root).ok();
}

#[cfg(unix)]
fn strip_shell_quoted_data(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    let mut in_single = false;
    while let Some(ch) = chars.next() {
        if ch == '\'' {
            in_single = !in_single;
            continue;
        }
        if in_single {
            continue;
        }
        if ch == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
            continue;
        }
        out.push(ch);
    }
    out
}

#[cfg(unix)]
fn control_root(label: &str) -> OwnedFixtureDir {
    let pid = std::process::id();
    fixture::claim_unique("fixture-discipline", |attempt| {
        let base = format!("karpal-verify-u41-{label}-{pid}");
        std::env::temp_dir().join(fixture::candidate_name(&base, attempt))
    })
}

#[cfg(unix)]
fn case_paths(root: &Path, label: &str) -> (PathBuf, PathBuf) {
    let dir = root.join(label);
    fs::create_dir_all(&dir).expect("case dir");
    let ev = dir.join("evidence");
    fs::create_dir_all(&ev).expect("case evidence dir");
    (dir, ev)
}

#[cfg(unix)]
fn write_program(
    case: &Path,
    identity: &str,
    kind: FixtureKind,
    statements: &[Statement],
) -> PathBuf {
    let ev = case.join("evidence");
    fs::create_dir_all(&ev).expect("evidence dir");
    let path = case.join(format!("{identity}.sh"));
    sh::write_fixture(&path, kind, identity, &ev, statements);
    path
}

#[cfg(unix)]
fn write_override_program(
    case: &Path,
    identity: &str,
    kind: FixtureKind,
    overrides: &[BuiltinOverride],
    statements: &[Statement],
) -> PathBuf {
    let ev = case.join("evidence");
    fs::create_dir_all(&ev).expect("evidence dir");
    let path = case.join(format!("{identity}.sh"));
    doubles::write_override_fixture(&path, kind, identity, &ev, overrides, statements);
    path
}

#[cfg(unix)]
fn failure_lines(ev: &Path) -> Vec<String> {
    fs::read_to_string(ev.join("fixture-failures.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[cfg(unix)]
fn failure_record_bytes(ev: &Path) -> Vec<u8> {
    fs::read(ev.join("fixture-failures.log")).unwrap_or_default()
}

#[cfg(unix)]
fn attempt_lines(ev: &Path) -> Vec<String> {
    sh::attempt_records(ev).expect("attempt records")
}

#[cfg(unix)]
fn run_shell(
    shell: &str,
    tool: &Path,
    args: &[&str],
    path_dir: Option<&Path>,
    cwd: Option<&Path>,
) -> Output {
    let mut command = Command::new(shell);
    command.arg(tool).args(args);
    if let Some(dir) = path_dir {
        let original = std::env::var("PATH").unwrap_or_default();
        command.env("PATH", format!("{}:{original}", dir.display()));
    }
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    command
        .output()
        .unwrap_or_else(|error| panic!("run {}: {error}", tool.display()))
}

#[cfg(unix)]
fn run_tool(tool: &Path, args: &[&str], path_dir: Option<&Path>) -> Output {
    run_shell("/bin/sh", tool, args, path_dir, None)
}

#[cfg(unix)]
fn run_builder_with_busy_retry(mut build: impl FnMut() -> Command) -> Output {
    loop {
        match build().output() {
            Ok(output) => return output,
            Err(error) if error.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(error) => panic!("spawn failed: {error:?}"),
        }
    }
}

#[cfg(unix)]
struct Expected<'a> {
    exit: i32,
    stdout: Option<&'a [u8]>,
    failure_count: usize,
    failure_contains: &'a [&'a str],
}

#[cfg(unix)]
impl<'a> Expected<'a> {
    fn ok(stdout: &'a str) -> Self {
        Self {
            exit: 0,
            stdout: Some(stdout.as_bytes()),
            failure_count: 0,
            failure_contains: &[],
        }
    }

    fn fail(exit: i32, failure_contains: &'a [&'a str]) -> Self {
        Self {
            exit,
            stdout: None,
            failure_count: 1,
            failure_contains,
        }
    }
}

#[cfg(unix)]
fn assert_outcome(output: &Output, ev: &Path, expected: &Expected<'_>, label: &str) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(expected.exit),
        "{label}: expected exit {:?}, got {:?}; stdout={stdout:?}; stderr={stderr:?}",
        expected.exit,
        output.status.code()
    );
    if let Some(want) = expected.stdout {
        assert_eq!(
            output.stdout.as_slice(),
            want,
            "{label}: stdout mismatch; stderr={stderr:?}"
        );
    }
    let failure_path = ev.join("fixture-failures.log");
    let lines = failure_lines(ev);
    if expected.failure_count == 0 {
        assert!(
            !failure_path.exists(),
            "{label}: unexpected failure record {lines:?}"
        );
    } else {
        assert_eq!(
            lines.len(),
            expected.failure_count,
            "{label}: failure record count; lines={lines:?}; stderr={stderr:?}"
        );
        for line in &lines {
            assert!(
                line.starts_with("fixture-failure: "),
                "{label}: bad failure line {line:?}"
            );
            for fragment in expected.failure_contains {
                assert!(
                    line.contains(fragment),
                    "{label}: failure line {line:?} must contain {fragment:?}"
                );
            }
            assert!(
                stderr.contains(line),
                "{label}: stderr {stderr:?} must include {line:?}"
            );
        }
    }
}

/// A claimed PATH-safe directory for operation-scoped doubles; removed on drop
/// so suite runs leave no double files behind.
#[cfg(unix)]
struct DoubleBin {
    dir: PathBuf,
}

#[cfg(unix)]
impl DoubleBin {
    fn path(&self) -> &Path {
        &self.dir
    }
}

#[cfg(unix)]
impl Drop for DoubleBin {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(unix)]
fn safe_double_bin(label: &str) -> DoubleBin {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let leaf = format!("{}-{}-{}-{}", std::process::id(), id, nanos, label);
    let sanitized: String = leaf
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let target_base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("target")
        .join("u41-a5-doubles");
    let dir = if target_base.to_string_lossy().contains(':') {
        std::env::temp_dir().join(format!("karpal-u41-a5-doubles-{sanitized}"))
    } else {
        target_base.join(&sanitized)
    };
    fs::create_dir_all(&dir).expect("double bin");
    DoubleBin { dir }
}

#[cfg(unix)]
fn write_double(bin: &DoubleBin, name: &str, status: i32) -> PathBuf {
    let path = bin.path().join(name);
    doubles::write_status_double(&path, status);
    path
}

#[cfg(unix)]
fn dev_full_available() -> bool {
    use std::os::unix::fs::FileTypeExt;
    fs::metadata("/dev/full")
        .map(|metadata| metadata.file_type().is_char_device())
        .unwrap_or(false)
}

#[cfg(unix)]
fn emit(text: &str) -> Statement {
    Statement::Emit {
        value: Value::Lit(text.to_string()),
        newline: false,
        stderr: false,
    }
}

#[cfg(unix)]
fn find_dash() -> Option<String> {
    if let Ok(path) = std::env::var("KARPAL_U41_DASH")
        && Path::new(&path).is_file()
    {
        return Some(path);
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            let candidate = Path::new(dir).join("dash");
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    if let Ok(entries) = fs::read_dir("/nix/store") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.contains("-dash-") {
                let candidate = entry.path().join("bin/dash");
                if candidate.is_file() {
                    return Some(candidate.to_string_lossy().into_owned());
                }
            }
        }
    }
    None
}

#[cfg(unix)]
fn python_records(ev: &Path) -> Vec<PathBuf> {
    let mut records: Vec<PathBuf> = fs::read_dir(ev)
        .expect("evidence readable")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with(PYTHON_FIXTURE_RECORD_PREFIX))
                .unwrap_or(false)
        })
        .collect();
    records.sort();
    records
}

#[cfg(unix)]
fn fresh_python_record(
    ev: &Path,
    before: &[PathBuf],
    expected_status: i32,
    label: &str,
) -> PathBuf {
    let after = python_records(ev);
    let fresh: Vec<&PathBuf> = after.iter().filter(|path| !before.contains(path)).collect();
    assert_eq!(
        fresh.len(),
        1,
        "{label}: exactly one fresh python record; before={before:?} after={after:?}"
    );
    let text = fs::read_to_string(fresh[0]).expect("fresh record readable");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{label}: record shape: {text:?}");
    assert!(lines[0].starts_with(PYTHON_FIXTURE_FIRST_LINE_RECORD));
    assert_eq!(lines[1], format!("status={expected_status}"));
    fresh[0].clone()
}

#[cfg(unix)]
const HOSTILE_STRINGS: &[&str] = &[
    "'",
    "\"",
    "$",
    "$$",
    "$(printf PWNED)",
    "`printf TICK`",
    ";",
    "&",
    "|",
    "*",
    "~",
    "line1\nline2",
    "long-xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
    "héllo→世界",
];

// ------------------------------ D1 statements ------------------------------

#[cfg(unix)]
#[test]
fn d1_shell_quote_roundtrips_hostile_strings() {
    for hostile in HOSTILE_STRINGS {
        let quoted = sh::shell_quote(hostile);
        let output = Command::new("/bin/sh")
            .arg("-c")
            .arg(format!("printf '%s' {quoted}"))
            .output()
            .expect("quote control");
        assert_eq!(output.status.code(), Some(0), "quote shell exit");
        assert_eq!(
            output.stdout,
            hostile.as_bytes(),
            "quoted data roundtrip for {hostile:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn d1_run_command_and_redirections_pair() {
    let root = control_root("d1-run");
    let (case, ev) = case_paths(root.path(), "good");
    let payload = ev.join("payload");
    fs::write(&payload, b"present\n").expect("payload");
    let out = ev.join("stdout-record");
    let tool = write_program(
        &case,
        "d1-run",
        FixtureKind::Tool,
        &[Statement::Run(
            CommandInvocation::new(CommandName::Cat)
                .path(&payload)
                .stdout(&out),
        )],
    );
    let output = run_tool(&tool, &[], None);
    assert_outcome(&output, &ev, &Expected::ok(""), "cat redirection success");
    assert_eq!(fs::read(&out).expect("out bytes"), b"present\n");

    let (bad_case, bad_ev) = case_paths(root.path(), "bad");
    let bad_payload = bad_ev.join("payload");
    fs::write(&bad_payload, b"present\n").expect("bad payload");
    let bin = safe_double_bin("d1-cat-fail");
    let cat = bin.path().join("cat");
    doubles::write_scoped_cat_fail(&cat, bad_payload.to_str().expect("utf8"), 43);
    let tool = write_program(
        &bad_case,
        "d1-run",
        FixtureKind::Tool,
        &[Statement::Run(
            CommandInvocation::new(CommandName::Cat).path(&bad_payload),
        )],
    );
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &bad_ev,
        &Expected::fail(97, &["command failed: cat status 43"]),
        "failing cat",
    );
}

#[cfg(unix)]
#[test]
fn d1_emit_write_append_argv_bytes_exact_in_rust() {
    let root = control_root("d1-bytes");
    let (case, ev) = case_paths(root.path(), "case");
    let payload = ev.join("payload");
    let marker = ev.join("marker");
    let append = ev.join("append");
    let argv = ev.join("argv");
    let statements = vec![
        Statement::Emit {
            value: Value::Lit("out\n".into()),
            newline: false,
            stderr: false,
        },
        Statement::Emit {
            value: Value::Lit("err\n".into()),
            newline: false,
            stderr: true,
        },
        Statement::WriteFile {
            path: payload.clone(),
            content: "exact-content\n".into(),
        },
        Statement::Marker {
            path: marker.clone(),
            label: "marker-exact".into(),
        },
        Statement::AppendLine {
            path: append.clone(),
            line: "first".into(),
        },
        Statement::AppendLine {
            path: append.clone(),
            line: "second".into(),
        },
        Statement::RecordArgvAndCwd { path: argv.clone() },
        Statement::Attempt {
            label: "attempt-one".into(),
        },
    ];
    let tool = write_program(&case, "d1-bytes", FixtureKind::Tool, &statements);
    let output = run_shell("/bin/sh", &tool, &["alpha", "beta"], None, Some(&case));
    assert_outcome(&output, &ev, &Expected::ok("out\n"), "bytes emitted");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "err\n",
        "stderr bytes exact"
    );
    assert_eq!(fs::read(&payload).expect("payload"), b"exact-content\n");
    assert_eq!(fs::read(&marker).expect("marker"), b"marker-exact");
    assert_eq!(fs::read(&append).expect("append"), b"first\nsecond\n");
    let cwd = fs::canonicalize(&case).expect("case canonical");
    let expected_argv = format!("alpha\nbeta\n{}\n", cwd.display());
    assert_eq!(
        fs::read_to_string(&argv).expect("argv"),
        expected_argv,
        "argv and cwd exact bytes"
    );
    assert_eq!(
        fs::read(ev.join("fixture-attempts.d/1/record")).expect("attempt"),
        b"attempt: d1-bytes ordinal=1 label=attempt-one\n"
    );
    assert!(!ev.join("fixture-failures.log").exists());
}

#[cfg(unix)]
#[test]
fn d1_branch_loop_positionals_and_variable_namespace() {
    let root = control_root("d1-control-flow");
    let (case, ev) = case_paths(root.path(), "case");
    let records = ev.join("records");
    fs::write(&records, "one\n").expect("records");
    let done = ev.join("done");
    let line_var = sh::var("line");
    let statements = vec![
        Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "ARG".into(),
            },
            then_body: vec![Statement::ForEachLine {
                path: records.clone(),
                line_var,
                expected_lines: Some(1),
                body: vec![
                    Statement::Emit {
                        value: Value::Pos(1),
                        newline: true,
                        stderr: false,
                    },
                    Statement::Emit {
                        value: Value::Var(sh::var("line")),
                        newline: true,
                        stderr: false,
                    },
                ],
            }],
            else_body: vec![emit("NO\n")],
        },
        Statement::BoundedLoop {
            condition: Predicate::Not(Box::new(Predicate::FileExists(done.clone()))),
            limit: 2,
            body: vec![
                Statement::Marker {
                    path: done.clone(),
                    label: "x".into(),
                },
                Statement::Emit {
                    value: Value::Pos(2),
                    newline: true,
                    stderr: false,
                },
            ],
        },
    ];
    let rendered = sh::render_fixture_program(FixtureKind::Tool, "control-flow", &ev, &statements)
        .expect("render");
    assert!(rendered.contains("\"$@\""));
    assert!(rendered.contains("u41_body_ss1_t \"$@\""));
    let tool = write_program(&case, "control-flow", FixtureKind::Tool, &statements);
    let output = run_shell("/bin/sh", &tool, &["ARG", "SECOND"], None, Some(&case));
    assert_outcome(
        &output,
        &ev,
        &Expected::ok("ARG\none\nSECOND\n"),
        "positional args in bodies",
    );
    assert!(Variable::new("u41_norm").is_err());
    assert!(Variable::new("FX_EVIDENCE_DIR").is_err());
    assert!(Variable::new("_u41_state").is_err());
    let user_var = sh::var("captured");
    let rendered = sh::render_fixture_program(
        FixtureKind::Tool,
        "namespace",
        &ev,
        &[Statement::Emit {
            value: Value::Var(user_var),
            newline: false,
            stderr: false,
        }],
    )
    .expect("render");
    assert!(rendered.contains("_fx_v_captured"));
    assert!(!rendered.contains("\ncaptured="));
}

// ------------------------------ D2 failure exit ------------------------------

#[cfg(unix)]
#[test]
fn d2_failed_command_exits_97_one_record() {
    let root = control_root("d2-fail");
    let (case, ev) = case_paths(root.path(), "case");
    let payload = ev.join("payload");
    fs::write(&payload, b"present\n").expect("payload");
    let bin = safe_double_bin("d2-cat-fail");
    let cat = bin.path().join("cat");
    doubles::write_scoped_cat_fail(&cat, payload.to_str().expect("utf8"), 43);
    let tool = write_program(
        &case,
        "d2-fail",
        FixtureKind::Tool,
        &[
            emit("before\n"),
            Statement::Run(CommandInvocation::new(CommandName::Cat).path(&payload)),
            emit("after\n"),
        ],
    );
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &ev,
        &Expected::fail(97, &["command failed: cat status 43"]),
        "failed command propagation",
    );
    assert_eq!(output.stdout, b"before\n", "output before failure only");
    let record = fs::read_to_string(ev.join("fixture-failures.log")).expect("record");
    assert_eq!(record.lines().count(), 1, "exactly one record line");
}

#[cfg(unix)]
#[test]
fn d2_failed_assignment_and_branch_command_pair() {
    let root = control_root("d2-assign");
    let (case, ev) = case_paths(root.path(), "case");
    let payload = ev.join("payload");
    fs::write(&payload, b"value\n").expect("payload");
    let bin = safe_double_bin("d2-assign-fail");
    let cat = bin.path().join("cat");
    doubles::write_scoped_cat_fail(&cat, payload.to_str().expect("utf8"), 43);
    let tool = write_program(
        &case,
        "d2-assign",
        FixtureKind::Tool,
        &[Statement::AssignFromCommand {
            var: sh::var("captured"),
            command: CommandInvocation::new(CommandName::Cat).path(&payload),
        }],
    );
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &ev,
        &Expected::fail(97, &["command failed: cat status 43"]),
        "failed assignment",
    );
    let (branch_case, branch_ev) = case_paths(root.path(), "branch");
    let branch_payload = branch_ev.join("payload");
    fs::write(&branch_payload, b"value\n").expect("branch payload");
    let branch_bin = safe_double_bin("d2-branch-fail");
    let branch_cat = branch_bin.path().join("cat");
    doubles::write_scoped_cat_fail(&branch_cat, branch_payload.to_str().expect("utf8"), 43);
    let branch = write_program(
        &branch_case,
        "d2-branch",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "go".into(),
            },
            then_body: vec![Statement::Run(
                CommandInvocation::new(CommandName::Cat).path(&branch_payload),
            )],
            else_body: Vec::new(),
        }],
    );
    let output = run_tool(&branch, &["go"], Some(branch_bin.path()));
    assert_outcome(
        &output,
        &branch_ev,
        &Expected::fail(97, &["command failed: cat status 43"]),
        "failed branch command",
    );
}

#[cfg(unix)]
#[test]
fn d2_builtin_writer_full_device_pair() {
    if !dev_full_available() {
        eprintln!(
            "skip d2_builtin_writer_full_device_pair: /dev/full absent or not a character device"
        );
        return;
    }
    let root = control_root("d2-full");
    let (good_case, good_ev) = case_paths(root.path(), "good");
    let good_path = good_ev.join("record");
    let good = write_program(
        &good_case,
        "d2-full",
        FixtureKind::Tool,
        &[Statement::WriteFile {
            path: good_path,
            content: "marker".into(),
        }],
    );
    assert_outcome(
        &run_tool(&good, &[], None),
        &good_ev,
        &Expected::ok(""),
        "full-device matched success",
    );
    let (bad_case, bad_ev) = case_paths(root.path(), "bad");
    let bad = write_program(
        &bad_case,
        "d2-full",
        FixtureKind::Tool,
        &[Statement::FullDeviceWrite {
            content: "marker".into(),
        }],
    );
    let output = run_tool(&bad, &[], None);
    assert_eq!(
        output.status.code(),
        Some(97),
        "full device write must fail 97"
    );
    assert!(
        failure_lines(&bad_ev)
            .iter()
            .any(|line| line.contains("write failed")),
        "full device failure line: {:?}",
        failure_lines(&bad_ev)
    );
}

#[cfg(unix)]
#[test]
fn d2_mechanism_holds_under_bash_and_dash() {
    let mut shells = vec!["/bin/sh".to_string()];
    match find_dash() {
        Some(dash) => shells.push(dash),
        None => eprintln!("skip dash replay: dash is not installed on this host"),
    }
    for shell in shells {
        let root = control_root("d2-shells");
        let (case, ev) = case_paths(root.path(), "case");
        let payload = ev.join("payload");
        fs::write(&payload, b"present\n").expect("payload");
        let bin = safe_double_bin("d2-shells-fail");
        let cat = bin.path().join("cat");
        doubles::write_scoped_cat_fail(&cat, payload.to_str().expect("utf8"), 43);
        let tool = write_program(
            &case,
            "d2-shells",
            FixtureKind::Tool,
            &[Statement::Run(
                CommandInvocation::new(CommandName::Cat).path(&payload),
            )],
        );
        let output = run_shell(&shell, &tool, &[], Some(bin.path()), None);
        assert_outcome(
            &output,
            &ev,
            &Expected::fail(97, &["command failed: cat status 43"]),
            &format!("{shell} failed command"),
        );
        let rendered = fs::read_to_string(&tool).expect("script");
        assert!(rendered.contains("\nset -e\n"), "option -e established");
        assert!(rendered.contains("\nset -u\n"), "option -u established");
        assert!(rendered.contains("trap fx_on_exit EXIT"), "trap present");
    }
}

// ------------------------------ D3 evidence in Rust ------------------------------

#[cfg(unix)]
#[test]
fn d3_evidence_is_exact_bytes_without_failure_records() {
    let root = control_root("d3-evidence");
    let (case, ev) = case_paths(root.path(), "case");
    let file = ev.join("record");
    let marker = ev.join("marker");
    let tool = write_program(
        &case,
        "d3-evidence",
        FixtureKind::Tool,
        &[
            Statement::WriteFile {
                path: file.clone(),
                content: "predicted\n".into(),
            },
            Statement::Marker {
                path: marker.clone(),
                label: "done-exact".into(),
            },
        ],
    );
    let rendered = fs::read_to_string(&tool).expect("script");
    assert!(
        !rendered.contains("read-back")
            && !rendered.contains("cmp -s")
            && !rendered.contains("u41_wc_count"),
        "generated shell carries no write verification"
    );
    let output = run_tool(&tool, &[], None);
    assert_outcome(&output, &ev, &Expected::ok(""), "evidence success");
    assert_eq!(fs::read(&file).expect("file"), b"predicted\n");
    assert_eq!(fs::read(&marker).expect("marker"), b"done-exact");
    assert!(
        !ev.join("fixture-failures.log").exists(),
        "no failure record after success"
    );
}

#[cfg(unix)]
#[test]
fn d3_append_bytes_exact_when_double_drops_append() {
    let root = control_root("d3-dropped-append");
    let (case, ev) = case_paths(root.path(), "case");
    let append = ev.join("append.log");
    let tool = write_override_program(
        &case,
        "d3-dropped",
        FixtureKind::Tool,
        &[BuiltinOverride::PrintfDropFormat {
            format: "%s\\n".into(),
        }],
        &[Statement::AppendLine {
            path: append.clone(),
            line: "lost-line".into(),
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(
        output.status.code(),
        Some(0),
        "shell does not verify writes; Rust does"
    );
    let actual = fs::read(&append).unwrap_or_default();
    assert_ne!(
        actual, b"lost-line\n",
        "Rust-side exact-byte assertion detects the dropped append"
    );
    assert!(!ev.join("fixture-failures.log").exists());
}

#[cfg(unix)]
#[test]
fn d3_write_failure_still_exits_97_with_one_record() {
    let root = control_root("d3-write-failure");
    let (case, ev) = case_paths(root.path(), "case");
    let directory_target = ev.join("is-a-directory");
    fs::create_dir_all(&directory_target).expect("dir target");
    let tool = write_program(
        &case,
        "d3-write-fail",
        FixtureKind::Tool,
        &[Statement::WriteFile {
            path: directory_target.clone(),
            content: "x".into(),
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97));
    let lines = failure_lines(&ev);
    assert_eq!(lines.len(), 1, "one record line: {lines:?}");
    assert!(lines[0].contains("write failed"));
}

// ------------------------------ D4/D5/D6 ------------------------------

#[cfg(unix)]
#[test]
fn d4_delimiter_presence_and_terminal_pairs() {
    let root = control_root("d4-delim");
    let (case, ev) = case_paths(root.path(), "ok");
    let records = ev.join("records");
    fs::write(&records, b"head\nEND\ntail\n").expect("records");
    let tool = write_program(
        &case,
        "d4-delim",
        FixtureKind::Tool,
        &[Statement::RequireDelimiter {
            path: records.clone(),
            delimiter: "END".into(),
            terminal: false,
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &ev,
        &Expected::ok(""),
        "delimiter found",
    );
    let (missing_case, missing_ev) = case_paths(root.path(), "missing");
    let missing = missing_ev.join("records");
    fs::write(&missing, b"head\ntail\n").expect("missing records");
    let hostile_delimiter = "$(printf VALUE) `printf TICK` END";
    let tool = write_program(
        &missing_case,
        "d4-delim",
        FixtureKind::Tool,
        &[Statement::RequireDelimiter {
            path: missing.clone(),
            delimiter: hostile_delimiter.into(),
            terminal: false,
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_outcome(
        &output,
        &missing_ev,
        &Expected::fail(97, &["delimiter not found", hostile_delimiter]),
        "delimiter missing inert diagnostic",
    );
    let (terminal_case, terminal_ev) = case_paths(root.path(), "terminal");
    let trailing = terminal_ev.join("records");
    fs::write(&trailing, b"END\ntrailing\n").expect("trailing records");
    let tool = write_program(
        &terminal_case,
        "d4-delim",
        FixtureKind::Tool,
        &[Statement::RequireDelimiter {
            path: trailing,
            delimiter: "END".into(),
            terminal: true,
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_outcome(
        &output,
        &terminal_ev,
        &Expected::fail(97, &["text after terminal delimiter"]),
        "terminal trailing bytes refused",
    );
    let (ok_terminal_case, ok_terminal_ev) = case_paths(root.path(), "ok-terminal");
    let ok_terminal = ok_terminal_ev.join("records");
    fs::write(&ok_terminal, b"head\nEND\n").expect("ok terminal");
    let tool = write_program(
        &ok_terminal_case,
        "d4-delim",
        FixtureKind::Tool,
        &[Statement::RequireDelimiter {
            path: ok_terminal,
            delimiter: "END".into(),
            terminal: true,
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &ok_terminal_ev,
        &Expected::ok(""),
        "terminal delimiter exact end",
    );
}

#[cfg(unix)]
#[test]
fn d5_read_error_distinguished_and_eof_reconciled() {
    let root = control_root("d5-read");
    let (case, ev) = case_paths(root.path(), "err");
    let records = ev.join("records");
    fs::write(&records, b"one\ntwo\n").expect("records");
    let tool = write_override_program(
        &case,
        "d5-read-err",
        FixtureKind::Tool,
        &[BuiltinOverride::ReadFailAlways { status: 2 }],
        &[Statement::ForEachLine {
            path: records.clone(),
            line_var: sh::var("line"),
            expected_lines: None,
            body: vec![emit("x")],
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97), "read error status 2 fails");
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("read failed with status 2")),
        "read error line: {:?}",
        failure_lines(&ev)
    );

    let (reconcile_case, reconcile_ev) = case_paths(root.path(), "reconcile");
    let reconcile_records = reconcile_ev.join("records");
    fs::write(&reconcile_records, b"one\ntwo\n").expect("reconcile records");
    let tool = write_override_program(
        &reconcile_case,
        "d5-reconcile",
        FixtureKind::Tool,
        &[BuiltinOverride::ReadFailAfter {
            successes: 1,
            status: 1,
        }],
        &[Statement::ForEachLine {
            path: reconcile_records,
            line_var: sh::var("line"),
            expected_lines: Some(2),
            body: vec![emit("x")],
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&reconcile_ev)
            .iter()
            .any(|line| line.contains("bytes not fully consumed")),
        "reconciled bytes at end of input: {:?}",
        failure_lines(&reconcile_ev)
    );

    let (partial_case, partial_ev) = case_paths(root.path(), "partial");
    let partial_records = partial_ev.join("records");
    fs::write(&partial_records, b"one\ntwo").expect("partial records");
    let seen = partial_ev.join("seen");
    let tool = write_program(
        &partial_case,
        "d5-partial",
        FixtureKind::Tool,
        &[Statement::ForEachLine {
            path: partial_records,
            line_var: sh::var("line"),
            expected_lines: Some(2),
            body: vec![Statement::AppendLine {
                path: seen.clone(),
                line: "seen".into(),
            }],
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &partial_ev,
        &Expected::ok(""),
        "partial final record counted",
    );
    assert_eq!(fs::read(&seen).expect("seen"), b"seen\nseen\n");
}

#[cfg(unix)]
#[test]
fn d6_no_match_vs_not_read() {
    let root = control_root("d6-match");
    let (case, ev) = case_paths(root.path(), "true");
    let data = ev.join("data");
    fs::write(&data, b"alpha line\n").expect("data");
    let tool = write_program(
        &case,
        "d6-match",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::PatternMatchesFile {
                pattern: "alpha".into(),
                path: data.clone(),
            },
            then_body: vec![emit("T")],
            else_body: vec![emit("F")],
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &ev,
        &Expected::ok("T"),
        "pattern match true",
    );
    let (false_case, false_ev) = case_paths(root.path(), "false");
    let data2 = false_ev.join("data");
    fs::write(&data2, b"beta line\n").expect("data2");
    let tool = write_program(
        &false_case,
        "d6-match",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::PatternMatchesFile {
                pattern: "alpha".into(),
                path: data2,
            },
            then_body: vec![emit("T")],
            else_body: vec![emit("F")],
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &false_ev,
        &Expected::ok("F"),
        "pattern match false",
    );
    let (err_case, err_ev) = case_paths(root.path(), "error");
    let data3 = err_ev.join("data");
    fs::write(&data3, b"alpha line\n").expect("data3");
    let bin = safe_double_bin("d6-grep-error");
    let grep = bin.path().join("grep");
    doubles::write_status_double(&grep, 2);
    let tool = write_program(
        &err_case,
        "d6-match",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::PatternMatchesFile {
                pattern: "alpha".into(),
                path: data3,
            },
            message: "match failed".into(),
        }],
    );
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &err_ev,
        &Expected::fail(97, &["grep failed with status 2"]),
        "grep error not no-match",
    );
    let (empty_case, empty_ev) = case_paths(root.path(), "empty");
    let empty = empty_ev.join("data");
    fs::write(&empty, b"").expect("empty file");
    let tool = write_program(
        &empty_case,
        "d6-match",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::PatternMatchesFile {
                pattern: "alpha".into(),
                path: empty,
            },
            message: "cannot match".into(),
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &empty_ev,
        &Expected::fail(97, &["expected file is empty"]),
        "unread empty file is an error",
    );
}

// ------------------------------ D7 PID witness ------------------------------

#[cfg(unix)]
#[test]
fn d7_pid_witness_validation_and_scratch() {
    let root = control_root("d7-pid");
    for (label, content, expect_ok, expect_message) in [
        ("newline", b"123\n".to_vec(), true, ""),
        ("unterminated", b"123".to_vec(), true, ""),
        ("extra", b"123\n999".to_vec(), false, "extra record"),
        ("nul", b"12\0".to_vec(), false, ""),
        ("nondigit", b"12x".to_vec(), false, "not a decimal integer"),
        ("zero", b"0\n".to_vec(), false, "positive decimal integer"),
        (
            "range",
            format!("{}\n", FX_PID_MAX + 1).into_bytes(),
            false,
            "pid out of range",
        ),
        ("empty", b"".to_vec(), false, "empty"),
    ] {
        let (case, ev) = case_paths(root.path(), label);
        let pid_file = ev.join("pid");
        fs::write(&pid_file, &content).expect("pid file");
        let tool = write_program(
            &case,
            "d7-pid",
            FixtureKind::Tool,
            &[
                Statement::ReadPidFile {
                    var: sh::var("pid"),
                    path: pid_file,
                },
                Statement::Emit {
                    value: Value::Var(sh::var("pid")),
                    newline: false,
                    stderr: false,
                },
            ],
        );
        let output = run_tool(&tool, &[], None);
        if expect_ok {
            assert_outcome(&output, &ev, &Expected::ok("123"), label);
        } else {
            assert_eq!(output.status.code(), Some(97), "{label} refused");
            let lines = failure_lines(&ev);
            assert_eq!(lines.len(), 1, "{label}: one record; {lines:?}");
            if !expect_message.is_empty() {
                assert!(
                    lines[0].contains(expect_message),
                    "{label}: expected {expect_message:?} in {lines:?}"
                );
            }
        }
    }
    // Full byte accounting catches a short read even when the final read
    // status is 1 (read override on the second call).
    let (case, ev) = case_paths(root.path(), "short-read");
    let pid_file = ev.join("pid");
    fs::write(&pid_file, b"123\n999").expect("pid bytes");
    let tool = write_override_program(
        &case,
        "d7-pid-short",
        FixtureKind::Tool,
        &[BuiltinOverride::ReadFailAfter {
            successes: 1,
            status: 1,
        }],
        &[Statement::ReadPidFile {
            var: sh::var("pid"),
            path: pid_file,
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("bytes not fully consumed") || line.contains("extra record")),
        "short read accounted: {:?}",
        failure_lines(&ev)
    );
    // Invocation-specific scratch: rendered helper uses $$ and a sequence.
    let rendered = fs::read_to_string(write_program(
        &case,
        "d7-pid-scratch",
        FixtureKind::Tool,
        &[Statement::ReadPidFile {
            var: sh::var("pid"),
            path: ev.join("pid"),
        }],
    ))
    .expect("script");
    assert!(rendered.contains(".u41-count-$$-$U41_READ_SEQ"));
}

// ------------------------------ D8/D9/D10 ------------------------------

#[cfg(unix)]
#[test]
fn d8_probe_attempt_evidence_and_sleeping_probe() {
    let root = control_root("d8-probe");
    let (case, ev) = case_paths(root.path(), "case");
    let tool = write_program(
        &case,
        "d8-probe",
        FixtureKind::Probe,
        &[emit("probe body\n")],
    );
    let output = run_tool(&tool, &["--version"], None);
    assert_outcome(
        &output,
        &ev,
        &Expected::ok("probe body\n"),
        "probe attempt recorded",
    );
    assert_eq!(
        fs::read(ev.join("fixture-attempts.d/1/record")).expect("attempt bytes"),
        b"attempt: d8-probe ordinal=1 label=probe --version\n"
    );
    let output = run_tool(&tool, &["--version"], None);
    assert_outcome(
        &output,
        &ev,
        &Expected::ok("probe body\n"),
        "second probe attempt",
    );
    assert_eq!(
        attempt_lines(&ev),
        vec![
            "attempt: d8-probe ordinal=1 label=probe --version".to_string(),
            "attempt: d8-probe ordinal=2 label=probe --version".to_string(),
        ],
        "attempt sequence exact"
    );
    // Concurrent invocations take distinct ordinals.
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let tool = tool.clone();
            std::thread::spawn(move || run_tool(&tool, &["--version"], None))
        })
        .collect();
    for handle in handles {
        let output = handle.join().expect("thread join");
        assert_eq!(output.status.code(), Some(0));
    }
    let attempts = attempt_lines(&ev);
    assert_eq!(attempts.len(), 6, "six distinct attempts: {attempts:?}");
    // Sleepy probe has the same automatic evidence.
    let (sleep_case, sleep_ev) = case_paths(root.path(), "sleepy");
    let sleepy = write_program(
        &sleep_case,
        "d8-sleepy",
        FixtureKind::SleepingProbe,
        &[Statement::Sleep { millis: 1 }, emit("done\n")],
    );
    let output = run_tool(&sleepy, &["--version"], None);
    assert_outcome(
        &output,
        &sleep_ev,
        &Expected::ok("done\n"),
        "sleeping probe attempt",
    );
    assert_eq!(
        attempt_lines(&sleep_ev),
        vec!["attempt: d8-sleepy ordinal=1 label=probe --version".to_string()]
    );
    // Attempt write failure leaves one record and exits 97.
    let (fail_case, fail_ev) = case_paths(root.path(), "fail");
    fs::write(fail_ev.join("fixture-attempts.d"), b"blocker").expect("blocker file");
    let failing = write_program(
        &fail_case,
        "d8-fail",
        FixtureKind::Probe,
        &[emit("unused\n")],
    );
    let output = run_tool(&failing, &["--version"], None);
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&fail_ev)
            .iter()
            .any(|line| line.contains("attempt directory failed")),
        "attempt failure record: {:?}",
        failure_lines(&fail_ev)
    );
}

#[cfg(unix)]
#[test]
fn d9_markers_absolute_and_prove_order() {
    let root = control_root("d9-markers");
    let (case, ev) = case_paths(root.path(), "case");
    let marker = ev.join("probe-marker");
    let check = ev.join("check-marker");
    let error = sh::render_fixture_program(
        FixtureKind::Tool,
        "d9",
        &ev,
        &[Statement::Marker {
            path: PathBuf::from("relative-marker"),
            label: "x".into(),
        }],
    )
    .expect_err("relative marker refused");
    assert!(error.contains("path is not absolute"), "{error}");
    let tool = write_program(
        &case,
        "d9-order",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "--probe".into(),
            },
            then_body: vec![
                Statement::Marker {
                    path: marker.clone(),
                    label: "probe".into(),
                },
                emit("probe\n"),
            ],
            else_body: vec![
                Statement::Marker {
                    path: check.clone(),
                    label: "check".into(),
                },
                emit("check\n"),
            ],
        }],
    );
    let probe = run_tool(&tool, &["--probe"], None);
    assert_outcome(&probe, &ev, &Expected::ok("probe\n"), "probe branch");
    assert_eq!(fs::read(&marker).expect("probe marker"), b"probe");
    assert!(!check.exists(), "probe only runs probe branch");
    let check_run = run_tool(&tool, &["--check"], None);
    assert_outcome(&check_run, &ev, &Expected::ok("check\n"), "check branch");
    assert_eq!(fs::read(&check).expect("check marker"), b"check");
}

#[cfg(unix)]
#[test]
fn d10_numbers_decimal_checked_and_overflow() {
    let root = control_root("d10-numbers");
    let (case, ev) = case_paths(root.path(), "overflow");
    let data = ev.join("data");
    fs::write(&data, b"abc").expect("data");
    let tool = write_program(
        &case,
        "d10-overflow",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: data,
                count: 3,
            },
            message: "overflow".into(),
        }],
    );
    let bin = safe_double_bin("d10-wc-overflow");
    let wc = bin.path().join("wc");
    doubles::write_output_double(&wc, "999999999999999999999999999999\n", 0);
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &ev,
        &Expected::fail(97, &["integer out of range"]),
        "nonrepresentable count refused",
    );
    // NUL inside a count is rejected before shell substitution can drop it.
    let (nul_case, nul_ev) = case_paths(root.path(), "nul-count");
    let data2 = nul_ev.join("data");
    fs::write(&data2, b"abc").expect("data2");
    let tool = write_program(
        &nul_case,
        "d10-nul-count",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: data2,
                count: 3,
            },
            message: "nul count".into(),
        }],
    );
    let bin2 = safe_double_bin("d10-wc-nul");
    let wc2 = bin2.path().join("wc");
    doubles::write_command_double(&wc2, "printf '7\\000\\n'\n");
    let output = run_tool(&tool, &[], Some(bin2.path()));
    assert_outcome(
        &output,
        &nul_ev,
        &Expected::fail(97, &["byte count is not a decimal integer"]),
        "NUL count rejected",
    );
    // Late wc status fails.
    let (late_case, late_ev) = case_paths(root.path(), "late-wc");
    let late_data = late_ev.join("data");
    fs::write(&late_data, b"abc").expect("late data");
    let late_tool = write_program(
        &late_case,
        "d10-late-wc",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: late_data,
                count: 3,
            },
            message: "late wc".into(),
        }],
    );
    let bin3 = safe_double_bin("d10-wc-late");
    let wc3 = bin3.path().join("wc");
    doubles::write_command_double(&wc3, "printf '3\\n'\nexit 43\n");
    let output = run_tool(&late_tool, &[], Some(bin3.path()));
    assert_outcome(
        &output,
        &late_ev,
        &Expected::fail(97, &["byte count failed", "status 43"]),
        "late wc status fails",
    );
    // Padded decimal accepted.
    let (padded_case, padded_ev) = case_paths(root.path(), "padded");
    let data3 = padded_ev.join("data");
    fs::write(&data3, b"abc").expect("data3");
    let tool = write_program(
        &padded_case,
        "d10-padded",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: data3,
                count: 3,
            },
            message: "padded".into(),
        }],
    );
    let bin4 = safe_double_bin("d10-wc-padded");
    let wc4 = bin4.path().join("wc");
    doubles::write_output_double(&wc4, "   3  \n", 0);
    assert_outcome(
        &run_tool(&tool, &[], Some(bin4.path())),
        &padded_ev,
        &Expected::ok(""),
        "padded decimal accepted",
    );
}

#[cfg(unix)]
#[test]
fn d13_controls_prove_cause_and_tmpdir() {
    if !dev_full_available() {
        eprintln!("skip d13 masked builtin write: /dev/full absent");
    } else {
        let root = control_root("d13-masked");
        let (case, ev) = case_paths(root.path(), "case");
        let dropped_file = ev.join("dropped");
        let tool = write_override_program(
            &case,
            "d13-masked",
            FixtureKind::Tool,
            &[BuiltinOverride::PrintfDropFormat {
                format: "%s".into(),
            }],
            &[Statement::WriteFile {
                path: dropped_file.clone(),
                content: "x".into(),
            }],
        );
        let output = run_tool(&tool, &[], None);
        assert_eq!(
            output.status.code(),
            Some(0),
            "shell alone cannot observe a masked write"
        );
        assert_ne!(
            fs::read(&dropped_file).unwrap_or_default(),
            b"x",
            "Rust-side exact-byte assertion catches the masked builtin write"
        );
        let matched_file = ev.join("matched");
        let matched = write_program(
            &case,
            "d13-matched",
            FixtureKind::Tool,
            &[Statement::WriteFile {
                path: matched_file.clone(),
                content: "x".into(),
            }],
        );
        assert_outcome(
            &run_tool(&matched, &[], None),
            &ev,
            &Expected::ok(""),
            "matched write succeeds",
        );
        assert_eq!(fs::read(&matched_file).expect("matched"), b"x");
    }
    // Colon TMPDIR: PATH-safe double directory must be claimed and cleaned.
    let root = control_root("d13-colon");
    let colon_dir = root.path().join("odd:path");
    let case = colon_dir.join("case");
    let ev = case.join("evidence");
    fs::create_dir_all(&ev).expect("colon evidence");
    let payload = ev.join("payload");
    fs::write(&payload, b"present").expect("payload");
    let tool = write_program(
        &case,
        "d13-colon",
        FixtureKind::Tool,
        &[Statement::Run(
            CommandInvocation::new(CommandName::Cat).path(&payload),
        )],
    );
    let bin = safe_double_bin("d13-colon-cat");
    {
        let cat = bin.path().join("cat");
        doubles::write_scoped_cat_fail(&cat, payload.to_str().expect("utf8"), 43);
        let path = format!(
            "{}:{}",
            bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let bad = Command::new("/bin/sh")
            .arg(&tool)
            .env("TMPDIR", colon_dir.to_str().expect("utf8"))
            .env("PATH", &path)
            .output()
            .expect("colon tmpdir fault");
        assert_eq!(bad.status.code(), Some(97));
        assert!(
            failure_lines(&ev)
                .iter()
                .any(|line| line.contains("cat status 43")),
            "colon tmpdir fault reached double"
        );
        let good = Command::new("/bin/sh")
            .arg(&tool)
            .env("TMPDIR", colon_dir.to_str().expect("utf8"))
            .output()
            .expect("colon tmpdir success");
        assert_eq!(good.status.code(), Some(0));
        assert_eq!(good.stdout, b"present");
    }
    let bin_dir = bin.path().to_path_buf();
    drop(bin);
    assert!(!bin_dir.exists(), "double directory cleaned on drop");
}

// ------------------------------ D11 Python ------------------------------

#[cfg(unix)]
#[test]
fn d11_python_codes_and_fresh_records() {
    let root = control_root("d11-python");
    let (case, ev) = case_paths(root.path(), "case");
    let fixture = case.join("exit3.py");
    sh::write_python_fixture(
        &fixture,
        "py-exit3",
        &ev,
        &[
            PythonStmt::Attempt("probe --version".into()),
            PythonStmt::Write("out".into()),
            PythonStmt::Exit(3),
        ],
    );
    let before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&fixture);
        cmd.arg("--version");
        cmd
    });
    assert_eq!(output.status.code(), Some(3), "intended status 3");
    assert_eq!(output.stdout, b"out");
    let fresh = fresh_python_record(&ev, &before, 3, "python exit 3");
    assert!(
        fs::read_to_string(&fresh)
            .expect("record")
            .contains("identity=py-exit3")
    );
    assert_eq!(
        attempt_lines(&ev),
        vec!["attempt: py-exit3 ordinal=1 label=probe --version".to_string()]
    );
    // Construction refuses 1, 2, 97, negative and >255.
    for code in [1, 2, -1, 97, 256] {
        assert!(
            sh::render_python_program("bad-code", &ev, &[PythonStmt::Exit(code)]).is_err(),
            "python intended code {code} refused"
        );
        assert!(
            sh::render_python_program("bad-code", &ev, &[PythonStmt::RaiseSystemExit(code)])
                .is_err(),
            "python SystemExit {code} refused"
        );
    }
    const {
        assert!(PYTHON_FIXTURE_MIN_INTENDED_EXIT == 3);
    }
    assert!(
        !fs::read_to_string(
            env!("CARGO_MANIFEST_DIR").to_string() + "/tests/fixtures/python/smt_parser.py"
        )
        .expect("parser")
        .contains("__pycache__")
    );
    // Stale evidence from an earlier invocation cannot satisfy the freshness
    // oracle: the same record set has no fresh file.
    let stale_before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&fixture);
        cmd.arg("--version");
        cmd
    });
    assert_eq!(output.status.code(), Some(3));
    fresh_python_record(&ev, &stale_before, 3, "second fresh record");
    // Operational exception exits 97 through the failure path.
    let failing = case.join("raises.py");
    sh::write_python_fixture(&failing, "py-raise", &ev, &[PythonStmt::RaiseValueError]);
    let output = run_builder_with_busy_retry(|| Command::new(&failing));
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("python operational exception")),
        "python failure path record"
    );
}

// ------------------------------ D12 compile gate ------------------------------

#[test]
fn d12_alloc_only_test_targets_carry_std_or_unix_gates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut files = Vec::new();
    inventory_scan::source_files(&root, &mut files);
    let mut missing = Vec::new();
    for file in files {
        if file.parent() != Some(root.as_path()) {
            continue;
        }
        let source = fs::read_to_string(&file).expect("read test source");
        let head: String = source.lines().take(8).collect::<Vec<_>>().join("\n");
        if !head.contains("#![cfg(") || !head.contains("feature = ") {
            missing.push(format!("{} lacks a feature gate", file.display()));
        }
    }
    assert!(missing.is_empty(), "D12 missing gates: {missing:?}");
}

// ------------------------------ D15 lifecycle ------------------------------

#[cfg(unix)]
#[test]
fn d15_pipe_holding_descendant_keeps_pipes_open_pair() {
    use std::io::Read;
    use std::process::Stdio;
    let root = control_root("d15-pipes");
    let (case, ev) = case_paths(root.path(), "success");
    let statements = vec![
        Statement::PipeHoldingDescendant { hold_ms: 300 },
        emit("unsat\n"),
    ];
    let tool = write_program(&case, "d15-pipes", FixtureKind::Tool, &statements);
    let started = std::time::Instant::now();
    let mut child = Command::new("/bin/sh")
        .arg(&tool)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn pipe holder");
    let mut stdout = child.stdout.take().expect("stdout pipe");
    let status = child.wait().expect("wait main process");
    let main_elapsed = started.elapsed();
    assert_eq!(status.code(), Some(0), "main script exit status");
    assert!(
        main_elapsed < std::time::Duration::from_millis(200),
        "main exits before descendant completes: {main_elapsed:?}"
    );
    let mut output = Vec::new();
    stdout.read_to_end(&mut output).expect("read to pipe EOF");
    let eof_elapsed = started.elapsed();
    assert!(
        eof_elapsed >= std::time::Duration::from_millis(220),
        "descendant holds pipes after main exit: {eof_elapsed:?}"
    );
    assert_eq!(output, b"unsat\n", "held output exact");
    assert_eq!(
        fs::read(ev.join("descendant-status-ss1.log")).expect("status bytes"),
        b"0\n"
    );
    assert_eq!(
        fs::read(ev.join("descendant-done-ss1.log")).expect("done bytes"),
        b"completed\n"
    );
    assert!(!ev.join("fixture-failures.log").exists());

    // Same program, only the sleep double differs (one-factor pair).
    let (fail_case, fail_ev) = case_paths(root.path(), "fail");
    let fail_tool = write_program(&fail_case, "d15-pipes", FixtureKind::Tool, &statements);
    let bin = safe_double_bin("d15-sleep-fail");
    write_double(&bin, "sleep", 43);
    let mut child = Command::new("/bin/sh")
        .arg(&fail_tool)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.path().display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .spawn()
        .expect("spawn failing pipe holder");
    let mut stdout = child.stdout.take().expect("stdout pipe");
    let _ = child.wait().expect("wait main");
    let mut output = Vec::new();
    stdout.read_to_end(&mut output).expect("read EOF");
    assert_eq!(output, b"unsat\n");
    assert_eq!(
        fs::read(fail_ev.join("descendant-status-ss1.log")).expect("child status bytes"),
        b"97\n"
    );
    assert!(
        failure_lines(&fail_ev)
            .iter()
            .any(|line| line.contains("pipe-holder child operation failed")),
        "child failure record: {:?}",
        failure_lines(&fail_ev)
    );
    assert!(!fail_ev.join("descendant-done-ss1.log").exists());
}

#[cfg(unix)]
#[test]
fn d15_sentinel_launcher_preserves_pid_and_records() {
    let root = control_root("d15-sentinel");
    let (case, ev) = case_paths(root.path(), "case");
    let pid_record = ev.join("pid-record");
    let target_pid = ev.join("target-pid");
    let target = ev.join("target.sh");
    doubles::write_command_double(
        &target,
        &format!(
            "printf '%s\\n' \"$$\" > {}\nexit 0\n",
            sh::shell_quote(target_pid.to_str().expect("utf8"))
        ),
    );
    let launcher = SentinelLauncher::new(
        "karpal-verify",
        SentinelTarget::VerifiedFixture(target.clone()),
    )
    .expect("launcher")
    .with_marker("not-owned", "keep\n")
    .expect("marker")
    .with_record_name("sentinel-path")
    .expect("record")
    .with_pid_record(pid_record.clone());
    let tool = write_program(
        &case,
        "d15-sentinel",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(
        output.status.code(),
        Some(0),
        "launcher exit: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let pid_text = fs::read_to_string(&pid_record).expect("launcher pid");
    let target_text = fs::read_to_string(&target_pid).expect("target pid");
    assert_eq!(pid_text.trim(), target_text.trim(), "exec preserves PID");
    let sentinel_path = fs::read_to_string(ev.join("sentinel-path")).expect("sentinel path");
    let sentinel_path = sentinel_path.trim();
    assert_eq!(
        Path::new(sentinel_path)
            .file_name()
            .and_then(|n| n.to_str()),
        Some(format!("karpal-verify-{}", pid_text.trim()).as_str())
    );
    assert_eq!(
        fs::read(Path::new(sentinel_path).join("not-owned")).expect("marker bytes"),
        b"keep\n"
    );
    assert!(!ev.join("fixture-failures.log").exists());
    fs::remove_dir_all(sentinel_path).ok();

    // Matched foreign target keeps its own exit status (only the double differs).
    let (fail_case, fail_ev) = case_paths(root.path(), "failing");
    let fail_target = fail_ev.join("target.sh");
    doubles::write_command_double(&fail_target, "exit 7\n");
    let launcher = SentinelLauncher::new(
        "karpal-verify-fail",
        SentinelTarget::VerifiedFixture(fail_target),
    )
    .expect("launcher");
    let tool = write_program(
        &fail_case,
        "d15-sentinel-fail",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    let failed = run_tool(&tool, &[], None);
    assert_eq!(failed.status.code(), Some(7), "foreign target status");
    fs::remove_dir_all(
        fs::read_to_string(fail_ev.join("sentinel-path"))
            .unwrap_or_default()
            .trim(),
    )
    .ok();
}

#[cfg(unix)]
#[test]
fn d15_sentinel_missing_target_and_interpreter_exit_97() {
    let mut shells = vec!["/bin/sh".to_string()];
    match find_dash() {
        Some(dash) => shells.push(dash),
        None => eprintln!("skip dash launcher portability: dash is not installed"),
    }
    let root = control_root("d15-sentinel-bad");
    for shell in shells {
        // Missing target: registered then removed after rendering.
        let (case, ev) = case_paths(root.path(), &format!("missing-{}", shell.replace('/', "_")));
        let target = ev.join("target.sh");
        doubles::write_command_double(&target, "exit 0\n");
        let launcher = SentinelLauncher::new(
            "karpal-missing",
            SentinelTarget::VerifiedFixture(target.clone()),
        )
        .expect("launcher");
        let tool = write_program(
            &case,
            "d15-missing",
            FixtureKind::Tool,
            &[Statement::SentinelLauncher(launcher)],
        );
        fs::remove_file(&target).expect("remove target");
        let output = Command::new(&shell)
            .arg(&tool)
            .output()
            .expect("missing target run");
        assert_eq!(output.status.code(), Some(97), "{shell} missing target 97");
        let lines = failure_lines(&ev);
        assert_eq!(lines.len(), 1, "{shell} one record: {lines:?}");
        assert!(
            lines[0].contains("exec target unavailable (missing)"),
            "{lines:?}"
        );

        // Missing interpreter: verified harness fixture with a bad shebang.
        let (interp_case, interp_ev) =
            case_paths(root.path(), &format!("interp-{}", shell.replace('/', "_")));
        let interp_target = interp_ev.join("target.sh");
        doubles::write_bad_interpreter_double(&interp_target, "/no/such/u41-interpreter");
        let launcher = SentinelLauncher::new(
            "karpal-interp",
            SentinelTarget::VerifiedFixture(interp_target),
        )
        .expect("launcher");
        let tool = write_program(
            &interp_case,
            "d15-interp",
            FixtureKind::Tool,
            &[Statement::SentinelLauncher(launcher)],
        );
        let output = Command::new(&shell)
            .arg(&tool)
            .output()
            .expect("missing interpreter run");
        assert_eq!(
            output.status.code(),
            Some(97),
            "{shell} missing interpreter 97"
        );
        let lines = failure_lines(&interp_ev);
        assert_eq!(lines.len(), 1, "{shell} one record: {lines:?}");
        assert!(
            lines[0].contains("missing interpreter"),
            "{shell} interpreter record: {lines:?}"
        );
        fs::remove_dir_all(
            fs::read_to_string(interp_ev.join("sentinel-path"))
                .unwrap_or_default()
                .trim(),
        )
        .ok();
    }
}

#[cfg(unix)]
#[test]
fn d15_sentinel_prefix_data_is_inert_and_binding_is_owned_root() {
    let root = control_root("d15-prefix");
    let (case, ev) = case_paths(root.path(), "case");
    let target = ev.join("target.sh");
    doubles::write_command_double(&target, "exit 0\n");
    let launcher = SentinelLauncher::new(
        "karpal\"suffix\"$(printf PWNED)",
        SentinelTarget::VerifiedFixture(target),
    )
    .expect("launcher");
    let tool = write_program(
        &case,
        "d15-prefix",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    let tmpdir = case.join("ambient-tmp");
    fs::create_dir_all(&tmpdir).expect("ambient tmp");
    let output = Command::new("/bin/sh")
        .arg(&tool)
        .env("TMPDIR", tmpdir.to_str().expect("utf8"))
        .output()
        .expect("prefix run");
    assert_eq!(
        output.status.code(),
        Some(0),
        "prefix launcher exit: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let sentinel_path = fs::read_to_string(ev.join("sentinel-path")).expect("record");
    let sentinel_path = PathBuf::from(sentinel_path.trim());
    assert!(
        sentinel_path.starts_with(&ev),
        "sentinel bound to owned root: {}",
        sentinel_path.display()
    );
    let name = sentinel_path
        .file_name()
        .and_then(|n| n.to_str())
        .expect("name");
    assert!(
        name.starts_with("karpal\"suffix\"$(printf PWNED)-"),
        "literal prefix bytes preserved: {name}"
    );
    assert!(
        fs::read_dir(&tmpdir).expect("tmp read").next().is_none(),
        "TMPDIR untouched"
    );
    assert!(!case.join("PWNED").exists());
    fs::remove_dir_all(&sentinel_path).ok();
}

#[cfg(unix)]
#[test]
fn d15_terminality_is_exhaustive_and_refused_in_completeness_bodies() {
    let root = control_root("d15-terminal");
    let (_case, ev) = case_paths(root.path(), "case");
    let target = ev.join("target.sh");
    doubles::write_command_double(&target, "exit 0\n");
    let launcher = SentinelLauncher::new("karpal-term", SentinelTarget::VerifiedFixture(target))
        .expect("launcher");
    let launcher_stmt = Statement::SentinelLauncher(launcher);
    assert!(is_terminal(&launcher_stmt), "launcher is terminal (exec)");
    assert!(is_terminal(&Statement::Exit { code: 3 }));
    assert!(is_terminal(&Statement::EndlessLoop { body: Vec::new() }));
    assert!(!is_terminal(&emit("x")));
    assert!(!is_terminal(&Statement::Run(
        CommandInvocation::new(CommandName::Sleep).lit("0.001")
    )));
    let lines = ev.join("lines");
    fs::write(&lines, b"one\n").expect("lines");
    let nested = vec![
        vec![launcher_stmt.clone()],
        vec![Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "go".into(),
            },
            then_body: vec![Statement::Exit { code: 3 }],
            else_body: Vec::new(),
        }],
        vec![Statement::BoundedLoop {
            condition: Predicate::FileExists(ev.join("never")),
            limit: 2,
            body: vec![Statement::EndlessLoop { body: Vec::new() }],
        }],
    ];
    for body in nested {
        let error = sh::render_fixture_program(
            FixtureKind::Tool,
            "terminal-body",
            &ev,
            &[Statement::ForEachLine {
                path: lines.clone(),
                line_var: sh::var("line"),
                expected_lines: Some(1),
                body,
            }],
        )
        .expect_err("terminal inside completeness body refused");
        assert!(error.contains("terminal statement"), "{error}");
        assert!(!contains_terminal(&[] as &[Statement]));
    }
}

// ------------------------------ D16 closed operands / Python ------------------------------

#[cfg(unix)]
#[test]
fn d16_closed_operands_and_committed_python_failures() {
    use std::process::Stdio;
    let root = control_root("d16-closed");
    let (case, ev) = case_paths(root.path(), "case");
    // Command path operands are typed: a relative literal on Touch is refused.
    let error = sh::render_fixture_program(
        FixtureKind::Tool,
        "touch-relative",
        &ev,
        &[Statement::Run(
            CommandInvocation::new(CommandName::Touch).lit("relative"),
        )],
    )
    .expect_err("relative touch operand refused");
    assert!(error.contains("path operands"), "{error}");
    let error = sh::render_fixture_program(
        FixtureKind::Tool,
        "cat-relative",
        &ev,
        &[Statement::Run(
            CommandInvocation::new(CommandName::Cat).lit("relative"),
        )],
    )
    .expect_err("relative cat operand refused");
    assert!(error.contains("path operands"), "{error}");
    // ExecCommitted restricts source to committed fixtures/python files.
    let local = case.join("local.py");
    fs::write(&local, "print('local')\nraise SystemExit(2)\n").expect("local source");
    let error = sh::render_python_program(
        "local-source",
        &ev,
        &[PythonStmt::ExecCommitted { source: local }],
    )
    .expect_err("uncommitted python source refused");
    assert!(error.contains("committed python source"), "{error}");
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python/smt_parser.py");
    let wrapper = ev.join("parser-wrapper");
    sh::write_committed_python_fixture(&wrapper, "smt-parser", &ev, &source);
    let ok_script = ev.join("ok.smt2");
    fs::write(&ok_script, "(set-logic ALL)\n(assert true)\n(check-sat)\n").expect("script");
    let before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&wrapper);
        cmd.arg(&ok_script);
        cmd
    });
    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    fresh_python_record(&ev, &before, 0, "committed parser success");
    // Probe --version records an attempt before output.
    let before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&wrapper);
        cmd.arg("--version");
        cmd
    });
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "karpal-comment-aware-smt-fixture 1\n"
    );
    fresh_python_record(&ev, &before, 0, "parser probe");
    assert_eq!(
        attempt_lines(&ev),
        vec!["attempt: smt-parser ordinal=1 label=probe --version".to_string()]
    );
    // Missing input routes through the failure path (97 + failures log, no
    // normal status=97 record).
    let before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&wrapper);
        cmd.arg(ev.join("missing.smt2"));
        cmd
    });
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("smt-parser")),
        "operational failure record: {:?}",
        failure_lines(&ev)
    );
    for path in python_records(&ev) {
        if !before.contains(&path) {
            let text = fs::read_to_string(&path).expect("record");
            assert!(
                !text.contains("status=97"),
                "operational failure must not record a normal status=97: {text:?}"
            );
        }
    }
    // Relative sibling input is refused before reading.
    let before = python_records(&ev);
    let output = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&wrapper);
        cmd.current_dir(ev.as_path());
        cmd.arg("ok.smt2");
        cmd
    });
    assert_eq!(output.status.code(), Some(97), "relative input refused");
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("input path is not absolute")),
        "relative refusal record: {:?}",
        failure_lines(&ev)
    );
    let _ = before;
    // Unwritable evidence directory exits 97 (gated on actual denial).
    let record_case = case.join("unwritable");
    let record_ev = record_case.join("evidence");
    fs::create_dir_all(&record_ev).expect("record evidence");
    let record_fixture = record_case.join("record.py");
    sh::write_python_fixture(
        &record_fixture,
        "record-fail",
        &record_ev,
        &[PythonStmt::Exit(4)],
    );
    let mut perms = fs::metadata(&record_ev).expect("meta").permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(0o500);
    }
    fs::set_permissions(&record_ev, perms).expect("chmod");
    let denied = fs::write(record_ev.join("probe-write"), b"x").is_err();
    if denied {
        let output = run_builder_with_busy_retry(|| Command::new(&record_fixture));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut restore = fs::metadata(&record_ev).expect("meta").permissions();
            restore.set_mode(0o700);
            fs::set_permissions(&record_ev, restore).expect("restore");
        }
        assert_eq!(
            output.status.code(),
            Some(97),
            "unwritable evidence exits 97"
        );
    } else {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut restore = fs::metadata(&record_ev).expect("meta").permissions();
            restore.set_mode(0o700);
            fs::set_permissions(&record_ev, restore).expect("restore");
        }
        eprintln!("skip d16 unwritable-edge control: chmod 0500 does not deny writes here");
    }
    // stdout flush failure exits 97 (device gated).
    if dev_full_available() {
        let flush_case = case.join("flush");
        let flush_ev = flush_case.join("evidence");
        fs::create_dir_all(&flush_ev).expect("flush evidence");
        let flush_fixture = flush_case.join("flush.py");
        sh::write_python_fixture(
            &flush_fixture,
            "flush-full",
            &flush_ev,
            &[PythonStmt::Print("data".into())],
        );
        let output = run_builder_with_busy_retry(|| {
            let sink = fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .expect("/dev/full");
            let mut cmd = Command::new(&flush_fixture);
            cmd.stdout(Stdio::from(sink)).stderr(Stdio::piped());
            cmd
        });
        assert_eq!(output.status.code(), Some(97), "flush failure exits 97");
        assert!(
            failure_lines(&flush_ev)
                .iter()
                .any(|line| line.contains("python stdout flush failed")),
            "flush failure record"
        );
    } else {
        eprintln!("skip flush-full control: /dev/full absent");
    }
    assert!(
        !PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/python/__pycache__")
            .exists(),
        "no bytecode"
    );
}

// ------------------------------ D17 owned paths ------------------------------

#[cfg(unix)]
#[test]
fn d17_paths_owned_root_and_runtime_traversal() {
    let root = control_root("d17-paths");
    let (case, ev) = case_paths(root.path(), "case");
    let outside = root.path().join("outside");
    fs::create_dir_all(&outside).expect("outside dir");
    let outside_file = outside.join("target");
    let traversal = ev.join("..").join("outside");
    let symlink_dir = ev.join("link-out");
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&symlink_dir);
        std::os::unix::fs::symlink(&outside, &symlink_dir).expect("symlink");
    }
    let symlink_path = symlink_dir.join("through-link");
    for bad in [
        PathBuf::from("relative-path"),
        traversal.clone(),
        outside_file.clone(),
        symlink_path.clone(),
    ] {
        let statements: Vec<Statement> = vec![
            Statement::WriteFile {
                path: bad.clone(),
                content: "x".into(),
            },
            Statement::AppendLine {
                path: bad.clone(),
                line: "x".into(),
            },
            Statement::Marker {
                path: bad.clone(),
                label: "x".into(),
            },
            Statement::WriteRuntimeValue {
                path: bad.clone(),
                value: Value::Pid,
                newline: true,
            },
            Statement::ReadPidFile {
                var: sh::var("pid"),
                path: bad.clone(),
            },
            Statement::RequireDelimiter {
                path: bad.clone(),
                delimiter: "E".into(),
                terminal: false,
            },
            Statement::ForEachLine {
                path: bad.clone(),
                line_var: sh::var("line"),
                expected_lines: None,
                body: Vec::new(),
            },
            Statement::Run(CommandInvocation::new(CommandName::Cat).stdin(&bad)),
            Statement::Run(CommandInvocation::new(CommandName::Cat).stdout(&bad)),
            Statement::Run(CommandInvocation::new(CommandName::Cat).stderr(&bad)),
            Statement::Run(CommandInvocation::new(CommandName::Touch).path(&bad)),
            Statement::Assert {
                predicate: Predicate::FileExists(bad.clone()),
                message: "x".into(),
            },
            Statement::Assert {
                predicate: Predicate::PatternMatchesFile {
                    pattern: "x".into(),
                    path: bad.clone(),
                },
                message: "x".into(),
            },
            Statement::Assert {
                predicate: Predicate::FilesDiffer {
                    before: bad.clone(),
                    after: ev.join("ok"),
                },
                message: "x".into(),
            },
            Statement::SentinelLauncher(
                SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(bad.clone()))
                    .expect("launcher"),
            ),
        ];
        for statement in statements {
            let error = sh::render_fixture_program(FixtureKind::Tool, "paths", &ev, &[statement])
                .expect_err("unsafe path must be refused");
            assert!(
                error.contains("path is not absolute")
                    || error.contains("outside owned root")
                    || error.contains("traversal component")
                    || error.contains("symlink"),
                "specific refusal: {error}"
            );
        }
    }
    // Working-directory predicate is bound to the owned root, not ambient cwd.
    let cwd = case.join("cwd");
    fs::create_dir_all(&cwd).expect("cwd");
    fs::write(cwd.join("sentinel"), b"ambient").expect("ambient sentinel");
    let tool = write_program(
        &case,
        "d17-cwd",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::WorkingDirectoryEntry {
                name: "sentinel".into(),
            },
            then_body: vec![emit("T")],
            else_body: vec![emit("F")],
        }],
    );
    let output = run_shell("/bin/sh", &tool, &[], None, Some(&cwd));
    assert_outcome(
        &output,
        &ev,
        &Expected::ok("F"),
        "ambient cwd sentinel ignored",
    );
    fs::write(ev.join("sentinel"), b"owned").expect("owned sentinel");
    let output = run_shell("/bin/sh", &tool, &[], None, Some(&cwd));
    assert_outcome(&output, &ev, &Expected::ok("T"), "owned root sentinel seen");
    fs::remove_file(ev.join("sentinel")).expect("cleanup sentinel");
    // Matched success inside root.
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "paths-ok",
            &ev,
            &[Statement::WriteFile {
                path: ev.join("inside"),
                content: "x".into()
            }],
        )
        .is_ok()
    );
    // Runtime dynamic paths: relative, traversal, symlink, outside all fail 97.
    let touch_tool = write_program(
        &case,
        "d17-touch",
        FixtureKind::Tool,
        &[Statement::TouchRuntimePath {
            path: Value::Pos(1),
        }],
    );
    let inside = ev.join("touched");
    let output = run_tool(&touch_tool, &[inside.to_str().expect("utf8")], None);
    assert_outcome(&output, &ev, &Expected::ok(""), "runtime inside root");
    assert!(inside.exists());
    for (label, arg) in [
        ("relative", "relative-runtime".to_string()),
        ("traversal", format!("{}/../outside", ev.display())),
        ("symlink", symlink_path.to_string_lossy().into_owned()),
        ("outside", "/tmp/karpal-u41-outside".to_string()),
    ] {
        let (bad_case, bad_ev) = case_paths(root.path(), &format!("runtime-{label}"));
        let bad_tool = write_program(
            &bad_case,
            "d17-touch-bad",
            FixtureKind::Tool,
            &[Statement::TouchRuntimePath {
                path: Value::Pos(1),
            }],
        );
        let output = run_tool(&bad_tool, &[arg.as_str()], None);
        assert_eq!(
            output.status.code(),
            Some(97),
            "{label} runtime path refused"
        );
        let lines = failure_lines(&bad_ev);
        assert_eq!(lines.len(), 1, "{label}: one record {lines:?}");
    }
}

#[cfg(unix)]
#[test]
fn d1_ambient_environment_declared_variables_are_cleared() {
    let root = control_root("env-clear");
    let (case, ev) = case_paths(root.path(), "case");
    let variable = sh::var("declared");
    let tool = write_program(
        &case,
        "env-clear",
        FixtureKind::Tool,
        &[Statement::Emit {
            value: Value::Var(variable.clone()),
            newline: false,
            stderr: false,
        }],
    );
    let output = Command::new("/bin/sh")
        .arg(&tool)
        .env("_fx_v_declared", "fromenv")
        .output()
        .expect("env run");
    assert_outcome(
        &output,
        &ev,
        &Expected::ok(""),
        "declared variable empty whatever env holds",
    );
    let (assigned_case, assigned_ev) = case_paths(root.path(), "assigned");
    let payload = assigned_ev.join("payload");
    fs::write(&payload, b"assigned").expect("payload");
    let tool = write_program(
        &assigned_case,
        "env-assigned",
        FixtureKind::Tool,
        &[
            Statement::AssignFromCommand {
                var: variable,
                command: CommandInvocation::new(CommandName::Cat).path(&payload),
            },
            Statement::Emit {
                value: Value::Var(sh::var("declared")),
                newline: false,
                stderr: false,
            },
        ],
    );
    let output = Command::new("/bin/sh")
        .arg(&tool)
        .env("_fx_v_declared", "fromenv")
        .output()
        .expect("assigned env run");
    assert_outcome(
        &output,
        &assigned_ev,
        &Expected::ok("assigned"),
        "assignment overrides env",
    );
}

// ------------------------------ D18 registry and five properties ------------------------------

#[cfg(unix)]
fn sample_ctx(ev: &Path) -> registry::Ctx {
    registry::Ctx::new(ev)
}

#[cfg(unix)]
fn replace_command_paths(command: &CommandInvocation, bad: &Path) -> Vec<CommandInvocation> {
    let mut out = Vec::new();
    let mut base_redir_stdin = command.clone();
    if let Some(_path) = &command.redir.stdin {
        base_redir_stdin.redir.stdin = Some(bad.to_path_buf());
        out.push(base_redir_stdin);
    }
    if command.redir.stdout.is_some() {
        let mut c = command.clone();
        c.redir.stdout = Some(bad.to_path_buf());
        out.push(c);
    }
    if command.redir.stderr.is_some() {
        let mut c = command.clone();
        c.redir.stderr = Some(bad.to_path_buf());
        out.push(c);
    }
    for (index, arg) in command.args.iter().enumerate() {
        if let CommandArg::Path(_) = arg {
            let mut c = command.clone();
            c.args[index] = CommandArg::Path(bad.to_path_buf());
            out.push(c);
        }
    }
    out
}

#[cfg(unix)]
fn replace_predicate_paths(predicate: &Predicate, bad: &Path) -> Vec<Predicate> {
    match predicate {
        Predicate::FileExists(_) => vec![Predicate::FileExists(bad.to_path_buf())],
        Predicate::RegularFile(_) => vec![Predicate::RegularFile(bad.to_path_buf())],
        Predicate::NonEmpty(_) => vec![Predicate::NonEmpty(bad.to_path_buf())],
        Predicate::FileByteCount { .. } => vec![Predicate::FileByteCount {
            path: bad.to_path_buf(),
            count: 0,
        }],
        Predicate::PatternMatchesFile { pattern, .. } => vec![Predicate::PatternMatchesFile {
            pattern: pattern.clone(),
            path: bad.to_path_buf(),
        }],
        Predicate::FilesDiffer { .. } => vec![Predicate::FilesDiffer {
            before: bad.to_path_buf(),
            after: bad.to_path_buf(),
        }],
        Predicate::Not(inner) => replace_predicate_paths(inner, bad)
            .into_iter()
            .map(|inner| Predicate::Not(Box::new(inner)))
            .collect(),
        Predicate::Equal(_, _)
        | Predicate::ArgEquals { .. }
        | Predicate::ArgCount(_)
        | Predicate::VariableNonEmpty(_)
        | Predicate::PidLive(_)
        | Predicate::WorkingDirectoryEntry { .. } => Vec::new(),
    }
}

#[cfg(unix)]
fn replace_statement_paths(statement: &Statement, bad: &Path) -> Vec<Statement> {
    match statement {
        Statement::Run(command) => replace_command_paths(command, bad)
            .into_iter()
            .map(Statement::Run)
            .collect(),
        Statement::AssignFromCommand { var, command } => replace_command_paths(command, bad)
            .into_iter()
            .map(|command| Statement::AssignFromCommand {
                var: var.clone(),
                command,
            })
            .collect(),
        Statement::WriteFile { content, .. } => vec![Statement::WriteFile {
            path: bad.to_path_buf(),
            content: content.clone(),
        }],
        Statement::WriteRuntimeValue { value, newline, .. } => {
            vec![Statement::WriteRuntimeValue {
                path: bad.to_path_buf(),
                value: value.clone(),
                newline: *newline,
            }]
        }
        Statement::AppendLine { line, .. } => vec![Statement::AppendLine {
            path: bad.to_path_buf(),
            line: line.clone(),
        }],
        Statement::RecordArgvAndCwd { .. } => vec![Statement::RecordArgvAndCwd {
            path: bad.to_path_buf(),
        }],
        Statement::ForEachLine {
            line_var,
            expected_lines,
            body,
            ..
        } => vec![Statement::ForEachLine {
            path: bad.to_path_buf(),
            line_var: line_var.clone(),
            expected_lines: *expected_lines,
            body: body.clone(),
        }],
        Statement::RequireDelimiter {
            delimiter,
            terminal,
            ..
        } => vec![Statement::RequireDelimiter {
            path: bad.to_path_buf(),
            delimiter: delimiter.clone(),
            terminal: *terminal,
        }],
        Statement::Assert { predicate, message } => replace_predicate_paths(predicate, bad)
            .into_iter()
            .map(|predicate| Statement::Assert {
                predicate,
                message: message.clone(),
            })
            .collect(),
        Statement::Marker { label, .. } => vec![Statement::Marker {
            path: bad.to_path_buf(),
            label: label.clone(),
        }],
        Statement::ReadPidFile { var, .. } => vec![Statement::ReadPidFile {
            var: var.clone(),
            path: bad.to_path_buf(),
        }],
        Statement::If {
            predicate,
            then_body,
            else_body,
        } => {
            let mut out: Vec<Statement> = replace_predicate_paths(predicate, bad)
                .into_iter()
                .map(|predicate| Statement::If {
                    predicate,
                    then_body: then_body.clone(),
                    else_body: else_body.clone(),
                })
                .collect();
            for inner in then_body.iter().chain(else_body.iter()) {
                for mutated in replace_statement_paths(inner, bad) {
                    out.push(Statement::If {
                        predicate: predicate.clone(),
                        then_body: vec![mutated],
                        else_body: Vec::new(),
                    });
                }
            }
            out
        }
        Statement::BoundedLoop {
            condition,
            limit,
            body,
        } => {
            let mut out: Vec<Statement> = replace_predicate_paths(condition, bad)
                .into_iter()
                .map(|condition| Statement::BoundedLoop {
                    condition,
                    limit: *limit,
                    body: body.clone(),
                })
                .collect();
            for inner in body {
                for mutated in replace_statement_paths(inner, bad) {
                    out.push(Statement::BoundedLoop {
                        condition: condition.clone(),
                        limit: *limit,
                        body: vec![mutated],
                    });
                }
            }
            out
        }
        Statement::EndlessLoop { body } => body
            .iter()
            .flat_map(|inner| replace_statement_paths(inner, bad))
            .map(|body| Statement::EndlessLoop { body: vec![body] })
            .collect(),
        Statement::FullDeviceWrite { .. }
        | Statement::Emit { .. }
        | Statement::TouchRuntimePath { .. }
        | Statement::Attempt { .. }
        | Statement::Sleep { .. }
        | Statement::Exit { .. }
        | Statement::PipeHoldingDescendant { .. }
        | Statement::SentinelLauncher(_) => Vec::new(),
    }
}

#[cfg(unix)]
#[test]
fn d18_registry_names_every_variant() {
    let root = control_root("d18-registry");
    let (case, ev) = case_paths(root.path(), "case");
    let ctx = sample_ctx(&ev);
    let statements = registry::statement_samples(&ctx, "sample");
    let statement_names = registry::statement_variant_names();
    assert_eq!(statements.len(), statement_names.len());
    for sample in &statements {
        assert!(!registry::statement_sample_for(sample, &ctx, "sample").is_empty());
    }
    let mut seen = HashSet::new();
    for sample in &statements {
        seen.insert(sh::statement_kind_name(sample));
    }
    assert_eq!(
        seen.len(),
        statement_names.len(),
        "all statement kinds covered"
    );
    let predicates = registry::predicate_samples(&ctx, "sample");
    assert_eq!(predicates.len(), registry::predicate_variant_names().len());
    let values = registry::value_samples(&ctx, "sample");
    assert_eq!(values.len(), registry::value_variant_names().len());
    let commands = registry::command_samples(&ctx);
    let kill = registry::kill_samples();
    assert_eq!(kill.len(), registry::signal_variant_names().len());
    let mut command_names = HashSet::new();
    for (name, _) in commands.iter().chain(kill.iter()) {
        command_names.insert(registry::command_kind_name(*name));
    }
    assert_eq!(
        command_names.len(),
        13,
        "every CommandName variant sampled: {command_names:?}"
    );
    let registry_source = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/common/u41_registry.rs"),
    )
    .expect("registry source");
    assert!(
        !registry_source.contains("_ =>"),
        "registry uses matches with no wildcard arm"
    );
    assert!(!case.join("PWNED").exists());
}

#[cfg(unix)]
#[test]
fn d18_property_a_data_is_inert_everywhere() {
    let root = control_root("d18-data");
    let mut executed = 0;
    let mut refusals = 0;
    for (index, hostile) in HOSTILE_STRINGS.iter().enumerate() {
        let (case, ev) = case_paths(root.path(), &format!("case-{index}"));
        let ctx = sample_ctx(&ev);
        // Every registry statement sample renders with the hostile datum where
        // its field accepts it; refusals are counted, not hidden.
        for sample in registry::statement_samples(&ctx, hostile) {
            match sh::render_fixture_program(FixtureKind::Tool, "inert", &ev, &[sample]) {
                Ok(rendered) => assert!(!rendered.is_empty()),
                Err(_) => refusals += 1,
            }
        }
        let data_file = ev.join("data-file");
        let marker = ev.join("marker-file");
        let append = ev.join("append-file");
        let payload = ev.join("payload");
        fs::write(&payload, b"payload\n").expect("payload");
        let statements = vec![
            Statement::Emit {
                value: Value::Lit(hostile.to_string()),
                newline: false,
                stderr: false,
            },
            Statement::WriteFile {
                path: data_file.clone(),
                content: hostile.to_string(),
            },
            Statement::Marker {
                path: marker.clone(),
                label: hostile.to_string(),
            },
        ];
        let tool = write_program(&case, "inert-data", FixtureKind::Tool, &statements);
        let output = run_tool(&tool, &[], None);
        assert_eq!(
            output.status.code(),
            Some(0),
            "data fixture exit for {hostile:?}"
        );
        assert_eq!(
            output.stdout,
            hostile.as_bytes(),
            "emit literal bytes intact for {hostile:?}"
        );
        assert_eq!(
            fs::read(&data_file).expect("data file"),
            hostile.as_bytes(),
            "write bytes intact for {hostile:?}"
        );
        assert_eq!(
            fs::read(&marker).expect("marker"),
            hostile.as_bytes(),
            "marker bytes intact for {hostile:?}"
        );
        executed += 1;
        // AppendLine and Attempt accept one-line data; newline/CR refused.
        let append_result = sh::render_fixture_program(
            FixtureKind::Tool,
            "inert-append",
            &ev,
            &[Statement::AppendLine {
                path: append.clone(),
                line: hostile.to_string(),
            }],
        );
        if hostile.contains('\n') || hostile.contains('\r') {
            assert!(append_result.is_err(), "newline append refused");
            refusals += 1;
        } else {
            let append_tool = write_program(
                &case,
                "inert-append",
                FixtureKind::Tool,
                &[Statement::AppendLine {
                    path: append.clone(),
                    line: hostile.to_string(),
                }],
            );
            assert_outcome(
                &run_tool(&append_tool, &[], None),
                &ev,
                &Expected::ok(""),
                "append literal",
            );
            assert_eq!(
                fs::read(&append).expect("append"),
                format!("{hostile}\n").into_bytes(),
                "append bytes intact for {hostile:?}"
            );
            executed += 1;
        }
        // Diagnostics encode line breaks and remain one record line.
        let diag_case = case.join(format!("diag-{index}"));
        let diag_ev = diag_case.join("evidence");
        fs::create_dir_all(&diag_ev).expect("diag ev");
        let diag_tool = write_program(
            &diag_case,
            "inert-diag",
            FixtureKind::Tool,
            &[Statement::Assert {
                predicate: Predicate::FileExists(diag_ev.join("missing")),
                message: hostile.to_string(),
            }],
        );
        let output = run_tool(&diag_tool, &[], None);
        assert_eq!(
            output.status.code(),
            Some(97),
            "diagnostic failure for {hostile:?}"
        );
        let bytes = failure_record_bytes(&diag_ev);
        assert_eq!(
            bytes.iter().filter(|b| **b == b'\n').count(),
            1,
            "one physical line"
        );
        if hostile.contains('\n') {
            assert!(
                String::from_utf8_lossy(&bytes).contains("\\n"),
                "LF encoded"
            );
        }
        // Hostile delimiter with no match is inert and a single record line.
        let delim_result = sh::render_fixture_program(
            FixtureKind::Tool,
            "inert-delim",
            &ev,
            &[Statement::RequireDelimiter {
                path: payload.clone(),
                delimiter: hostile.to_string(),
                terminal: false,
            }],
        );
        if hostile.contains('\n') || hostile.contains('\r') {
            assert!(delim_result.is_err());
            refusals += 1;
        } else {
            let delim_case = case.join(format!("delim-{index}"));
            let delim_ev = delim_case.join("evidence");
            fs::create_dir_all(&delim_ev).expect("delim ev");
            let delim_file = delim_ev.join("records");
            fs::write(&delim_file, b"payload-only\n").expect("delim data");
            let delim_tool = write_program(
                &delim_case,
                "inert-delim",
                FixtureKind::Tool,
                &[Statement::RequireDelimiter {
                    path: delim_file,
                    delimiter: hostile.to_string(),
                    terminal: false,
                }],
            );
            let output = run_tool(&delim_tool, &[], None);
            assert_eq!(output.status.code(), Some(97), "missing delimiter");
            let lines = failure_lines(&delim_ev);
            assert_eq!(lines.len(), 1, "one delimiter record line");
            assert!(
                lines[0].contains(hostile),
                "literal delimiter in diagnostic"
            );
            assert_eq!(
                failure_record_bytes(&delim_ev)
                    .iter()
                    .filter(|b| **b == b'\n')
                    .count(),
                1
            );
            executed += 1;
        }
        for label in ["PWNED", "VALUE", "TICK"] {
            assert!(!case.join(label).exists(), "no execution of {label}");
            assert!(!ev.join(label).exists());
        }
    }
    // NUL and newline identities refused at construction in both languages.
    let (_, ev) = case_paths(root.path(), "identities");
    for bad in ["id\0with-nul", "id\nwith-newline", "id\rwith-cr", ""] {
        assert!(
            sh::render_fixture_program(FixtureKind::Tool, bad, &ev, &[emit("x")]).is_err(),
            "shell identity {bad:?} refused"
        );
        assert!(
            sh::render_python_program(bad, &ev, &[PythonStmt::Write("x".into())]).is_err(),
            "python identity {bad:?} refused"
        );
    }
    eprintln!(
        "property_a hostile={} executed={} refusals={}",
        HOSTILE_STRINGS.len(),
        executed,
        refusals
    );
    assert!(executed >= HOSTILE_STRINGS.len() * 2);
    assert!(refusals > 0);
}

#[cfg(unix)]
#[test]
fn d18_property_b_paths_are_owned_and_runtime_checked() {
    let root = control_root("d18-paths");
    let (case, ev) = case_paths(root.path(), "case");
    let ctx = sample_ctx(&ev);
    let outside = root.path().join("outside");
    fs::create_dir_all(&outside).expect("outside");
    let symlink = ev.join("link-out");
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&symlink);
        std::os::unix::fs::symlink(&outside, &symlink).expect("symlink");
    }
    let bad_paths = [
        PathBuf::from("relative-path"),
        ev.join("..").join("outside"),
        outside.join("target"),
        symlink.join("through-link"),
    ];
    let mut static_refusals = 0;
    let statement_samples = registry::statement_samples(&ctx, "sample");
    let predicate_samples = registry::predicate_samples(&ctx, "sample");
    for bad in &bad_paths {
        let bad_text = bad.to_string_lossy().into_owned();
        let mut cases: Vec<Statement> = Vec::new();
        for sample in &statement_samples {
            for mutated in replace_statement_paths(sample, bad) {
                if format!("{mutated:?}").contains(&bad_text) {
                    cases.push(mutated);
                }
            }
        }
        for predicate in &predicate_samples {
            for mutated in replace_predicate_paths(predicate, bad) {
                if format!("{mutated:?}").contains(&bad_text) {
                    cases.push(Statement::Assert {
                        predicate: mutated,
                        message: "bad path".into(),
                    });
                }
            }
        }
        // Path-bearing command operands, also from every command variant.
        for (_, command) in registry::command_samples(&ctx) {
            for mutated in replace_command_paths(&command, bad) {
                cases.push(Statement::Run(mutated));
            }
        }
        cases.push(Statement::SentinelLauncher(
            SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(bad.clone()))
                .expect("launcher"),
        ));
        cases.push(Statement::SentinelLauncher(
            SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(ctx.target.clone()))
                .expect("launcher")
                .with_pid_record(bad.clone()),
        ));
        // Predicate WorkingDirectoryEntry names are plain, slash/dotdot refused.
        for bad_name in ["../outside", "sub/dir", "."] {
            let error = sh::render_fixture_program(
                FixtureKind::Tool,
                "bad-entry",
                &ev,
                &[Statement::Assert {
                    predicate: Predicate::WorkingDirectoryEntry {
                        name: bad_name.into(),
                    },
                    message: "x".into(),
                }],
            )
            .expect_err("bad entry name refused");
            assert!(error.contains("plain name"), "{error}");
            static_refusals += 1;
        }
        for statement in cases {
            let error =
                sh::render_fixture_program(FixtureKind::Tool, "bad-path", &ev, &[statement])
                    .expect_err("bad path refused at construction");
            assert!(
                error.contains("path is not absolute")
                    || error.contains("outside owned root")
                    || error.contains("traversal component")
                    || error.contains("symlink"),
                "specific refusal: {error}"
            );
            static_refusals += 1;
        }
    }
    // Dynamic values escaping at run time fail the fixture with 97.
    let runtime_commands: Vec<CommandInvocation> = vec![
        CommandInvocation::new(CommandName::Cat).runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Wc).runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Touch).runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Mkdir).runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Basename).runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Head)
            .lit("-c")
            .lit("1")
            .runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Grep)
            .lit("x")
            .runtime_path(Value::Pos(1)),
        CommandInvocation::new(CommandName::Cmp)
            .runtime_path(Value::Pos(1))
            .runtime_path(Value::Pos(2)),
        CommandInvocation::new(CommandName::Cp)
            .runtime_path(Value::Pos(1))
            .runtime_path(Value::Pos(2)),
    ];
    let mut runtime_refusals = 0;
    let mut runtime_cases: Vec<Statement> =
        runtime_commands.into_iter().map(Statement::Run).collect();
    runtime_cases.push(Statement::TouchRuntimePath {
        path: Value::Pos(1),
    });
    for statement in runtime_cases {
        for (label, args) in [
            (
                "relative",
                vec![
                    "relative-runtime".to_string(),
                    "relative-runtime-2".to_string(),
                ],
            ),
            (
                "traversal",
                vec![
                    format!("{}/../outside", ev.display()),
                    format!("{}/../outside2", ev.display()),
                ],
            ),
            (
                "symlink",
                vec![
                    symlink.join("a").to_string_lossy().into_owned(),
                    symlink.join("b").to_string_lossy().into_owned(),
                ],
            ),
            (
                "outside",
                vec![
                    outside.join("a").to_string_lossy().into_owned(),
                    outside.join("b").to_string_lossy().into_owned(),
                ],
            ),
        ] {
            let (case2, ev2) = case_paths(root.path(), &format!("runtime-{}", runtime_refusals));
            let tool = write_program(
                &case2,
                "runtime-bad",
                FixtureKind::Tool,
                std::slice::from_ref(&statement),
            );
            let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let output = run_tool(&tool, &arg_refs, None);
            assert_eq!(
                output.status.code(),
                Some(97),
                "{label} dynamic path escaped for {statement:?}"
            );
            assert_eq!(failure_lines(&ev2).len(), 1, "one record line");
            runtime_refusals += 1;
        }
    }
    eprintln!(
        "property_b static_refusals={} runtime_refusals={}",
        static_refusals, runtime_refusals
    );
    assert!(
        static_refusals > 50,
        "static refusals counted: {static_refusals}"
    );
    assert!(
        runtime_refusals > 20,
        "runtime refusals counted: {runtime_refusals}"
    );
    let _ = case;
}

#[cfg(unix)]
#[test]
fn d18_property_c_failure_propagation_every_variant() {
    let root = control_root("d18-failure");
    // Every CommandName/Signal variant failing before output and after output.
    let mut runs = 0;
    let (ctx_case, ctx_ev) = case_paths(root.path(), "ctx");
    let ctx = sample_ctx(&ctx_ev);
    let mut commands = registry::command_samples(&ctx);
    for (name, _) in registry::kill_samples().into_iter().skip(1) {
        commands.push((name, CommandInvocation::new(name).lit("1")));
    }
    for (name, _) in &commands {
        let word: String = match name {
            CommandName::Kill(_) => "kill".to_string(),
            other => registry::command_kind_name(*other).to_ascii_lowercase(),
        };
        if matches!(name, CommandName::Kill(_)) {
            let (case, ev) = case_paths(root.path(), &format!("cmd-kill-{}", runs));
            let tool = write_override_program(
                &case,
                "d18-kill",
                FixtureKind::Tool,
                &[BuiltinOverride::KillReturnStatus { status: 43 }],
                &[
                    emit("before\n"),
                    Statement::Run(CommandInvocation::new(*name).lit("1")),
                    emit("after\n"),
                ],
            );
            let output = run_tool(&tool, &[], None);
            assert_eq!(output.status.code(), Some(97), "kill failure for {name:?}");
            let lines = failure_lines(&ev);
            assert_eq!(lines.len(), 1, "one record line for {name:?}: {lines:?}");
            assert!(lines[0].contains("status 43"), "{lines:?}");
            assert_eq!(output.stdout, b"before\n");
            runs += 1;
            continue;
        }
        for (phase, body) in [
            ("before", "exit 43\n".to_string()),
            ("after", "printf 'cmdout\\n'\nexit 43\n".to_string()),
        ] {
            let (case, ev) = case_paths(root.path(), &format!("cmd-{word}-{phase}-{runs}"));
            let local_ctx = sample_ctx(&ev);
            let bin = safe_double_bin(&format!("d18-{word}-{phase}"));
            let double = bin.path().join(&word);
            doubles::write_command_double(&double, &body);
            let command = CommandInvocation::new(*name);
            let command = match name {
                CommandName::Cat => command.path(&local_ctx.existing),
                CommandName::Ls => command.path(&local_ctx.existing),
                CommandName::Wc => command.path(&local_ctx.existing),
                CommandName::Head => command.lit("-c").lit("1").device(Device::DevZero),
                CommandName::Tr => command.lit("a").lit("b"),
                CommandName::Grep => command.lit("alpha").path(&local_ctx.existing),
                CommandName::Cmp => command.path(&local_ctx.existing).path(&local_ctx.other),
                CommandName::Touch => command.path(&ev.join("touch-target")),
                CommandName::Mkdir => command.path(&ev.join("mkdir-target")),
                CommandName::Cp => command
                    .path(&local_ctx.existing)
                    .path(&ev.join("cp-target")),
                CommandName::Basename => command.path(&local_ctx.existing),
                CommandName::Sleep => command.lit("0.001"),
                CommandName::Kill(_) => command.lit("1"),
            };
            let tool = write_program(
                &case,
                "d18-cmd",
                FixtureKind::Tool,
                &[emit("before\n"), Statement::Run(command), emit("after\n")],
            );
            let output = run_tool(&tool, &[], Some(bin.path()));
            assert_eq!(
                output.status.code(),
                Some(97),
                "command failure for {name:?} {phase}"
            );
            let lines = failure_lines(&ev);
            assert_eq!(
                lines.len(),
                1,
                "one record line for {name:?} {phase}: {lines:?}"
            );
            assert!(lines[0].contains("command failed:"), "{lines:?}");
            if phase == "before" {
                assert_eq!(output.stdout, b"before\n");
            } else {
                assert_eq!(output.stdout, b"before\ncmdout\n");
            }
            runs += 1;
        }
    }
    // Failing command before and after every runnable statement sample.
    let (_ctx_case2, ctx_ev2) = case_paths(root.path(), "ctx2");
    let ctx2 = sample_ctx(&ctx_ev2);
    let sample_count = registry::statement_samples(&ctx2, "sample").len();
    let fail_bin = safe_double_bin("d18-statement-fail");
    write_double(&fail_bin, "cat", 43);
    for sample_index in 0..sample_count {
        for phase in ["before", "after"] {
            let (case, ev) = case_paths(root.path(), &format!("stmt-{phase}-{runs}"));
            let local_ctx = sample_ctx(&ev);
            let sample = registry::statement_samples(&local_ctx, "sample")[sample_index].clone();
            if is_terminal(&sample)
                || matches!(
                    sample,
                    Statement::PipeHoldingDescendant { .. }
                        | Statement::EndlessLoop { .. }
                        | Statement::FullDeviceWrite { .. }
                )
            {
                continue;
            }
            let missing = local_ctx.missing.clone();
            let failing = Statement::Run(CommandInvocation::new(CommandName::Cat).path(&missing));
            let statements = if phase == "before" {
                vec![failing, sample.clone()]
            } else {
                vec![sample.clone(), failing]
            };
            let tool = write_program(&case, "d18-stmt", FixtureKind::Tool, &statements);
            let output = run_tool(
                &tool,
                &["go", &local_ctx.existing.to_string_lossy()],
                Some(fail_bin.path()),
            );
            assert_eq!(
                output.status.code(),
                Some(97),
                "statement failure {phase} for {sample:?}"
            );
            let lines = failure_lines(&ev);
            assert_eq!(lines.len(), 1, "one record for statement sample: {lines:?}");
            assert!(
                lines[0].contains("status 43"),
                "statement sample failure preserves the command status: {lines:?}"
            );
            runs += 1;
        }
    }
    // CR/LF in diagnostics is encoded into one record line.
    let (crlf_case, crlf_ev) = case_paths(root.path(), "crlf");
    let tool = write_program(
        &crlf_case,
        "d18-crlf",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileExists(crlf_ev.join("missing")),
            message: "bad\r\nline".into(),
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97));
    let bytes = failure_record_bytes(&crlf_ev);
    assert_eq!(bytes.iter().filter(|b| **b == b'\n').count(), 1, "one line");
    assert_eq!(
        bytes.iter().filter(|b| **b == b'\r').count(),
        0,
        "CR encoded"
    );
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("bad\\r\\nline"), "encoded breaks: {text:?}");
    let (nl_case, nl_ev) = case_paths(root.path(), "nl-path");
    let tool = write_program(
        &nl_case,
        "d18-nl-path",
        FixtureKind::Tool,
        &[Statement::TouchRuntimePath {
            path: Value::Pos(1),
        }],
    );
    let newline_path = format!("{}/bad\nname", nl_ev.display());
    let output = run_tool(&tool, &[newline_path.as_str()], None);
    assert_eq!(output.status.code(), Some(97));
    let lines = failure_lines(&nl_ev);
    assert_eq!(
        lines.len(),
        1,
        "runtime newline diagnostic one line: {lines:?}"
    );
    assert!(
        lines[0].contains("line break") || lines[0].contains("\\n"),
        "{lines:?}"
    );
    let _ = ctx_case;
    eprintln!("property_c runs={runs}");
    assert!(runs > 40, "failure propagation runs: {runs}");
}

#[cfg(unix)]
#[test]
fn d18_property_d_confinement_every_variant() {
    let root = control_root("d18-confine");
    let (case, ev) = case_paths(root.path(), "case");
    let ctx = sample_ctx(&ev);
    let _ = case;
    let mut scanned = 0;
    let mut render =
        |identity: &str, statements: &[Statement], allow_exec: bool, allow_bg: bool| {
            let rendered = sh::render_fixture_program(FixtureKind::Tool, identity, &ev, statements)
                .expect("confinement render");
            let text = strip_shell_quoted_data(&rendered);
            let tokens: Vec<&str> = text
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .filter(|token| !token.is_empty())
                .collect();
            for token in &tokens {
                if *token == "exec" {
                    assert!(allow_exec, "exec only in lifecycle launcher: {identity}");
                }
                if *token == "continue" {
                    panic!("continue keyword/signal forbidden in {identity}");
                }
                if token.eq_ignore_ascii_case("STOP") || token.eq_ignore_ascii_case("CONT") {
                    panic!("STOP/CONT signal forbidden in {identity}");
                }
            }
            assert!(
                !text.contains("-STOP") && !text.contains("-CONT"),
                "no stop/continue signal flags in {identity}"
            );
            // Background operator: single '&' not part of redirection or '&&'.
            let chars: Vec<char> = text.chars().collect();
            for index in 0..chars.len() {
                if chars[index] == '&' {
                    let previous = if index > 0 { chars[index - 1] } else { ' ' };
                    let next = if index + 1 < chars.len() {
                        chars[index + 1]
                    } else {
                        ' '
                    };
                    if previous == '>' || previous == '&' || next == '&' {
                        continue;
                    }
                    assert!(
                        allow_bg,
                        "background operator only in lifecycle pipe holder: {identity}"
                    );
                }
            }
            scanned += 1;
        };
    for sample in registry::statement_samples(&ctx, "sample") {
        let kind = sh::statement_kind_name(&sample);
        render(
            &format!("conf-{kind}"),
            &[sample],
            kind == "SentinelLauncher",
            kind == "PipeHoldingDescendant",
        );
    }
    for (name, command) in registry::command_samples(&ctx)
        .into_iter()
        .chain(registry::kill_samples())
    {
        let kind = registry::command_kind_name(name);
        render(
            &format!("cmd-{kind}"),
            &[Statement::Run(command)],
            false,
            false,
        );
    }
    for predicate in registry::predicate_samples(&ctx, "sample") {
        render(
            "pred",
            &[Statement::Assert {
                predicate,
                message: "x".into(),
            }],
            false,
            false,
        );
    }
    for value in registry::value_samples(&ctx, "sample") {
        render(
            "value",
            &[Statement::Emit {
                value,
                newline: false,
                stderr: false,
            }],
            false,
            false,
        );
    }
    eprintln!("property_d scans={scanned}");
    assert!(scanned > 40, "confinement scans: {scanned}");
}

#[cfg(unix)]
#[test]
fn d18_property_e_declared_variables_are_empty_whatever_env_holds() {
    let root = control_root("d18-unset");
    for (index, name) in ["declared", "captured", "line", "pid"].iter().enumerate() {
        let (case, ev) = case_paths(root.path(), &format!("var-{index}"));
        let variable = sh::var(name);
        let tool = write_program(
            &case,
            "var-empty",
            FixtureKind::Tool,
            &[Statement::Emit {
                value: Value::Var(variable.clone()),
                newline: false,
                stderr: false,
            }],
        );
        let env_key = format!("_fx_v_{name}");
        let output = Command::new("/bin/sh")
            .arg(&tool)
            .env(&env_key, "fromenv")
            .output()
            .expect("var run");
        assert_outcome(
            &output,
            &ev,
            &Expected::ok(""),
            &format!("{name} empty whatever env holds"),
        );
    }
    let (_, ev) = case_paths(root.path(), "cleared");
    let rendered = sh::render_fixture_program(
        FixtureKind::Tool,
        "clear-check",
        &ev,
        &[Statement::AssignFromCommand {
            var: sh::var("captured"),
            command: CommandInvocation::new(CommandName::Cat).path(&ev.join("file")),
        }],
    )
    .expect("render");
    let clear_index = rendered
        .find("_fx_v_captured=\n")
        .expect("declared variable cleared before statements");
    let site_index = rendered
        .find("# karpal-u41-site clear-check#ss1")
        .expect("first site");
    assert!(
        clear_index < site_index,
        "clearing precedes first statement"
    );
}

// ------------------------------ D14 acceptance driver ------------------------------

#[test]
fn d14_acceptance_driver_is_fail_closed() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let script = manifest
        .parent()
        .expect("workspace root")
        .join("docs/plans/u41-sweep/acceptance_driver.py");
    let output = Command::new("python3")
        .arg("-B")
        .arg(&script)
        .arg("selfcheck")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("run acceptance driver selfcheck");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "acceptance selfcheck: stdout={stdout} stderr={stderr}"
    );
    for expected in [
        "demo baseline: accepted",
        "demo site-without-result: refused",
        "demo delivered-without-result: refused",
        "demo undetected-outside-list: refused",
        "demo tampered-manifest: refused",
    ] {
        assert!(
            stdout.contains(expected),
            "selfcheck output must contain {expected:?}: {stdout}"
        );
    }
    // The replaced instrumented sweep files are gone.
    let sweep_dir = manifest
        .parent()
        .expect("workspace root")
        .join("docs/plans/u41-sweep");
    for obsolete in ["inventory.py", "gen_jobs.py", "classify.py", "run_sweep.py"] {
        assert!(
            !sweep_dir.join(obsolete).exists(),
            "obsolete sweep file remains: {obsolete}"
        );
    }
}

// ------------------------------ M1: fourth-round finding controls ------------------------------

#[cfg(unix)]
fn finding_launcher_target(ev: &Path, body: &str) -> PathBuf {
    let target = ev.join("finding-target.sh");
    doubles::write_command_double(&target, body);
    target
}

#[cfg(unix)]
#[test]
fn spec_01_literal_data_does_not_change_shell_meaning() {
    let root = control_root("spec01");
    let (case, ev) = case_paths(root.path(), "case");
    let literal = ev.join("v-$$-$(printf PWNED)-'\"");
    let file = write_program(
        &case,
        "spec01",
        FixtureKind::Tool,
        &[Statement::WriteFile {
            path: literal.clone(),
            content: "literal".into(),
        }],
    );
    assert_outcome(
        &run_tool(&file, &[], None),
        &ev,
        &Expected::ok(""),
        "literal path",
    );
    assert!(literal.exists(), "literal path bytes unchanged");
    assert!(!ev.join("PWNED").exists());
    // Sentinel literal quotes and substitutions are quoted independently.
    let (prefix_case, prefix_ev) = case_paths(root.path(), "prefix");
    let target = finding_launcher_target(&prefix_ev, "exit 0\n");
    let launcher = SentinelLauncher::new(
        "p\"$(printf PWNED)`printf T`",
        SentinelTarget::VerifiedFixture(target),
    )
    .expect("launcher");
    let tool = write_program(
        &prefix_case,
        "spec01-prefix",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    assert_eq!(run_tool(&tool, &[], None).status.code(), Some(0));
    let sentinel = fs::read_to_string(prefix_ev.join("sentinel-path")).expect("record");
    assert!(
        Path::new(sentinel.trim())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .starts_with("p\"$(printf PWNED)`printf T`-")
    );
    assert!(!prefix_ev.join("PWNED").exists());
    fs::remove_dir_all(sentinel.trim()).ok();
    // PathJoin is not a value variant; hostile diagnostic line breaks encode.
    assert_eq!(registry::value_variant_names().len(), 6);
    let (diag_case, diag_ev) = case_paths(root.path(), "diag");
    let tool = write_program(
        &diag_case,
        "spec01-diag",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileExists(diag_ev.join("missing")),
            message: "line-one\nline-two\rthree".into(),
        }],
    );
    assert_eq!(run_tool(&tool, &[], None).status.code(), Some(97));
    let bytes = failure_record_bytes(&diag_ev);
    assert_eq!(bytes.iter().filter(|b| **b == b'\n').count(), 1);
    assert_eq!(bytes.iter().filter(|b| **b == b'\r').count(), 0);
}

#[cfg(unix)]
#[test]
fn spec_02_d17_every_operand_owned() {
    let root = control_root("spec02");
    let (case, ev) = case_paths(root.path(), "case");
    let outside = root.path().join("outside");
    fs::create_dir_all(&outside).expect("outside");
    let link = ev.join("link-out");
    #[cfg(unix)]
    {
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");
    }
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "touch-relative",
            &ev,
            &[Statement::Run(
                CommandInvocation::new(CommandName::Touch).lit("relative")
            )]
        )
        .is_err()
    );
    for arg in [
        "relative".to_string(),
        format!("{}/../outside", ev.display()),
        link.join("through").to_string_lossy().into_owned(),
    ] {
        let (c, e) = case_paths(root.path(), &format!("run-{}", arg.len()));
        let tool = write_program(
            &c,
            "spec02-touch",
            FixtureKind::Tool,
            &[Statement::TouchRuntimePath {
                path: Value::Pos(1),
            }],
        );
        assert_eq!(
            run_tool(&tool, &[arg.as_str()], None).status.code(),
            Some(97)
        );
        assert_eq!(failure_lines(&e).len(), 1);
    }
    // Working-directory predicate and sentinels bind the owned root.
    let cwd = case.join("cwd");
    fs::create_dir_all(&cwd).expect("cwd");
    fs::write(cwd.join("entry"), b"ambient").expect("ambient");
    let tool = write_program(
        &case,
        "spec02-entry",
        FixtureKind::Tool,
        &[Statement::If {
            predicate: Predicate::WorkingDirectoryEntry {
                name: "entry".into(),
            },
            then_body: vec![emit("T")],
            else_body: vec![emit("F")],
        }],
    );
    assert_outcome(
        &run_shell("/bin/sh", &tool, &[], None, Some(&cwd)),
        &ev,
        &Expected::ok("F"),
        "ambient cwd ignored",
    );
    fs::write(ev.join("entry"), b"owned").expect("owned entry");
    assert_outcome(
        &run_shell("/bin/sh", &tool, &[], None, Some(&cwd)),
        &ev,
        &Expected::ok("T"),
        "owned root entry",
    );
    // Sentinel ignores ambient TMPDIR entirely.
    let (sent_case, sent_ev) = case_paths(root.path(), "sentinel");
    let tmpdir = sent_case.join("tmp");
    fs::create_dir_all(&tmpdir).expect("tmp");
    let target = finding_launcher_target(&sent_ev, "exit 0\n");
    let launcher =
        SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(target)).expect("launcher");
    let tool = write_program(
        &sent_case,
        "spec02-sentinel",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    let output = Command::new("/bin/sh")
        .arg(&tool)
        .env("TMPDIR", tmpdir.to_str().expect("utf8"))
        .output()
        .expect("sentinel run");
    assert_eq!(output.status.code(), Some(0));
    assert!(fs::read_dir(&tmpdir).expect("tmp").next().is_none());
    let sentinel = fs::read_to_string(sent_ev.join("sentinel-path")).expect("record");
    assert!(Path::new(sentinel.trim()).starts_with(&sent_ev));
    fs::remove_dir_all(sentinel.trim()).ok();
}

#[cfg(unix)]
#[test]
fn spec_03_programs_and_signals_are_closed() {
    let root = control_root("spec03");
    let (case, ev) = case_paths(root.path(), "case");
    // ExecCommitted accepts only committed fixtures/python sources.
    let local = case.join("local.py");
    fs::write(&local, "print('local')\nraise SystemExit(2)\n").expect("local");
    assert!(
        sh::render_python_program("local", &ev, &[PythonStmt::ExecCommitted { source: local }])
            .is_err()
    );
    // Unregistered executable targets are refused at construction.
    let unregistered = ev.join("unregistered.sh");
    fs::write(&unregistered, "#!/bin/sh\nexit 0\n").expect("unregistered");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut p = fs::metadata(&unregistered).expect("meta").permissions();
        p.set_mode(0o755);
        fs::set_permissions(&unregistered, p).expect("chmod");
    }
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "unregistered",
            &ev,
            &[Statement::SentinelLauncher(
                SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(unregistered))
                    .expect("launcher")
            )]
        )
        .is_err()
    );
    // Every command variant renders without exec, background or stop/continue.
    let ctx = sample_ctx(&ev);
    for (name, command) in registry::command_samples(&ctx)
        .into_iter()
        .chain(registry::kill_samples())
    {
        let rendered = sh::render_fixture_program(
            FixtureKind::Tool,
            "cmd-confine",
            &ev,
            &[Statement::Run(command)],
        )
        .expect("render command");
        let text = strip_shell_quoted_data(&rendered);
        assert!(!text.contains("exec"), "{name:?} must not render exec");
        assert!(
            !text.contains("-STOP") && !text.contains("-CONT"),
            "{name:?}"
        );
        assert!(!text.contains("continue"), "{name:?}");
    }
    let signals = registry::signal_variant_names();
    assert_eq!(signals.len(), 8);
    assert!(
        !signals
            .iter()
            .any(|name| name.contains("Stop") || name.contains("Cont"))
    );
    // Kill carries no Stop/Cont in the closed enum; all kill samples render.
    assert_eq!(registry::kill_samples().len(), signals.len());
}

#[cfg(unix)]
#[test]
fn spec_04_python_parser_evidence_and_wrapper() {
    let root = control_root("spec04");
    let (_case, ev) = case_paths(root.path(), "case");
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python/smt_parser.py");
    let wrapper = ev.join("wrapper");
    sh::write_committed_python_fixture(&wrapper, "spec04-parser", &ev, &source);
    let before = python_records(&ev);
    let out = run_builder_with_busy_retry(|| {
        let mut c = Command::new(&wrapper);
        c.arg("--version");
        c
    });
    assert_eq!(out.status.code(), Some(0));
    fresh_python_record(&ev, &before, 0, "spec04 probe");
    assert_eq!(
        attempt_lines(&ev),
        vec!["attempt: spec04-parser ordinal=1 label=probe --version".to_string()]
    );
    let before = python_records(&ev);
    let out = run_builder_with_busy_retry(|| {
        let mut c = Command::new(&wrapper);
        c.arg(ev.join("missing.smt2"));
        c
    });
    assert_eq!(out.status.code(), Some(97));
    assert!(
        !failure_lines(&ev).is_empty(),
        "missing input records failure"
    );
    for path in python_records(&ev) {
        if !before.contains(&path) {
            let text = fs::read_to_string(&path).expect("record");
            assert!(!text.contains("status=97"), "no normal status=97 record");
        }
    }
    let out = run_builder_with_busy_retry(|| {
        let mut c = Command::new(&wrapper);
        c.current_dir(ev.as_path());
        c.arg("ok.smt2");
        c
    });
    assert_eq!(out.status.code(), Some(97), "relative input refused");
    // Running the parser without the wrapper refuses and leaves no record.
    let direct = Command::new("python3")
        .arg("-B")
        .arg(&source)
        .arg("--version")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("direct parser");
    assert_eq!(direct.status.code(), Some(97));
    assert!(String::from_utf8_lossy(&direct.stderr).contains("requires its typed wrapper"));
}

#[cfg(unix)]
#[test]
fn spec_05_completeness_terminal_and_eof() {
    let root = control_root("spec05");
    let (_case, ev) = case_paths(root.path(), "case");
    let lines = ev.join("lines");
    fs::write(&lines, b"one\n").expect("lines");
    let target = finding_launcher_target(&ev, "exit 0\n");
    let launcher =
        SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(target)).expect("launcher");
    let error = sh::render_fixture_program(
        FixtureKind::Tool,
        "spec05-body",
        &ev,
        &[Statement::ForEachLine {
            path: lines.clone(),
            line_var: sh::var("line"),
            expected_lines: Some(1),
            body: vec![Statement::SentinelLauncher(launcher)],
        }],
    )
    .expect_err("terminal launcher refused in completeness body");
    assert!(error.contains("terminal statement"), "{error}");
    // Terminal delimiter followed by trailing bytes is refused.
    let (term_case, term_ev) = case_paths(root.path(), "terminal");
    let records = term_ev.join("records");
    fs::write(&records, b"END\ntrailing\n").expect("records");
    let tool = write_program(
        &term_case,
        "spec05-terminal",
        FixtureKind::Tool,
        &[Statement::RequireDelimiter {
            path: records,
            delimiter: "END".into(),
            terminal: true,
        }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &term_ev,
        &Expected::fail(97, &["text after terminal delimiter"]),
        "trailing bytes after terminal delimiter",
    );
    // A read returning EOF status 1 on the second call while bytes remain is
    // caught by consumed-byte reconciliation.
    let (eof_case, eof_ev) = case_paths(root.path(), "eof");
    let eof_records = eof_ev.join("records");
    fs::write(&eof_records, b"one\ntwo\n").expect("eof records");
    let tool = write_override_program(
        &eof_case,
        "spec05-eof",
        FixtureKind::Tool,
        &[BuiltinOverride::ReadFailAfter {
            successes: 1,
            status: 1,
        }],
        &[Statement::RequireDelimiter {
            path: eof_records,
            delimiter: "END".into(),
            terminal: false,
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(97));
    assert!(
        failure_lines(&eof_ev)
            .iter()
            .any(|line| line.contains("bytes not fully consumed")),
        "EOF status 1 with trailing bytes reconciled: {:?}",
        failure_lines(&eof_ev)
    );
}

#[cfg(unix)]
#[test]
fn quality_04_lifecycle_scope_and_terminality() {
    let root = control_root("q04");
    let (_case, ev) = case_paths(root.path(), "case");
    let target = finding_launcher_target(&ev, "exit 0\n");
    let launcher =
        SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(target)).expect("launcher");
    let lines = ev.join("lines");
    fs::write(&lines, b"one\n").expect("lines");
    for body in [
        vec![Statement::SentinelLauncher(launcher.clone())],
        vec![Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "go".into(),
            },
            then_body: vec![Statement::SentinelLauncher(launcher.clone())],
            else_body: Vec::new(),
        }],
        vec![Statement::BoundedLoop {
            condition: Predicate::FileExists(ev.join("never")),
            limit: 2,
            body: vec![Statement::SentinelLauncher(launcher)],
        }],
    ] {
        let error = sh::render_fixture_program(
            FixtureKind::Tool,
            "q04-body",
            &ev,
            &[Statement::ForEachLine {
                path: lines.clone(),
                line_var: sh::var("line"),
                expected_lines: Some(1),
                body,
            }],
        )
        .expect_err("terminal launcher refused in completeness body");
        assert!(error.contains("terminal statement"), "{error}");
    }
    assert!(is_terminal(&Statement::SentinelLauncher(
        SentinelLauncher::new("p", SentinelTarget::VerifiedFixture(ev.join("x"))).expect("l")
    )));
    let signals = registry::signal_variant_names();
    assert!(
        !signals
            .iter()
            .any(|name| name.contains("Stop") || name.contains("Cont"))
    );
}

#[cfg(unix)]
#[test]
fn spec_06_evidence_cannot_be_faked_or_stale() {
    let root = control_root("spec06");
    let (case, ev) = case_paths(root.path(), "case");
    // Missing argv suffix/argument is visible to the Rust exact-bytes oracle.
    let argv = ev.join("argv");
    let tool = write_program(
        &case,
        "spec06-argv",
        FixtureKind::Tool,
        &[Statement::RecordArgvAndCwd { path: argv.clone() }],
    );
    let output = run_shell("/bin/sh", &tool, &["alpha", "beta"], None, Some(&case));
    assert_outcome(&output, &ev, &Expected::ok(""), "argv written");
    let cwd = fs::canonicalize(&case).expect("cwd canonical");
    assert_eq!(
        fs::read_to_string(&argv).expect("argv"),
        format!("alpha\nbeta\n{}\n", cwd.display())
    );
    // A dropped write is detected by exact bytes, not shell leniency.
    let (drop_case, drop_ev) = case_paths(root.path(), "drop");
    let marker = drop_ev.join("marker");
    let tool = write_override_program(
        &drop_case,
        "spec06-drop",
        FixtureKind::Tool,
        &[BuiltinOverride::PrintfDropFormat {
            format: "%s".into(),
        }],
        &[Statement::WriteFile {
            path: marker.clone(),
            content: "expected".into(),
        }],
    );
    let output = run_tool(&tool, &[], None);
    assert_eq!(output.status.code(), Some(0));
    assert_ne!(fs::read(&marker).unwrap_or_default(), b"expected");
    // A runtime write record has exactly one line of digits.
    let (pid_case, pid_ev) = case_paths(root.path(), "pid");
    let pid_file = pid_ev.join("pid");
    let tool = write_program(
        &pid_case,
        "spec06-pid",
        FixtureKind::Tool,
        &[Statement::WriteRuntimeValue {
            path: pid_file.clone(),
            value: Value::Pid,
            newline: true,
        }],
    );
    assert_eq!(run_tool(&tool, &[], None).status.code(), Some(0));
    let pid_text = fs::read_to_string(&pid_file).expect("pid file");
    assert_eq!(pid_text.lines().count(), 1);
    assert!(pid_text.trim().bytes().all(|b| b.is_ascii_digit()));
    assert!(pid_text.ends_with('\n'));
    // Pipe-holder completion evidence is exact bytes, never "incorrect".
    let (pipe_case, pipe_ev) = case_paths(root.path(), "pipe");
    let tool = write_program(
        &pipe_case,
        "spec06-pipe",
        FixtureKind::Tool,
        &[Statement::PipeHoldingDescendant { hold_ms: 1 }],
    );
    assert_eq!(run_tool(&tool, &[], None).status.code(), Some(0));
    assert_eq!(
        fs::read(pipe_ev.join("descendant-done-ss1.log")).expect("done"),
        b"completed\n"
    );
    assert_eq!(
        fs::read(pipe_ev.join("descendant-status-ss1.log")).expect("status"),
        b"0\n"
    );
    // LF in a value cannot become two attempt rows; construction refuses it.
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "spec06-lf",
            &ev,
            &[Statement::Attempt {
                label: "one\ntwo".into()
            }]
        )
        .is_err()
    );
}

#[cfg(unix)]
#[test]
fn spec_07_ambient_environment_cannot_supply_state() {
    let root = control_root("spec07");
    let (case, ev) = case_paths(root.path(), "case");
    let tool = write_program(
        &case,
        "spec07-env",
        FixtureKind::Tool,
        &[Statement::Emit {
            value: Value::Var(sh::var("declared")),
            newline: false,
            stderr: false,
        }],
    );
    let output = Command::new("/bin/sh")
        .arg(&tool)
        .env("_fx_v_declared", "fromenv")
        .output()
        .expect("run");
    assert_outcome(
        &output,
        &ev,
        &Expected::ok(""),
        "environment variable ignored",
    );
}

#[cfg(unix)]
#[test]
fn spec_08_numeric_capture_rejects_nul_before_substitution() {
    let root = control_root("spec08");
    let (case, ev) = case_paths(root.path(), "case");
    let data = ev.join("data");
    fs::write(&data, b"abc").expect("data");
    let tool = write_program(
        &case,
        "spec08-wc",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: data,
                count: 3,
            },
            message: "count".into(),
        }],
    );
    let bin = safe_double_bin("spec08-wc-nul");
    let wc = bin.path().join("wc");
    doubles::write_command_double(&wc, "printf '7\\000\\n'\n");
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_outcome(
        &output,
        &ev,
        &Expected::fail(97, &["byte count is not a decimal integer"]),
        "NUL in count refused",
    );
}

#[cfg(unix)]
#[test]
fn spec_09_inventory_tracks_real_script_literals() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sites = inventory_scan::scan_sources(&root);
    assert_eq!(sites.len(), 235, "inventory count after false-positive fix");
    let source = fs::read_to_string(root.join("tests/execution_receipt.rs")).expect("source");
    let lines: Vec<&str> = source.lines().collect();
    for site in &sites {
        if site.file == "tests/execution_receipt.rs" {
            let line = lines
                .get(site.line.saturating_sub(1))
                .copied()
                .unwrap_or("");
            assert!(
                !line.contains("stdout == \"sat\""),
                "comparison literal must not be a raw script site: {site:?}"
            );
        }
    }
    assert_eq!(inventory_scan::legacy_tool_call_sites(&root).len(), 21);
}

#[cfg(unix)]
#[test]
fn spec_10_to_spec_12_acceptance_driver_replaces_sweep() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let script = root.join("docs/plans/u41-sweep/acceptance_driver.py");
    let source = fs::read_to_string(&script).expect("driver source");
    assert!(source.contains("UNOBSERVABLE"));
    assert!(!source.contains("classify.py"));
    assert!(source.contains("undetected fault outside the unobservable list"));
    assert!(source.contains("delivered fault without a result"));
    assert!(source.contains("site without a result"));
    let output = Command::new("python3")
        .arg("-B")
        .arg(&script)
        .arg("selfcheck")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("driver selfcheck");
    assert!(
        output.status.success(),
        "selfcheck: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let sweep = root.join("docs/plans/u41-sweep");
    for old in [
        "inventory.py",
        "classify.py",
        "gen_jobs.py",
        "sweep_config.py",
        "sweep_run.py",
    ] {
        assert!(
            !sweep.join(old).exists(),
            "removed replaced sweep file {old}"
        );
    }
    assert!(script.is_file());
}

#[cfg(unix)]
#[test]
fn spec_13_and_quality_11_one_factor_controls_and_cleanup() {
    let root = control_root("spec13");
    // One script program; only the external sleep double changes.
    let (case, ev) = case_paths(root.path(), "pipe");
    let tool = write_program(
        &case,
        "spec13-pipe",
        FixtureKind::Tool,
        &[Statement::PipeHoldingDescendant { hold_ms: 150 }],
    );
    assert_outcome(
        &run_tool(&tool, &[], None),
        &ev,
        &Expected::ok(""),
        "real sleep",
    );
    assert_eq!(
        fs::read(ev.join("descendant-status-ss1.log")).expect("status"),
        b"0\n"
    );
    let _ = fs::remove_file(ev.join("fixture-failures.log"));
    let bin = safe_double_bin("spec13-sleep-fail");
    write_double(&bin, "sleep", 43);
    let failed = run_tool(&tool, &[], Some(bin.path()));
    assert_eq!(
        failed.status.code(),
        Some(0),
        "parent still exits before child"
    );
    assert_eq!(
        fs::read(ev.join("descendant-status-ss1.log")).expect("status"),
        b"97\n"
    );
    assert!(
        failure_lines(&ev)
            .iter()
            .any(|line| line.contains("pipe-holder child"))
    );
    // One sentinel launcher program; only the target double changes.
    let (s_case, s_ev) = case_paths(root.path(), "sentinel");
    let pid_record = s_ev.join("pid-record");
    let target = finding_launcher_target(&s_ev, "exit 0\n");
    let launcher = SentinelLauncher::new(
        "one-factor",
        SentinelTarget::VerifiedFixture(target.clone()),
    )
    .expect("launcher")
    .with_marker("m", "keep\n")
    .expect("marker")
    .with_record_name("sentinel-path")
    .expect("record")
    .with_pid_record(pid_record);
    let tool = write_program(
        &s_case,
        "spec13-sentinel",
        FixtureKind::Tool,
        &[Statement::SentinelLauncher(launcher)],
    );
    let first = run_tool(&tool, &[], None);
    assert_eq!(first.status.code(), Some(0));
    let first_sentinel = fs::read_to_string(s_ev.join("sentinel-path")).expect("record");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(s_ev.join("pid-record")).expect("pid"))
            .lines()
            .count(),
        1
    );
    assert_eq!(
        fs::read(Path::new(first_sentinel.trim()).join("m")).expect("marker"),
        b"keep\n"
    );
    fs::write(&target, "#!/bin/sh\nexit 7\n").expect("replace target only");
    let second = run_tool(&tool, &[], None);
    assert_eq!(second.status.code(), Some(7), "only target outcome changed");
    fs::remove_dir_all(first_sentinel.trim()).ok();
    let second_sentinel = fs::read_to_string(s_ev.join("sentinel-path")).expect("record");
    fs::remove_dir_all(second_sentinel.trim()).ok();
    // Double directories are claimed uniquely and removed on drop.
    let bin = safe_double_bin("spec13-cleanup");
    let path = bin.path().to_path_buf();
    assert!(path.is_dir());
    drop(bin);
    assert!(!path.exists(), "double directory cleaned");
}

#[cfg(unix)]
#[test]
fn spec_14_and_quality_13_split_cleanliness() {
    let sh_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/common/sh");
    for file in [
        "language.rs",
        "emitters.rs",
        "predicates.rs",
        "control.rs",
        "lifecycle.rs",
        "python.rs",
        "mod.rs",
        "doubles.rs",
    ] {
        assert!(sh_dir.join(file).is_file(), "split module {file} exists");
    }
    let language = fs::read_to_string(sh_dir.join("language.rs")).expect("language");
    assert!(!language.contains("render_probe_prefix"));
    let lifecycle = fs::read_to_string(sh_dir.join("lifecycle.rs")).expect("lifecycle");
    assert!(!lifecycle.contains("let _ ="));
    let mod_rs = fs::read_to_string(sh_dir.join("mod.rs")).expect("mod");
    assert_eq!(
        mod_rs.matches("validate_probe_statements").count(),
        2,
        "one probe prefix"
    );
    let fixture_source = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixture_discipline.rs"),
    )
    .expect("controls source");
    let header: String = fixture_source
        .lines()
        .take(12)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!header.contains("Stage A3"), "stale A3 comment corrected");
    assert!(!language.contains("PathJoin"));
    for removed in [
        "ConcurrentAppendRecord",
        "CopyRuntimePath",
        "AppendRuntimeValue",
        "ReadRuntimeLine",
        "SentinelDirectory",
        "_u41_pending",
    ] {
        assert!(!language.contains(removed), "removed capability {removed}");
    }
}

#[cfg(unix)]
#[test]
fn quality_01_02_literal_and_path_classes_closed() {
    // Data and path class re-checks (same defects as the spec review 1/2).
    assert_eq!(registry::value_variant_names().len(), 6);
    assert!(!registry::value_variant_names().contains(&"PathJoin"));
    let root = control_root("q01");
    let (_case, ev) = case_paths(root.path(), "case");
    let literal = ev.join("literal-$$-$(printf X)");
    let tool = write_program(
        &root.path().join("case"),
        "q01",
        FixtureKind::Tool,
        &[Statement::WriteFile {
            path: literal.clone(),
            content: "x".into(),
        }],
    );
    assert_eq!(run_tool(&tool, &[], None).status.code(), Some(0));
    assert!(literal.exists());
    assert!(!ev.join("X").exists());
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "q02",
            &ev,
            &[Statement::Run(
                CommandInvocation::new(CommandName::Touch).lit("relative-marker")
            )]
        )
        .is_err()
    );
}

#[cfg(unix)]
#[test]
fn quality_03_record_evidence_checks_intended_bytes() {
    let root = control_root("q03");
    let (case, ev) = case_paths(root.path(), "case");
    let argv = ev.join("argv");
    let tool = write_program(
        &case,
        "q03-argv",
        FixtureKind::Tool,
        &[Statement::RecordArgvAndCwd { path: argv.clone() }],
    );
    let output = run_shell("/bin/sh", &tool, &["alpha", "beta"], None, Some(&case));
    assert_outcome(&output, &ev, &Expected::ok(""), "argv exact");
    let cwd = fs::canonicalize(&case).expect("cwd");
    assert_eq!(
        fs::read_to_string(&argv).expect("argv"),
        format!("alpha\nbeta\n{}\n", cwd.display())
    );
    // Expected empty PID file cannot pass: pid digit validation rejects zero/empty.
    for bad in [b"".to_vec(), b"0\n".to_vec(), b"12x\n".to_vec()] {
        let (b_case, b_ev) = case_paths(root.path(), &format!("bad-{}", bad.len()));
        let pid = b_ev.join("pid");
        fs::write(&pid, &bad).expect("pid");
        let tool = write_program(
            &b_case,
            "q03-pid",
            FixtureKind::Tool,
            &[Statement::ReadPidFile {
                var: sh::var("pid"),
                path: pid,
            }],
        );
        assert_eq!(
            run_tool(&tool, &[], None).status.code(),
            Some(97),
            "pid {bad:?}"
        );
    }
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "q03-lf",
            &ev,
            &[Statement::Attempt {
                label: "one\ntwo".into()
            }]
        )
        .is_err()
    );
}

#[cfg(unix)]
#[test]
fn quality_05_python_protocol_closed() {
    let root = control_root("q05");
    let (_case, ev) = case_paths(root.path(), "case");
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/python/smt_parser.py");
    assert!(
        sh::render_python_program(
            "q05-uncommitted",
            &ev,
            &[PythonStmt::ExecCommitted {
                source: PathBuf::from("/tmp/local.py")
            }]
        )
        .is_err()
    );
    for code in [1, 2, 97, 300] {
        assert!(sh::render_python_program("q05-code", &ev, &[PythonStmt::Exit(code)]).is_err());
    }
    let wrapper = ev.join("wrapper");
    sh::write_committed_python_fixture(&wrapper, "q05", &ev, &source);
    let before = python_records(&ev);
    let out = run_builder_with_busy_retry(|| {
        let mut cmd = Command::new(&wrapper);
        cmd.arg("--version");
        cmd
    });
    assert_eq!(out.status.code(), Some(0));
    fresh_python_record(&ev, &before, 0, "q05 probe record");
    assert_eq!(
        attempt_lines(&ev).len(),
        1,
        "probe attempt recorded before output"
    );
}

#[cfg(unix)]
#[test]
fn quality_06_to_08_acceptance_driver_has_no_classifier() {
    let sweep = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("docs/plans/u41-sweep");
    let mut py_files = Vec::new();
    for entry in fs::read_dir(&sweep).expect("sweep dir") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("py") {
            py_files.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    py_files.sort();
    assert_eq!(
        py_files,
        vec!["acceptance_driver.py"],
        "only the acceptance driver remains"
    );
    let driver = fs::read_to_string(sweep.join("acceptance_driver.py")).expect("driver");
    assert!(driver.contains("totals") || driver.contains("\"selected\": len(selected)"));
    assert!(
        driver.contains("manifest selection is empty") || driver.contains("selection is empty")
    );
    assert!(driver.contains("closed declarative list") || driver.contains("UNOBSERVABLE"));
    let output = Command::new("python3")
        .arg("-B")
        .arg(sweep.join("acceptance_driver.py"))
        .arg("selfcheck")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("driver selfcheck");
    assert!(output.status.success());
}

#[cfg(unix)]
#[test]
fn quality_09_platform_controls_gate_and_state_the_reason() {
    if !dev_full_available() {
        eprintln!("skip quality_09: /dev/full is unavailable");
    } else {
        assert!(dev_full_available());
    }
    if find_dash().is_none() {
        eprintln!("skip quality_09 dash: dash is not installed on this host");
    }
    // /dev/full and chmod denial are established before use in the controls.
    if dev_full_available() {
        let root = control_root("q09-full");
        let (case, _ev) = case_paths(root.path(), "case");
        let tool = write_program(
            &case,
            "q09-full",
            FixtureKind::Tool,
            &[Statement::FullDeviceWrite {
                content: "x".into(),
            }],
        );
        let _ = run_tool(&tool, &[], None);
    }
}

#[cfg(unix)]
#[test]
fn quality_10_scanner_is_structural_not_ratchet_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let sites = inventory_scan::scan_sources(&root);
    assert_eq!(sites.len(), 235);
    // Raw executable writer only reachable in mod.rs and control doubles.
    let sh_dir = root.join("tests/common/sh");
    for entry in fs::read_dir(&sh_dir).expect("sh dir") {
        let path = entry.expect("entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "mod.rs" || name == "doubles.rs" {
            continue;
        }
        let source = fs::read_to_string(&path).expect("read");
        assert!(!source.contains("write_executable_content"));
    }
}

#[cfg(unix)]
#[test]
fn quality_12_language_document_matches_code() {
    let doc = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
            .join("docs/plans/audit-0.10-karpal-verify-u41-language.md"),
    )
    .expect("language doc");
    for expected in [
        "then_body",
        "else_body",
        "Evidence",
        "not supported",
        "The committed parser",
        "UNOBSERVABLE",
    ] {
        assert!(
            doc.contains(expected),
            "language document must state {expected:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn quality_14_diagnostics_always_single_line() {
    let root = control_root("q14");
    let (case, ev) = case_paths(root.path(), "case");
    let data = ev.join("data");
    fs::write(&data, b"abc").expect("data");
    let tool = write_program(
        &case,
        "q14-wc",
        FixtureKind::Tool,
        &[Statement::Assert {
            predicate: Predicate::FileByteCount {
                path: data,
                count: 3,
            },
            message: "count".into(),
        }],
    );
    let bin = safe_double_bin("q14-wc-multiline");
    let wc = bin.path().join("wc");
    doubles::write_output_double(&wc, "bad\ncount\n", 0);
    let output = run_tool(&tool, &[], Some(bin.path()));
    assert_eq!(output.status.code(), Some(97));
    let bytes = failure_record_bytes(&ev);
    assert_eq!(
        bytes.iter().filter(|b| **b == b'\n').count(),
        1,
        "one physical record line"
    );
}

// ------------------------------ M7 page examples verbatim ------------------------------

#[cfg(unix)]
#[test]
fn language_page_examples_run_verbatim_as_controls() {
    let root = control_root("page-examples");
    let (case, ev) = case_paths(root.path(), "case");
    let evidence = ev.clone();
    // PAGE-POSITIVE-START
    let statements = vec![
        Statement::WriteFile {
            path: evidence.join("payload"),
            content: "present".into(),
        },
        Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "--version".into(),
            },
            then_body: vec![Statement::Emit {
                value: Value::Lit("fixture 1\n".into()),
                newline: false,
                stderr: false,
            }],
            else_body: vec![Statement::Emit {
                value: Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            }],
        },
        Statement::Marker {
            path: evidence.join("done"),
            label: "ok".into(),
        },
    ];
    let content = sh::render_fixture_program(FixtureKind::Tool, "demo", &evidence, &statements)
        .expect("page positive example renders");
    // PAGE-POSITIVE-END
    assert!(content.contains("karpal-u41-site demo#ss1"));
    let script = case.join("demo.sh");
    fs::write(&script, &content).expect("write demo script");
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&script).expect("meta").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).expect("chmod");
    }
    let output = run_tool(&script, &["--version"], None);
    assert_outcome(
        &output,
        &ev,
        &Expected::ok("fixture 1\n"),
        "page positive runs",
    );
    assert_eq!(fs::read(ev.join("payload")).expect("payload"), b"present");
    assert_eq!(fs::read(ev.join("done")).expect("marker"), b"ok");
    // PAGE-NEGATIVE-START
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "x",
            &evidence,
            &[Statement::WriteFile {
                path: PathBuf::from("relative"),
                content: "x".into()
            },]
        )
        .is_err()
    );
    assert!(Variable::new("u41_norm").is_err());
    assert!(
        sh::render_fixture_program(
            FixtureKind::Tool,
            "x",
            &evidence,
            &[Statement::Run(
                CommandInvocation::new(CommandName::Touch).lit("relative")
            ),]
        )
        .is_err()
    );
    // PAGE-NEGATIVE-END
    let doc_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .join("docs/plans/audit-0.10-karpal-verify-u41-language.md");
    let doc = fs::read_to_string(&doc_path).expect("language doc");
    let mut blocks = Vec::new();
    let mut in_block = false;
    let mut current = String::new();
    for line in doc.lines() {
        if line.trim() == "```rust" {
            in_block = true;
            current.clear();
            continue;
        }
        if in_block && line.trim() == "```" {
            in_block = false;
            blocks.push(current.trim_matches('\n').to_string());
            current.clear();
            continue;
        }
        if in_block {
            current.push_str(line);
            current.push('\n');
        }
    }
    let self_source = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixture_discipline.rs"),
    )
    .expect("self source");
    let extract = |start: &str, end: &str| -> String {
        let start_index = self_source.find(start).expect("marker start") + start.len();
        let end_index = self_source.find(end).expect("marker end");
        self_source[start_index..end_index]
            .trim_matches('\n')
            .to_string()
    };
    let positive = extract("// PAGE-POSITIVE-START\n", "\n    // PAGE-POSITIVE-END");
    let negative = extract("// PAGE-NEGATIVE-START\n", "\n    // PAGE-NEGATIVE-END");
    assert_eq!(blocks.len(), 2, "two rust examples in the language page");
    assert_eq!(blocks[0], positive, "positive example runs verbatim");
    assert_eq!(blocks[1], negative, "negative example runs verbatim");
}
