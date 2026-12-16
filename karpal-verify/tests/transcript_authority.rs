// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

#[cfg(unix)]
use karpal_verify::LocalProcessRunner;
use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan, LeanConfig,
    LeanDiagnostic, LeanOutput, Obligation, ObligationBundle, Origin, SmtConfig, SmtOutput,
    SmtVerdict, Sort, VerifierRunner, parse_lean_output, parse_smt_output, write_bundle_artifacts,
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
        output_truncated: false,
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
            sorry_count: 0,
            malformed_lines: Vec::new(),
        }),
        artifact_digest_at_execution: None,
        output_truncated: false,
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
        binding: None,
    }
}

#[cfg(unix)]
fn run_script(kind: CommandKind, script: &str) -> ExecutionResult {
    let _data = sh::acquire();
    let tool = sh::sh_tool(script);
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
    let tool = sh::sh_tool(script);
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
    Obligation::associativity("law", Origin::new("crate", "item"), Sort::Int, "op")
}

fn stored_smt_result(
    stdout: &str,
    status: ExecutionStatus,
    smt_output: Option<SmtOutput>,
) -> ExecutionResult {
    ExecutionResult {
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
    }
}

#[cfg(unix)]
#[test]
fn fixtures_are_written_once_and_spawn_through_a_stable_interpreter() {
    let _data = sh::acquire();
    for _ in 0..40 {
        let tool = sh::sh_tool("printf 'unsat\\n'\nexit 0\n");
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
        output_truncated: false,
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
        output_truncated: false,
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
        output_truncated: false,
    };
    assert!(!kani.is_trusted_success());
}

#[cfg(unix)]
#[test]
fn a_status_keyword_with_trailing_text_is_not_a_response() {
    let result = run_script(
        CommandKind::Smt,
        "printf 'sat ; prior result\\nunsat\\n'\nexit 0\n",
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
    for script in [
        "printf 'sat\\n(model\\nunsat\\n)\\n'\nexit 0\n",
        "printf 'sat\\n(model\\n(unsat))\\n'\nexit 0\n",
    ] {
        let result = run_script(CommandKind::Smt, script);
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
    assert_eq!(result.status, ExecutionStatus::Failure);
    let output = result
        .smt_output
        .as_ref()
        .expect("SMT output should be parsed");
    assert_eq!(output.non_response_lines, vec!["unsupported ; diagnostic"]);
    assert!(!result.is_trusted_success());
}

#[test]
fn a_stored_parse_that_disagrees_with_the_transcript_is_ignored() {
    let stored_unsat = stored_smt_result(
        "sat",
        ExecutionStatus::Unsat,
        Some(parse_smt_output("unsat", "")),
    );
    assert!(!stored_unsat.is_trusted_success());

    let without_stored_parse = stored_smt_result("sat", ExecutionStatus::Unsat, None);
    assert!(!without_stored_parse.is_trusted_success());

    // The converse: a trusted transcript is trusted even when the stored parse
    // disagrees or is absent, because the decision recomputes from the transcript.
    let trusted_with_stale_parse = stored_smt_result(
        "unsat",
        ExecutionStatus::Unsat,
        Some(parse_smt_output("sat", "")),
    );
    assert!(trusted_with_stale_parse.is_trusted_success());
    let trusted_without_stored_parse = stored_smt_result("unsat", ExecutionStatus::Unsat, None);
    assert!(trusted_without_stored_parse.is_trusted_success());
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
    assert!(
        result
            .certificate_for(0, &obligation)
            .expect("statement is bound")
            .is_none()
    );
}

#[cfg(unix)]
#[test]
fn an_escaped_sorry_inside_json_is_an_admission() {
    let result = run_script(
        CommandKind::Lean,
        "printf '%s\\n' '{\"severity\":\"warning\",\"message\":\"uses \\u0073orry\"}' >&2\nexit 0\n",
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
fn the_stored_status_guards_are_now_truly_redundant() {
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
    // The decision no longer reads the stored fields in either direction.
    for stored in &stored_parses {
        let result = stored_smt_result("unsat", ExecutionStatus::Unsat, stored.clone());
        assert!(
            result.is_trusted_success(),
            "raw `unsat` transcript is trusted regardless of stored fields"
        );
    }
}
