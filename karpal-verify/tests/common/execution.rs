// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

//! Shared execution oracle for integration fixtures.
//!
//! Every executed fixture result must have exited cleanly (`Some(0)`), produced
//! the exact expected stdout and stderr, and carried the parsed status implied
//! by its transcript: SMT `Sat`/`Unsat` as requested, Lean's
//! `parse_lean_output` error/admission policy, and Kani's completion status.
//! Expectations default to empty expected stderr; sites with intentional
//! stderr content pass the exact expected text. Report helpers inspect
//! every present row result and the Lean module result. They deliberately do
//! not require the report itself to be trusted: execution can succeed while a
//! report is rejected, unbound, foreign, or otherwise untrusted.

#![allow(dead_code)]

use karpal_verify::{
    CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus, InvocationPlan,
    ModuleReport, Obligation, ObligationReport, Origin, Sort, VerificationReport,
    parse_lean_output, parse_smt_output,
};

pub const SMT_UNSAT: &str = "unsat\n";
pub const SMT_SAT: &str = "sat\n";
pub const KANI_SUCCESS: &str = "VERIFICATION:- SUCCESSFUL\n";
pub const KANI_FAILED: &str = "VERIFICATION:- FAILED\n";
pub const LEAN_CLEAN: &str = "";

/// Expected execution fields with an exact stdout transcript. `trusted` is
/// optional so rejected/unbound/foreign executions can be checked without
/// demanding trust.
#[derive(Clone, Copy, Debug)]
pub struct ExpectedExecution<'a> {
    pub status: ExecutionStatus,
    pub stdout: &'a str,
    pub stderr: &'a str,
    pub trusted: Option<bool>,
}

impl<'a> ExpectedExecution<'a> {
    pub const fn exact(status: ExecutionStatus, stdout: &'a str) -> Self {
        Self {
            status,
            stdout,
            stderr: "",
            trusted: None,
        }
    }

    pub const fn trusted(self, trusted: bool) -> Self {
        Self {
            trusted: Some(trusted),
            ..self
        }
    }
}

/// Expected Lean module transcript. The status is derived from parsing the
/// expected transcript using the production Lean error/admission policy.
#[derive(Clone, Copy, Debug)]
pub struct LeanExpectation<'a> {
    pub stdout: &'a str,
    pub stderr: &'a str,
    pub trusted: Option<bool>,
}

impl<'a> LeanExpectation<'a> {
    pub const fn new(stdout: &'a str, stderr: &'a str) -> Self {
        Self {
            stdout,
            stderr,
            trusted: None,
        }
    }

    pub const fn exact(stdout: &'a str) -> Self {
        Self::new(stdout, "")
    }

    pub const fn clean() -> Self {
        Self::new(LEAN_CLEAN, "")
    }

    pub const fn trusted(self, trusted: bool) -> Self {
        Self {
            trusted: Some(trusted),
            ..self
        }
    }
}

/// Report-level oracle. Presence flags control whether missing row/module
/// results fail; every present result is always checked.
#[derive(Clone, Debug)]
pub struct ReportOracle<'a> {
    pub smt: ExpectedExecution<'a>,
    pub kani: ExpectedExecution<'a>,
    pub lean: LeanExpectation<'a>,
    pub require_smt_rows: bool,
    pub require_kani_rows: bool,
    pub require_lean_module: bool,
}

impl<'a> ReportOracle<'a> {
    /// Standard fixture success: SMT proved `unsat`, Kani completed
    /// successfully, and the Lean module produced clean output. Kani rows and
    /// the Lean module are checked when present; callers opt into requiring
    /// their presence.
    pub fn fixture_success() -> Self {
        Self {
            smt: ExpectedExecution::exact(ExecutionStatus::Unsat, SMT_UNSAT),
            kani: ExpectedExecution::exact(ExecutionStatus::Success, KANI_SUCCESS),
            lean: LeanExpectation::clean(),
            require_smt_rows: true,
            require_kani_rows: false,
            require_lean_module: false,
        }
    }

    pub fn with_smt(mut self, smt: ExpectedExecution<'a>) -> Self {
        self.smt = smt;
        self
    }

    pub fn with_kani(mut self, kani: ExpectedExecution<'a>) -> Self {
        self.kani = kani;
        self
    }

    pub fn with_lean(mut self, lean: LeanExpectation<'a>) -> Self {
        self.lean = lean;
        self
    }

    pub fn require_smt_rows(mut self, require: bool) -> Self {
        self.require_smt_rows = require;
        self
    }

    pub fn require_kani_rows(mut self, require: bool) -> Self {
        self.require_kani_rows = require;
        self
    }

    pub fn require_lean_module(mut self, require: bool) -> Self {
        self.require_lean_module = require;
        self
    }

    pub fn trusted(mut self, trusted: bool) -> Self {
        self.smt = self.smt.trusted(trusted);
        self.kani = self.kani.trusted(trusted);
        self.lean = self.lean.trusted(trusted);
        self
    }
}

/// The production Lean status policy for a transcript.
pub fn lean_expected_status(stdout: &str, stderr: &str) -> ExecutionStatus {
    let parsed = parse_lean_output(stdout, stderr);
    if parsed.error_count() == 0 && parsed.sorry_count == 0 {
        ExecutionStatus::Success
    } else {
        ExecutionStatus::Failure
    }
}

/// Maximum captured-transcript bytes shown verbatim in an assertion message.
const MAX_DIAGNOSTIC_PREVIEW_BYTES: usize = 512;

/// Render a captured buffer for a failure diagnostic, showing ordinary buffers
/// in full and truncating multi-megabyte ones to a bounded preview.
fn bounded_buffer(text: &str) -> String {
    let len = text.len();
    if len <= MAX_DIAGNOSTIC_PREVIEW_BYTES {
        return format!("{text:?} ({len} bytes)");
    }
    let mut end = MAX_DIAGNOSTIC_PREVIEW_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!(
        "{:?}... ({len} bytes total, truncated to {end})",
        &text[..end]
    )
}

fn bounded_debug<T: std::fmt::Debug>(value: &T) -> String {
    bounded_buffer(&format!("{value:?}"))
}

pub fn assert_exact_stdout(result: &ExecutionResult, expected_stdout: &str, context: &str) {
    assert!(
        result.stdout == expected_stdout,
        "{context}: exact stdout (expected={}, actual={})",
        bounded_buffer(expected_stdout),
        bounded_buffer(&result.stdout)
    );
}

pub fn assert_exact_stderr(result: &ExecutionResult, expected_stderr: &str, context: &str) {
    assert!(
        result.stderr == expected_stderr,
        "{context}: exact stderr (expected={}, actual={}, stdout_len={} bytes, stdout={})",
        bounded_buffer(expected_stderr),
        bounded_buffer(&result.stderr),
        result.stdout.len(),
        bounded_buffer(&result.stdout)
    );
}

fn assert_clean_exit_and_stdout_stderr(
    result: &ExecutionResult,
    expected_stdout: &str,
    expected_stderr: &str,
    context: &str,
) {
    assert_eq!(
        result.exit_code,
        Some(0),
        "{context}: fixture exit (stderr={}, stdout={})",
        bounded_buffer(&result.stderr),
        bounded_buffer(&result.stdout)
    );
    assert_exact_stdout(result, expected_stdout, context);
    assert_exact_stderr(result, expected_stderr, context);
}

/// Assert the shared execution contract: clean exit, exact stdout and stderr
/// bytes and intended parsed status. Used for malformed-transcript fixtures
/// whose intended status is Failure rather than the transcript's parse
/// category.
pub fn assert_execution(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    context: &str,
) {
    assert_execution_with_stderr(result, expected_status, expected_stdout, "", context);
}

/// As [`assert_execution`], with an explicit expected stderr transcript.
pub fn assert_execution_with_stderr(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    expected_stderr: &str,
    context: &str,
) {
    assert_clean_exit_and_stdout_stderr(result, expected_stdout, expected_stderr, context);
    assert_eq!(
        result.status,
        expected_status,
        "{context}: parsed status (stderr={})",
        bounded_buffer(&result.stderr)
    );
}

/// Assert the common execution contract for an SMT result.
pub fn assert_smt(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    context: &str,
) {
    assert_smt_with_stderr(result, expected_status, expected_stdout, "", context);
}

/// As [`assert_smt`], with an explicit expected stderr transcript.
pub fn assert_smt_with_stderr(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    expected_stderr: &str,
    context: &str,
) {
    assert_eq!(
        result.plan.kind,
        CommandKind::Smt,
        "{context}: SMT plan kind"
    );
    assert_clean_exit_and_stdout_stderr(result, expected_stdout, expected_stderr, context);
    assert_eq!(
        result.status,
        expected_status,
        "{context}: SMT parsed status (stderr={})",
        bounded_buffer(&result.stderr)
    );
    let expected_parse = parse_smt_output(expected_stdout, expected_stderr);
    assert_eq!(
        expected_parse.status,
        Some(expected_status),
        "{context}: expected SMT transcript must parse to the requested status"
    );
    let actual_parse = parse_smt_output(&result.stdout, &result.stderr);
    assert_eq!(
        actual_parse.status,
        Some(expected_status),
        "{context}: actual SMT transcript parsed status"
    );
    if let Some(cache) = &result.smt_output
        && cache != &actual_parse
    {
        panic!(
            "{context}: stored SMT parse must match the transcript (expected={}, actual={})",
            bounded_debug(&actual_parse),
            bounded_debug(cache)
        );
    }
}

/// Assert the common execution contract for a Kani result.
pub fn assert_kani(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    context: &str,
) {
    assert_kani_with_stderr(result, expected_status, expected_stdout, "", context);
}

/// As [`assert_kani`], with an explicit expected stderr transcript.
pub fn assert_kani_with_stderr(
    result: &ExecutionResult,
    expected_status: ExecutionStatus,
    expected_stdout: &str,
    expected_stderr: &str,
    context: &str,
) {
    assert_eq!(
        result.plan.kind,
        CommandKind::Kani,
        "{context}: Kani plan kind"
    );
    assert_clean_exit_and_stdout_stderr(result, expected_stdout, expected_stderr, context);
    assert_eq!(
        result.status,
        expected_status,
        "{context}: Kani parsed status (stderr={})",
        bounded_buffer(&result.stderr)
    );
}

/// Assert the common execution contract for a Lean result, deriving the
/// intended status via `parse_lean_output` and the error/admission policy.
pub fn assert_lean(
    result: &ExecutionResult,
    expected_stdout: &str,
    expected_stderr: &str,
    context: &str,
) {
    assert_eq!(
        result.plan.kind,
        CommandKind::Lean,
        "{context}: Lean plan kind"
    );
    assert_clean_exit_and_stdout_stderr(result, expected_stdout, expected_stderr, context);
    let expected_parse = parse_lean_output(expected_stdout, expected_stderr);
    let expected_status = if expected_parse.error_count() == 0 && expected_parse.sorry_count == 0 {
        ExecutionStatus::Success
    } else {
        ExecutionStatus::Failure
    };
    assert_eq!(
        result.status,
        expected_status,
        "{context}: Lean parsed status (stderr={})",
        bounded_buffer(&result.stderr)
    );
    if result.lean_output.as_ref() != Some(&expected_parse) {
        panic!(
            "{context}: stored Lean parse must match the transcript (expected={}, actual={})",
            bounded_debug(&expected_parse),
            bounded_debug(&result.lean_output)
        );
    }
}

pub fn assert_lean_stdout(result: &ExecutionResult, expected_stdout: &str, context: &str) {
    assert_lean(result, expected_stdout, "", context);
}

pub fn assert_trusted_success(result: &ExecutionResult, context: &str) {
    assert!(
        result.is_trusted_success(),
        "{context}: fixture result must be a trusted success (status={:?}, exit={:?}, stderr={})",
        result.status,
        result.exit_code,
        bounded_buffer(&result.stderr)
    );
}

pub fn assert_untrusted_success(result: &ExecutionResult, context: &str) {
    assert!(
        !result.is_trusted_success(),
        "{context}: fixture result must remain untrusted (status={:?}, exit={:?}, stderr={})",
        result.status,
        result.exit_code,
        bounded_buffer(&result.stderr)
    );
}

fn check_smt_expectation(result: &ExecutionResult, expected: ExpectedExecution<'_>, context: &str) {
    assert_smt_with_stderr(
        result,
        expected.status,
        expected.stdout,
        expected.stderr,
        context,
    );
    if let Some(trusted) = expected.trusted {
        assert_eq!(result.is_trusted_success(), trusted, "{context}: SMT trust");
    }
}

fn check_kani_expectation(
    result: &ExecutionResult,
    expected: ExpectedExecution<'_>,
    context: &str,
) {
    assert_kani_with_stderr(
        result,
        expected.status,
        expected.stdout,
        expected.stderr,
        context,
    );
    if let Some(trusted) = expected.trusted {
        assert_eq!(
            result.is_trusted_success(),
            trusted,
            "{context}: Kani trust"
        );
    }
}

fn check_lean_expectation(result: &ExecutionResult, expected: LeanExpectation<'_>, context: &str) {
    assert_lean(result, expected.stdout, expected.stderr, context);
    if let Some(trusted) = expected.trusted {
        assert_eq!(
            result.is_trusted_success(),
            trusted,
            "{context}: Lean trust"
        );
    }
}

/// Check every present row result and the Lean module result. Per-row
/// expectations can require exact stdout independently via the callbacks.
pub fn assert_report_execution_with_rows<'a, S, K>(
    report: &VerificationReport,
    context: &str,
    oracle: &ReportOracle<'a>,
    mut smt: S,
    mut kani: K,
) where
    S: FnMut(usize) -> ExpectedExecution<'a>,
    K: FnMut(usize) -> ExpectedExecution<'a>,
{
    for (index, row) in report.obligations.iter().enumerate() {
        match row.result.as_ref() {
            Some(result) => {
                check_smt_expectation(result, smt(index), &format!("{context}: row {index} SMT"))
            }
            None if oracle.require_smt_rows => {
                panic!("{context}: row {index} SMT result missing");
            }
            None => {}
        }
        match row.kani_result.as_ref() {
            Some(result) => {
                check_kani_expectation(result, kani(index), &format!("{context}: row {index} Kani"))
            }
            None if oracle.require_kani_rows => {
                panic!("{context}: row {index} Kani result missing");
            }
            None => {}
        }
    }
    match report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
    {
        Some(result) => {
            check_lean_expectation(result, oracle.lean, &format!("{context}: Lean module"))
        }
        None if oracle.require_lean_module => {
            panic!("{context}: Lean module result missing");
        }
        None => {}
    }
}

pub fn assert_report_execution(
    report: &VerificationReport,
    oracle: &ReportOracle<'_>,
    context: &str,
) {
    assert_report_execution_with_rows(report, context, oracle, |_| oracle.smt, |_| oracle.kani);
}

/// Oracle for every present row/module result using the standard fixture
/// transcripts, without requiring any result to be present. Used after report
/// executions that retain only a subset of backend plans.
pub fn assert_present_report_execution(report: &VerificationReport, context: &str) {
    let oracle = ReportOracle::fixture_success()
        .require_smt_rows(false)
        .require_kani_rows(false)
        .require_lean_module(false);
    assert_report_execution(report, &oracle, context);
}

/// Explicit negative assertion for an intentional process-exit failure. The
/// expected exit code, stdout/stderr bytes and parsed status are all asserted
/// so a generic tool failure (e.g. a failing `cat` wrapper returning 43) cannot
/// masquerade as the intended rejection.
pub fn assert_process_failure(
    result: &ExecutionResult,
    expected_exit_code: i32,
    expected_stdout: &str,
    expected_status: ExecutionStatus,
    context: &str,
) {
    assert_process_failure_with_stderr(
        result,
        expected_exit_code,
        expected_stdout,
        "",
        expected_status,
        context,
    );
}

/// As [`assert_process_failure`], with an explicit expected stderr transcript.
pub fn assert_process_failure_with_stderr(
    result: &ExecutionResult,
    expected_exit_code: i32,
    expected_stdout: &str,
    expected_stderr: &str,
    expected_status: ExecutionStatus,
    context: &str,
) {
    assert_eq!(
        result.exit_code,
        Some(expected_exit_code),
        "{context}: fixture exit (stderr={}, stdout={})",
        bounded_buffer(&result.stderr),
        bounded_buffer(&result.stdout)
    );
    assert_exact_stdout(result, expected_stdout, context);
    assert_exact_stderr(result, expected_stderr, context);
    assert_eq!(
        result.status,
        expected_status,
        "{context}: parsed status (stderr={})",
        bounded_buffer(&result.stderr)
    );
}

/// Explicit expectation for real external provider smoke executions (Lean and
/// Kani binaries). Real tools decide success through their own transcripts,
/// which production code parses: a Lean run may succeed silently, and a Kani
/// run may report its `VERIFICATION:- SUCCESSFUL` record on stderr. This
/// expectation therefore checks only exit `Some(0)` and the status production
/// derives, with no stdout or stderr content requirement. It is the sole
/// non-exact expectation, used only by `tests/provider_execution.rs`.
pub fn assert_external_provider_success(result: &ExecutionResult, context: &str) {
    assert_eq!(
        result.exit_code,
        Some(0),
        "{context}: provider exit (stderr={}, stdout={})",
        bounded_buffer(&result.stderr),
        bounded_buffer(&result.stdout)
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Success,
        "{context}: provider status (stderr={}, stdout={})",
        bounded_buffer(&result.stderr),
        bounded_buffer(&result.stdout)
    );
}

/// Shared report-control expectation for bound fixture reports: SMT and Kani
/// succeed with their exact transcripts and the Lean module transcript must
/// match `expected_lean_stdout`.
pub fn assert_fixture_report_controls(
    report: &VerificationReport,
    expected_lean_stdout: &str,
    context: &str,
) {
    let expected_stdout = format!("{expected_lean_stdout}\n");
    let lean_trusted = lean_expected_status(&expected_stdout, "") == ExecutionStatus::Success;
    let oracle = ReportOracle::fixture_success()
        .require_kani_rows(true)
        .require_lean_module(true)
        .with_smt(ExpectedExecution::exact(ExecutionStatus::Unsat, SMT_UNSAT).trusted(true))
        .with_kani(ExpectedExecution::exact(ExecutionStatus::Success, KANI_SUCCESS).trusted(true))
        .with_lean(LeanExpectation::exact(&expected_stdout).trusted(lean_trusted));
    assert_report_execution(report, &oracle, context);
}

// ---------------------------------------------------------------------------
// Synthetic test-support builders shared by execution_oracle and
// report_consumption so their fake plans and results cannot drift.
// ---------------------------------------------------------------------------

/// Build a synthetic plan with no inputs or binding for oracle controls.
pub fn test_support_plan(kind: CommandKind) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: "oracle-fixture".into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    }
}

/// Build a synthetic SMT execution result carrying the parsed transcript.
pub fn test_support_smt_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: test_support_plan(CommandKind::Smt),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output(stdout, "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

/// Build a synthetic Kani execution result with the given transcript and status.
pub fn test_support_kani_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: test_support_plan(CommandKind::Kani),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

/// Build a synthetic Lean execution result carrying the parsed transcript.
pub fn test_support_lean_result(stdout: &str, status: ExecutionStatus) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: test_support_plan(CommandKind::Lean),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(parse_lean_output(stdout, "")),
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

/// Build a synthetic report row with SMT and optional Kani results.
pub fn test_support_report_row(
    id: usize,
    result: Option<ExecutionResult>,
    kani_result: Option<ExecutionResult>,
) -> ObligationReport {
    let obligation = Obligation::associativity(
        "law",
        Origin::new("karpal-verify-tests", "execution_oracle"),
        Sort::Int,
        "op",
    );
    ObligationReport {
        obligation_id: id,
        obligation,
        obligation_name: format!("law-{id}"),
        summary: String::new(),
        artifact_path: None,
        lean_theorem_ref: None,
        lean_diagnostics: Vec::new(),
        result,
        certificate: None,
        kani_result,
        kani_certificate: None,
        lean_certificate: None,
    }
}

/// Build a synthetic verification report around the given rows and module.
pub fn test_support_report(
    obligations: Vec<ObligationReport>,
    lean_module: Option<ModuleReport>,
) -> VerificationReport {
    VerificationReport {
        bundle_name: "bundle".into(),
        root: "root".into(),
        obligations,
        lean_module,
        additional_failures: Vec::new(),
    }
}

/// Build a synthetic Lean module report with no result.
pub fn test_support_missing_lean_module() -> ModuleReport {
    ModuleReport {
        module_name: "M".into(),
        artifact_path: None,
        theorem_refs: Vec::new(),
        theorems: Vec::new(),
        prelude_imports: Vec::new(),
        prelude_aliases: Vec::new(),
        diagnostics: Vec::new(),
        theorem_failures: Vec::new(),
        result: None,
        certificate: None,
        module_failure: None,
        export_failure: None,
        source_digest: None,
    }
}
