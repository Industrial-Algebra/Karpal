// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

use common::execution::{
    KANI_SUCCESS, ReportOracle, SMT_UNSAT, assert_execution_with_stderr, assert_kani, assert_lean,
    assert_process_failure, assert_report_execution, assert_smt, test_support_kani_result,
    test_support_lean_result, test_support_missing_lean_module, test_support_report,
    test_support_report_row, test_support_smt_result,
};
use karpal_verify::{ExecutionStatus, parse_lean_output, parse_smt_output};

#[test]
#[should_panic(expected = "parsed status")]
fn assert_execution_with_stderr_rejects_wrong_status() {
    let result = test_support_smt_result("sat\n", ExecutionStatus::Unsat);
    assert_execution_with_stderr(
        &result,
        ExecutionStatus::Sat,
        "sat\n",
        "",
        "oracle execution status",
    );
}

#[test]
#[should_panic(expected = "Kani parsed status")]
fn assert_kani_rejects_wrong_status() {
    let result = test_support_kani_result(KANI_SUCCESS, ExecutionStatus::Failure);
    assert_kani(
        &result,
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "oracle kani status",
    );
}

#[test]
#[should_panic(expected = "Lean parsed status")]
fn assert_lean_rejects_wrong_status() {
    let result = test_support_lean_result("", ExecutionStatus::Failure);
    assert_lean(&result, "", "", "oracle lean status");
}

#[test]
#[should_panic(expected = "row 1 SMT: exact stdout")]
fn assert_report_execution_checks_every_row() {
    let first = test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat);
    let second = test_support_smt_result("unsat \n", ExecutionStatus::Unsat);
    let report = test_support_report(
        vec![
            test_support_report_row(0, Some(first), None),
            test_support_report_row(1, Some(second), None),
        ],
        None,
    );
    assert_report_execution(&report, &ReportOracle::fixture_success(), "oracle two rows");
}

#[test]
#[should_panic(expected = "row 0 SMT result missing")]
fn require_smt_rows_rejects_missing_result() {
    let report = test_support_report(vec![test_support_report_row(0, None, None)], None);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success(),
        "oracle missing SMT result",
    );
}

#[test]
#[should_panic(expected = "row 0 Kani result missing")]
fn require_kani_rows_rejects_missing_result() {
    let report = test_support_report(
        vec![test_support_report_row(
            0,
            Some(test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat)),
            None,
        )],
        None,
    );
    let oracle = ReportOracle::fixture_success().require_kani_rows(true);
    assert_report_execution(&report, &oracle, "oracle missing Kani result");
}

#[test]
#[should_panic(expected = "Lean module result missing")]
fn require_lean_module_rejects_missing_result() {
    let report = test_support_report(
        vec![test_support_report_row(
            0,
            Some(test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat)),
            None,
        )],
        Some(test_support_missing_lean_module()),
    );
    let oracle = ReportOracle::fixture_success().require_lean_module(true);
    assert_report_execution(&report, &oracle, "oracle missing Lean module");
}

#[test]
#[should_panic(expected = "SMT trust")]
fn oracle_trusted_true_rejects_untrusted_success() {
    let mut untrusted = test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat);
    untrusted.output_truncated = true;
    let report = test_support_report(
        vec![test_support_report_row(0, Some(untrusted), None)],
        None,
    );
    let oracle = ReportOracle::fixture_success().trusted(true);
    assert_report_execution(&report, &oracle, "oracle trusted true");
}

#[test]
#[should_panic(expected = "SMT trust")]
fn oracle_trusted_false_rejects_trusted_success() {
    let result = test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat);
    let report = test_support_report(vec![test_support_report_row(0, Some(result), None)], None);
    let oracle = ReportOracle::fixture_success().trusted(false);
    assert_report_execution(&report, &oracle, "oracle trusted false");
}

#[test]
#[should_panic(expected = "stored SMT parse must match the transcript")]
fn assert_smt_rejects_disagreeing_stored_parse() {
    let mut result = test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat);
    result.smt_output = Some(parse_smt_output("sat\n", ""));
    assert_smt(
        &result,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "oracle stored SMT parse",
    );
}

#[test]
#[should_panic(expected = "stored Lean parse must match the transcript")]
fn assert_lean_rejects_disagreeing_stored_parse() {
    let mut result = test_support_lean_result("", ExecutionStatus::Success);
    result.lean_output = Some(parse_lean_output("[f]:1:1: error: nope", ""));
    assert_lean(&result, "", "", "oracle stored Lean parse");
}

#[test]
#[should_panic(expected = "fixture exit")]
fn assert_process_failure_rejects_wrong_exit_code() {
    let mut result = test_support_smt_result("", ExecutionStatus::Failure);
    result.exit_code = Some(1);
    assert_process_failure(
        &result,
        43,
        "",
        ExecutionStatus::Failure,
        "oracle process exit",
    );
}
