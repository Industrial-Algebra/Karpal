// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::fs;

use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan, LeanConfig,
    LocalProcessRunner, Obligation, ObligationBundle, Origin, SmtConfig, Sort, VerifierRunner,
    dry_run_bundle_artifacts, dry_run_report, execute_report, parse_smt_output,
};

fn origin() -> Origin {
    Origin::new("karpal-verify", "report_summaries")
}

fn bundle_with(names: &[&str]) -> ObligationBundle {
    let mut bundle = ObligationBundle::new("demo", origin());
    for name in names {
        bundle = bundle.with(Obligation::associativity(
            *name,
            origin(),
            Sort::Int,
            "combine",
        ));
    }
    bundle
}

fn root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "karpal-verify-report-summaries-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_failed_smt_execution_is_a_failed_backend() {
    let bundle = bundle_with(&["law"]);
    let dir = root("smt-fail");
    let mut artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    artifacts.plans.retain(|plan| plan.kind == CommandKind::Smt);

    struct FailingSmt;
    impl VerifierRunner for FailingSmt {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Failure,
                stdout: String::new(),
                stderr: "failed".into(),
                exit_code: Some(1),
                backend_version: None,
                smt_output: Some(parse_smt_output("", "failed")),
                lean_output: None,
                artifact_digest_at_execution: plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned()),
                output_truncated: false,
            }
        }
    }

    let report = execute_report(&bundle, &artifacts, &FailingSmt);
    assert_eq!(report.failure_count(), 1);
    assert_eq!(report.failed_backends(), vec!["smt:law"]);
    let details = report.failed_backend_details();
    assert_eq!(details.len(), 1);
    assert_eq!(details[0].backend, "smt");
    assert_eq!(details[0].obligation_id, Some(0));
    assert_eq!(details[0].name, "law");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dry_run_runs_nothing_and_fails_nothing() {
    let bundle = bundle_with(&["law"]);
    let dir = root("dry");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    let report = dry_run_report(&bundle, &artifacts);

    assert_eq!(report.unrun_count(), 1);
    assert_eq!(report.executed_count(), 0);
    assert_eq!(report.failure_count(), 0);
    assert!(report.failed_backends().is_empty());
    assert!(!report.is_success());
    assert!(
        report.to_json().contains("\"unrun_count\":1"),
        "unexpected json: {}",
        report.to_json()
    );
    assert!(
        report.to_markdown().contains("unrun=1"),
        "unexpected markdown: {}",
        report.to_markdown()
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn failures_are_listed_in_report_order() {
    let bundle = bundle_with(&["law0", "law1", "law2"]);
    let dir = root("order");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");

    struct OrderedFailure;
    impl VerifierRunner for OrderedFailure {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            match plan.kind {
                CommandKind::Smt => {
                    let fails = matches!(plan.obligation_id, Some(0) | Some(2));
                    if fails {
                        ExecutionResult {
                            plan: plan.clone(),
                            status: ExecutionStatus::Failure,
                            stdout: String::new(),
                            stderr: "failed".into(),
                            exit_code: Some(1),
                            backend_version: None,
                            smt_output: Some(parse_smt_output("", "failed")),
                            lean_output: None,
                            artifact_digest_at_execution: plan
                                .binding
                                .as_ref()
                                .and_then(|binding| binding.input_digests().first().cloned()),
                            output_truncated: false,
                        }
                    } else {
                        ExecutionResult {
                            plan: plan.clone(),
                            status: ExecutionStatus::Unsat,
                            stdout: "unsat".into(),
                            stderr: String::new(),
                            exit_code: Some(0),
                            backend_version: None,
                            smt_output: Some(parse_smt_output("unsat", "")),
                            lean_output: None,
                            artifact_digest_at_execution: plan
                                .binding
                                .as_ref()
                                .and_then(|binding| binding.input_digests().first().cloned()),
                            output_truncated: false,
                        }
                    }
                }
                CommandKind::Kani => {
                    let fails = plan.obligation_id == Some(1);
                    if fails {
                        ExecutionResult {
                            plan: plan.clone(),
                            status: ExecutionStatus::Failure,
                            stdout: String::new(),
                            stderr: "failed".into(),
                            exit_code: Some(1),
                            backend_version: None,
                            smt_output: None,
                            lean_output: None,
                            artifact_digest_at_execution: plan
                                .binding
                                .as_ref()
                                .and_then(|binding| binding.input_digests().first().cloned()),
                            output_truncated: false,
                        }
                    } else {
                        ExecutionResult {
                            plan: plan.clone(),
                            status: ExecutionStatus::Success,
                            stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
                            stderr: String::new(),
                            exit_code: Some(0),
                            backend_version: None,
                            smt_output: None,
                            lean_output: None,
                            artifact_digest_at_execution: plan
                                .binding
                                .as_ref()
                                .and_then(|binding| binding.input_digests().first().cloned()),
                            output_truncated: false,
                        }
                    }
                }
                CommandKind::Lean => ExecutionResult {
                    plan: plan.clone(),
                    status: ExecutionStatus::Failure,
                    stdout: String::new(),
                    stderr: "error: failed".into(),
                    exit_code: Some(1),
                    backend_version: None,
                    smt_output: None,
                    lean_output: None,
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                },
            }
        }
    }

    let report = execute_report(&bundle, &artifacts, &OrderedFailure);
    assert_eq!(
        report.failed_backends(),
        vec!["smt:law0", "kani:law1", "smt:law2", "lean:Demo"]
    );
    let details = report.failed_backend_details();
    assert_eq!(
        details
            .iter()
            .map(|failure| failure.backend)
            .collect::<Vec<_>>(),
        vec!["smt", "kani", "smt", "lean"]
    );
    assert_eq!(
        details
            .iter()
            .map(|failure| failure.obligation_id)
            .collect::<Vec<_>>(),
        vec![Some(0), Some(1), Some(2), None]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_truncated_smt_stdout_is_not_trusted() {
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: "tool".into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    };
    let stdout = "unsat\n(model\n  (define-fun x () Int 1)";
    let result = ExecutionResult {
        plan,
        status: ExecutionStatus::Unsat,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output(stdout, "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: true,
    };
    assert!(!result.is_trusted_success());
}

#[allow(dead_code)]
fn _runner_marker(_: &LocalProcessRunner) {}
