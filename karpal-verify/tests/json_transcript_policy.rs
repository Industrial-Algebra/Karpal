// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

#[cfg(unix)]
use std::{
    fs,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus, LeanConfig, LocalProcessRunner,
    Obligation, ObligationBundle, Origin, SlotCheck, SmtConfig, Sort, SymbolDeclaration, Term,
    TrustError, VerificationReport, VerificationTier, VerifierRunner, execute_report,
    write_bundle_artifacts,
};
use karpal_verify::{
    json::{JSON_MAX_DEPTH, decode_top_level_string_field_with_work, key_comparison_bound},
    parse_lean_output,
};

#[cfg(unix)]
fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("json-transcript-policy", |id| {
        let base = format!("karpal-verify-json-policy-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = root.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\nset -e\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("tool write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
fn law_obligation() -> Obligation {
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
struct LeanFixture {
    result: ExecutionResult,
    report: VerificationReport,
    obligation: Obligation,
}

#[cfg(unix)]
fn run_lean_line(line: &str, to_stderr: bool) -> LeanFixture {
    let root = temp_dir("lean-line");
    fs::write(root.path().join("lean-output"), format!("{line}\n"))
        .expect("lean fixture output should be written");
    let body = if to_stderr {
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" >&2 || exit $?\nexit 0\n"
    } else {
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" || exit $?\nexit 0\n"
    };
    let tool = write_tool(root.path(), "lean-tool.sh", body);
    let obligation = law_obligation();
    let bundle =
        ObligationBundle::new("policy", Origin::new("crate", "item")).with(obligation.clone());
    let tool_text = tool.to_str().expect("fixture path is UTF-8");
    let mut batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        "M",
        &SmtConfig::new(tool_text),
        &LeanConfig::new(tool_text),
    )
    .expect("artifacts should be written");
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    let plan = batch.plans.first().expect("Lean plan should exist").clone();
    let result = LocalProcessRunner::new().run(&plan);
    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    let line_output = format!("{line}\n");
    let (expected_stdout, expected_stderr) = if to_stderr {
        ("", line_output.as_str())
    } else {
        (line_output.as_str(), "")
    };
    common::execution::assert_lean(
        &result,
        expected_stdout,
        expected_stderr,
        "Lean direct fixture",
    );
    let oracle = common::execution::ReportOracle::fixture_success()
        .require_smt_rows(false)
        .require_kani_rows(false)
        .require_lean_module(true)
        .with_lean(common::execution::LeanExpectation::new(
            expected_stdout,
            expected_stderr,
        ));
    common::execution::assert_report_execution(&report, &oracle, "Lean report fixture");
    LeanFixture {
        result,
        report,
        obligation,
    }
}

#[cfg(unix)]
fn assert_r6_record_fails_closed(line: &str, to_stderr: bool) {
    let fixture = run_lean_line(line, to_stderr);
    assert_eq!(
        fixture.result.status,
        ExecutionStatus::Failure,
        "record {line:?} stderr={to_stderr} must be an error"
    );
    assert!(!fixture.result.is_trusted_success());
    assert!(
        matches!(
            fixture.result.certificate_for(0, &fixture.obligation),
            Err(TrustError::NotChecking)
        ),
        "record {line:?} stderr={to_stderr} direct certificate must be refused, got {:?}",
        fixture.result.certificate_for(0, &fixture.obligation)
    );
    assert!(
        !fixture.report.is_success(),
        "record {line:?} stderr={to_stderr} report must not succeed"
    );
    assert!(
        fixture.report.obligations.iter().all(|row| {
            row.certificate.is_none()
                && row.lean_certificate.is_none()
                && row.kani_certificate.is_none()
        }),
        "record {line:?} stderr={to_stderr} must not mint any row certificate"
    );
    assert!(
        !matches!(fixture.report.module_check(), SlotCheck::Certified(_)),
        "record {line:?} stderr={to_stderr} module must not certify"
    );
    if let Some(module) = &fixture.report.lean_module {
        assert!(module.certificate.is_none());
        if let Some(result) = &module.result {
            assert!(!result.is_trusted_success());
        }
    }
}

#[cfg(unix)]
#[test]
fn json_auxiliary_error_and_sorry_never_certify() {
    let error_record = r#"{"severity":"info","message":"M.lean:5:2: error: type mismatch"}"#;
    let sorry_record = r#"{"severity":"warning","message":"ok","data":"declaration uses sorry"}"#;
    for to_stderr in [false, true] {
        assert_r6_record_fails_closed(error_record, to_stderr);
        let error_fixture = run_lean_line(error_record, to_stderr);
        let error_output = error_fixture
            .result
            .lean_output
            .as_ref()
            .expect("Lean output should be parsed");
        assert_eq!(error_output.error_count(), 1);
        assert_eq!(error_output.malformed_count(), 0);
        assert_eq!(error_output.sorry_count, 0);

        assert_r6_record_fails_closed(sorry_record, to_stderr);
        let sorry_fixture = run_lean_line(sorry_record, to_stderr);
        let sorry_output = sorry_fixture
            .result
            .lean_output
            .as_ref()
            .expect("Lean output should be parsed");
        assert_eq!(sorry_output.sorry_count, 1);
        assert_eq!(sorry_output.error_count(), 0);
        assert_eq!(sorry_output.malformed_count(), 0);
    }

    // Plain-text and ordinary JSON admission controls fail closed too.
    let plain = "sample.lean:4:2: warning: declaration uses 'sorry'";
    assert_r6_record_fails_closed(plain, false);
    assert_r6_record_fails_closed(plain, true);
    let ordinary_json = r#"{"severity":"warning","message":"declaration uses sorry"}"#;
    assert_r6_record_fails_closed(ordinary_json, false);
    assert_r6_record_fails_closed(ordinary_json, true);

    // Ordinary benign info control still certifies directly and in the report.
    let control = run_lean_line(r#"{"severity":"info","message":"ok"}"#, false);
    assert_eq!(control.result.status, ExecutionStatus::Success);
    assert!(control.result.is_trusted_success());
    assert!(
        control
            .result
            .certificate_for(0, &control.obligation)
            .expect("matching identity")
            .is_some()
    );
    assert!(control.report.is_success());
    assert!(matches!(
        control.report.module_check(),
        SlotCheck::Certified(_)
    ));
}

#[test]
fn json_policy_covers_nested_escaped_and_multiline_values_but_not_keys() {
    // Nested auxiliary values are values even though keys are not.
    let nested = parse_lean_output(
        r#"{"severity":"warning","message":"ok","data":{"note":"uses sorry"},"more":[{"text":"sorry"}]}"#,
        "",
    );
    assert_eq!(nested.malformed_count(), 0);
    assert_eq!(nested.error_count(), 0);
    assert_eq!(nested.sorry_count, 1);
    assert_eq!(nested.diagnostics.len(), 1);
    assert_eq!(nested.diagnostics[0].severity, "warning");
    assert_eq!(nested.diagnostics[0].message, "ok");

    // Escaped `sorry` is decoded before policy evaluation.
    let escaped_sorry =
        parse_lean_output(r#"{"severity":"warning","message":"uses \u0073orry"}"#, "");
    assert_eq!(escaped_sorry.malformed_count(), 0);
    assert_eq!(escaped_sorry.error_count(), 0);
    assert_eq!(escaped_sorry.sorry_count, 1);
    assert_eq!(escaped_sorry.diagnostics.len(), 1);

    // Escaped leading error marker gets exactly one synthetic error diagnostic.
    let escaped_error =
        parse_lean_output(r#"{"severity":"info","message":"\u0065rror: failed"}"#, "");
    assert_eq!(escaped_error.malformed_count(), 0);
    assert_eq!(escaped_error.sorry_count, 0);
    assert_eq!(escaped_error.error_count(), 1);
    assert_eq!(escaped_error.diagnostics.len(), 2);
    assert_eq!(
        escaped_error
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == "error")
            .count(),
        1
    );
    assert!(escaped_error.diagnostics.iter().all(|diagnostic| {
        diagnostic.file.is_none()
            && diagnostic.line.is_none()
            && diagnostic.column.is_none()
            && diagnostic.theorem_hits.is_empty()
    }));

    // Decoded multiline values expose a leading marker after a line break and
    // indentation; escaped line breaks cannot hide it.
    let multiline = parse_lean_output(
        r#"{"severity":"warning","message":"ok\n  ERROR: failed"}"#,
        "",
    );
    assert_eq!(multiline.malformed_count(), 0);
    assert_eq!(multiline.sorry_count, 0);
    assert_eq!(multiline.error_count(), 1);
    assert_eq!(multiline.diagnostics.len(), 2);
    assert_eq!(
        multiline
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == "error")
            .count(),
        1
    );
    assert_eq!(multiline.diagnostics[0].severity, "warning");
    assert_eq!(multiline.diagnostics[0].message, "ok\n  ERROR: failed");

    // One physical record sets each policy flag at most once even when many
    // values carry the same admission and marker.
    let aggregate = parse_lean_output(
        r#"{"severity":"warning","message":"ok\n  ERROR: failed","data":["sorry","more sorry",{"note":"sorry"}],"extra":"M.lean:1:2: error: x"}"#,
        "",
    );
    assert_eq!(aggregate.malformed_count(), 0);
    assert_eq!(aggregate.sorry_count, 1);
    assert_eq!(aggregate.error_count(), 1);
    assert_eq!(aggregate.diagnostics.len(), 2);
    assert_eq!(
        aggregate
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == "error")
            .count(),
        1
    );

    // Already-error severity keeps the original error diagnostic without a
    // duplicated synthetic error, and can still record an admission.
    let already_error = parse_lean_output(
        r#"{"severity":"error","message":"error: declaration uses sorry"}"#,
        "",
    );
    assert_eq!(already_error.malformed_count(), 0);
    assert_eq!(already_error.sorry_count, 1);
    assert_eq!(already_error.error_count(), 1);
    assert_eq!(already_error.diagnostics.len(), 1);
    assert_eq!(already_error.diagnostics[0].severity, "error");
    assert_eq!(
        already_error.diagnostics[0].message,
        "error: declaration uses sorry"
    );

    // Auxiliary metadata cannot invent theorem hits or locations; top-level
    // message attribution is preserved for both original and synthetic rows.
    let auxiliary = parse_lean_output(
        r#"{"severity":"warning","message":"ok","data":"sample.lean:12:3: error: theorem law failed sorry"}"#,
        "",
    );
    assert_eq!(auxiliary.malformed_count(), 0);
    assert_eq!(auxiliary.sorry_count, 1);
    assert_eq!(auxiliary.error_count(), 1);
    assert_eq!(auxiliary.diagnostics.len(), 2);
    assert!(auxiliary.theorem_hits.is_empty());
    assert!(auxiliary.standalone_theorem_hits.is_empty());
    assert!(auxiliary.diagnostics.iter().all(|diagnostic| {
        diagnostic.file.is_none()
            && diagnostic.line.is_none()
            && diagnostic.column.is_none()
            && diagnostic.message == "ok"
            && diagnostic.theorem_hits.is_empty()
    }));

    // Benign keys containing both forms never create policy effects; only
    // values (here benign) are evaluated.
    let benign_keys = parse_lean_output(
        r#"{"severity":"info","message":"ok","sorry":"benign","error:":"benign","nested":{"sorry":"benign","error:":"benign"}}"#,
        "",
    );
    assert_eq!(benign_keys.malformed_count(), 0);
    assert_eq!(benign_keys.sorry_count, 0);
    assert_eq!(benign_keys.error_count(), 0);
    assert_eq!(benign_keys.diagnostics.len(), 1);
    assert_eq!(benign_keys.diagnostics[0].severity, "info");
    assert_eq!(benign_keys.diagnostics[0].message, "ok");

    // `: ERROR:` anywhere is also case-insensitively an error marker.
    let embedded = parse_lean_output(
        r#"{"severity":"info","message":"prefix: ERROR: suffix"}"#,
        "",
    );
    assert_eq!(embedded.sorry_count, 0);
    assert_eq!(embedded.error_count(), 1);
    assert_eq!(embedded.malformed_count(), 0);
}

#[test]
fn malformed_json_has_no_partial_policy_effects() {
    let deep = format!(
        r#"{{"severity":"warning","message":"sorry","x":{}0{}}}"#,
        "[".repeat(JSON_MAX_DEPTH),
        "]".repeat(JSON_MAX_DEPTH)
    );
    let malformed_cases = [
        r#"{"severity":"warning","message":"sorry","bad":-}"#.to_string(),
        r#"{"severity":"info","message":"error: failed","s":"\q"}"#.to_string(),
        r#"[{"severity":"warning","message":"sorry"}]"#.to_string(),
        r#"{"severity":"warning","message":"sorry","severity":"info"}"#.to_string(),
        r#"{"severity":"warning","data":"sorry"}"#.to_string(),
        r#"{"message":"error: failed","data":"sorry"}"#.to_string(),
        r#"{"severity":"bogus","message":"error: failed","data":"sorry"}"#.to_string(),
        r#"{"severity":"warning","message":false,"data":"sorry"}"#.to_string(),
        r#"{"severity":false,"message":"error: failed","data":"sorry"}"#.to_string(),
        format!("\u{00a0}{}", r#"{"severity":"warning","message":"sorry"}"#),
        format!("\u{feff}{}", r#"{"severity":"warning","message":"sorry"}"#),
        deep,
    ];
    for candidate in malformed_cases {
        let parsed = parse_lean_output(&candidate, "");
        assert_eq!(
            parsed.malformed_count(),
            1,
            "candidate {candidate:?} must retain one malformed record"
        );
        assert_eq!(parsed.malformed_lines.len(), 1);
        assert_eq!(parsed.error_count(), 1);
        assert_eq!(
            parsed.sorry_count, 0,
            "candidate {candidate:?} must not commit partial admission policy"
        );
        assert!(
            parsed.diagnostics.is_empty(),
            "candidate {candidate:?} must not add synthetic diagnostics: {:?}",
            parsed.diagnostics
        );
        assert!(parsed.theorem_hits.is_empty());
    }

    // Work instrumentation and key-comparison bound remain unchanged.
    let mut wide = String::from(r#"{"severity":"info","message":"ok""#);
    for index in 0..128 {
        wide.push_str(&format!(r#","k{index}":"v{index}""#));
    }
    wide.push('}');
    let (decoded, work) = decode_top_level_string_field_with_work(&wide, "severity");
    assert_eq!(decoded, Ok(Some("info".into())));
    assert_eq!(work.objects.len(), 1);
    assert_eq!(work.objects[0].depth, 1);
    assert_eq!(work.objects[0].key_count, 130);
    assert!(work.objects[0].within_bound());
    assert!(work.objects[0].key_comparisons <= key_comparison_bound(130));

    // Valid top-level selection and attribution controls remain intact.
    let selected = parse_lean_output(
        r#"{"nested":{"severity":"error","message":"wrong"},"severity":"warning","message":"theorem law failed"}"#,
        "",
    );
    assert_eq!(selected.malformed_count(), 0);
    assert_eq!(selected.error_count(), 0);
    assert_eq!(selected.sorry_count, 0);
    assert_eq!(selected.diagnostics.len(), 1);
    assert_eq!(selected.diagnostics[0].severity, "warning");
    assert_eq!(selected.diagnostics[0].message, "theorem law failed");
    assert!(selected.theorem_hits.iter().any(|hit| hit == "law"));

    let valid_error = parse_lean_output(r#"{"severity":"error","message":"failed"}"#, "");
    assert_eq!(valid_error.malformed_count(), 0);
    assert_eq!(valid_error.error_count(), 1);
    assert_eq!(valid_error.diagnostics.len(), 1);
    assert_eq!(valid_error.diagnostics[0].severity, "error");
    assert_eq!(valid_error.diagnostics[0].message, "failed");
}
