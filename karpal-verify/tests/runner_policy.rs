// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;
use common::sh;

#[cfg(unix)]
fn legacy_tool(script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = sh::fixture_tool_path("legacy_tool");
    std::fs::write(&path, format!("#!/bin/sh\n{script}")).expect("legacy tool write");
    let mut permissions = std::fs::metadata(&path)
        .expect("legacy tool metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("legacy tool chmod");
    path
}

use std::path::Path;
#[cfg(unix)]
use std::sync::Mutex;

#[cfg(unix)]
use karpal_verify::{
    ArtifactBatch, ExecutionAuthority, LocalProcessRunner, SmtVerdict, SymbolDeclaration, Term,
    TrustError, VerificationTier, dry_run_bundle_artifacts, parse_lean_output,
};
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, DryRunner, ExecutionResult, ExecutionResultFields,
    ExecutionStatus, LeanConfig, Obligation, ObligationBundle, ObligationReport, Origin, SmtConfig,
    SmtOutput, Sort, VerificationReport, VerifierRunner, write_bundle_artifacts,
};

#[cfg(unix)]
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

#[cfg(unix)]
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
    let tool = legacy_tool(script);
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
    let result = run_script(
        CommandKind::Smt,
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nprintf 'unsat\\n' || fx printf\nexit 1\n",
    );
    common::execution::assert_process_failure(
        &result,
        1,
        "unsat\n",
        ExecutionStatus::Failure,
        "failing SMT process fixture",
    );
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "sat\nunsat\n",
        "contradictory statuses fixture",
    );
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "(error \"invalid input\")\nunsat\n",
        "error response fixture",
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "unsat\n(error \"model is not available\")\n",
        "get model error fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[cfg(unix)]
#[test]
fn missing_status_is_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'hello\\n'\nexit 0\n");
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "hello\n",
        "missing status fixture",
    );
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
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "single unsat control",
    );
    common::execution::assert_trusted_success(&result, "single unsat control");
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
    common::execution::assert_smt(
        &sat,
        ExecutionStatus::Sat,
        common::execution::SMT_SAT,
        "sat response control",
    );
    assert!(
        sat.certificate_for(0, &test_obligation())
            .expect("statement is bound")
            .is_none()
    );

    let unknown = run_script(CommandKind::Smt, "printf 'unknown\\n'\nexit 0\n");
    common::execution::assert_smt(
        &unknown,
        ExecutionStatus::Unknown,
        "unknown\n",
        "unknown response control",
    );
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
    common::execution::assert_lean(
        &result,
        "sample.lean:4:2: warning: declaration uses 'sorry'\n",
        "",
        "lean sorry control",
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
    common::execution::assert_lean(
        &result,
        "sample.lean:4:2: error: unknown identifier\n",
        "",
        "lean error control",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
}

#[cfg(unix)]
#[test]
fn lean_clean_output_is_trusted_success() {
    let result = run_script(CommandKind::Lean, "exit 0\n");
    common::execution::assert_lean_stdout(&result, "", "lean clean control");
    common::execution::assert_trusted_success(&result, "lean clean control");
    assert_eq!(result.status, ExecutionStatus::Success);
    assert!(result.is_trusted_success());
}

#[test]
fn opaque_rows_keep_smt_and_lean_plans_without_kani() {
    let obligation =
        Obligation::associativity("law", Origin::new("crate", "item"), Sort::Int, "op");
    let bundle =
        ObligationBundle::new("opaque_policy", Origin::new("crate", "item")).with(obligation);
    let root = common::fixture::claim_unique("runner_policy_opaque", |id| {
        let base = format!("karpal-verify-runner-policy-opaque-{}", std::process::id());
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    });
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path()),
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
    let lean_root = common::fixture::claim_unique("runner-policy-lean", |id| {
        std::env::temp_dir().join(format!(
            "karpal-verify-runner-policy-lean-{}-{id}",
            std::process::id()
        ))
    });
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(lean_root.path()),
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
    common::execution::assert_lean(
        &checked,
        "sample.lean:4:2: warning: declaration uses lemma\n",
        "",
        "lemma warning control",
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
    common::execution::assert_execution(
        &root_array,
        ExecutionStatus::Failure,
        "[{\"severity\":\"error\",\"message\":\"failed\"}]\n",
        "root array fixture",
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
    common::execution::assert_execution(
        &bom,
        ExecutionStatus::Failure,
        "\u{feff}{\"severity\":\"error\",\"message\":\"failed\"}\n",
        "bom fixture",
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
    common::execution::assert_execution(
        &multiline_reason,
        ExecutionStatus::Failure,
        "unsat\n(:reason-unknown\ntimeout\n)\n",
        "multiline reason fixture",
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
    common::execution::assert_lean_stdout(
        &valid_json,
        "{\"severity\":\"info\",\"message\":\"ok\"}\n",
        "strict valid JSON control",
    );
    common::execution::assert_trusted_success(&valid_json, "strict valid JSON control");
    assert_eq!(valid_json.status, ExecutionStatus::Success);
    assert!(valid_json.is_trusted_success());
}

#[cfg(unix)]
fn direct_obligation(name: &str) -> Obligation {
    Obligation::for_property::<karpal_proof::IsAssociative>(
        name,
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
fn direct_temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("runner-policy", |id| {
        let base = format!("karpal-verify-runner-policy-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
fn direct_batch(root: &Path, bundle: &ObligationBundle, module: &str) -> ArtifactBatch {
    use std::os::unix::fs::PermissionsExt;
    let tool = root.join("tool.sh");
    std::fs::write(
        &tool,
        "#!/bin/sh\nset -e\ncase \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; --harness) cat \"$3\" >/dev/null || exit $?; printf 'VERIFICATION:- SUCCESSFUL\\n'; exit 0;; *) cat \"$1\" >/dev/null || exit $?; printf 'unsat\\n'; exit 0;; esac\n",
    )
    .expect("direct tool write");
    let mut permissions = std::fs::metadata(&tool).expect("metadata").permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&tool, permissions).expect("chmod");
    let tool = tool.to_str().expect("tool path UTF-8");
    let mut batch = write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        module,
        &SmtConfig::new(tool),
        &LeanConfig::new(tool),
    )
    .expect("direct artifacts");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = tool.to_string();
        }
    }
    batch
}

#[cfg(unix)]
fn assert_position_mismatch(error: TrustError, context: &str) {
    match error {
        TrustError::Mismatch { expected, found } => {
            assert!(
                expected.to_ascii_lowercase().contains("position"),
                "{context}: expected detail must name position, got {expected:?}"
            );
            assert!(
                found
                    .as_deref()
                    .is_some_and(|value| value.to_ascii_lowercase().contains("position")),
                "{context}: found detail must name position, got {found:?}"
            );
        }
        other => panic!("{context}: expected position Mismatch, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn direct_certificate_requires_smt_kani_position() {
    let bundle = ObligationBundle::new("two", Origin::new("crate", "item"))
        .with(direct_obligation("alpha"))
        .with(direct_obligation("beta"));
    let alpha = &bundle.obligations()[0];
    let beta = &bundle.obligations()[1];
    let root = direct_temp_dir("direct-position");
    let batch = direct_batch(root.path(), &bundle, "M");

    for kind in [CommandKind::Smt, CommandKind::Kani] {
        let plan0 = batch
            .plans
            .iter()
            .find(|plan| plan.kind == kind && plan.obligation_id == Some(0))
            .expect("row 0 plan")
            .clone();
        let plan1 = batch
            .plans
            .iter()
            .find(|plan| plan.kind == kind && plan.obligation_id == Some(1))
            .expect("row 1 plan")
            .clone();

        let control0 = LocalProcessRunner::new().run(&plan0);
        match kind {
            CommandKind::Smt => {
                common::execution::assert_smt(
                    &control0,
                    ExecutionStatus::Unsat,
                    common::execution::SMT_UNSAT,
                    "direct SMT row 0 control",
                );
            }
            CommandKind::Kani => {
                common::execution::assert_kani(
                    &control0,
                    ExecutionStatus::Success,
                    common::execution::KANI_SUCCESS,
                    "direct Kani row 0 control",
                );
            }
            CommandKind::Lean => unreachable!(),
        }
        common::execution::assert_trusted_success(&control0, "direct row 0 control");
        assert!(
            control0
                .certificate_for(0, alpha)
                .expect("matching identity")
                .is_some(),
            "{kind:?} row 0 control certifies"
        );
        for obligation_id in [Some(9), None] {
            let mut mutated = plan0.clone();
            mutated.obligation_id = obligation_id;
            let result = LocalProcessRunner::new().run(&mutated);
            match kind {
                CommandKind::Smt => common::execution::assert_smt(
                    &result,
                    ExecutionStatus::Unsat,
                    common::execution::SMT_UNSAT,
                    "direct mutated SMT control",
                ),
                CommandKind::Kani => common::execution::assert_kani(
                    &result,
                    ExecutionStatus::Success,
                    common::execution::KANI_SUCCESS,
                    "direct mutated Kani control",
                ),
                CommandKind::Lean => unreachable!(),
            }
            assert!(result.is_observed(), "{kind:?} observed");
            assert_position_mismatch(
                result
                    .certificate_for(0, alpha)
                    .expect_err("wrong obligation id must not certify"),
                &format!("{kind:?} row 0 obligation_id={obligation_id:?}"),
            );
        }

        let control1 = LocalProcessRunner::new().run(&plan1);
        match kind {
            CommandKind::Smt => common::execution::assert_smt(
                &control1,
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
                "direct SMT row 1 control",
            ),
            CommandKind::Kani => common::execution::assert_kani(
                &control1,
                ExecutionStatus::Success,
                common::execution::KANI_SUCCESS,
                "direct Kani row 1 control",
            ),
            CommandKind::Lean => unreachable!(),
        }
        common::execution::assert_trusted_success(&control1, "direct row 1 control");
        assert!(
            control1
                .certificate_for(1, beta)
                .expect("matching row 1 identity")
                .is_some(),
            "{kind:?} nonzero row control certifies"
        );
        assert_position_mismatch(
            control1
                .certificate_for(0, alpha)
                .expect_err("row 1 cannot serve row 0"),
            &format!("{kind:?} nonzero row wrong request"),
        );
        for obligation_id in [Some(9), Some(0), None] {
            let mut mutated = plan1.clone();
            mutated.obligation_id = obligation_id;
            let result = LocalProcessRunner::new().run(&mutated);
            match kind {
                CommandKind::Smt => common::execution::assert_smt(
                    &result,
                    ExecutionStatus::Unsat,
                    common::execution::SMT_UNSAT,
                    "direct row 1 mutated SMT control",
                ),
                CommandKind::Kani => common::execution::assert_kani(
                    &result,
                    ExecutionStatus::Success,
                    common::execution::KANI_SUCCESS,
                    "direct row 1 mutated Kani control",
                ),
                CommandKind::Lean => unreachable!(),
            }
            assert!(result.is_observed(), "{kind:?} row 1 observed");
            assert_position_mismatch(
                result
                    .certificate_for(1, beta)
                    .expect_err("mutated row 1 must not certify"),
                &format!("{kind:?} row 1 obligation_id={obligation_id:?}"),
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn receipt_precedence_precedes_identity() {
    let bundle =
        ObligationBundle::new("one", Origin::new("crate", "item")).with(direct_obligation("alpha"));
    let obligation = &bundle.obligations()[0];
    let root = direct_temp_dir("receipt-precedence");
    let batch = direct_batch(root.path(), &bundle, "M");
    let plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0))
        .expect("SMT plan")
        .clone();
    let mut plan9 = plan.clone();
    plan9.obligation_id = Some(9);
    let control = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &control,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "receipt precedence SMT control",
    );
    common::execution::assert_trusted_success(&control, "receipt precedence SMT control");
    let identity_invalid = LocalProcessRunner::new().run(&plan9);
    common::execution::assert_smt(
        &identity_invalid,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "receipt precedence identity-invalid control",
    );
    assert!(identity_invalid.is_observed());
    assert!(identity_invalid.is_trusted_success());
    assert_position_mismatch(
        identity_invalid
            .certificate_for(0, obligation)
            .expect_err("identity-invalid control must require precedence"),
        "identity invalid baseline",
    );

    // Private rejection precedes identity.
    struct ForeignPlanRunner;
    impl VerifierRunner for ForeignPlanRunner {
        fn run(&self, plan: &karpal_verify::InvocationPlan) -> ExecutionResult {
            let mut foreign = plan.clone();
            foreign.obligation_id = Some(9);
            LocalProcessRunner::new().run(&foreign)
        }
    }
    let rejected = ForeignPlanRunner
        .run_all(std::slice::from_ref(&plan))
        .into_iter()
        .next()
        .expect("foreign result");
    assert_eq!(rejected.rejection_reason(), Some("foreign plan"));
    common::execution::assert_smt(
        &rejected,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "receipt precedence foreign result",
    );
    assert_eq!(
        rejected.certificate_for(0, obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );

    // Unobserved precedes identity.
    let mut unobserved_fields = control.fields();
    unobserved_fields.plan = plan9.clone();
    let unobserved = ExecutionResult::from_fields(unobserved_fields);
    assert!(!unobserved.is_observed());
    assert_eq!(
        unobserved.certificate_for(0, obligation),
        Err(TrustError::Unobserved)
    );

    // Execution changed precedes identity.
    let mut changed = identity_invalid.clone();
    changed.stdout.push(' ');
    assert!(!changed.observation_matches());
    assert_eq!(
        changed.certificate_for(0, obligation),
        Err(TrustError::ExecutionChanged)
    );

    // Unbound precedes identity, using an actual runner outcome for a plan
    // without an export-derived binding.
    let mut unbound_plan = plan.clone();
    unbound_plan.binding = None;
    unbound_plan.obligation_id = Some(9);
    let unbound = LocalProcessRunner::new().run(&unbound_plan);
    common::execution::assert_smt(
        &unbound,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "receipt precedence unbound result",
    );
    assert!(unbound.is_observed());
    assert!(unbound.observation_matches());
    assert_eq!(unbound.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(
        unbound.certificate_for(0, obligation),
        Err(TrustError::Unbound)
    );

    // Not checking precedes identity, using an actual observed runner refusal
    // whose authority is ObservedOnly while its plan retains invalid identity.
    let missing_path = root.path().join("missing.smt2");
    let missing_path = missing_path.to_string_lossy().into_owned();
    let mut not_checking_plan = plan9.clone();
    not_checking_plan.input_files[0] = missing_path.clone();
    if let Some(last) = not_checking_plan.args.last_mut() {
        *last = missing_path;
    }
    let not_checking = LocalProcessRunner::new().run(&not_checking_plan);
    assert_eq!(not_checking.status, ExecutionStatus::Failure);
    assert_eq!(not_checking.exit_code, None);
    assert_eq!(not_checking.stdout, "");
    assert!(
        not_checking.stderr.starts_with("artifact missing:"),
        "unexpected not-checking stderr: {}",
        not_checking.stderr
    );
    assert!(not_checking.is_observed());
    assert!(not_checking.observation_matches());
    assert_eq!(not_checking.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(
        not_checking.certificate_for(0, obligation),
        Err(TrustError::NotChecking)
    );
}
