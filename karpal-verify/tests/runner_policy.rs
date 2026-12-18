// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

use std::path::Path;
#[cfg(unix)]
use std::sync::Mutex;

use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, DryRunner, ExecutionResult, ExecutionResultFields,
    ExecutionStatus, LeanConfig, LocalProcessRunner, Obligation, ObligationBundle,
    ObligationReport, Origin, SmtConfig, SmtOutput, SmtVerdict, Sort, SymbolDeclaration, Term,
    TrustError, VerificationReport, VerificationTier, VerifierRunner, dry_run_bundle_artifacts,
    parse_lean_output, write_bundle_artifacts,
};

#[cfg(unix)]
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

fn test_obligation() -> Obligation {
    Obligation::for_property::<karpal_proof::IsAssociative>(
        "law",
        Origin::new("crate", "item"),
        VerificationTier::External,
        Term::eq(Term::app("k", []), Term::int(1)),
    )
    .with_symbol(SymbolDeclaration::constant_defined(
        "k",
        Sort::Int,
        Term::int(1),
    ))
}

#[cfg(unix)]
fn run_script(kind: CommandKind, script: &str) -> ExecutionResult {
    let _guard = SPAWN_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let _data = sh::acquire();
    let tool = sh::sh_tool(script);
    let bundle =
        ObligationBundle::new("policy", Origin::new("crate", "item")).with(test_obligation());
    let layout = ArtifactLayout::new(tool.with_extension("bound"));
    let tool = tool.to_str().expect("fixture path is UTF-8");
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "Policy",
        &SmtConfig::new(tool),
        &LeanConfig::new(tool),
    )
    .expect("bound artifacts should be written");
    let plan = match kind {
        CommandKind::Smt => batch
            .plan(CommandKind::Smt, 0)
            .expect("SMT plan should exist")
            .clone(),
        CommandKind::Lean => batch
            .plans
            .iter()
            .find(|plan| plan.kind == CommandKind::Lean)
            .expect("Lean plan should exist")
            .clone(),
        CommandKind::Kani => batch
            .plan(CommandKind::Kani, 0)
            .expect("Kani plan should exist")
            .clone(),
    };
    let result = LocalProcessRunner::new().run(&plan);
    sh::cleanup();
    assert!(
        result.exit_code.is_some(),
        "fixture {} failed to spawn: stderr={}",
        plan.executable,
        result.stderr
    );
    result
}

#[cfg(unix)]
#[test]
fn unsat_on_a_failing_process_is_failure_without_certificate() {
    let result = run_script(CommandKind::Smt, "printf 'unsat\\n'\nexit 1\n");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, Some(1));
    assert_eq!(
        result.certificate_for(0, &test_obligation()),
        Err(TrustError::NotChecking),
        "a local failing process has no checking authority"
    );
}

#[cfg(unix)]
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

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn get_model_error_after_unsat_is_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n(error \"model is not available\")\\n'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[cfg(unix)]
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

#[cfg(unix)]
#[test]
fn single_unsat_on_success_is_trusted() {
    let result = run_script(CommandKind::Smt, "printf 'unsat\\n'\nexit 0\n");
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert!(result.is_trusted_success());
    assert!(
        result
            .certificate_for(0, &test_obligation())
            .expect("statement is bound")
            .is_some()
    );
}

#[cfg(unix)]
#[test]
fn sat_and_unknown_are_not_successes_for_an_unsat_policy() {
    let sat = run_script(CommandKind::Smt, "printf 'sat\\n'\nexit 0\n");
    assert_eq!(sat.status, ExecutionStatus::Sat);
    assert!(
        sat.certificate_for(0, &test_obligation())
            .expect("statement is bound")
            .is_none()
    );

    let unknown = run_script(CommandKind::Smt, "printf 'unknown\\n'\nexit 0\n");
    assert_eq!(unknown.status, ExecutionStatus::Unknown);
    assert!(
        unknown
            .certificate_for(0, &test_obligation())
            .expect("statement is bound")
            .is_none()
    );
}

#[cfg(unix)]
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
    assert_eq!(
        result.certificate_for(0, &test_obligation()),
        Err(TrustError::NotChecking),
        "a local failing Lean process has no checking authority"
    );
}

#[cfg(unix)]
#[test]
fn lean_error_is_failure() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' 'sample.lean:4:2: error: unknown identifier'\nexit 0\n",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[cfg(unix)]
#[test]
fn lean_clean_output_is_trusted_success() {
    let result = run_script(CommandKind::Lean, "exit 0\n");
    assert_eq!(result.status, ExecutionStatus::Success);
    assert!(result.is_trusted_success());
}

#[test]
fn opaque_rows_keep_smt_and_lean_plans_without_kani() {
    let obligation =
        Obligation::associativity("law", Origin::new("crate", "item"), Sort::Int, "op");
    let bundle =
        ObligationBundle::new("opaque_policy", Origin::new("crate", "item")).with(obligation);
    let root = std::env::temp_dir().join(format!(
        "karpal-verify-runner-policy-opaque-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "OpaquePolicy",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque artifacts should be written");
    let smt = batch.plan(CommandKind::Smt, 0).expect("SMT plan exists");
    assert_eq!(smt.binding.as_ref().expect("SMT bound").position(), Some(0));
    assert!(batch.plan(CommandKind::Kani, 0).is_none());
    assert!(batch.record(ArtifactKind::Kani, 0).is_none());
    assert!(
        batch
            .plans
            .iter()
            .any(|plan| plan.kind == CommandKind::Lean)
    );
    let _ = std::fs::remove_dir_all(&root);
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
    ExecutionResult::from_fields(ExecutionResultFields {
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
    })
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
        additional_failures: Vec::new(),
    }
}

#[test]
fn a_failed_process_with_a_success_status_never_counts_as_success() {
    for exit in [Some(1), Some(0)] {
        let result = hand_built_result(ExecutionStatus::Unsat, exit);
        let report = report_of(Some(result));
        // An unbound hand-built plan certifies nothing, whatever its exit code.
        assert!(
            !report.is_success(),
            "exit {exit:?}: an unbound row cannot make the aggregate succeed"
        );
        assert!(
            !report.obligations[0].succeeded(),
            "exit {exit:?}: an unbound plan must not pass `succeeded`"
        );
        assert_eq!(
            report.success_count(),
            0,
            "exit {exit:?}: `success_count` must count bound trusted successes only"
        );
    }
    assert!(!report_of(None).is_success());
}

/// `sorry` is an admitted proof. The transcript count is the authority: a Lean
/// result whose status says success is still untrusted while any `sorry` was
/// printed, and trusted once none was.
#[cfg(unix)]
#[test]
fn lean_sorry_count_gates_trust_even_with_a_success_status() {
    let obligation = test_obligation();
    let bundle =
        ObligationBundle::new("policy", Origin::new("crate", "item")).with(obligation.clone());
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(std::env::temp_dir().join(format!(
            "karpal-verify-runner-policy-lean-{}",
            std::process::id()
        ))),
        "Policy",
        &SmtConfig::default(),
        &LeanConfig::new("/nonexistent/lean"),
    )
    .expect("dry run artifacts should be created");
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let lean_digest = lean_plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned())
        .expect("Lean plan is bound");
    let mut result = hand_built_result(ExecutionStatus::Success, Some(0));
    result.plan = lean_plan;
    result.artifact_digest_at_execution = Some(lean_digest);
    result.stdout = "sample.lean:4:2: warning: declaration uses sorry: law\n".into();
    result.smt_output = None;
    result.lean_output = Some(parse_lean_output(&result.stdout, ""));
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved),
        "a safe transcript fixture is unobserved and never certifies"
    );

    result.stdout = "sample.lean:4:2: warning: declaration uses lemma\n".into();
    result.lean_output = Some(parse_lean_output(&result.stdout, ""));
    assert!(result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    result.stdout = "sample.lean:4:2: warning: declaration uses sorry: law\n".into();
    result.lean_output = None;
    assert!(
        !result.is_trusted_success(),
        "a missing stored parse cannot hide a sorry transcript"
    );

    // Independent real checking input certifies; a post-observation edit is
    // ExecutionChanged and can never be certified.
    let checked = run_script(
        CommandKind::Lean,
        "printf '%s\n' 'sample.lean:4:2: warning: declaration uses lemma'\nexit 0\n",
    );
    assert!(
        checked
            .certificate_for(0, &obligation)
            .expect("statement is bound")
            .is_some()
    );
    let mut edited = checked;
    edited.stdout = "sample.lean:4:2: warning: declaration uses sorry: law\n".into();
    edited.lean_output = Some(parse_lean_output(&edited.stdout, ""));
    assert!(!edited.is_trusted_success());
    assert_eq!(
        edited.certificate_for(0, &obligation),
        Err(TrustError::ExecutionChanged)
    );
}

#[cfg(unix)]
#[test]
fn strict_transcript_candidates_are_untrusted_observed_failures() {
    let root_array = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '[{\"severity\":\"error\",\"message\":\"failed\"}]'\nexit 0\n",
    );
    assert_eq!(root_array.status, ExecutionStatus::Failure);
    assert!(!root_array.is_trusted_success());
    let output = root_array
        .lean_output
        .as_ref()
        .expect("Lean output should be parsed");
    assert_eq!(output.malformed_count(), 1);
    assert_eq!(output.error_count(), 1);
    assert!(output.diagnostics.is_empty());
    assert_eq!(
        root_array.certificate_for(0, &test_obligation()),
        Err(TrustError::NotChecking)
    );

    let bom = run_script(
        CommandKind::Lean,
        "printf '\\357\\273\\277{\"severity\":\"error\",\"message\":\"failed\"}\\n'\nexit 0\n",
    );
    assert_eq!(bom.status, ExecutionStatus::Failure);
    assert!(!bom.is_trusted_success());
    let output = bom
        .lean_output
        .as_ref()
        .expect("Lean output should be parsed");
    assert_eq!(output.malformed_count(), 1);
    assert_eq!(output.error_count(), 1);
    assert!(output.diagnostics.is_empty());

    let multiline_reason = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n(:reason-unknown\\ntimeout\\n)\\n'\nexit 0\n",
    );
    assert_eq!(multiline_reason.status, ExecutionStatus::Failure);
    assert!(!multiline_reason.is_trusted_success());
    let smt = multiline_reason
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(smt.reason_unknown, None);
    assert!(!smt.non_response_lines.is_empty());
    assert_eq!(
        multiline_reason.certificate_for(0, &test_obligation()),
        Err(TrustError::NotChecking)
    );

    let valid_json = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\":\"info\",\"message\":\"ok\"}'\nexit 0\n",
    );
    assert_eq!(valid_json.status, ExecutionStatus::Success);
    assert!(valid_json.is_trusted_success());
}
