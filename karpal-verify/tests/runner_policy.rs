// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

use std::{path::Path, sync::Mutex};

use karpal_verify::{
    CommandKind, DryRunner, ExecutionResult, ExecutionStatus, LeanOutput, LocalProcessRunner,
    Obligation, ObligationReport, Origin, SmtOutput, SmtVerdict, Sort, VerificationReport,
    VerifierRunner, hash::sha256_hex,
};

static SPAWN_LOCK: Mutex<()> = Mutex::new(());

fn test_obligation() -> Obligation {
    Obligation::associativity("law", Origin::new("crate", "item"), Sort::Int, "op")
}

fn obligation_digest(obligation: &Obligation) -> String {
    sha256_hex(obligation.canonical().as_bytes())
}

fn run_script(kind: CommandKind, script: &str) -> ExecutionResult {
    let _guard = SPAWN_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _data = sh::acquire();
    let tool = sh::sh_tool(script);
    // The plan binds a real artifact and passes it as the tool's argument, so
    // the certificate path is exercised end to end (the scripts ignore it).
    let (artifact, artifact_digest) = sh::data_file("(; bound artifact)\n");
    let artifact = artifact
        .to_str()
        .expect("fixture path is UTF-8")
        .to_string();
    let mut plan =
        sh::plan_on(kind, &tool).with_statement_digest(obligation_digest(&test_obligation()));
    plan.input_files = vec![artifact.clone()];
    plan.artifact_digest = Some(artifact_digest);
    plan.args.push(artifact);
    let result = LocalProcessRunner::new().run(&plan);
    sh::cleanup();
    assert!(
        result.exit_code.is_some(),
        "fixture {} failed to spawn: stderr={}",
        tool.display(),
        result.stderr
    );
    result
}

#[test]
fn unsat_on_a_failing_process_is_failure_without_certificate() {
    let result = run_script(CommandKind::Smt, "printf 'unsat\\n'\nexit 1\n");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, Some(1));
    assert!(
        result
            .certificate_for(&test_obligation())
            .expect("statement is bound")
            .is_none()
    );
}

#[test]
fn contradictory_statuses_are_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'sat\\nunsat\\n'\nexit 0\n");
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

#[test]
fn error_response_is_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf '(error \"invalid input\")\\nunsat\\n'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    let verdict = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed")
        .verdict();
    match verdict {
        SmtVerdict::Untrusted(message) => assert!(
            message.contains("solver reported an error"),
            "unexpected message: {message}"
        ),
        other => panic!("expected untrusted verdict, got {other:?}"),
    }
}

#[test]
fn get_model_error_after_unsat_is_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n(error \"model is not available\")\\n'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[test]
fn missing_status_is_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'hello\\n'\nexit 0\n");
    assert_eq!(result.status, ExecutionStatus::Failure);
    let verdict = result
        .smt_output
        .as_ref()
        .unwrap_or_else(|| {
            panic!(
                "SMT output should be parsed: exit={:?} stderr={:?} stdout={:?}",
                result.exit_code, result.stderr, result.stdout
            )
        })
        .verdict();
    match verdict {
        SmtVerdict::Untrusted(message) => assert!(
            message.contains("0 status tokens"),
            "unexpected message: {message}"
        ),
        other => panic!("expected untrusted verdict, got {other:?}"),
    }
}

#[test]
fn single_unsat_on_success_is_trusted() {
    let result = run_script(CommandKind::Smt, "printf 'unsat\\n'\nexit 0\n");
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert!(result.is_trusted_success());
    assert!(
        result
            .certificate_for(&test_obligation())
            .expect("statement is bound")
            .is_some()
    );
}

#[test]
fn sat_and_unknown_are_not_successes_for_an_unsat_policy() {
    let sat = run_script(CommandKind::Smt, "printf 'sat\\n'\nexit 0\n");
    assert_eq!(sat.status, ExecutionStatus::Sat);
    assert!(
        sat.certificate_for(&test_obligation())
            .expect("statement is bound")
            .is_none()
    );

    let unknown = run_script(CommandKind::Smt, "printf 'unknown\\n'\nexit 0\n");
    assert_eq!(unknown.status, ExecutionStatus::Unknown);
    assert!(
        unknown
            .certificate_for(&test_obligation())
            .expect("statement is bound")
            .is_none()
    );
}

#[test]
fn lean_sorry_warning_is_failure_without_certificate() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' \"sample.lean:4:2: warning: declaration uses 'sorry'\"\nexit 0\n",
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
    assert!(
        result
            .certificate_for(&test_obligation())
            .expect("statement is bound")
            .is_none()
    );
}

#[test]
fn lean_error_is_failure() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' 'sample.lean:4:2: error: unknown identifier'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[test]
fn lean_clean_output_is_trusted_success() {
    let result = run_script(CommandKind::Lean, "exit 0\n");
    assert_eq!(result.status, ExecutionStatus::Success);
    assert!(result.is_trusted_success());
}

#[test]
fn dry_run_is_never_trusted() {
    let plan = sh::plan_on(CommandKind::Smt, Path::new("/bin/sh"));
    let result = DryRunner.run(&plan);
    assert!(!result.is_trusted_success());
}

/// A result whose status field claims success but whose process failed is exactly
/// the shape a persisted or hand-built report can carry. Neither the obligation,
/// nor the aggregate, nor the evidence tier that `amari` derives from it may
/// count it; a certificate already refuses the same result.
fn hand_built_result(status: ExecutionStatus, exit_code: Option<i32>) -> ExecutionResult {
    ExecutionResult {
        plan: sh::plan_on(CommandKind::Smt, Path::new("/nonexistent/solver")),
        status,
        stdout: "unsat\n".into(),
        stderr: String::new(),
        exit_code,
        backend_version: None,
        smt_output: Some(SmtOutput {
            status: Some(status),
            statuses: vec![status],
            error_lines: Vec::new(),
            model: None,
            reason_unknown: None,
            non_response_lines: Vec::new(),
        }),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    }
}

fn report_of(result: Option<ExecutionResult>) -> VerificationReport {
    let obligation =
        Obligation::associativity("law", Origin::new("crate", "item"), Sort::Int, "op");
    VerificationReport {
        bundle_name: "bundle".into(),
        root: "root".into(),
        obligations: vec![ObligationReport {
            obligation_id: 0,
            obligation,
            obligation_name: "law".into(),
            summary: String::new(),
            artifact_path: None,
            lean_theorem_ref: None,
            lean_diagnostics: Vec::new(),
            result,
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        }],
        lean_module: None,
    }
}

#[test]
fn a_failed_process_with_a_success_status_never_counts_as_success() {
    for exit in [Some(1), Some(0)] {
        let result = hand_built_result(ExecutionStatus::Unsat, exit);
        let report = report_of(Some(result));
        assert_eq!(
            !report.is_success(),
            exit != Some(0),
            "exit {exit:?}: the aggregate must mirror the certificate rule"
        );
        assert_eq!(
            report.obligations[0].succeeded(),
            exit == Some(0),
            "exit {exit:?}: `succeeded` must require a trusted success"
        );
        assert_eq!(
            report.success_count(),
            usize::from(exit == Some(0)),
            "exit {exit:?}: `success_count` must count trusted successes only"
        );
    }
    assert!(!report_of(None).is_success());
}

/// `sorry` is an admitted proof. The transcript count is the authority: a Lean
/// result whose status says success is still untrusted while any `sorry` was
/// printed, and trusted once none was.
#[test]
fn lean_sorry_count_gates_trust_even_with_a_success_status() {
    let obligation = test_obligation();
    let mut result = hand_built_result(ExecutionStatus::Success, Some(0));
    result.plan = sh::plan_on(CommandKind::Lean, Path::new("/nonexistent/lean"))
        .with_statement_digest(obligation_digest(&obligation))
        .with_artifact_digest("lean-module-digest-under-test");
    result.artifact_digest_at_execution = Some("lean-module-digest-under-test".into());
    result.stdout = "sample.lean:4:2: warning: declaration uses 'sorry'\n".into();
    result.smt_output = None;
    result.lean_output = Some(LeanOutput {
        diagnostics: Vec::new(),
        theorem_hits: vec!["theorem law".into()],
        sorry_count: 1,
        malformed_lines: Vec::new(),
    });
    assert!(!result.is_trusted_success());
    assert!(
        result
            .certificate_for(&obligation)
            .expect("statement is bound")
            .is_none()
    );

    result.stdout.clear();
    result
        .lean_output
        .as_mut()
        .expect("lean output")
        .sorry_count = 0;
    assert!(result.is_trusted_success());
    assert!(
        result
            .certificate_for(&obligation)
            .expect("statement is bound")
            .is_some()
    );

    result.stdout = "sample.lean:4:2: warning: declaration uses 'sorry'\n".into();
    result.lean_output = None;
    assert!(
        !result.is_trusted_success(),
        "a missing stored parse cannot hide a sorry transcript"
    );
}
