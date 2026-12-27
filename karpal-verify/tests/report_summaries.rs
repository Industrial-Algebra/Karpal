// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

#[cfg(unix)]
use std::fs;

use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, ExecutionResult, ExecutionResultFields,
    ExecutionStatus, InvocationPlan, LeanConfig, LocalProcessRunner, Obligation, ObligationBundle,
    Origin, Parameter, SmtConfig, Sort, SymbolDeclaration, Term, VerificationTier, VerifierRunner,
    dry_run_bundle_artifacts, dry_run_report, execute_report, parse_smt_output,
};

fn origin() -> Origin {
    Origin::new("karpal-verify", "report_summaries")
}

fn defined_associativity(name: &str, origin: Origin) -> Obligation {
    let combine = |left: Term, right: Term| Term::app("combine", [left, right]);
    Obligation::for_property::<karpal_proof::IsAssociative>(
        name,
        origin,
        VerificationTier::External,
        Term::eq(
            combine(combine(Term::var("x"), Term::var("y")), Term::var("z")),
            combine(Term::var("x"), combine(Term::var("y"), Term::var("z"))),
        ),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "combine",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
        Term::add(Term::var("a"), Term::var("b")),
    ))
    .with_variable("x", Sort::Int)
    .with_variable("y", Sort::Int)
    .with_variable("z", Sort::Int)
}

fn bundle_with(names: &[&str]) -> ObligationBundle {
    let origin = origin();
    let mut bundle = ObligationBundle::new("demo", origin.clone());
    for name in names {
        bundle = bundle.with(defined_associativity(name, origin.clone()));
    }
    bundle
}

fn root(name: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("report_summaries", |id| {
        let base = format!("karpal-verify-report-summaries-{name}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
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
            ExecutionResult::from_fields(ExecutionResultFields {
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
            })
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
}

#[test]
fn opaque_rows_keep_dry_run_serialization_without_kani() {
    let bundle = ObligationBundle::new("opaque_demo", origin()).with(Obligation::associativity(
        "law",
        origin(),
        Sort::Int,
        "combine",
    ));
    let dir = root("opaque-dry");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque dry run artifacts should build");
    assert!(artifacts.plan(CommandKind::Smt, 0).is_some());
    assert!(artifacts.plan(CommandKind::Kani, 0).is_none());
    assert!(artifacts.record(ArtifactKind::Kani, 0).is_none());
    assert!(
        artifacts
            .plans
            .iter()
            .any(|plan| plan.kind == CommandKind::Lean)
    );
    let report = dry_run_report(&bundle, &artifacts);
    assert_eq!(report.unrun_count(), 1);
    let row_json = report.obligations[0].to_json();
    assert!(
        row_json.contains("\"kani\":{\"status\":\"unrun\",\"outcome\":\"unrun\""),
        "unexpected opaque row json: {row_json}"
    );
    assert!(
        row_json.contains("\"smt\":{\"status\":\"dryrun\",\"outcome\":\"dryrun\""),
        "SMT dry-run serialization remains: {row_json}"
    );
}

#[cfg(unix)]
#[test]
fn failures_are_listed_in_report_order() {
    let bundle = bundle_with(&["law0", "law1", "law2"]);
    let dir = root("order");
    let smt_body = "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\ngrep -q 'obligation: law1' \"$1\"\nstatus=$?\nif [ \"$status\" -eq 0 ]; then printf 'unsat\\n' || fx printf; exit 0; elif [ \"$status\" -eq 1 ]; then printf 'sat\\n' || fx printf; exit 1; else fx \"grep status $status\"; fi\n";
    let lean_body = "printf 'KarpalVerify.lean:1:1: error: failed\\n'\nexit 0\n";
    let kani_body = "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\ngrep -q 'law1' \"$3\"\nstatus=$?\nif [ \"$status\" -eq 0 ]; then printf 'VERIFICATION:- FAILED\\n' || fx printf; exit 0; elif [ \"$status\" -eq 1 ]; then printf 'VERIFICATION:- SUCCESSFUL\\n' || fx printf; exit 0; else fx \"grep status $status\"; fi\n";
    let artifacts = write_fixture_batch_at(&bundle, &dir, smt_body, lean_body, kani_body);

    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    for (index, row) in report.obligations.iter().enumerate() {
        let smt = row.result.as_ref().expect("SMT result");
        if index == 1 {
            common::execution::assert_smt(
                smt,
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
                "order SMT row 1 control",
            );
        } else {
            common::execution::assert_process_failure(
                smt,
                1,
                common::execution::SMT_SAT,
                ExecutionStatus::Failure,
                "order SMT sat control",
            );
        }
        let kani = row.kani_result.as_ref().expect("Kani result");
        if index == 1 {
            common::execution::assert_kani(
                kani,
                ExecutionStatus::Failure,
                common::execution::KANI_FAILED,
                "order Kani row 1 control",
            );
            common::execution::assert_untrusted_success(kani, "order Kani row 1 control");
        } else {
            common::execution::assert_kani(
                kani,
                ExecutionStatus::Success,
                common::execution::KANI_SUCCESS,
                "order Kani control",
            );
            common::execution::assert_trusted_success(kani, "order Kani control");
        }
    }
    let lean = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("Lean result");
    common::execution::assert_lean(
        lean,
        "KarpalVerify.lean:1:1: error: failed\n",
        "",
        "order Lean control",
    );
    common::execution::assert_untrusted_success(lean, "order Lean control");
    assert_eq!(
        report.failed_backends(),
        vec![
            "smt:law0",
            "lean:law0",
            "kani:law1",
            "lean:law1",
            "smt:law2",
            "lean:law2"
        ]
    );
    let details = report.failed_backend_details();
    assert_eq!(
        details
            .iter()
            .map(|failure| failure.backend)
            .collect::<Vec<_>>(),
        vec!["smt", "lean", "kani", "lean", "smt", "lean"]
    );
    assert_eq!(
        details
            .iter()
            .map(|failure| failure.obligation_id)
            .collect::<Vec<_>>(),
        vec![Some(0), Some(0), Some(1), Some(1), Some(2), Some(2)]
    );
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
    let result = ExecutionResult::from_fields(ExecutionResultFields {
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
    });
    assert!(!result.is_trusted_success());
}

#[allow(dead_code)]
fn _runner_marker(_: &LocalProcessRunner) {}

fn two_row_bundle() -> ObligationBundle {
    bundle_with(&["alpha", "beta"])
}

fn trusted_result(plan: &InvocationPlan) -> ExecutionResult {
    let digest = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned());
    match plan.kind {
        CommandKind::Smt => ExecutionResult::from_fields(ExecutionResultFields {
            plan: plan.clone(),
            status: ExecutionStatus::Unsat,
            stdout: "unsat".into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: None,
            smt_output: Some(parse_smt_output("unsat", "")),
            lean_output: None,
            artifact_digest_at_execution: digest,
            output_truncated: false,
        }),
        CommandKind::Kani => ExecutionResult::from_fields(ExecutionResultFields {
            plan: plan.clone(),
            status: ExecutionStatus::Success,
            stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: digest,
            output_truncated: false,
        }),
        CommandKind::Lean => ExecutionResult::from_fields(ExecutionResultFields {
            plan: plan.clone(),
            status: ExecutionStatus::Success,
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: None,
            smt_output: None,
            lean_output: Some(karpal_verify::LeanOutput {
                diagnostics: Vec::new(),
                theorem_hits: Vec::new(),
                standalone_theorem_hits: Vec::new(),
                sorry_count: 0,
                malformed_lines: Vec::new(),
            }),
            artifact_digest_at_execution: digest,
            output_truncated: false,
        }),
    }
}

#[cfg(unix)]
fn write_tool(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).expect("fixture dir should be created");
    let path = dir.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("fixture tool should be written");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("fixture chmod");
    path
}

#[cfg(unix)]
fn write_fixture_batch_at(
    bundle: &ObligationBundle,
    dir: &std::path::Path,
    smt_body: &str,
    lean_body: &str,
    kani_body: &str,
) -> karpal_verify::ArtifactBatch {
    let smt_tool = write_tool(dir, "smt-tool.sh", smt_body);
    let lean_tool = write_tool(dir, "lean-tool.sh", lean_body);
    let kani_tool = write_tool(dir, "kani-tool.sh", kani_body);
    let mut batch = karpal_verify::write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(dir.join("artifacts")),
        "Demo",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("artifacts should be written");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    batch
}

#[cfg(unix)]
const SMT_OK: &str = "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n";
#[cfg(unix)]
const LEAN_OK: &str = "cat \"$1\" >/dev/null || exit $?\nexit 0\n";
#[cfg(unix)]
const KANI_OK: &str =
    "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n";

#[cfg(unix)]
fn assert_running_fixture_success(report: &karpal_verify::VerificationReport, context: &str) {
    assert!(
        report.is_success(),
        "{context}: baseline fixture must succeed: {:?}",
        report.failed_backend_details()
    );
    let oracle = common::execution::ReportOracle::fixture_success()
        .require_kani_rows(false)
        .require_lean_module(true)
        .with_smt(
            common::execution::ExpectedExecution::exact(
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
            )
            .trusted(true),
        )
        .with_kani(
            common::execution::ExpectedExecution::exact(
                ExecutionStatus::Success,
                common::execution::KANI_SUCCESS,
            )
            .trusted(true),
        )
        .with_lean(common::execution::LeanExpectation::clean().trusted(true));
    common::execution::assert_report_execution(report, &oracle, context);
}

#[cfg(unix)]
fn write_batch(
    bundle: &ObligationBundle,
    label: &str,
) -> (
    common::fixture::OwnedFixtureDir,
    karpal_verify::ArtifactBatch,
) {
    let dir = root(label);
    let batch = write_fixture_batch_at(bundle, &dir, SMT_OK, LEAN_OK, KANI_OK);
    (dir, batch)
}

#[cfg(unix)]
fn exact_failure(
    report: &karpal_verify::VerificationReport,
    backend: &'static str,
) -> karpal_verify::BackendFailure {
    report
        .failed_backend_details()
        .into_iter()
        .find(|failure| failure.backend == backend)
        .unwrap_or_else(|| {
            panic!(
                "missing {backend} failure: {:?}",
                report.failed_backend_details()
            )
        })
}

#[cfg(unix)]
#[test]
fn a_result_in_the_wrong_backend_slot_fails_that_row() {
    let bundle = two_row_bundle();
    let (_dir, batch) = write_batch(&bundle, "wrong-slot");
    let mut report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    assert_running_fixture_success(&report, "wrong-slot baseline");
    let row1_smt = report.obligations[1]
        .result
        .clone()
        .expect("row 1 SMT result should exist");
    report.obligations[0].result = Some(row1_smt.clone());
    report.obligations[0].kani_result = Some(row1_smt.clone());
    report.lean_module.as_mut().expect("module").result = Some(row1_smt);

    assert!(!report.obligations[0].succeeded());
    let details = report.failed_backend_details();
    assert!(
        details.contains(&karpal_verify::BackendFailure {
            backend: "kani",
            obligation_id: Some(0),
            name: "alpha".into(),
            reason: "kind".into(),
        }),
        "unexpected failures: {details:?}"
    );
    assert!(
        details.contains(&karpal_verify::BackendFailure {
            backend: "lean",
            obligation_id: Some(0),
            name: "alpha".into(),
            reason: "kind".into(),
        }),
        "unexpected failures: {details:?}"
    );
    let row_json = report.obligations[0].to_json();
    assert!(
        row_json.contains("\"trusted\":false"),
        "unexpected row json: {row_json}"
    );
    assert_eq!(
        row_json.matches("\"trusted\":false").count(),
        3,
        "all row backends must be untrusted: {row_json}"
    );
    let report_json = report.to_json();
    assert!(
        report_json
            .contains("\"lean\":{\"status\":\"unsat\",\"outcome\":\"failed\",\"trusted\":false"),
        "module must be untrusted: {report_json}"
    );
    assert!(!report.is_success());
}

#[cfg(unix)]
#[test]
fn an_unbound_result_fails_its_row_in_public_consumption() {
    let bundle = bundle_with(&["law"]);
    let dir = root("unbound-row");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    let mut report = dry_run_report(&bundle, &artifacts);
    let tool = write_tool(&dir, "unbound-tool.sh", "printf 'unsat\\n'\nexit 0\n");
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("utf8").into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: Some(0),
        binding: None,
    };
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "unbound row SMT control",
    );
    common::execution::assert_trusted_success(&result, "unbound row SMT control");
    assert!(result.is_observed());
    assert_eq!(
        result.certificate_for(0, &bundle.obligations()[0]),
        Err(karpal_verify::TrustError::Unbound)
    );
    report.obligations[0].result = Some(result);

    assert!(!report.obligations[0].succeeded());
    let details = report.failed_backend_details();
    assert!(
        details.contains(&karpal_verify::BackendFailure {
            backend: "smt",
            obligation_id: Some(0),
            name: "law".into(),
            reason: "unbound".into(),
        }),
        "unexpected failures: {details:?}"
    );
    #[cfg(feature = "amari")]
    {
        let three_tier = karpal_verify::three_tier_report(&bundle, &[], Some(&report));
        assert_eq!(three_tier.obligations[0].external_success, Some(false));
        assert_eq!(three_tier.verified_count(), 0);
        assert_eq!(
            three_tier.obligations[0].evidence_tier,
            karpal_verify::VerificationTier::External
        );
    }
}

#[test]
fn a_misplaced_plan_fails_the_row_where_it_is_found_and_leaves_its_own_row_unrun() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let bundle = two_row_bundle();
    let dir = root("misplaced-plan");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    let mut misplaced = artifacts
        .plan(CommandKind::Smt, 0)
        .expect("row 0 SMT plan should exist")
        .clone();
    misplaced.obligation_id = Some(1);
    let mut batch = artifacts;
    batch.plans = vec![misplaced];

    struct ObservingRunner {
        calls: AtomicUsize,
    }
    impl VerifierRunner for ObservingRunner {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            self.calls.fetch_add(1, Ordering::SeqCst);
            trusted_result(plan)
        }
    }
    let runner = ObservingRunner {
        calls: AtomicUsize::new(0),
    };
    let report = execute_report(&bundle, &batch, &runner);
    assert_eq!(
        runner.calls.load(Ordering::SeqCst),
        0,
        "a misplaced plan must never execute"
    );
    assert_eq!(report.success_count(), 0);
    assert_eq!(report.failure_count(), 1);
    assert_eq!(report.unrun_count(), 1);
    assert_eq!(report.executed_count(), 1);
    assert!(report.obligations[0].result.is_none());
    assert_eq!(
        report.obligations[0].smt_check(),
        karpal_verify::report::SlotCheck::Absent
    );
    let details = report.failed_backend_details();
    assert!(
        details.contains(&karpal_verify::BackendFailure {
            backend: "smt",
            obligation_id: Some(1),
            name: "beta".into(),
            reason: "position".into(),
        }),
        "unexpected failures: {details:?}"
    );
    assert!(!report.is_success());
}

#[test]
fn a_missing_plan_is_unrun_not_failed() {
    let bundle = two_row_bundle();
    let dir = root("missing-plan");
    let mut artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    artifacts.plans.retain(|plan| plan.obligation_id != Some(1));
    let report = execute_report(&bundle, &artifacts, &karpal_verify::DryRunner);
    assert_eq!(report.success_count(), 0);
    assert_eq!(report.failure_count(), 0);
    assert_eq!(report.unrun_count(), 2);
    assert_eq!(report.executed_count(), 0);
    assert!(report.failed_backend_details().is_empty());
    assert!(!report.is_success());
}

#[cfg(unix)]
#[test]
fn an_unbound_module_yields_no_certificate_with_or_without_rows() {
    let empty = ObligationBundle::new("empty", origin());
    for (label, bundle, two_rows) in [
        ("empty-unbound", empty, false),
        ("rows-unbound", two_row_bundle(), true),
    ] {
        let dir = root(label);
        let mut artifacts = dry_run_bundle_artifacts(
            &bundle,
            &ArtifactLayout::new(&dir),
            "Demo",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .expect("dry run artifacts should build");
        if two_rows {
            for plan in &mut artifacts.plans {
                if plan.kind == CommandKind::Lean {
                    plan.binding = None;
                }
            }
        } else {
            for plan in &mut artifacts.plans {
                plan.binding = None;
            }
        }
        let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
        assert_eq!(
            report.module_check(),
            karpal_verify::report::SlotCheck::Unbound,
            "{label}"
        );
        assert!(
            report
                .lean_module
                .as_ref()
                .expect("module report")
                .certificate
                .is_none(),
            "{label}"
        );
        assert!(!report.is_success(), "{label}");
    }
}

#[cfg(unix)]
#[test]
fn the_module_binding_must_list_the_bundle_in_order() {
    let origin = || Origin::new("karpal-verify", "module-order");
    let alpha = Obligation::associativity("alpha", origin(), Sort::Int, "combine");
    let beta = Obligation::associativity("beta", origin(), Sort::Int, "combine");
    let orig = ObligationBundle::new("pair", origin())
        .with(alpha.clone())
        .with(beta.clone());
    let reversed = ObligationBundle::new("pair", origin())
        .with(beta)
        .with(alpha);
    let dir = root("module-order");
    let orig_batch = write_fixture_batch_at(&orig, &dir, SMT_OK, LEAN_OK, KANI_OK);
    let baseline = execute_report(&orig, &orig_batch, &LocalProcessRunner::new());
    assert_running_fixture_success(&baseline, "module-order baseline");
    let reversed_dir = root("module-order-reversed");
    let reversed_batch = write_fixture_batch_at(&reversed, &reversed_dir, SMT_OK, LEAN_OK, KANI_OK);
    let mut mixed = orig_batch;
    mixed.plans.retain(|plan| plan.kind == CommandKind::Lean);
    mixed.plans.extend(
        reversed_batch
            .plans
            .into_iter()
            .filter(|plan| plan.kind != CommandKind::Lean),
    );
    let report = execute_report(&reversed, &mixed, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(false)
            .require_lean_module(false)
            .trusted(true),
        "reversed report control",
    );
    assert_eq!(
        report.module_check(),
        karpal_verify::report::SlotCheck::WrongSlot("statement".into())
    );
    for row in &report.obligations {
        assert!(row.lean_certificate.is_none());
    }
    assert!(
        report
            .lean_module
            .as_ref()
            .expect("module report")
            .certificate
            .is_none()
    );
    assert!(!report.is_success());
}

#[test]
fn an_empty_report_is_not_a_success() {
    let bundle = ObligationBundle::new("empty", origin());
    let dir = root("empty-report");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");
    let report = dry_run_report(&bundle, &artifacts);
    assert!(!report.is_success());
    assert_eq!(report.executed_count(), 0);
    assert_eq!(report.unrun_count(), 0);
    assert_eq!(report.failure_count(), 0);
}

#[cfg(unix)]
#[test]
fn every_failure_carries_its_reason() {
    let name = "alpha";
    let expected = |reason: &str| karpal_verify::BackendFailure {
        backend: "smt",
        obligation_id: Some(0),
        name: name.into(),
        reason: reason.into(),
    };

    // kind and position: actual observed results placed in the wrong slot.
    let bundle = two_row_bundle();
    let (_dir, batch) = write_batch(&bundle, "reason-kind");
    let mut report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    assert_running_fixture_success(&report, "reason-kind baseline");
    let row1_smt = report.obligations[1].result.clone().expect("row 1 SMT");
    report.obligations[0].result = Some(row1_smt);
    assert_eq!(exact_failure(&report, "smt"), expected("position"));
    let (_dir2, batch2) = write_batch(&bundle, "reason-kind2");
    let mut kind_report = execute_report(&bundle, &batch2, &LocalProcessRunner::new());
    assert_running_fixture_success(&kind_report, "reason-kind2 baseline");
    let kani = kind_report.obligations[0]
        .kani_result
        .clone()
        .expect("row 0 Kani");
    kind_report.obligations[0].result = Some(kani);
    assert_eq!(exact_failure(&kind_report, "smt"), expected("kind"));

    // position (row 0 holding row 1's SMT result)
    let (_dir, batch) = write_batch(&bundle, "reason-position");
    let mut report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    assert_running_fixture_success(&report, "reason-position baseline");
    let row1_smt = report.obligations[1].result.clone().expect("row 1 SMT");
    report.obligations[0].result = Some(row1_smt);
    assert_eq!(exact_failure(&report, "smt"), expected("position"));

    // statement: actual checking result rechecked against an edited obligation.
    let dir = root("reason-statement");
    let true_bundle = bundle_with(&["alpha"]);
    let artifacts = write_fixture_batch_at(&true_bundle, &dir, SMT_OK, LEAN_OK, KANI_OK);
    let mut report = execute_report(&true_bundle, &artifacts, &LocalProcessRunner::new());
    assert_running_fixture_success(&report, "reason-statement baseline");
    report.obligations[0].obligation =
        Obligation::associativity("alpha", origin(), Sort::Int, "combine");
    report.obligations[0].obligation.conclusion = karpal_verify::Term::Bool(false);
    assert_eq!(exact_failure(&report, "smt"), expected("statement"));

    // artifact: post-observation edit is ExecutionChanged (downstream digest
    // comparison is unreachable under the public receipt invariant).
    let (_dir, batch) = write_batch(&bundle_with(&["alpha"]), "reason-artifact");
    let mut report = execute_report(&bundle_with(&["alpha"]), &batch, &LocalProcessRunner::new());
    assert_running_fixture_success(&report, "reason-artifact baseline");
    report.obligations[0]
        .result
        .as_mut()
        .expect("SMT result")
        .artifact_digest_at_execution = Some("wrong-artifact".into());
    assert_eq!(exact_failure(&report, "smt"), expected("execution changed"));

    // unbound: a real unbound local invocation is observed but Unbound.
    let dir = root("reason-unbound");
    let bundle = bundle_with(&["alpha"]);
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&dir),
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("artifacts");
    let mut report = dry_run_report(&bundle, &artifacts);
    let tool = write_tool(&dir, "unbound-tool.sh", "printf 'unsat\\n'\nexit 0\n");
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("utf8").into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: Some(0),
        binding: None,
    };
    let unbound_result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &unbound_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "unbound SMT control",
    );
    common::execution::assert_trusted_success(&unbound_result, "unbound SMT control");
    report.obligations[0].result = Some(unbound_result);
    assert_eq!(exact_failure(&report, "smt"), expected("unbound"));

    // failed: a local failed checking process has no authority (NotChecking).
    let dir = root("reason-failed");
    let bundle = bundle_with(&["alpha"]);
    let artifacts = write_fixture_batch_at(
        &bundle,
        &dir,
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\ncat \"$1\" >/dev/null || fx cat-input\nprintf 'sat\\n' || fx printf\nexit 1\n",
        LEAN_OK,
        KANI_OK,
    );
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let smt = row.result.as_ref().expect("failed SMT result");
    common::execution::assert_process_failure(
        smt,
        1,
        "sat\n",
        ExecutionStatus::Failure,
        "failed-report SMT control",
    );
    assert!(!smt.is_trusted_success());
    let kani = row.kani_result.as_ref().expect("Kani control");
    common::execution::assert_kani(
        kani,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "failed-report Kani control",
    );
    common::execution::assert_trusted_success(kani, "failed-report Kani control");
    let lean = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("Lean control");
    common::execution::assert_lean_stdout(lean, "", "failed-report Lean control");
    common::execution::assert_trusted_success(lean, "failed-report Lean control");
    assert_eq!(exact_failure(&report, "smt"), expected("not checking"));

    // untrusted: a genuine complete SMT Sat checking outcome is Untrusted.
    let dir = root("reason-untrusted");
    let bundle = bundle_with(&["alpha"]);
    let artifacts = write_fixture_batch_at(
        &bundle,
        &dir,
        "cat \"$1\" >/dev/null || exit $?\nprintf 'sat\\n'\nexit 0\n",
        LEAN_OK,
        KANI_OK,
    );
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let smt = row.result.as_ref().expect("untrusted SMT result");
    common::execution::assert_smt(
        smt,
        ExecutionStatus::Sat,
        common::execution::SMT_SAT,
        "untrusted SMT control",
    );
    common::execution::assert_untrusted_success(smt, "untrusted SMT control");
    let kani = row.kani_result.as_ref().expect("Kani control");
    common::execution::assert_kani(
        kani,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "untrusted-report Kani control",
    );
    common::execution::assert_trusted_success(kani, "untrusted-report Kani control");
    let lean = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("Lean control");
    common::execution::assert_lean_stdout(lean, "", "untrusted-report Lean control");
    common::execution::assert_trusted_success(lean, "untrusted-report Lean control");
    assert_eq!(exact_failure(&report, "smt"), expected("untrusted"));
}

#[cfg(unix)]
#[test]
fn renderers_report_only_certified_slots_as_trusted() {
    let bundle = bundle_with(&["alpha"]);
    let dir = root("renderers");
    let batch = write_fixture_batch_at(
        &bundle,
        &dir,
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\ncat \"$1\" >/dev/null || fx cat-input\nprintf 'sat\\n' || fx printf\nexit 1\n",
        LEAN_OK,
        KANI_OK,
    );
    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let smt_result = row.result.as_ref().expect("SMT result");
    common::execution::assert_process_failure(
        smt_result,
        1,
        "sat\n",
        ExecutionStatus::Failure,
        "renderers SMT control",
    );
    assert!(!smt_result.is_trusted_success());
    let kani_result = row.kani_result.as_ref().expect("Kani result");
    common::execution::assert_kani(
        kani_result,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "renderers Kani control",
    );
    common::execution::assert_trusted_success(kani_result, "renderers Kani control");
    let lean_result = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("Lean result");
    common::execution::assert_lean_stdout(lean_result, "", "renderers Lean control");
    common::execution::assert_trusted_success(lean_result, "renderers Lean control");
    let row_json = row.to_json();
    assert!(
        row_json
            .contains("\"smt\":{\"status\":\"failure\",\"outcome\":\"failed\",\"trusted\":false")
            && row_json.contains("\"reason\":\"not checking\""),
        "unexpected row json: {row_json}"
    );
    let row_markdown = row.to_markdown();
    assert!(
        row_markdown.contains("SMT: failure (trusted=false")
            && row_markdown.contains("reason=not checking"),
        "unexpected row markdown: {row_markdown}"
    );
    let report_json = report.to_json();
    assert!(
        report_json
            .contains("\"smt\":{\"status\":\"failure\",\"outcome\":\"failed\",\"trusted\":false")
            && report_json.contains("\"reason\":\"not checking\""),
        "unexpected report json: {report_json}"
    );
    let report_markdown = report.to_markdown();
    assert!(
        report_markdown.contains("failure (trusted=false")
            && report_markdown.contains("reason=not checking"),
        "unexpected report markdown: {report_markdown}"
    );
}
