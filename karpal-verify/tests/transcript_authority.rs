// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

#[cfg(unix)]
use karpal_verify::LocalProcessRunner;
use karpal_verify::{
    CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan, LeanDiagnostic, LeanOutput,
    SmtVerdict, VerifierRunner, parse_lean_output, parse_smt_output,
};

#[cfg(unix)]
#[test]
fn stderr_output_makes_an_smt_run_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n'\nprintf 'warning: noisy\\n' >&2\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn two_statuses_on_one_line_are_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'sat unsat\\n'\nexit 0\n");
    assert_eq!(result.status, ExecutionStatus::Failure);
    let verdict = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed")
        .verdict();
    match verdict {
        SmtVerdict::Untrusted(message) => assert!(
            message.contains("2 status tokens"),
            "unexpected message: {message}"
        ),
        other => panic!("expected untrusted verdict, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn spaced_error_paren_is_an_error() {
    let result = run_script(
        CommandKind::Smt,
        "printf '( error \"bad\")\\nunsat\\n'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn unsupported_is_unknown_and_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'unsupported\\n'\nexit 0\n");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
    let mentioned = result.smt_output.as_ref().is_some_and(|output| {
        output
            .error_lines
            .iter()
            .any(|line| line.contains("unsupported"))
    });
    assert!(
        mentioned,
        "unsupported should be mentioned in the transcript"
    );
}

#[test]
fn a_stored_status_that_the_transcript_does_not_reproduce_is_untrusted() {
    let plan = sample_plan(CommandKind::Smt);
    let sat = ExecutionResult {
        plan: plan.clone(),
        status: ExecutionStatus::Unsat,
        stdout: "sat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("sat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
    };
    assert!(!sat.is_trusted_success());

    let unsat = ExecutionResult {
        stdout: "unsat".into(),
        smt_output: Some(parse_smt_output("unsat", "")),
        ..sat
    };
    assert!(unsat.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn locationless_sorry_warning_is_an_admission() {
    let result = run_script(
        CommandKind::Lean,
        "printf \"warning: declaration uses 'sorry'\\n\"\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(
        result
            .lean_output
            .as_ref()
            .expect("Lean output should be parsed")
            .sorry_count,
        1
    );
}

#[cfg(unix)]
#[test]
fn sorry_inside_json_output_is_an_admission() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\":\"warning\",\"message\":\"declaration uses sorry\"}'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn error_inside_json_output_is_an_error() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\":\"error\",\"message\":\"bad\"}'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(
        result
            .lean_output
            .as_ref()
            .expect("Lean output should be parsed")
            .error_count(),
        1
    );
}

#[cfg(unix)]
#[test]
fn kani_needs_a_positive_completion_record() {
    let empty = run_script(CommandKind::Kani, "exit 0\n");
    assert_eq!(empty.status, ExecutionStatus::Failure);
    assert!(!empty.is_trusted_success());
    assert!(empty.stderr.contains("kani: no completion record"));

    let failed = run_script(
        CommandKind::Kani,
        "printf '%s\\n' 'VERIFICATION:- FAILED'\nexit 0\n",
    );
    assert_eq!(failed.status, ExecutionStatus::Failure);
    assert!(!failed.is_trusted_success());

    let successful = run_script(
        CommandKind::Kani,
        "printf '%s\\n' 'VERIFICATION:- SUCCESSFUL'\nexit 0\n",
    );
    assert_eq!(successful.status, ExecutionStatus::Success);
    assert!(successful.is_trusted_success());

    let nonzero = run_script(
        CommandKind::Kani,
        "printf '%s\\n' 'VERIFICATION:- SUCCESSFUL'\nexit 1\n",
    );
    assert_eq!(nonzero.status, ExecutionStatus::Failure);
    assert!(!nonzero.is_trusted_success());
}

#[test]
fn a_stored_lean_success_with_an_error_diagnostic_is_untrusted() {
    let result = ExecutionResult {
        plan: sample_plan(CommandKind::Lean),
        status: ExecutionStatus::Success,
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(LeanOutput {
            diagnostics: vec![LeanDiagnostic {
                file: Some("KarpalVerify.lean".into()),
                line: Some(3),
                column: Some(1),
                severity: "error".into(),
                message: "bad proof".into(),
                theorem_hits: Vec::new(),
            }],
            theorem_hits: Vec::new(),
            sorry_count: 0,
        }),
        artifact_digest_at_execution: None,
    };
    assert!(!result.is_trusted_success());
}

fn sample_plan(kind: CommandKind) -> InvocationPlan {
    InvocationPlan {
        kind,
        executable: "tool".into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        statement_digest: None,
        artifact_digest: None,
        theorem_digests: Vec::new(),
    }
}

#[cfg(unix)]
fn run_script(kind: CommandKind, script: &str) -> ExecutionResult {
    let tool = sh::sh_tool(script);
    let plan = sh::plan_on(kind, &tool);
    LocalProcessRunner::new().run(&plan)
}

#[test]
fn a_status_the_policy_rejects_is_untrusted_even_with_a_clean_transcript() {
    // Each transcript below is what a trusted run of its kind looks like;
    // only the stored status is wrong. The policy check alone refuses them.
    let smt = ExecutionResult {
        plan: sample_plan(CommandKind::Smt),
        status: ExecutionStatus::Unknown,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
    };
    assert!(!smt.is_trusted_success());

    let lean = ExecutionResult {
        plan: sample_plan(CommandKind::Lean),
        status: ExecutionStatus::Failure,
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(parse_lean_output("", "")),
        artifact_digest_at_execution: None,
    };
    assert!(!lean.is_trusted_success());

    let kani = ExecutionResult {
        plan: sample_plan(CommandKind::Kani),
        status: ExecutionStatus::Unknown,
        stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
    };
    assert!(!kani.is_trusted_success());
}
