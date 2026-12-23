// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;
#[cfg(unix)]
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

#[cfg(unix)]
use karpal_verify::LocalProcessRunner;
#[cfg(unix)]
use karpal_verify::{ArtifactKind, OUTPUT_CAP, TrustError, write_bundle_artifacts};
use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus,
    InvocationPlan, LeanConfig, LeanDiagnostic, LeanOutput, Obligation, ObligationBundle, Origin,
    SmtConfig, SmtOutput, SmtVerdict, Sort, SymbolDeclaration, Term, VerificationTier,
    VerifierRunner, dry_run_bundle_artifacts, execute_report, parse_lean_output, parse_smt_output,
};

#[cfg(unix)]
#[test]
fn stderr_output_makes_an_smt_run_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n'\nprintf 'warning: noisy\\n' >&2\nexit 0\n",
    );
    common::execution::assert_execution_with_stderr(
        &result,
        ExecutionStatus::Failure,
        "unsat\n",
        "warning: noisy\n",
        "stderr output fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn two_statuses_on_one_line_are_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'sat unsat\\n'\nexit 0\n");
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "sat unsat\n",
        "two statuses fixture",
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
fn spaced_error_paren_is_an_error() {
    let result = run_script(
        CommandKind::Smt,
        "printf '( error \"bad\")\\nunsat\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "( error \"bad\")\nunsat\n",
        "spaced error fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn unsupported_is_unknown_and_untrusted() {
    let result = run_script(CommandKind::Smt, "printf 'unsupported\\n'\nexit 0\n");
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "unsupported\n",
        "unsupported fixture",
    );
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
    let sat = ExecutionResult::from_fields(ExecutionResultFields {
        plan: plan.clone(),
        status: ExecutionStatus::Unsat,
        stdout: "sat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("sat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!sat.is_trusted_success());

    let mut unsat = sat.clone();
    unsat.stdout = "unsat".into();
    unsat.smt_output = Some(parse_smt_output("unsat", ""));
    assert!(unsat.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn locationless_sorry_warning_is_an_admission() {
    let result = run_script(
        CommandKind::Lean,
        "printf \"warning: declaration uses 'sorry'\\n\"\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "warning: declaration uses 'sorry'\n",
        "locationless sorry fixture",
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "{\"severity\":\"warning\",\"message\":\"declaration uses sorry\"}\n",
        "sorry json fixture",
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
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "{\"severity\":\"error\",\"message\":\"bad\"}\n",
        "error json fixture",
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
    common::execution::assert_kani_with_stderr(
        &empty,
        ExecutionStatus::Failure,
        "",
        "kani: no completion record",
        "kani empty fixture",
    );
    assert!(!empty.is_trusted_success());

    let failed = run_script(
        CommandKind::Kani,
        "printf '%s\\n' 'VERIFICATION:- FAILED'\nexit 0\n",
    );
    common::execution::assert_kani(
        &failed,
        ExecutionStatus::Failure,
        common::execution::KANI_FAILED,
        "kani failed fixture",
    );
    assert_eq!(failed.status, ExecutionStatus::Failure);
    assert!(!failed.is_trusted_success());

    let successful = run_script(
        CommandKind::Kani,
        "printf '%s\\n' 'VERIFICATION:- SUCCESSFUL'\nexit 0\n",
    );
    common::execution::assert_kani(
        &successful,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "kani successful fixture",
    );
    assert_eq!(successful.status, ExecutionStatus::Success);
    assert!(successful.is_trusted_success());

    let nonzero = run_script(
        CommandKind::Kani,
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nprintf '%s\\n' 'VERIFICATION:- SUCCESSFUL' || fx printf\nexit 1\n",
    );
    common::execution::assert_process_failure(
        &nonzero,
        1,
        common::execution::KANI_SUCCESS,
        ExecutionStatus::Failure,
        "kani nonzero fixture",
    );
    assert_eq!(nonzero.status, ExecutionStatus::Failure);
    assert!(!nonzero.is_trusted_success());
}

#[test]
fn a_stored_lean_success_with_an_error_diagnostic_is_untrusted() {
    let result = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Lean),
        status: ExecutionStatus::Success,
        stdout: "KarpalVerify.lean:3:1: error: bad proof\n".into(),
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
            standalone_theorem_hits: Vec::new(),
            sorry_count: 0,
            malformed_lines: Vec::new(),
        }),
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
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
        binding: None,
    }
}

#[cfg(unix)]
fn run_script(kind: CommandKind, script: &str) -> ExecutionResult {
    let _data = sh::acquire();
    let tool = legacy_tool(script);
    let plan = sh::plan_on(kind, &tool);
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

#[cfg(unix)]
fn run_bound_script(_kind: CommandKind, script: &str, obligation: &Obligation) -> ExecutionResult {
    let _data = sh::acquire();
    let tool = legacy_tool(script);
    let bundle =
        ObligationBundle::new("bound", Origin::new("crate", "item")).with(obligation.clone());
    let layout = ArtifactLayout::new(tool.with_extension("bound"));
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "Bound",
        &SmtConfig::default(),
        &LeanConfig::new(tool.to_str().expect("fixture path is UTF-8")),
    )
    .expect("bound artifacts should be written");
    let plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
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

fn stored_smt_result(
    stdout: &str,
    status: ExecutionStatus,
    smt_output: Option<SmtOutput>,
) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Smt),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

#[cfg(unix)]
#[test]
fn fixtures_are_written_once_and_spawn_through_a_stable_interpreter() {
    let _data = sh::acquire();
    for _ in 0..40 {
        let tool = legacy_tool("printf 'unsat\\n'\nexit 0\n");
        let plan = sh::plan_on(CommandKind::Smt, &tool);
        assert_eq!(
            plan.executable,
            "/bin/sh",
            "fixture {} must run through /bin/sh",
            tool.display()
        );
        assert_eq!(
            plan.args.first().map(String::as_str),
            tool.to_str(),
            "fixture {} must be passed as the interpreter script argument",
            tool.display()
        );
        let result = LocalProcessRunner::new().run(&plan);
        common::execution::assert_smt(
            &result,
            ExecutionStatus::Unsat,
            common::execution::SMT_UNSAT,
            "fixture written once control",
        );
        assert!(
            result.exit_code.is_some(),
            "fixture {} failed to spawn: stderr={}",
            tool.display(),
            result.stderr
        );
        assert_eq!(result.exit_code, Some(0), "fixture {}", tool.display());
        assert_eq!(result.status, ExecutionStatus::Unsat);
        assert!(result.is_trusted_success());
    }
}

#[test]
fn a_status_the_policy_rejects_is_untrusted_even_with_a_clean_transcript() {
    // Each transcript below is what a trusted run of its kind looks like;
    // only the stored status is wrong. The policy check alone refuses them.
    let smt = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Smt),
        status: ExecutionStatus::Unknown,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!smt.is_trusted_success());

    let lean = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Lean),
        status: ExecutionStatus::Failure,
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(parse_lean_output("", "")),
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!lean.is_trusted_success());

    let kani = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Kani),
        status: ExecutionStatus::Unknown,
        stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!kani.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn a_status_keyword_with_trailing_text_is_not_a_response() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'sat ; prior result\\nunsat\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "sat ; prior result\nunsat\n",
        "status trailing text fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    let output = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(output.non_response_lines, vec!["sat ; prior result"]);
    assert!(matches!(output.verdict(), SmtVerdict::Untrusted(_)));
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn an_error_on_a_status_line_is_not_a_response() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'sat (error \"oops\")\\nunsat\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "sat (error \"oops\")\nunsat\n",
        "error on status line fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    let output = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(output.non_response_lines, vec!["sat (error \"oops\")"]);
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn a_keyword_inside_a_model_block_is_not_a_status() {
    for (script, expected_stdout) in [
        (
            "printf 'sat\\n(model\\nunsat\\n)\\n'\nexit 0\n",
            "sat\n(model\nunsat\n)\n",
        ),
        (
            "printf 'sat\\n(model\\n(unsat))\\n'\nexit 0\n",
            "sat\n(model\n(unsat))\n",
        ),
    ] {
        let result = run_script(CommandKind::Smt, script);
        common::execution::assert_execution(
            &result,
            ExecutionStatus::Sat,
            expected_stdout,
            "keyword in model block fixture",
        );
        assert_eq!(result.status, ExecutionStatus::Sat);
        let output = result
            .smt_output
            .as_ref()
            .expect("SMT output should be parsed");
        assert_eq!(output.statuses, vec![ExecutionStatus::Sat]);
        assert_eq!(output.status, Some(ExecutionStatus::Sat));
        assert!(
            output
                .model
                .as_deref()
                .is_some_and(|model| model.contains("unsat")),
            "model should contain the model-block text: {:?}",
            output.model
        );
        assert!(output.error_lines.is_empty());
        assert_eq!(output.verdict(), SmtVerdict::Sat);
        assert!(output.non_response_lines.is_empty());
        assert!(
            !result.is_trusted_success(),
            "Sat is trusted only for a Sat policy, not the Unsat policy"
        );
    }
}

#[cfg(unix)]
#[test]
fn text_that_is_not_a_response_is_untrusted() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsupported ; diagnostic\\nunsat\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Failure,
        "unsupported ; diagnostic\nunsat\n",
        "unsupported diagnostic fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    let output = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(output.non_response_lines, vec!["unsupported ; diagnostic"]);
    assert!(!result.is_trusted_success());
}

#[test]
fn a_stale_parse_cache_makes_the_run_untrusted() {
    let smt_stale = stored_smt_result(
        "unsat",
        ExecutionStatus::Unsat,
        Some(parse_smt_output("sat", "")),
    );
    assert!(!smt_stale.is_trusted_success());

    let lean_stale = lean_result_with_cache(
        "",
        "",
        ExecutionStatus::Success,
        parse_lean_output("error: failed", ""),
    );
    assert!(!lean_stale.is_trusted_success());

    let smt_without_cache = stored_smt_result("unsat", ExecutionStatus::Unsat, None);
    assert!(smt_without_cache.is_trusted_success());
    let lean_without_cache = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Lean),
        status: ExecutionStatus::Success,
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(lean_without_cache.is_trusted_success());

    let smt_equal = stored_smt_result(
        "unsat",
        ExecutionStatus::Unsat,
        Some(parse_smt_output("unsat", "")),
    );
    assert!(smt_equal.is_trusted_success());
    let lean_equal =
        lean_result_with_cache("", "", ExecutionStatus::Success, parse_lean_output("", ""));
    assert!(lean_equal.is_trusted_success());
}

#[test]
fn verdict_rejects_a_stored_parse_with_inconsistent_fields() {
    let output = SmtOutput {
        status: Some(ExecutionStatus::Sat),
        statuses: vec![ExecutionStatus::Unsat],
        error_lines: Vec::new(),
        model: None,
        reason_unknown: None,
        non_response_lines: Vec::new(),
    };
    assert!(matches!(output.verdict(), SmtVerdict::Untrusted(_)));
}

#[cfg(unix)]
#[test]
fn a_reason_block_is_the_only_other_allowed_text() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n(:reason-unknown \"incomplete\")\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &result,
        ExecutionStatus::Unsat,
        "unsat\n(:reason-unknown \"incomplete\")\n",
        "reason block fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert!(result.is_trusted_success());
    let output = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(output.reason_unknown.as_deref(), Some("incomplete"));
    assert!(output.non_response_lines.is_empty());

    let trailing = run_script(
        CommandKind::Smt,
        "printf 'unsat\\n(:reason-unknown \"x\") extra\\n'\nexit 0\n",
    );
    common::execution::assert_execution(
        &trailing,
        ExecutionStatus::Failure,
        "unsat\n(:reason-unknown \"x\") extra\n",
        "reason block trailing fixture",
    );
    assert!(!trailing.is_trusted_success());
    assert!(
        !trailing
            .smt_output
            .as_ref()
            .expect("SMT output should be parsed")
            .non_response_lines
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn a_json_error_diagnostic_with_spaces_is_an_error() {
    let obligation = test_obligation();
    let result = run_bound_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\": \"error\", \"message\":\"failed\"}'\nexit 0\n",
        &obligation,
    );
    common::execution::assert_lean(
        &result,
        "{\"severity\": \"error\", \"message\":\"failed\"}\n",
        "",
        "json error spaces fixture",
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
    // It must decode: a diagnostic with the decoded severity and message,
    // not an undecodable line counted as malformed.
    let output = result
        .lean_output
        .as_ref()
        .expect("Lean output should be parsed");
    assert!(
        output.malformed_lines.is_empty(),
        "a valid JSON diagnostic must decode: {:?}",
        output.malformed_lines
    );
    assert!(
        output
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == "error"
                && diagnostic.message.contains("failed")),
        "decoded error diagnostic expected: {:?}",
        output.diagnostics
    );
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::NotChecking),
        "a local failed diagnostic run has no checking authority"
    );
}

#[cfg(unix)]
#[test]
fn an_escaped_sorry_inside_json_is_an_admission() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\":\"warning\",\"message\":\"uses \\u0073orry\"}' >&2\nexit 0\n",
    );
    common::execution::assert_lean(
        &result,
        "",
        "{\"severity\":\"warning\",\"message\":\"uses \\u0073orry\"}\n",
        "escaped sorry stderr fixture",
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
    assert!(!result.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn an_undecodable_json_line_is_untrusted() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\": \"error\", \"message\": \"\\uZZZZ\"}'\nexit 0\n",
    );
    common::execution::assert_lean(
        &result,
        "{\"severity\": \"error\", \"message\": \"\\uZZZZ\"}\n",
        "",
        "undecodable json fixture",
    );
    assert_eq!(result.status, ExecutionStatus::Failure);
    let output = result
        .lean_output
        .as_ref()
        .expect("Lean output should be parsed");
    assert_eq!(output.malformed_lines.len(), 1);
    assert_eq!(output.error_count(), 1);
    assert!(!result.is_trusted_success());
}

#[test]
fn a_surrogate_pair_in_json_decodes() {
    let decoded =
        karpal_verify::json::decode_json_string_value(r#"{"message":"\uD83D\uDE00"}"#, "message");
    assert_eq!(decoded.as_deref(), Some("😀"));
    let parsed = parse_lean_output(r#"{"severity":"warning","message":"\uD83D\uDE00"}"#, "");
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.sorry_count, 0);
    assert_eq!(parsed.diagnostics[0].message, "😀");
}

#[test]
fn stored_status_and_cache_must_agree_with_the_transcript() {
    let stored_statuses = [
        ExecutionStatus::Unsat,
        ExecutionStatus::Sat,
        ExecutionStatus::Unknown,
        ExecutionStatus::Failure,
        ExecutionStatus::Success,
    ];
    let stored_parses = [
        None,
        Some(parse_smt_output("unsat", "")),
        Some(parse_smt_output("sat", "")),
    ];
    for status in stored_statuses {
        for stored in &stored_parses {
            let result = stored_smt_result("sat", status, stored.clone());
            assert!(
                !result.is_trusted_success(),
                "raw `sat` transcript must stay untrusted with stored status {status:?}"
            );
        }
    }
    assert!(stored_smt_result("unsat", ExecutionStatus::Unsat, None).is_trusted_success());
    assert!(
        stored_smt_result(
            "unsat",
            ExecutionStatus::Unsat,
            Some(parse_smt_output("unsat", ""))
        )
        .is_trusted_success()
    );
    for stale in [
        Some(parse_smt_output("sat", "")),
        Some(parse_smt_output("unknown", "")),
    ] {
        assert!(
            !stored_smt_result("unsat", ExecutionStatus::Unsat, stale).is_trusted_success(),
            "a stored parse that contradicts the transcript makes the run untrusted"
        );
    }
}

fn lean_result_with_cache(
    stdout: &str,
    stderr: &str,
    status: ExecutionStatus,
    cache: LeanOutput,
) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Lean),
        status,
        stdout: stdout.into(),
        stderr: stderr.into(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(cache),
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

fn lean_result_from_transcript(
    stdout: &str,
    stderr: &str,
    status: ExecutionStatus,
) -> (LeanOutput, ExecutionResult) {
    let parsed = parse_lean_output(stdout, stderr);
    let result = lean_result_with_cache(stdout, stderr, status, parsed.clone());
    (parsed, result)
}

#[test]
fn lean_json_lines_are_complete_top_level_records() {
    let parsed = parse_lean_output(r#"{"severity":"info","message":"ok"}"#, "");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "info");
    assert_eq!(parsed.diagnostics[0].message, "ok");
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.sorry_count, 0);
    assert!(parsed.malformed_lines.is_empty());
    let (_, result) = lean_result_from_transcript(
        r#"{"severity":"info","message":"ok"}"#,
        "",
        ExecutionStatus::Success,
    );
    assert!(result.is_trusted_success());

    let nested =
        r#"{"nested":{"severity":"info","message":"x"},"severity":"warning","message":"ok"}"#;
    let parsed = parse_lean_output(nested, "");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "warning");
    assert_eq!(parsed.diagnostics[0].message, "ok");
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.sorry_count, 0);
    assert!(parsed.malformed_lines.is_empty());
    let (_, result) = lean_result_from_transcript(nested, "", ExecutionStatus::Success);
    assert!(result.is_trusted_success());

    let spaced = r#"{ "severity" : "info" , "message" : "ok A" }"#;
    let parsed = parse_lean_output(spaced, "");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "info");
    assert_eq!(parsed.diagnostics[0].message, "ok A");
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.sorry_count, 0);
    assert!(parsed.malformed_lines.is_empty());
    let (_, result) = lean_result_from_transcript(spaced, "", ExecutionStatus::Success);
    assert!(result.is_trusted_success());

    let error_record = r#"{"nested":{"severity":"info"},"severity":"error","message":"failed"}"#;
    let (parsed, result) = lean_result_from_transcript(error_record, "", ExecutionStatus::Success);
    assert_eq!(parsed.error_count(), 1);
    assert!(parsed.malformed_lines.is_empty());
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.severity == "error" && diagnostic.message == "failed" })
    );
    assert!(!result.is_trusted_success());

    let sorry_stderr = r#"{"nested":{"message":"ok"},"severity":"warning","message":"uses sorry"}"#;
    let (parsed, result) = lean_result_from_transcript("", sorry_stderr, ExecutionStatus::Success);
    assert_eq!(parsed.sorry_count, 1);
    assert_eq!(parsed.error_count(), 0);
    assert!(parsed.malformed_lines.is_empty());
    assert!(!result.is_trusted_success());

    let unclosed = r#"{"severity":"warning","message":"ok""#;
    let (parsed, result) = lean_result_from_transcript(unclosed, "", ExecutionStatus::Success);
    assert_eq!(parsed.malformed_count(), 1);
    assert_eq!(parsed.malformed_lines.len(), 1);
    assert_eq!(parsed.error_count(), 1);
    assert!(!result.is_trusted_success());

    let trailing = r#"{"severity":"warning","message":"ok"} : error: sorry"#;
    let (parsed, result) = lean_result_from_transcript(trailing, "", ExecutionStatus::Success);
    assert_eq!(parsed.malformed_count(), 1);
    assert_eq!(parsed.malformed_lines.len(), 1);
    assert!(parsed.error_count() > 0);
    assert!(!result.is_trusted_success());
}

#[test]
fn a_reason_block_holds_exactly_one_allowed_value() {
    for symbol in karpal_verify::runner::SMT_REASON_UNKNOWN_VALUES {
        let bare = format!("unsat\n(:reason-unknown {symbol})");
        let parsed = parse_smt_output(&bare, "");
        assert_eq!(parsed.reason_unknown.as_deref(), Some(symbol));
        assert!(parsed.non_response_lines.is_empty());
        assert!(
            stored_smt_result(&bare, ExecutionStatus::Unsat, Some(parsed)).is_trusted_success()
        );

        let quoted = format!("unsat\n(:reason-unknown \"{symbol}\")");
        let parsed = parse_smt_output(&quoted, "");
        assert_eq!(parsed.reason_unknown.as_deref(), Some(symbol));
        assert!(parsed.non_response_lines.is_empty());
        assert!(
            stored_smt_result(&quoted, ExecutionStatus::Unsat, Some(parsed)).is_trusted_success()
        );
    }

    let invalid = [
        "sat\n(:reason-unknown\nsat\n(error \"oops\")\n)",
        "unsat\n(:reason-unknown\n(error \"oops\")\n)",
        "unknown\n(:reason-unknown incomplete extra)",
        "unknown\n(:reason-unknown \"memout\n\")",
        "unknown\n(:reason-unknown (incomplete (theory x)))",
        "unknown\n(:reason-unknown whatever)",
    ];
    for transcript in invalid {
        let parsed = parse_smt_output(transcript, "");
        assert!(
            parsed.reason_unknown.is_none(),
            "invalid reason block stored a value: {transcript:?}"
        );
        assert!(
            parsed
                .non_response_lines
                .iter()
                .any(|line| line.contains("(:reason-unknown")),
            "invalid reason block was not recorded for {transcript:?}: {:?}",
            parsed.non_response_lines
        );
        let result = stored_smt_result(transcript, ExecutionStatus::Failure, Some(parsed));
        assert!(!result.is_trusted_success());
    }

    let trusted_control = stored_smt_result(
        "unsat",
        ExecutionStatus::Unsat,
        Some(parse_smt_output("unsat", "")),
    );
    assert!(trusted_control.is_trusted_success());

    let spaced_error = parse_smt_output("( error \"x\")", "");
    assert!(
        !stored_smt_result(
            "( error \"x\")",
            ExecutionStatus::Failure,
            Some(spaced_error)
        )
        .is_trusted_success()
    );

    let unsolicited_model = parse_smt_output("unsat\n(model (x Int))", "");
    assert!(!unsolicited_model.non_response_lines.is_empty());
    assert!(
        !stored_smt_result(
            "unsat\n(model (x Int))",
            ExecutionStatus::Failure,
            Some(unsolicited_model)
        )
        .is_trusted_success()
    );
}

#[test]
fn a_stored_status_that_contradicts_the_transcript_is_untrusted() {
    let smt = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Smt),
        status: ExecutionStatus::Unsat,
        stdout: "sat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("sat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!smt.is_trusted_success());

    let lean = lean_result_with_cache(
        "sat",
        "",
        ExecutionStatus::Unsat,
        parse_lean_output("sat", ""),
    );
    assert!(!lean.is_trusted_success());

    let kani = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Kani),
        status: ExecutionStatus::Unsat,
        stdout: "sat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(!kani.is_trusted_success());
}

#[test]
fn a_kani_nonzero_exit_is_untrusted() {
    for exit_code in [Some(1), None] {
        let result = ExecutionResult::from_fields(ExecutionResultFields {
            plan: sample_plan(CommandKind::Kani),
            status: ExecutionStatus::Success,
            stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
            stderr: String::new(),
            exit_code,
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        });
        assert!(
            !result.is_trusted_success(),
            "Kani must refuse exit code {exit_code:?}"
        );
    }
    let control = ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_plan(CommandKind::Kani),
        status: ExecutionStatus::Success,
        stdout: "VERIFICATION:- SUCCESSFUL\n".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert!(control.is_trusted_success());
}

#[test]
fn diagnostics_are_regenerated_from_the_transcript() {
    struct CachedLeanRunner {
        stdout: String,
        stderr: String,
        cache: LeanOutput,
    }
    impl VerifierRunner for CachedLeanRunner {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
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
                    stdout: self.stdout.clone(),
                    stderr: self.stderr.clone(),
                    exit_code: Some(0),
                    backend_version: None,
                    smt_output: None,
                    lean_output: Some(self.cache.clone()),
                    artifact_digest_at_execution: digest,
                    output_truncated: false,
                }),
            }
        }
    }

    let obligation = test_obligation();
    let bundle = ObligationBundle::new("report", Origin::new("crate", "item")).with(obligation);
    let diagnostics_root = common::fixture::claim_unique("transcript-diagnostics", |id| {
        std::env::temp_dir().join(format!(
            "karpal-verify-u17-diagnostics-{}-{id}",
            std::process::id()
        ))
    });
    let layout = ArtifactLayout::new(diagnostics_root.path());
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "Mod",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should build");

    let stale_cache = CachedLeanRunner {
        stdout: String::new(),
        stderr: String::new(),
        cache: parse_lean_output("KarpalVerify.lean:1:1: error: theorem alpha failed", ""),
    };
    let report = execute_report(&bundle, &artifacts, &stale_cache);
    let module = report.lean_module.as_ref().expect("Lean module report");
    assert!(module.diagnostics.is_empty());
    assert!(module.theorem_failures.is_empty());
    assert!(
        !module
            .result
            .as_ref()
            .expect("module result")
            .is_trusted_success()
    );
    assert!(!report.is_success());

    let stale_clean_cache = CachedLeanRunner {
        stdout: r#"{"severity":"error","message":"theorem alpha failed"}"#.into(),
        stderr: String::new(),
        cache: parse_lean_output("", ""),
    };
    let report = execute_report(&bundle, &artifacts, &stale_clean_cache);
    let module = report.lean_module.as_ref().expect("Lean module report");
    assert_eq!(module.diagnostics, vec!["theorem alpha failed".to_string()]);
    assert!(
        !module
            .result
            .as_ref()
            .expect("module result")
            .is_trusted_success()
    );
    assert!(!report.is_success());
}

#[cfg(unix)]
fn bound_plans_for(obligation: &Obligation) -> (InvocationPlan, InvocationPlan, InvocationPlan) {
    let _data = sh::acquire();
    let tool = legacy_tool("exit 0\n");
    let bundle =
        ObligationBundle::new("bound", Origin::new("crate", "item")).with(obligation.clone());
    let layout = ArtifactLayout::new(tool.with_extension("bound"));
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "Bound",
        &SmtConfig::default(),
        &LeanConfig::new(tool.to_str().expect("fixture path is UTF-8")),
    )
    .expect("bound artifacts should be written");
    let smt = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Smt)
        .expect("SMT plan should exist")
        .clone();
    let kani = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Kani)
        .expect("Kani plan should exist")
        .clone();
    let lean = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    sh::cleanup();
    (smt, kani, lean)
}

#[cfg(unix)]
fn truncated_result(
    kind: CommandKind,
    plan: InvocationPlan,
    status: ExecutionStatus,
    stdout: String,
    output_truncated: bool,
) -> ExecutionResult {
    let stderr = String::new();
    let digest = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned());
    ExecutionResult::from_fields(ExecutionResultFields {
        plan,
        status,
        smt_output: (kind == CommandKind::Smt).then(|| parse_smt_output(&stdout, &stderr)),
        lean_output: (kind == CommandKind::Lean).then(|| parse_lean_output(&stdout, &stderr)),
        stdout,
        stderr,
        exit_code: Some(0),
        backend_version: None,
        artifact_digest_at_execution: digest,
        output_truncated,
    })
}

#[cfg(unix)]
#[test]
fn a_truncated_transcript_is_never_trusted() {
    let obligation = test_obligation();
    let (smt_plan, kani_plan, lean_plan) = bound_plans_for(&obligation);
    let cap = OUTPUT_CAP;

    let mut smt_late = vec![b' '; cap - 6];
    smt_late.extend_from_slice(b"unsat\n");
    smt_late.extend_from_slice(b"sat\n");
    let retained = String::from_utf8_lossy(&smt_late[..cap]).into_owned();
    assert_eq!(retained.len(), cap);
    let result = truncated_result(
        CommandKind::Smt,
        smt_plan.clone(),
        ExecutionStatus::Unsat,
        retained,
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    let mut smt_mid = vec![b' '; cap - 5];
    smt_mid.extend_from_slice(b"unsat");
    smt_mid.extend_from_slice(b"xyz\n");
    let retained = String::from_utf8_lossy(&smt_mid[..cap]).into_owned();
    assert_eq!(retained.len(), cap);
    let result = truncated_result(
        CommandKind::Smt,
        smt_plan.clone(),
        ExecutionStatus::Unsat,
        retained,
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    let mut lean_late = vec![b' '; cap];
    lean_late.extend_from_slice(b"warning: uses sorry\n");
    let retained = String::from_utf8_lossy(&lean_late[..cap]).into_owned();
    assert_eq!(retained.len(), cap);
    let result = truncated_result(
        CommandKind::Lean,
        lean_plan.clone(),
        ExecutionStatus::Success,
        retained,
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    let mut kani_late = vec![b' '; cap - 25];
    kani_late.extend_from_slice(b"VERIFICATION:- SUCCESSFUL");
    kani_late.extend_from_slice(b"\nVERIFICATION:- FAILED\n");
    let retained = String::from_utf8_lossy(&kani_late[..cap]).into_owned();
    assert_eq!(retained.len(), cap);
    let result = truncated_result(
        CommandKind::Kani,
        kani_plan.clone(),
        ExecutionStatus::Success,
        retained,
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    let mut split = vec![b' '; cap - 1];
    split.extend_from_slice("α".as_bytes());
    let retained = String::from_utf8_lossy(&split[..cap]).into_owned();
    assert_eq!(retained.len(), OUTPUT_CAP + 2);
    let result = truncated_result(
        CommandKind::Smt,
        smt_plan,
        ExecutionStatus::Failure,
        retained,
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );
}

#[cfg(unix)]
#[test]
fn opaque_rows_keep_smt_and_lean_bindings_and_truncation_stays_untrusted() {
    let _data = sh::acquire();
    let opaque =
        Obligation::associativity("opaque_law", Origin::new("crate", "item"), Sort::Int, "op");
    let bundle =
        ObligationBundle::new("opaque_bound", Origin::new("crate", "item")).with(opaque.clone());
    let pid = std::process::id();
    let root = common::fixture::claim_unique("transcript-opaque", |id| {
        let base = format!("karpal-verify-transcript-opaque-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    });
    let tool = legacy_tool("printf 'unsat\n'\nexit 0\n");
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "Bound",
        &SmtConfig::default(),
        &LeanConfig::new(tool.to_str().expect("fixture path UTF-8")),
    )
    .expect("opaque artifacts should be written");
    assert!(batch.plan(CommandKind::Kani, 0).is_none());
    assert!(batch.record(ArtifactKind::Kani, 0).is_none());
    let smt_plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan exists")
        .clone();
    assert_eq!(
        smt_plan.binding.as_ref().expect("SMT bound").position(),
        Some(0)
    );
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan exists");
    assert_eq!(
        lean_plan
            .binding
            .as_ref()
            .expect("Lean bound")
            .statement_digests(),
        [opaque.digest().expect("valid digest")].as_slice()
    );
    let result = truncated_result(
        CommandKind::Smt,
        smt_plan,
        ExecutionStatus::Unsat,
        "unsat\n".into(),
        true,
    );
    assert!(result.output_truncated);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &opaque),
        Err(TrustError::Unobserved),
        "synthetic truncation is unobserved"
    );
    sh::cleanup();
}

#[test]
fn strict_transcript_outcomes_preserve_valid_controls() {
    let valid = r#"{"severity":"info","message":"ok"}"#;
    let parsed = parse_lean_output(valid, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.diagnostics.len(), 1);

    let json_error = r#"{"severity":"error","message":"failed"}"#;
    let parsed = parse_lean_output(json_error, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 1);

    for bad in [
        r#"{"severity":"info","message":"ok","pos":-}"#,
        "\u{00a0}{\"severity\":\"info\",\"message\":\"ok\"}",
        r#"{"severity":"info","message":"ok","p":{"k":0,"k":1}}"#,
        "\u{feff}{\"severity\":\"error\",\"message\":\"failed\"}",
        r#"[{"severity":"error","message":"failed"}]"#,
    ] {
        let parsed = parse_lean_output(bad, "");
        assert!(
            parsed.malformed_count() > 0,
            "strict candidate must be malformed: {bad:?}"
        );
        assert!(
            parsed.error_count() > 0,
            "strict candidate must count as an error: {bad:?}"
        );
        assert!(parsed.diagnostics.is_empty(), "{bad:?}");
    }

    let multiline = parse_smt_output("unsat\n(:reason-unknown\ntimeout\n)", "");
    assert_eq!(multiline.reason_unknown, None);
    assert!(!multiline.non_response_lines.is_empty());
    assert!(matches!(multiline.verdict(), SmtVerdict::Untrusted(_)));
    let single = parse_smt_output("unsat\r\n(:reason-unknown timeout)\r\n", "");
    assert_eq!(single.reason_unknown.as_deref(), Some("timeout"));
    assert!(single.non_response_lines.is_empty());
    assert!(matches!(single.verdict(), SmtVerdict::Unsat));
}
