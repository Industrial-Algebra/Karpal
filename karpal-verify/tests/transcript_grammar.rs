// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[cfg(unix)]
mod common;

#[cfg(unix)]
use std::sync::atomic::{AtomicUsize, Ordering};

#[cfg(unix)]
use karpal_verify::Sort;
use karpal_verify::{
    CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus, InvocationPlan,
    LeanExport, LeanOutput, LeanTheorem, Obligation, Origin, VerificationTier,
    json::{self, JSON_MAX_DEPTH, JsonRecordError},
    parse_lean_output, parse_smt_output,
};

fn sample_lean_plan() -> InvocationPlan {
    InvocationPlan {
        kind: CommandKind::Lean,
        executable: "lean".into(),
        args: vec!["input.lean".into()],
        working_directory: None,
        input_files: vec!["input.lean".into()],
        obligation_id: None,
        binding: None,
    }
}

fn lean_result_from_parsed(stdout: &str, stderr: &str, parsed: LeanOutput) -> ExecutionResult {
    ExecutionResult::from_fields(ExecutionResultFields {
        plan: sample_lean_plan(),
        status: ExecutionStatus::Success,
        stdout: stdout.into(),
        stderr: stderr.into(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: Some(parsed),
        artifact_digest_at_execution: None,
        output_truncated: false,
    })
}

fn assert_untrusted_lean(stdout: &str, stderr: &str) -> LeanOutput {
    let parsed = parse_lean_output(stdout, stderr);
    let result = lean_result_from_parsed(stdout, stderr, parsed.clone());
    assert!(parsed.error_count() > 0 || parsed.malformed_count() > 0 || parsed.sorry_count > 0);
    assert!(
        !result.is_trusted_success(),
        "transcript must be untrusted: stdout={stdout:?} stderr={stderr:?} parsed={parsed:?}"
    );
    parsed
}

fn json_err_is_malformed(result: Result<Option<String>, JsonRecordError>) -> bool {
    matches!(result, Err(JsonRecordError::Malformed { .. }))
}

fn goal(name: &str) -> Obligation {
    Obligation::for_property::<karpal_proof::IsAssociative>(
        name,
        Origin::new("karpal-verify-tests", "u27"),
        VerificationTier::External,
        karpal_verify::Term::bool(true),
    )
}

fn export_module(module_name: &str, names: &[&str]) -> LeanExport {
    let obligations = names.iter().map(|name| goal(name)).collect::<Vec<_>>();
    karpal_verify::export(module_name, &obligations).expect("lean export")
}

fn theorem<'a>(export: &'a LeanExport, theorem_name: &str) -> &'a LeanTheorem {
    export
        .theorems
        .iter()
        .find(|theorem| theorem.theorem_name == theorem_name)
        .unwrap_or_else(|| panic!("missing theorem {theorem_name} in {:?}", export.theorems))
}

fn locationless_json_error(message: &str) -> String {
    format!(
        "{{\"severity\":\"error\",\"message\":{}}}",
        json::string(message)
    )
}

// 1. Exact number grammar.
#[test]
fn json_rejects_every_malformed_number_production() {
    let wrap = |number: &str| format!(r#"{{"severity":"info","message":"ok","n":{number}}}"#);

    for valid in [
        "0",
        "-0",
        "0.0",
        "-0.5",
        "1",
        "-1",
        "10",
        "1.25",
        "1e2",
        "1E2",
        "1e+2",
        "1e-2",
        "-0.5E-2",
        "1234567890.123456e+10",
    ] {
        assert_eq!(
            json::decode_top_level_string_field(&wrap(valid), "severity"),
            Ok(Some("info".into())),
            "valid number production rejected: {valid}"
        );
    }

    for invalid in [
        "-",
        "--1",
        "+1",
        "+0",
        "01",
        "-01",
        "00",
        "1.",
        ".1",
        "1e",
        "1e+",
        "1e-",
        "1E",
        "1e+-2",
        "NaN",
        "Infinity",
        "-Infinity",
        "0x1",
        "1_0",
        "1abc",
        "1.2.3",
        "1..2",
        "1-2",
    ] {
        assert!(
            json_err_is_malformed(json::decode_top_level_string_field(
                &wrap(invalid),
                "severity"
            )),
            "malformed number accepted: {invalid}"
        );
    }

    let pos_minus = r#"{"severity":"info","message":"ok","pos":-}"#;
    assert!(json_err_is_malformed(json::decode_top_level_string_field(
        pos_minus, "severity"
    )));
    for (stdout, stderr) in [(pos_minus, ""), ("", pos_minus)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 1);
        assert_eq!(parsed.error_count(), 1);
        assert!(parsed.diagnostics.is_empty());
        let result = lean_result_from_parsed(stdout, stderr, parsed);
        assert!(!result.is_trusted_success());
    }

    for (record, label) in [
        (
            r#"{"severity":"info","message":"ok","n":01}"#,
            "leading zero",
        ),
        (
            r#"{"severity":"info","message":"ok","n":-01}"#,
            "signed leading zero",
        ),
        (
            r#"{"severity":"info","message":"ok","n":1e}"#,
            "exponent missing digits",
        ),
        (
            r#"{"severity":"info","message":"ok","n":1e+}"#,
            "exponent sign missing digits",
        ),
        (
            r#"{"severity":"info","message":"ok","n":1abc}"#,
            "number-like run",
        ),
        (
            r#"{"severity":"info","message":"ok","n":1.}"#,
            "empty fraction",
        ),
    ] {
        for (stdout, stderr) in [(record, ""), ("", record)] {
            let parsed = parse_lean_output(stdout, stderr);
            assert_eq!(parsed.malformed_count(), 1, "{label}");
            assert_eq!(parsed.error_count(), 1, "{label}");
            assert!(parsed.diagnostics.is_empty(), "{label}");
            let result = lean_result_from_parsed(stdout, stderr, parsed);
            assert!(!result.is_trusted_success(), "{label}");
        }
    }
}

// 2. Only space, tab, CR and LF are JSON whitespace; both runner streams.
#[test]
fn json_accepts_only_json_whitespace() {
    let base = r#"{"severity":"info","message":"ok"}"#;
    let spaced = " \t\r\n{\r\n\t \"severity\" :\t\"info\" ,\r\n\"message\"\n:\"ok\"\t} \r\n";
    assert_eq!(
        json::decode_top_level_string_field(spaced, "severity"),
        Ok(Some("info".into()))
    );
    let single_line = " \t\r{ \"severity\" : \"info\" , \"message\" : \"ok\" } \t\r";
    for (stdout, stderr) in [(single_line, ""), ("", single_line)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 0);
        assert_eq!(parsed.error_count(), 0);
        assert_eq!(parsed.diagnostics.len(), 1);
        assert!(lean_result_from_parsed(stdout, stderr, parsed).is_trusted_success());
    }

    for whitespace in [
        "\u{00a0}", // NBSP
        "\u{1680}", "\u{2000}", "\u{2003}", "\u{202f}", "\u{205f}", "\u{3000}", "\u{0085}",
    ] {
        let leading = format!("{whitespace}{base}");
        let internal = format!("{{\"severity\":{whitespace}\"info\",\"message\":\"ok\"}}");
        let trailing = format!("{base}{whitespace}");
        for (label, record) in [
            ("leading", &leading),
            ("internal", &internal),
            ("trailing", &trailing),
        ] {
            assert!(
                json_err_is_malformed(json::decode_top_level_string_field(record, "severity")),
                "{label} {whitespace:?} must be rejected"
            );
            let stdout = assert_untrusted_lean(record, "");
            assert_eq!(stdout.malformed_count(), 1, "{label} stdout");
            assert_eq!(stdout.error_count(), 1, "{label} stdout");
            let stderr = assert_untrusted_lean("", record);
            assert_eq!(stderr.malformed_count(), 1, "{label} stderr");
            assert_eq!(stderr.error_count(), 1, "{label} stderr");
        }
    }
}

// 3. Duplicate keys at every depth, including escaped-equivalent spellings.
#[test]
fn json_rejects_duplicate_keys_at_every_depth() {
    for duplicate in [
        r#"{"severity":"info","severity":"error"}"#,
        r#"{"severity":"info","message":"ok","p":{"k":0,"k":1}}"#,
        r#"{"severity":"info","message":"ok","nested":{"deep":{"k":0,"k":1}}}"#,
        r#"{"severity":"info","message":"ok","k":"a","\u006b":"b"}"#,
        r#"{"severity":"info","message":"ok","nested":{"k":"a","\u006b":"b"}}"#,
        r#"{"severity":"info","message":"ok","a":[{"k":1,"k":2}]}"#,
        r#"{"severity":"info","message":"ok","\u0073everity":"error"}"#,
    ] {
        assert_eq!(
            json::decode_top_level_string_field(duplicate, "severity"),
            Err(JsonRecordError::Duplicate),
            "duplicate key accepted: {duplicate}"
        );
        let parsed = assert_untrusted_lean(duplicate, "");
        assert_eq!(parsed.malformed_count(), 1, "{duplicate}");
        assert_eq!(parsed.error_count(), 1, "{duplicate}");
        assert!(parsed.diagnostics.is_empty(), "{duplicate}");
    }

    let same_key_different_objects =
        r#"{"severity":"info","message":"ok","a":{"k":1},"b":{"k":2},"c":[{"k":3},{"k":4}]}"#;
    assert_eq!(
        json::decode_top_level_string_field(same_key_different_objects, "severity"),
        Ok(Some("info".into()))
    );
    let parsed = parse_lean_output(same_key_different_objects, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert!(lean_result_from_parsed(same_key_different_objects, "", parsed).is_trusted_success());
}

// 4. Exact depth boundary and error precedence.
#[test]
fn json_depth_and_errors_are_exact() {
    assert_eq!(JSON_MAX_DEPTH, 64);

    // Primitive root is structurally valid but not a diagnostic object.
    for primitive in ["0", "true", "false", "null", r#""x""#] {
        assert_eq!(
            json::decode_top_level_string_field(primitive, "severity"),
            Err(JsonRecordError::NotDiagnostic),
            "primitive root {primitive}"
        );
    }
    assert_eq!(
        json::decode_top_level_string_field("[]", "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );
    assert_eq!(
        json::decode_top_level_string_field("{}", "severity"),
        Ok(None)
    );

    // Root container is depth 1: 63 nested arrays inside the root object have
    // maximum depth 64; 64 nested arrays reach depth 65.
    let nested_in_object = |arrays: usize| {
        format!(
            r#"{{"severity":"info","message":"ok","v":{}0{}}}"#,
            "[".repeat(arrays),
            "]".repeat(arrays)
        )
    };
    assert_eq!(
        json::decode_top_level_string_field(&nested_in_object(63), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&nested_in_object(64), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );
    let root_array = |arrays: usize| format!("{}0{}", "[".repeat(arrays), "]".repeat(arrays));
    assert_eq!(
        json::decode_top_level_string_field(&root_array(64), "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );
    assert_eq!(
        json::decode_top_level_string_field(&root_array(65), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );
    // Empty containers count once; depth returns to the parent after close.
    let sibling_items = ["[]"; 80].join(",");
    let siblings = format!(r#"{{"severity":"info","message":"ok","s":[{sibling_items}]}}"#);
    assert_eq!(
        json::decode_top_level_string_field(&siblings, "severity"),
        Ok(Some("info".into()))
    );
    // A real empty container at depth 64 is accepted; one deeper is depth 65.
    let empty_nested = |outer_arrays: usize| {
        format!(
            r#"{{"severity":"info","message":"ok","v":{}[]{}"#,
            "[".repeat(outer_arrays),
            "]".repeat(outer_arrays)
        ) + "}"
    };
    assert_eq!(
        json::decode_top_level_string_field(&empty_nested(62), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&empty_nested(63), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );

    let mixed_record = |containers: usize| {
        let mut open = String::new();
        let mut close = String::new();
        for index in 0..containers {
            if index % 2 == 0 {
                open.push_str(r#"{"k":"#);
                close.insert(0, '}');
            } else {
                open.push('[');
                close.insert(0, ']');
            }
        }
        format!(r#"{{"severity":"info","message":"ok","v":{open}0{close}}}"#)
    };
    assert_eq!(
        json::decode_top_level_string_field(&mixed_record(63), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&mixed_record(64), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );

    // Mixed boundary whose deepest container is an object at depth 64/65.
    let object_at_depth = |outer_arrays: usize, object: &str| {
        format!(
            r#"{{"severity":"info","message":"ok","v":{}{object}{}}}"#,
            "[".repeat(outer_arrays),
            "]".repeat(outer_arrays)
        )
    };
    assert_eq!(
        json::decode_top_level_string_field(&object_at_depth(62, r#"{"k":0}"#), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&object_at_depth(62, "{}"), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&object_at_depth(63, r#"{"k":0}"#), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );

    // Sibling containers each reach depth 64 independently; closing one
    // resets depth for the next, including empty-container chains.
    let chain = |outer_arrays: usize, bottom: &str| {
        format!(
            "{}{bottom}{}",
            "[".repeat(outer_arrays),
            "]".repeat(outer_arrays)
        )
    };
    let deep_scalar = chain(63, "0");
    let deep_empty = chain(62, "[]");
    let depth_siblings = format!(
        r#"{{"severity":"info","message":"ok","a":{deep_scalar},"b":{deep_empty},"c":{deep_empty},"d":{deep_scalar}}}"#
    );
    assert_eq!(
        json::decode_top_level_string_field(&depth_siblings, "severity"),
        Ok(Some("info".into()))
    );
    let root_array_depth_siblings = format!("[{},{}]", chain(63, "0"), chain(62, "[]"));
    assert_eq!(
        json::decode_top_level_string_field(&root_array_depth_siblings, "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );

    // Mixed array/object chain whose deepest container is an OBJECT.
    let mixed_object_at_depth = |outer_containers: usize| {
        let mut open = String::new();
        let mut close = String::new();
        for index in 0..outer_containers {
            if index % 2 == 0 {
                open.push('[');
                close.insert(0, ']');
            } else {
                open.push_str(r#"{"k":"#);
                close.insert(0, '}');
            }
        }
        open.push_str(r#"{"deep":0}"#);
        format!(r#"{{"severity":"info","message":"ok","v":{open}{close}}}"#)
    };
    assert_eq!(
        json::decode_top_level_string_field(&mixed_object_at_depth(62), "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(&mixed_object_at_depth(63), "severity"),
        Err(JsonRecordError::DepthExceeded { depth: 65 })
    );

    // Semantic NotDiagnostic is deferred until structural validation finishes.
    assert!(json_err_is_malformed(json::decode_top_level_string_field(
        r#"{"severity":false,"v":-}"#,
        "severity"
    )));
    assert!(matches!(
        json::decode_top_level_string_field(r#"{"severity":false,"v":1.}"#, "severity"),
        Err(JsonRecordError::Malformed { .. })
    ));
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":false,"severity":"ok"}"#, "severity"),
        Err(JsonRecordError::Duplicate)
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":false}"#, "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":false,"v":[1,2]}"#, "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );

    // Structural errors, first left-to-right wins.
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":"info","message":"ok""#, "severity"),
        Err(JsonRecordError::Incomplete)
    );
    assert_eq!(
        json::decode_top_level_string_field(
            r#"{"severity":"info","message":"ok"} extra"#,
            "severity"
        ),
        Err(JsonRecordError::Malformed {
            reason: "trailing text"
        })
    );
    for (malformed, label) in [
        (r#"{"severity" "info"}"#, "missing colon"),
        (r#"{"severity":"\q"}"#, "invalid escape"),
        (r#"{"severity":"\uD83D"}"#, "unpaired high surrogate"),
        (r#"{"severity":"\uDE00"}"#, "unpaired low surrogate"),
        (r#"{"a": tru}"#, "incomplete literal"),
        (r#"{"a": truex}"#, "literal run"),
        (r#"{"a":1,}"#, "trailing object comma"),
        (r#"{"a":[1,]}"#, "trailing array comma"),
        (r#"{"a":1 "b":2}"#, "missing comma"),
        (r#"{"a":1,,"b":2}"#, "empty key"),
        ("\u{feff}{\"severity\":\"info\"}", "initial BOM"),
    ] {
        assert!(
            json_err_is_malformed(json::decode_top_level_string_field(malformed, "severity")),
            "{label} should be Malformed: {malformed:?}"
        );
    }
    assert_eq!(
        json::decode_top_level_string_field("", "severity"),
        Err(JsonRecordError::Incomplete)
    );
    assert_eq!(
        json::decode_top_level_string_field(
            r#"{"severity":"info","message":"\uD83D\uDE00"}"#,
            "message"
        ),
        Ok(Some("😀".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"a":-,"a":1}"#, "severity"),
        Err(JsonRecordError::Malformed {
            reason: "invalid number"
        })
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"a":1,"a":-}"#, "severity"),
        Err(JsonRecordError::Duplicate)
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"a":1}"#, "severity"),
        Ok(None)
    );
    assert!(json_err_is_malformed(json::decode_top_level_string_field(
        r#"{"a":-}"#,
        "severity"
    )));
}

// 5. Runner physical framing: root arrays, bracket locations, BOM and NBSP.
#[test]
fn runner_rejects_root_array_and_bom_candidates() {
    let root_array = r#"[{"severity":"error","message":"failed"}]"#;
    for (stdout, stderr) in [(root_array, ""), ("", root_array)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 1);
        assert_eq!(parsed.error_count(), 1);
        assert!(parsed.diagnostics.is_empty());
        let result = lean_result_from_parsed(stdout, stderr, parsed);
        assert!(!result.is_trusted_success());
    }

    // Plain text cannot preempt a strict JSON object candidate on either stream.
    let object = r#"{"message":"file:1:2: info: ok","severity":"error"}"#;
    for (stdout, stderr) in [(object, ""), ("", object)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 0);
        assert_eq!(parsed.error_count(), 1);
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].severity, "error");
        assert_eq!(parsed.diagnostics[0].message, "file:1:2: info: ok");
        let result = lean_result_from_parsed(stdout, stderr, parsed);
        assert!(!result.is_trusted_success());
    }

    let array_wrapped = format!("[{object}]");
    for (stdout, stderr) in [(array_wrapped.as_str(), ""), ("", array_wrapped.as_str())] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 1);
        assert_eq!(parsed.error_count(), 1);
        assert!(parsed.diagnostics.is_empty());
        let result = lean_result_from_parsed(stdout, stderr, parsed);
        assert!(!result.is_trusted_success());
    }

    // A valid JSON array must not match the bracket-location grammar.
    let deceptive_array = r#"["]:1:2: info: ok",{"severity":"error","message":"failed"}]"#;
    for (stdout, stderr) in [(deceptive_array, ""), ("", deceptive_array)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.malformed_count(), 1);
        assert_eq!(parsed.error_count(), 1);
        assert!(parsed.diagnostics.is_empty());
        assert!(!lean_result_from_parsed(stdout, stderr, parsed).is_trusted_success());
    }

    // Anchored bracket-location controls.
    let bracket = "[path with spaces/file.lean]:12:34: warning: bracket note";
    let parsed = parse_lean_output(bracket, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(
        parsed.diagnostics[0].file.as_deref(),
        Some("[path with spaces/file.lean]")
    );
    assert_eq!(parsed.diagnostics[0].line, Some(12));
    assert_eq!(parsed.diagnostics[0].column, Some(34));
    assert_eq!(parsed.diagnostics[0].severity, "warning");
    assert_eq!(parsed.diagnostics[0].message, "bracket note");

    let bracket_error = "[f]:1:2: error: theorem law_one failed";
    let parsed = parse_lean_output(bracket_error, "");
    assert_eq!(parsed.error_count(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "error");

    for nonmatching in [
        " [f]:1:2: error: failed",
        "[f]:x:2: error: failed",
        "[f]:1:y: error: failed",
        "[f]:1:2:error: failed",
        "[f]:1:2: fatal: failed",
        "[f\"]:1:2: error: failed",
    ] {
        assert!(
            json_err_is_malformed(json::decode_top_level_string_field(nonmatching, "severity"))
                || parse_lean_output(nonmatching, "").malformed_count() == 1
        );
        let parsed = assert_untrusted_lean(nonmatching, "");
        assert_eq!(
            parsed.malformed_count(),
            1,
            "nonmatching bracket {nonmatching:?}"
        );
        assert_eq!(parsed.diagnostics.len(), 0, "{nonmatching:?}");
    }

    // Exact #11 and whitespace before BOM.
    let plain_error = r#"{"severity":"error","message":"failed"}"#;
    let plain = parse_lean_output(plain_error, "");
    assert_eq!(plain.malformed_count(), 0);
    assert_eq!(plain.error_count(), 1);
    assert_eq!(plain.diagnostics.len(), 1);

    for prefixed in [
        format!("\u{feff}{plain_error}"),
        format!(" \u{feff}{plain_error}"),
        format!("\t\u{feff}{plain_error}"),
        format!("\r\u{feff}{plain_error}"),
        format!("\n\u{feff}{plain_error}"),
        format!("\u{00a0}\u{feff}{plain_error}"),
        format!("\u{00a0}{plain_error}"),
        format!("{plain_error}\u{00a0}"),
    ] {
        for (stdout, stderr) in [(prefixed.as_str(), ""), ("", prefixed.as_str())] {
            let parsed = assert_untrusted_lean(stdout, stderr);
            assert_eq!(parsed.malformed_count(), 1, "{prefixed:?}");
            assert_eq!(parsed.error_count(), 1, "{prefixed:?}");
            assert!(parsed.diagnostics.is_empty(), "{prefixed:?}");
        }
    }

    #[cfg(unix)]
    {
        let bom_result = bound_lean_result(
            "printf '\\357\\273\\277{\"severity\":\"error\",\"message\":\"failed\"}\\n'",
        );
        common::execution::assert_lean(
            &bom_result,
            "\u{feff}{\"severity\":\"error\",\"message\":\"failed\"}\n",
            "",
            "BOM Lean fixture",
        );
        assert_eq!(bom_result.status, ExecutionStatus::Failure);
        assert!(!bom_result.is_trusted_success());
        let output = bom_result.lean_output.as_ref().expect("parsed lean output");
        assert_eq!(output.malformed_count(), 1);
        assert_eq!(output.error_count(), 1);
        assert_eq!(
            bom_result.certificate_for(0, &goal("law")),
            Err(karpal_verify::TrustError::NotChecking)
        );
    }
}

// Reviewer follow-up: bracket sorry admissions, unmatched identities,
// synthetic locations/hits, exporter identifier domain and streaming large
// plain transcripts.
#[test]
fn bracket_sorry_and_unmatched_identity_regressions() {
    let bracket_sorry = "[warning: declaration uses sorry]:1:2: info: ok";
    for (stdout, stderr) in [(bracket_sorry, ""), ("", bracket_sorry)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.sorry_count, 1, "stdout={stdout:?} stderr={stderr:?}");
        assert_eq!(parsed.error_count(), 0);
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].severity, "info");
        assert!(
            !lean_result_from_parsed(stdout, stderr, parsed).is_trusted_success(),
            "bracket sorry admission must be untrusted on both streams"
        );
    }
    let bracket_sorry_bare = "[sorry]:1:2: info: ok";
    for (stdout, stderr) in [(bracket_sorry_bare, ""), ("", bracket_sorry_bare)] {
        let parsed = parse_lean_output(stdout, stderr);
        assert_eq!(parsed.sorry_count, 1);
        assert!(!lean_result_from_parsed(stdout, stderr, parsed).is_trusted_success());
    }

    let export_m = export_module("M", &["law-one"]);
    let law_one = theorem(&export_m, "law_one");
    let header = law_one.declaration_start_line;
    let outside = law_one.declaration_end_line + 5;

    for (message, expected_hit) in [
        ("theorem «N».«law_one».", "«N».«law_one»".to_string()),
        ("theorem α.law_one failed", "α.law_one".to_string()),
        ("theorem M.law_one' failed", "M.law_one'".to_string()),
    ] {
        let line = format!("M.lean:{header}:1: error: {message}");
        let parsed = parse_lean_output(&line, "");
        assert_eq!(
            parsed.diagnostics[0].theorem_hits,
            vec![expected_hit.clone()]
        );
        assert_eq!(parsed.theorem_hits, vec![expected_hit]);
        assert!(
            parsed
                .theorem_diagnostics_in_module("M", law_one)
                .is_empty(),
            "well-formed unmatched identity must suppress span fallback: {line:?}"
        );
        assert!(!parsed.has_theorem_failure_in_module("M", law_one));
    }

    // Unquoted Unicode module names match their supplied module witness.
    let export_alpha = export_module("α", &["law-one"]);
    let alpha_law = theorem(&export_alpha, "law_one");
    let alpha_line = locationless_json_error("theorem α.law_one failed");
    let parsed_alpha = parse_lean_output(&alpha_line, "");
    assert_eq!(parsed_alpha.theorem_hits, vec!["α.law_one".to_string()]);
    assert_eq!(
        parsed_alpha
            .theorem_diagnostics_in_module("α", alpha_law)
            .len(),
        1
    );
    assert_eq!(
        parsed_alpha
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        0
    );

    // Exporter-admitted raw module containing « round-trips through diagnostics.
    let export_ab = export_module("A«B", &["law-one"]);
    let ab_law = theorem(&export_ab, "law_one");
    assert_eq!(ab_law.witness_ref("A«B"), "«A«B».«law_one»");
    let ab_diag = locationless_json_error(&format!("theorem {} failed", ab_law.witness_ref("A«B")));
    let parsed_ab = parse_lean_output(&ab_diag, "");
    assert_eq!(parsed_ab.theorem_hits, vec!["«A«B».«law_one»".to_string()]);
    assert_eq!(
        parsed_ab.theorem_diagnostics_in_module("A«B", ab_law).len(),
        1
    );
    assert!(parsed_ab.has_theorem_failure_in_module("A«B", ab_law));
    // Nested closing guillemets remain malformed.
    let malformed_ab = locationless_json_error("theorem ««law_one»» failed");
    let parsed_malformed_ab = parse_lean_output(&malformed_ab, "");
    assert!(parsed_malformed_ab.theorem_hits.is_empty());

    // Synthetic error diagnostics preserve parsed location and hits.
    let plain_warning =
        format!("M.lean:{outside}:1: warning: theorem «M».«law_one» failed: error: nope");
    let parsed_plain_warning = parse_lean_output(&plain_warning, "");
    assert_eq!(parsed_plain_warning.diagnostics.len(), 2);
    assert_eq!(parsed_plain_warning.error_count(), 1);
    for diagnostic in &parsed_plain_warning.diagnostics {
        assert_eq!(diagnostic.file.as_deref(), Some("M.lean"));
        assert_eq!(diagnostic.line, Some(outside));
        assert_eq!(diagnostic.column, Some(1));
        assert_eq!(diagnostic.theorem_hits, vec!["«M».«law_one»".to_string()]);
    }
    assert_eq!(parsed_plain_warning.diagnostics[1].severity, "error");
    assert!(
        parsed_plain_warning
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty()
    );
    assert!(!parsed_plain_warning.has_theorem_failure_in_module("M", law_one));

    let bracket_warning =
        format!("[M.lean]:{outside}:1: warning: theorem «M».«law_one» failed: error: nope");
    let parsed_bracket_warning = parse_lean_output(&bracket_warning, "");
    assert_eq!(parsed_bracket_warning.diagnostics.len(), 2);
    assert_eq!(parsed_bracket_warning.error_count(), 1);
    for diagnostic in &parsed_bracket_warning.diagnostics {
        assert_eq!(diagnostic.file.as_deref(), Some("[M.lean]"));
        assert_eq!(diagnostic.line, Some(outside));
        assert_eq!(diagnostic.column, Some(1));
        assert_eq!(diagnostic.theorem_hits, vec!["«M».«law_one»".to_string()]);
    }
    assert!(
        parsed_bracket_warning
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty()
    );
    assert!(!parsed_bracket_warning.has_theorem_failure_in_module("M", law_one));

    let in_span_warning =
        format!("M.lean:{header}:1: warning: theorem «M».«law_one» failed: error: nope");
    let parsed_in_span = parse_lean_output(&in_span_warning, "");
    assert_eq!(parsed_in_span.diagnostics.len(), 2);
    assert_eq!(
        parsed_in_span
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        2
    );
    assert!(parsed_in_span.has_theorem_failure_in_module("M", law_one));
}

#[test]
fn lean_identifier_suffix_and_letterlike_regressions() {
    let export_m = export_module("M", &["law-one", "law+one"]);
    let law_one = theorem(&export_m, "law_one");
    let law_one_d0 = theorem(&export_m, "law_one__d0");
    let header = law_one.declaration_start_line;

    let unmatched = [
        ("M.law_one!", "M.law_one!"),
        ("M.law_one?", "M.law_one?"),
        ("law_one!", "law_one!"),
        ("«M».law_one?", "«M».law_one?"),
        ("N!.law_one", "N!.law_one"),
        ("℘.law_one", "℘.law_one"),
        ("M.law_one℘", "M.law_one℘"),
        ("wrong?Name", "wrong?Name"),
        ("M.law_one₁", "M.law_one₁"),
        ("M.law_one'", "M.law_one'"),
        ("϶.law_one", "϶.law_one"),
        ("M.law_one϶", "M.law_one϶"),
        ("M.law_one᾽", "M.law_one᾽"),
        ("«϶».«law_one»", "«϶».«law_one»"),
    ];
    for (candidate, expected_hit) in unmatched {
        let message = format!("theorem {candidate} failed");
        for line in [
            locationless_json_error(&message),
            format!("M.lean:{header}:1: error: {message}"),
        ] {
            let parsed = parse_lean_output(&line, "");
            assert_eq!(
                parsed.diagnostics[0].theorem_hits,
                vec![expected_hit.to_string()],
                "{line:?}"
            );
            assert_eq!(
                parsed.theorem_hits,
                vec![expected_hit.to_string()],
                "{line:?}"
            );
            assert!(
                parsed
                    .theorem_diagnostics_in_module("M", law_one)
                    .is_empty(),
                "unmatched identifier must suppress span fallback: {line:?}"
            );
            assert!(
                parsed
                    .theorem_diagnostics_in_module("M", law_one_d0)
                    .is_empty(),
                "{line:?}"
            );
            assert!(!parsed.has_theorem_failure_in_module("M", law_one));
            assert!(!parsed.has_theorem_failure_in_module("M", law_one_d0));
        }
    }

    // Lean's Char.isAlpha/isAlphanum are ASCII-only. Explicit ranges do not
    // make excluded Unicode letters or rest-only subscripts valid bare names.
    for candidate in [
        "λ.law_one",
        "Π.law_one",
        "Σ.law_one",
        "Aλ.law_one",
        "AΠ.law_one",
        "AΣ.law_one",
        "ₐ.law_one",
        "ᵢ.law_one",
        "₁.law_one",
        "中.law_one",
        "M١.law_one",
    ] {
        let parsed = parse_lean_output(
            &locationless_json_error(&format!("theorem {candidate} failed")),
            "",
        );
        assert!(parsed.theorem_hits.is_empty(), "{candidate}");
        assert!(!parsed.has_theorem_failure_in_module("M", law_one));
        assert!(!parsed.has_theorem_failure_in_module("M", law_one_d0));
    }

    let export_coptic = export_module("϶", &["law-one"]);
    let coptic_law = theorem(&export_coptic, "law_one");
    assert_eq!(coptic_law.witness_ref("϶"), "«϶».«law_one»");
    for (candidate, expected_hit) in [
        ("϶.law_one", "϶.law_one"),
        ("«϶».«law_one»", "«϶».«law_one»"),
    ] {
        let message = format!("theorem {candidate} failed");
        for line in [
            locationless_json_error(&message),
            format!("M.lean:{header}:1: error: {message}"),
        ] {
            let parsed = parse_lean_output(&line, "");
            assert_eq!(
                parsed.theorem_hits,
                vec![expected_hit.to_string()],
                "{line:?}"
            );
            assert_eq!(
                parsed.theorem_diagnostics_in_module("϶", coptic_law).len(),
                1,
                "{line:?}"
            );
            assert!(parsed.has_theorem_failure_in_module("϶", coptic_law));
            assert!(
                parsed
                    .theorem_diagnostics_in_module("M", law_one)
                    .is_empty()
            );
        }
    }

    // Positive M.law_one and second allocated name remain matched.
    for (candidate, expected_hit, expected_witness, row) in [
        ("M.law_one", "M.law_one", "«M».«law_one»", 0usize),
        ("«M».«law_one»", "«M».«law_one»", "«M».«law_one»", 0usize),
        (
            "«M».«law_one__d0»",
            "«M».«law_one__d0»",
            "«M».«law_one__d0»",
            1usize,
        ),
    ] {
        let message = format!("theorem {candidate} failed");
        let target = if row == 0 { law_one } else { law_one_d0 };
        let target_line = target.declaration_start_line;
        for line in [
            locationless_json_error(&message),
            format!("M.lean:{target_line}:1: error: {message}"),
        ] {
            let parsed = parse_lean_output(&line, "");
            assert_eq!(
                parsed.diagnostics[0].theorem_hits,
                vec![expected_hit.to_string()],
                "{line:?}"
            );
            assert_eq!(
                parsed.theorem_diagnostics_in_module("M", target).len(),
                1,
                "{line:?}"
            );
            assert!(parsed.has_theorem_failure_in_module("M", target));
            assert_eq!(parsed.theorem_hits, vec![expected_hit.to_string()]);
        }
        assert_eq!(law_one.witness_ref("M"), "«M».«law_one»");
        assert_eq!(law_one_d0.witness_ref("M"), "«M».«law_one__d0»");
        assert!(matches!(
            export_m.theorems[row].theorem_name.as_str(),
            "law_one" | "law_one__d0"
        ));
        let _ = expected_witness;
    }

    // Malformed non-identifier suffix follows the documented fallback rules.
    let malformed_json = locationless_json_error("theorem M.law_one‼ failed");
    let parsed_malformed_json = parse_lean_output(&malformed_json, "");
    assert!(parsed_malformed_json.theorem_hits.is_empty());
    assert!(!parsed_malformed_json.has_theorem_failure_in_module("M", law_one));
    let malformed_located = format!("M.lean:{header}:1: error: theorem M.law_one‼ failed");
    let parsed_malformed_located = parse_lean_output(&malformed_located, "");
    assert!(parsed_malformed_located.theorem_hits.is_empty());
    assert_eq!(
        parsed_malformed_located
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        1,
        "malformed name may use physical-line fallback"
    );

    // Both stored report and evaluated JSON consumers.
    #[cfg(unix)]
    {
        for (candidate, should_match) in [
            ("M.law_one!", false),
            ("M.law_one?", false),
            ("law_one!", false),
            ("N!.law_one", false),
            ("℘.law_one", false),
            ("M.law_one'", false),
            ("϶.law_one", false),
            ("M.law_one϶", false),
            ("M.law_one᾽", false),
            ("«϶».«law_one»", false),
            ("λ.law_one", false),
            ("Π.law_one", false),
            ("Σ.law_one", false),
            ("Aλ.law_one", false),
            ("AΠ.law_one", false),
            ("AΣ.law_one", false),
            ("ₐ.law_one", false),
            ("ᵢ.law_one", false),
            ("₁.law_one", false),
            ("中.law_one", false),
            ("M١.law_one", false),
            ("M.law_one", true),
        ] {
            let line = locationless_json_error(&format!("theorem {candidate} failed"));
            let (report, json_text, _) =
                run_lean_report_fixture(&["law-one", "law+one"], "M", &line);
            let module = report.lean_module.as_ref().expect("module");
            let value: serde_json::Value = serde_json::from_str(&json_text).expect("report json");
            if should_match {
                assert_eq!(module.theorem_failures, vec!["«M».«law_one»".to_string()]);
                assert_eq!(
                    report.obligations[0].lean_diagnostics,
                    vec![format!("theorem {candidate} failed")]
                );
                assert!(report.obligations[1].lean_diagnostics.is_empty());
                assert_eq!(value["lean_module"]["theorem_failures"][0], "«M».«law_one»");
                assert_eq!(
                    value["obligations"][0]["lean_diagnostics"][0],
                    format!("theorem {candidate} failed")
                );
                assert_eq!(value["obligations"][1]["lean_diagnostic_count"], 0);
            } else {
                assert!(
                    module.theorem_failures.is_empty(),
                    "{candidate} must not attribute to M.law_one"
                );
                assert!(report.obligations[0].lean_diagnostics.is_empty());
                assert!(report.obligations[1].lean_diagnostics.is_empty());
                assert!(
                    value["lean_module"]["theorem_failures"]
                        .as_array()
                        .expect("array")
                        .is_empty()
                );
                assert_eq!(value["obligations"][0]["lean_diagnostic_count"], 0);
                assert_eq!(value["obligations"][1]["lean_diagnostic_count"], 0);
            }
        }

        let quoted_lambda = locationless_json_error("theorem «λ».«law_one» failed");
        let (report, json_text, _) = run_lean_report_fixture(&["law-one"], "λ", &quoted_lambda);
        assert_eq!(
            report
                .lean_module
                .as_ref()
                .expect("lambda module")
                .theorem_failures,
            vec!["«λ».«law_one»".to_string()]
        );
        let value: serde_json::Value = serde_json::from_str(&json_text).expect("lambda json");
        assert_eq!(value["lean_module"]["theorem_failures"][0], "«λ».«law_one»");
        assert_eq!(value["obligations"][0]["lean_diagnostic_count"], 1);
    }
}

#[test]
fn large_plain_transcripts_stream_tokens_without_retaining_states() {
    let a_text = "a ".repeat(karpal_verify::OUTPUT_CAP / 2);
    assert_eq!(a_text.len(), karpal_verify::OUTPUT_CAP);
    let parsed_a = parse_lean_output(&a_text, "");
    assert_eq!(parsed_a.error_count(), 0);
    assert_eq!(parsed_a.sorry_count, 0);
    assert!(parsed_a.theorem_hits.is_empty());
    assert!(parsed_a.diagnostics.is_empty());

    let underscore_text = "_ ".repeat(karpal_verify::OUTPUT_CAP / 2);
    let parsed_underscore = parse_lean_output(&underscore_text, "");
    assert_eq!(parsed_underscore.error_count(), 0);
    assert_eq!(parsed_underscore.sorry_count, 0);
    assert_eq!(parsed_underscore.theorem_hits, vec!["_".to_string()]);

    let repeated_lines = "_\n".repeat(karpal_verify::OUTPUT_CAP / 2);
    assert_eq!(repeated_lines.len(), karpal_verify::OUTPUT_CAP);
    let both_streams = parse_lean_output(&repeated_lines, &repeated_lines);
    assert_eq!(both_streams.theorem_hits, vec!["_".to_string()]);
    assert_eq!(both_streams.standalone_theorem_hits, vec!["_".to_string()]);
    assert!(both_streams.diagnostics.is_empty());
    assert_eq!(both_streams.error_count(), 0);
    assert_eq!(both_streams.sorry_count, 0);
}

#[test]
fn repeated_line_hits_deduplicate_with_provenance() {
    let repeated_diag = "M.lean:5:1: error: theorem «M».«law_one» failed\n".repeat(256);
    let diagnostics = parse_lean_output(&repeated_diag, "");
    assert_eq!(diagnostics.diagnostics.len(), 256);
    assert_eq!(diagnostics.error_count(), 256);
    assert_eq!(diagnostics.theorem_hits, vec!["«M».«law_one»".to_string()]);
    assert!(diagnostics.standalone_theorem_hits.is_empty());

    let repeated_standalone = "theorem «M».«law_one» failed\n".repeat(256);
    let standalone = parse_lean_output(&repeated_standalone, "");
    assert!(standalone.diagnostics.is_empty());
    assert_eq!(standalone.theorem_hits, vec!["«M».«law_one»".to_string()]);
    assert_eq!(
        standalone.standalone_theorem_hits,
        vec!["«M».«law_one»".to_string()]
    );

    let mixed = format!("{repeated_diag}{repeated_standalone}");
    let both = parse_lean_output(&mixed, "");
    assert_eq!(both.diagnostics.len(), 256);
    assert_eq!(both.theorem_hits, vec!["«M».«law_one»".to_string()]);
    assert_eq!(
        both.standalone_theorem_hits,
        vec!["«M».«law_one»".to_string()]
    );
}

// 6. Exact R5 deep record returns bounded untrusted data in a 2 MiB child
// thread; only unguarded recursion aborts the child process.
#[test]
fn json_depth_is_bounded_without_process_abort() {
    let exe = std::env::current_exe().expect("current test binary");
    let output = std::process::Command::new(exe)
        .arg("--exact")
        .arg("json_depth_child_probe")
        .arg("--nocapture")
        .env("KARPAL_VERIFY_U27_DEEP_CHILD", "1")
        .output()
        .expect("spawn deep-record child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "deep-record child failed/aborted: status={:?}\nstdout={stdout}\nstderr={stderr}",
        output.status
    );
    assert!(
        stdout
            .contains("U27_DEEP_CHILD_COMPLETED malformed=1 errors=1 diagnostics=0 trusted=false"),
        "deep-record child did not complete the semantic assertions:\nstdout={stdout}\nstderr={stderr}"
    );
}

#[test]
fn json_depth_child_probe() {
    if std::env::var_os("KARPAL_VERIFY_U27_DEEP_CHILD").is_none() {
        return;
    }
    let depth = 16_384usize;
    let record = format!(
        r#"{{"severity":"info","message":"ok","v":{}0{}}}"#,
        "[".repeat(depth),
        "]".repeat(depth)
    );
    assert_eq!(record.len(), 32_808);
    let handle = std::thread::Builder::new()
        .name("u27-deep-record".into())
        .stack_size(2 * 1024 * 1024)
        .spawn(move || {
            let parsed = parse_lean_output(&record, "");
            let trusted = lean_result_from_parsed(&record, "", parsed.clone()).is_trusted_success();
            (
                parsed.malformed_count(),
                parsed.error_count(),
                parsed.diagnostics.len(),
                trusted,
            )
        })
        .expect("spawn 2 MiB thread");
    let (malformed, errors, diagnostics, trusted) = handle.join().expect("join 2 MiB thread");
    assert_eq!(malformed, 1);
    assert_eq!(errors, 1);
    assert_eq!(diagnostics, 0);
    assert!(!trusted);
    println!(
        "U27_DEEP_CHILD_COMPLETED malformed={malformed} errors={errors} diagnostics={diagnostics} trusted={trusted}"
    );
}

// 7. Deterministic key-comparison work bound, no wall clock.
#[test]
fn duplicate_key_work_is_deterministic_and_linear() {
    let wide_fixture = {
        let mut raw = String::from(r#"{"severity": "info", "message": "ok""#);
        for index in 0..9000 {
            raw.push_str(&format!(", \"{index}\": 0"));
        }
        raw.push_str("}\n");
        raw
    };
    assert_eq!(wide_fixture.len(), 97_928);
    let (decoded, work) = json::decode_top_level_string_field_with_work(&wide_fixture, "severity");
    assert_eq!(decoded, Ok(Some("info".into())));
    assert_eq!(work.objects.len(), 1);
    let root = work.objects[0];
    assert_eq!(root.depth, 1);
    assert_eq!(root.key_count, 9002);
    assert!(root.key_comparisons > 0);
    assert!(
        root.key_comparisons <= 4 * root.key_count * 14 + 8,
        "comparisons {} exceeded deterministic bound",
        root.key_comparisons
    );
    assert!(root.within_bound());
    let parsed = parse_lean_output(&wide_fixture, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(json::key_comparison_bound(usize::MAX), usize::MAX);

    let nested_fixture = {
        let mut raw = String::from(r#"{"severity":"info","message":"ok","wide":{"#);
        for index in 0..9000 {
            if index > 0 {
                raw.push(',');
            }
            raw.push_str(&format!("\"{index}\":{index}"));
        }
        raw.push_str("}}");
        raw
    };
    let (decoded, work) =
        json::decode_top_level_string_field_with_work(&nested_fixture, "severity");
    assert_eq!(decoded, Ok(Some("info".into())));
    assert_eq!(work.objects.len(), 2);
    let nested = work
        .objects
        .iter()
        .find(|object| object.key_count == 9000)
        .expect("nested 9000-key object work");
    assert_eq!(nested.depth, 2);
    assert!(nested.within_bound(), "{nested:?}");
    assert!(nested.key_comparisons > 0);
    let root = work
        .objects
        .iter()
        .find(|object| object.key_count == 3)
        .expect("root work");
    assert_eq!(root.depth, 1);
    assert!(root.within_bound(), "{root:?}");
    assert!(work.objects.iter().all(|object| object.within_bound()));
    let parsed = parse_lean_output(&nested_fixture, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.diagnostics.len(), 1);
}

// 8. SMT reason blocks are one raw physical line checked before trimming.
#[test]
fn smt_reason_rejects_raw_newlines_before_trimming() {
    let exact = "unsat\n(:reason-unknown\ntimeout\n)";
    let parsed = parse_smt_output(exact, "");
    assert_eq!(parsed.reason_unknown, None);
    assert!(!parsed.non_response_lines.is_empty());
    assert!(matches!(
        parsed.verdict(),
        karpal_verify::SmtVerdict::Untrusted(_)
    ));

    let mut separators = vec!["\r", "\n", "\r\n"];
    separators.sort();
    for separator in separators {
        let invalid = [
            format!("unsat\n(:reason-unknown{separator}timeout)"),
            format!("unsat\n(:reason-unknown timeout{separator})"),
            format!("unsat\n(:reason-unknown{separator}\"timeout\")"),
            format!("unsat\n(:reason-unknown \"timeout\"{separator})"),
            format!("unsat\n(:reason-unknown \"time{separator}out\")"),
            format!("unsat\n(:reason-unknown time{separator}out)"),
        ];
        for transcript in invalid {
            let parsed = parse_smt_output(&transcript, "");
            assert_eq!(
                parsed.reason_unknown, None,
                "separator {separator:?} accepted in {transcript:?}"
            );
            assert!(
                !parsed.non_response_lines.is_empty(),
                "no non-response evidence for {transcript:?}"
            );
            assert!(
                matches!(parsed.verdict(), karpal_verify::SmtVerdict::Untrusted(_)),
                "transcript not untrusted: {transcript:?}"
            );
        }
    }

    for symbol in karpal_verify::runner::SMT_REASON_UNKNOWN_VALUES {
        for transcript in [
            format!("unsat\n(:reason-unknown {symbol})"),
            format!("unsat\n(:reason-unknown \"{symbol}\")"),
            format!("unsat\r\n(:reason-unknown {symbol})\r\n"),
            format!("unsat\r\n(:reason-unknown \"{symbol}\")\r\n"),
        ] {
            let parsed = parse_smt_output(&transcript, "");
            assert_eq!(
                parsed.reason_unknown.as_deref(),
                Some(symbol),
                "valid single-line block rejected: {transcript:?}"
            );
            assert!(parsed.non_response_lines.is_empty(), "{transcript:?}");
            assert!(
                !matches!(parsed.verdict(), karpal_verify::SmtVerdict::Untrusted(_)),
                "{transcript:?}"
            );
        }
    }

    let outside_crlf = "unsat\r\n";
    let parsed = parse_smt_output(outside_crlf, "");
    assert_eq!(parsed.status, Some(ExecutionStatus::Unsat));
    assert!(parsed.non_response_lines.is_empty());

    let sat_reason = "unsat\n(:reason-unknown sat)";
    let parsed = parse_smt_output(sat_reason, "");
    assert_eq!(parsed.reason_unknown, None);
    assert!(!parsed.non_response_lines.is_empty());
    assert!(matches!(
        parsed.verdict(),
        karpal_verify::SmtVerdict::Untrusted(_)
    ));
}

// 9. Raw parser hits and context-resolved quote/module-aware attribution.
#[test]
fn quoted_theorem_diagnostics_are_quote_and_module_aware() {
    let export_m = export_module("M", &["law-one", "law+one"]);
    assert_eq!(export_m.theorems[0].obligation_name, "law-one");
    assert_eq!(export_m.theorems[0].theorem_name, "law_one");
    assert_eq!(export_m.theorems[1].obligation_name, "law+one");
    assert_eq!(export_m.theorems[1].theorem_name, "law_one__d0");
    assert_eq!(export_m.theorems[0].witness_ref("M"), "«M».«law_one»");
    let law_one = theorem(&export_m, "law_one");
    let law_one_d0 = theorem(&export_m, "law_one__d0");
    assert!(law_one.declaration_start_line >= 1);
    assert!(law_one.declaration_end_line > law_one.declaration_start_line);
    assert!(law_one_d0.declaration_start_line > law_one.declaration_end_line);

    // Exact JSON error input, parser-level hits and context-relative M.
    let unqualified = locationless_json_error("theorem «law_one» failed");
    let parsed = parse_lean_output(&unqualified, "");
    assert_eq!(parsed.malformed_count(), 0);
    assert_eq!(parsed.error_count(), 1);
    assert_eq!(parsed.diagnostics.len(), 1);
    let diagnostic = &parsed.diagnostics[0];
    assert_eq!(diagnostic.line, None);
    assert_eq!(diagnostic.theorem_hits, vec!["«law_one»".to_string()]);
    assert_eq!(parsed.theorem_hits, vec!["«law_one»".to_string()]);
    assert_eq!(parsed.theorem_diagnostics_in_module("M", law_one).len(), 1);
    assert_eq!(
        parsed.theorem_diagnostics_in_module("M", law_one_d0).len(),
        0
    );
    assert!(parsed.has_theorem_failure_in_module("M", law_one));
    assert!(!parsed.has_theorem_failure_in_module("M", law_one_d0));
    // Unqualified is context-relative: the same metadata resolves under N too.
    assert_eq!(parsed.theorem_diagnostics_in_module("N", law_one).len(), 1);

    let export_n = export_module("N", &["law-one", "law+one"]);
    let n_law_one = theorem(&export_n, "law_one");
    assert_eq!(n_law_one.witness_ref("N"), "«N».«law_one»");
    assert_eq!(
        parsed.theorem_diagnostics_in_module("N", n_law_one).len(),
        1
    );

    // Law+one allocated name matches only the second theorem.
    let second = locationless_json_error("theorem «law_one__d0» failed");
    let parsed_second = parse_lean_output(&second, "");
    assert_eq!(
        parsed_second.theorem_hits,
        vec!["«law_one__d0»".to_string()]
    );
    assert_eq!(
        parsed_second
            .theorem_diagnostics_in_module("M", law_one_d0)
            .len(),
        1
    );
    assert_eq!(
        parsed_second
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        0
    );
    // Raw obligation names are not allocated theorem identities.
    for raw in ["law-one", "law+one"] {
        let raw_diag = locationless_json_error(&format!("theorem «{raw}» failed"));
        let parsed_raw = parse_lean_output(&raw_diag, "");
        assert_eq!(
            parsed_raw.theorem_hits,
            vec![format!("«{raw}»")],
            "raw hit spelling"
        );
        assert!(
            parsed_raw
                .theorem_diagnostics_in_module("M", law_one)
                .is_empty()
        );
        assert!(
            parsed_raw
                .theorem_diagnostics_in_module("M", law_one_d0)
                .is_empty()
        );
    }

    // Qualified M matches M and rejects N and conflicting spans.
    let qualified_m = locationless_json_error("theorem «M».«law_one» failed");
    let parsed_q = parse_lean_output(&qualified_m, "");
    assert_eq!(
        parsed_q.diagnostics[0].theorem_hits,
        vec!["«M».«law_one»".to_string()]
    );
    assert_eq!(parsed_q.theorem_hits, vec!["«M».«law_one»".to_string()]);
    assert_eq!(
        parsed_q.theorem_diagnostics_in_module("M", law_one).len(),
        1
    );
    assert_eq!(
        parsed_q.theorem_diagnostics_in_module("N", n_law_one).len(),
        0
    );
    assert!(parsed_q.has_theorem_failure_in_module("M", law_one));
    assert!(!parsed_q.has_theorem_failure_in_module("N", n_law_one));

    let unquoted_qualified = locationless_json_error("theorem M.law_one failed");
    let parsed_uq = parse_lean_output(&unquoted_qualified, "");
    assert_eq!(
        parsed_uq.diagnostics[0].theorem_hits,
        vec!["M.law_one".to_string()]
    );
    assert_eq!(parsed_uq.theorem_hits, vec!["M.law_one".to_string()]);
    assert_eq!(
        parsed_uq.theorem_diagnostics_in_module("M", law_one).len(),
        1
    );
    assert_eq!(
        parsed_uq
            .theorem_diagnostics_in_module("N", n_law_one)
            .len(),
        0
    );

    let conflicting_span = format!(
        "M.lean:{}:1: error: theorem «M».«law_one» failed",
        law_one.declaration_end_line + 50
    );
    let parsed_conflict = parse_lean_output(&conflicting_span, "");
    assert_eq!(
        parsed_conflict.diagnostics[0].theorem_hits,
        vec!["«M».«law_one»".to_string()]
    );
    assert!(
        parsed_conflict
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty(),
        "conflicting physical span must reject qualified attribution"
    );
    assert!(
        !parsed_conflict.has_theorem_failure_in_module("M", law_one),
        "conflicting physical span must reject aggregate failure attribution"
    );
    let matching_span = format!(
        "M.lean:{}:1: error: theorem «M».«law_one» failed",
        law_one.declaration_start_line
    );
    let parsed_matching = parse_lean_output(&matching_span, "");
    assert_eq!(
        parsed_matching
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        1
    );

    // Qualified quoted module with a dot and space keeps component boundaries.
    let export_abc = export_module("A.B C", &["law-one"]);
    let abc_law = &export_abc.theorems[0];
    assert_eq!(abc_law.witness_ref("A.B C"), "«A.B C».«law_one»");
    let abc_diag = locationless_json_error("theorem «A.B C».«law_one» failed");
    let parsed_abc = parse_lean_output(&abc_diag, "");
    assert_eq!(
        parsed_abc.theorem_hits,
        vec!["«A.B C».«law_one»".to_string()]
    );
    assert_eq!(
        parsed_abc
            .theorem_diagnostics_in_module("A.B C", abc_law)
            .len(),
        1
    );
    assert_eq!(
        parsed_abc.theorem_diagnostics_in_module("M", law_one).len(),
        0
    );
    // A single quoted component containing a dot is not a qualified witness.
    let single_component = locationless_json_error("theorem «M.law_one» failed");
    let parsed_single = parse_lean_output(&single_component, "");
    assert_eq!(parsed_single.theorem_hits, vec!["«M.law_one»".to_string()]);
    assert_eq!(
        parsed_single
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        0
    );

    // Quoted whitespace / internal-token negatives do not create bare hits.
    for (message, expected) in [
        ("theorem «x law_one y» failed", "«x law_one y»"),
        ("theorem «pre_law_one_post» failed", "«pre_law_one_post»"),
        ("theorem «x M.law_one y» failed", "«x M.law_one y»"),
    ] {
        let json_error = locationless_json_error(message);
        let parsed_neg = parse_lean_output(&json_error, "");
        assert_eq!(
            parsed_neg.diagnostics[0].theorem_hits,
            vec![expected.to_string()],
            "message {message:?}"
        );
        assert!(
            !parsed_neg.diagnostics[0]
                .theorem_hits
                .iter()
                .any(|hit| hit == "law_one" || hit == "M.law_one"),
            "spurious bare hit for {message:?}"
        );
        assert!(
            parsed_neg
                .theorem_diagnostics_in_module("M", law_one)
                .is_empty()
        );
        assert!(
            parsed_neg
                .theorem_diagnostics_in_module("M", law_one_d0)
                .is_empty()
        );
    }

    // Exact per-diagnostic and aggregate hits for two JSON lines.
    let two_lines = format!(
        "{}\n{}",
        locationless_json_error("theorem «law_one» failed"),
        locationless_json_error("theorem «M».«law_one» failed")
    );
    let parsed_two = parse_lean_output(&two_lines, "");
    assert_eq!(parsed_two.diagnostics.len(), 2);
    assert_eq!(
        parsed_two.diagnostics[0].theorem_hits,
        vec!["«law_one»".to_string()]
    );
    assert_eq!(
        parsed_two.diagnostics[1].theorem_hits,
        vec!["«M».«law_one»".to_string()]
    );
    let mut expected_aggregate = vec!["«M».«law_one»".to_string(), "«law_one»".to_string()];
    expected_aggregate.sort();
    assert_eq!(parsed_two.theorem_hits, expected_aggregate);

    // Physical spans: header/proof/outside/wrong theorem, fallback rules.
    let header_line = law_one.declaration_start_line;
    let proof_line = law_one.declaration_end_line;
    let outside_line = law_one_d0.declaration_end_line + 5;
    let plain_header = format!("M.lean:{header_line}:1: error: type mismatch");
    let parsed_header = parse_lean_output(&plain_header, "");
    assert!(parsed_header.diagnostics[0].theorem_hits.is_empty());
    assert_eq!(
        parsed_header
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        1
    );
    assert_eq!(
        parsed_header
            .theorem_diagnostics_in_module("M", law_one_d0)
            .len(),
        0
    );
    let plain_proof = format!("M.lean:{proof_line}:1: error: type mismatch");
    let parsed_proof = parse_lean_output(&plain_proof, "");
    assert_eq!(
        parsed_proof
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        1
    );
    let plain_outside = format!("M.lean:{outside_line}:1: error: type mismatch");
    let parsed_outside = parse_lean_output(&plain_outside, "");
    assert!(
        parsed_outside
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty()
    );
    assert!(
        parsed_outside
            .theorem_diagnostics_in_module("M", law_one_d0)
            .is_empty()
    );
    let wrong_span = format!(
        "M.lean:{}:1: error: type mismatch",
        law_one_d0.declaration_start_line
    );
    let parsed_wrong_span = parse_lean_output(&wrong_span, "");
    assert!(
        parsed_wrong_span
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty()
    );
    assert_eq!(
        parsed_wrong_span
            .theorem_diagnostics_in_module("M", law_one_d0)
            .len(),
        1
    );

    // A well-formed unmatched name suppresses line fallback; absent or
    // malformed quoted names may still use the documented span fallback.
    let wrong_name = format!("M.lean:{header_line}:1: error: theorem «wrong_name» failed");
    let parsed_wrong_name = parse_lean_output(&wrong_name, "");
    assert_eq!(
        parsed_wrong_name.diagnostics[0].theorem_hits,
        vec!["«wrong_name»".to_string()]
    );
    assert!(
        parsed_wrong_name
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty(),
        "unmatched well-formed name must not fall back to line span"
    );
    let standalone = format!(
        "M.lean:{}:1: error: theorem «M».«law_one» failed\ntheorem «M».«law_one» failed",
        law_one.declaration_end_line + 50
    );
    let parsed_standalone = parse_lean_output(&standalone, "");
    assert!(
        parsed_standalone
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty(),
        "out-of-span diagnostic must not claim span attribution"
    );
    assert!(
        parsed_standalone.has_theorem_failure_in_module("M", law_one),
        "independent standalone theorem hit must survive out-of-span diagnostic"
    );
    let standalone_only = "theorem «M».«law_one» failed";
    let parsed_standalone_only = parse_lean_output(standalone_only, "");
    assert!(parsed_standalone_only.diagnostics.is_empty());
    assert!(
        parsed_standalone_only.has_theorem_failure_in_module("M", law_one),
        "standalone theorem hit must attribute"
    );
    let out_of_span_only = format!(
        "M.lean:{}:1: error: theorem «M».«law_one» failed",
        law_one.declaration_end_line + 50
    );
    let parsed_out_of_span_only = parse_lean_output(&out_of_span_only, "");
    assert!(
        !parsed_out_of_span_only.has_theorem_failure_in_module("M", law_one),
        "out-of-span diagnostic alone must not attribute"
    );

    let malformed_quote = format!("M.lean:{header_line}:1: error: theorem ««law_one»» failed");
    let parsed_malformed_quote = parse_lean_output(&malformed_quote, "");
    assert!(
        parsed_malformed_quote.diagnostics[0]
            .theorem_hits
            .is_empty()
    );
    assert_eq!(
        parsed_malformed_quote
            .theorem_diagnostics_in_module("M", law_one)
            .len(),
        1,
        "malformed quoted name may use physical-line fallback"
    );
    let json_malformed_quote = locationless_json_error("theorem ««law_one»» failed");
    let parsed_json_malformed = parse_lean_output(&json_malformed_quote, "");
    assert!(parsed_json_malformed.diagnostics[0].theorem_hits.is_empty());
    assert!(
        parsed_json_malformed
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty(),
        "locationless JSON supplies no fallback span"
    );
    let json_absent_name = locationless_json_error("type mismatch");
    let parsed_absent = parse_lean_output(&json_absent_name, "");
    assert!(
        parsed_absent
            .theorem_diagnostics_in_module("M", law_one)
            .is_empty()
    );

    // Both report consumers: execute_report stored fields and JSON/Markdown
    // evaluation fields.
    #[cfg(unix)]
    {
        let (report, json_text, markdown) =
            run_lean_report_fixture(&["law-one", "law+one"], "M", &unqualified);
        let module = report.lean_module.as_ref().expect("module report");
        assert_eq!(module.theorem_failures, vec!["«M».«law_one»".to_string()]);
        assert_eq!(
            report.obligations[0].lean_diagnostics,
            vec!["theorem «law_one» failed".to_string()]
        );
        assert!(report.obligations[1].lean_diagnostics.is_empty());
        let json: serde_json::Value = serde_json::from_str(&json_text).expect("valid report json");
        assert_eq!(json["lean_module"]["theorem_failures"][0], "«M».«law_one»");
        assert_eq!(
            json["obligations"][0]["lean_diagnostics"][0],
            "theorem «law_one» failed"
        );
        assert_eq!(json["obligations"][1]["lean_diagnostic_count"], 0);
        assert!(markdown.contains("Lean theorem failures: 1"));
        assert!(!markdown.contains("law_one__d0"));

        let (qualified_report, qualified_json, qualified_markdown) =
            run_lean_report_fixture(&["law-one", "law+one"], "M", &qualified_m);
        assert_eq!(
            qualified_report
                .lean_module
                .as_ref()
                .expect("module")
                .theorem_failures,
            vec!["«M».«law_one»".to_string()]
        );
        let qualified_value: serde_json::Value =
            serde_json::from_str(&qualified_json).expect("qualified json");
        assert_eq!(
            qualified_value["lean_module"]["theorem_failures"][0],
            "«M».«law_one»"
        );
        assert_eq!(
            qualified_value["obligations"][0]["lean_diagnostics"][0],
            "theorem «M».«law_one» failed"
        );
        assert!(qualified_markdown.contains("Lean theorem failures: 1"));

        let (wrong_context_report, wrong_context_json, wrong_context_markdown) =
            run_lean_report_fixture(&["law-one", "law+one"], "N", &qualified_m);
        assert!(
            wrong_context_report
                .lean_module
                .as_ref()
                .expect("module")
                .theorem_failures
                .is_empty(),
            "N context must reject M-qualified witness"
        );
        let wrong_context_value: serde_json::Value =
            serde_json::from_str(&wrong_context_json).expect("wrong context json");
        assert!(
            wrong_context_value["obligations"][0]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
        assert!(wrong_context_markdown.contains("Lean theorem failures: 0"));

        let second = locationless_json_error("theorem «M».«law_one__d0» failed");
        let (second_report, second_json, second_markdown) =
            run_lean_report_fixture(&["law-one", "law+one"], "M", &second);
        let module = second_report.lean_module.as_ref().expect("module report");
        assert_eq!(
            module.theorem_failures,
            vec!["«M».«law_one__d0»".to_string()]
        );
        assert!(second_report.obligations[0].lean_diagnostics.is_empty());
        assert_eq!(
            second_report.obligations[1].lean_diagnostics,
            vec!["theorem «M».«law_one__d0» failed".to_string()]
        );
        assert_eq!(second_report.success_count(), 0);
        assert_eq!(second_report.failure_count(), 2);
        assert_eq!(second_report.executed_count(), 2);
        assert_eq!(second_report.unrun_count(), 0);
        let second_value: serde_json::Value =
            serde_json::from_str(&second_json).expect("second theorem json");
        assert_eq!(
            second_value["lean_module"]["theorem_failures"][0],
            "«M».«law_one__d0»"
        );
        assert_eq!(second_value["lean_module"]["theorem_failure_count"], 1);
        assert_eq!(
            second_value["obligations"][0]["lean_theorem_ref"],
            "«M».«law_one»"
        );
        assert_eq!(
            second_value["obligations"][1]["lean_theorem_ref"],
            "«M».«law_one__d0»"
        );
        assert_eq!(second_value["obligations"][0]["outcome"], "failed");
        assert_eq!(second_value["obligations"][1]["outcome"], "failed");
        assert_eq!(second_value["obligations"][0]["lean"]["outcome"], "failed");
        assert_eq!(second_value["obligations"][1]["lean"]["outcome"], "failed");
        assert_eq!(second_value["obligations"][0]["lean_diagnostic_count"], 0);
        assert!(
            second_value["obligations"][0]["lean_diagnostics"]
                .as_array()
                .expect("array")
                .is_empty()
        );
        assert_eq!(second_value["obligations"][1]["lean_diagnostic_count"], 1);
        assert_eq!(
            second_value["obligations"][1]["lean_diagnostics"][0],
            "theorem «M».«law_one__d0» failed"
        );
        assert!(second_markdown.contains("Lean theorem failures: 1"));
    }
}

// 10. Plain text, valid JSON controls, genuine bound fixture and deadline
// precedence (the deterministic Lean hook cases live in runner.rs).
#[test]
fn strict_parser_preserves_plain_text_and_deadline_precedence() {
    let plain = parse_lean_output("sample.lean:4:2: error: unknown identifier", "");
    assert_eq!(plain.malformed_count(), 0);
    assert_eq!(plain.error_count(), 1);
    assert_eq!(plain.diagnostics[0].line, Some(4));
    assert_eq!(plain.diagnostics[0].column, Some(2));
    assert_eq!(plain.diagnostics[0].severity, "error");

    let warning = parse_lean_output("sample.lean:4:2: warning: declaration uses lemma", "");
    assert_eq!(warning.error_count(), 0);
    assert_eq!(warning.sorry_count, 0);

    let json_info = r#"{"severity":"info","message":"ok"}"#;
    let parsed_info = parse_lean_output(json_info, "");
    assert_eq!(parsed_info.malformed_count(), 0);
    assert_eq!(parsed_info.error_count(), 0);
    assert_eq!(parsed_info.diagnostics.len(), 1);
    assert!(
        lean_result_from_parsed(json_info, "", parsed_info).is_trusted_success(),
        "clean valid JSON is a trusted control"
    );

    let json_error = locationless_json_error("failed");
    let parsed_error = parse_lean_output(&json_error, "");
    assert_eq!(parsed_error.malformed_count(), 0);
    assert_eq!(parsed_error.error_count(), 1);
    assert!(!lean_result_from_parsed(&json_error, "", parsed_error).is_trusted_success());

    let json_sorry = r#"{"severity":"warning","message":"uses \u0073orry"}"#;
    let parsed_sorry = parse_lean_output(json_sorry, "");
    assert_eq!(parsed_sorry.sorry_count, 1);
    assert!(!lean_result_from_parsed(json_sorry, "", parsed_sorry).is_trusted_success());

    #[cfg(unix)]
    {
        let plain_result =
            bound_lean_result("printf '%s\\n' 'sample.lean:4:2: error: unknown identifier'");
        common::execution::assert_lean(
            &plain_result,
            "sample.lean:4:2: error: unknown identifier\n",
            "",
            "plain error Lean fixture",
        );
        assert_eq!(plain_result.status, ExecutionStatus::Failure);
        assert!(!plain_result.is_trusted_success());
        assert_eq!(
            plain_result
                .lean_output
                .as_ref()
                .expect("parsed lean output")
                .error_count(),
            1
        );
        assert_eq!(
            plain_result.certificate_for(0, &goal("law")),
            Err(karpal_verify::TrustError::NotChecking)
        );

        let clean_result =
            bound_lean_result("printf '%s\\n' '{\"severity\":\"info\",\"message\":\"ok\"}'");
        common::execution::assert_lean(
            &clean_result,
            "{\"severity\":\"info\",\"message\":\"ok\"}\n",
            "",
            "clean JSON Lean fixture",
        );
        common::execution::assert_trusted_success(&clean_result, "clean JSON Lean fixture");
        assert_eq!(clean_result.status, ExecutionStatus::Success);
        assert!(clean_result.is_trusted_success());
        assert!(
            clean_result
                .lean_output
                .as_ref()
                .expect("parsed lean output")
                .malformed_lines
                .is_empty()
        );
        assert!(
            matches!(clean_result.certificate_for(0, &goal("law")), Ok(Some(_))),
            "matching bound obligation must yield a positive certificate"
        );

        let malformed_result =
            bound_lean_result("printf '%s\\n' '[{\"severity\":\"error\",\"message\":\"failed\"}]'");
        common::execution::assert_lean(
            &malformed_result,
            "[{\"severity\":\"error\",\"message\":\"failed\"}]\n",
            "",
            "malformed array Lean fixture",
        );
        assert_eq!(malformed_result.status, ExecutionStatus::Failure);
        assert!(!malformed_result.is_trusted_success());
        assert_eq!(
            malformed_result
                .lean_output
                .as_ref()
                .expect("parsed lean output")
                .malformed_count(),
            1
        );
        assert_eq!(
            malformed_result.certificate_for(0, &goal("law")),
            Err(karpal_verify::TrustError::NotChecking)
        );

        for (body, stdout, stderr) in [
            (
                "printf '%s\\n' '[warning: declaration uses sorry]:1:2: info: ok'",
                "[warning: declaration uses sorry]:1:2: info: ok\n",
                "",
            ),
            (
                "printf '%s\\n' '[warning: declaration uses sorry]:1:2: info: ok' >&2",
                "",
                "[warning: declaration uses sorry]:1:2: info: ok\n",
            ),
        ] {
            let bracket_sorry = bound_lean_result(body);
            common::execution::assert_lean(
                &bracket_sorry,
                stdout,
                stderr,
                "bracket sorry Lean fixture",
            );
            assert_eq!(bracket_sorry.status, ExecutionStatus::Failure);
            assert!(!bracket_sorry.is_trusted_success());
            let output = bracket_sorry
                .lean_output
                .as_ref()
                .expect("parsed lean output");
            assert_eq!(output.sorry_count, 1);
            assert_eq!(
                bracket_sorry.certificate_for(0, &goal("law")),
                Err(karpal_verify::TrustError::NotChecking)
            );
        }

        for record in [
            r#"{"severity":"info","message":"ok","n":01}"#,
            r#"{"severity":"info","message":"ok","n":-01}"#,
            r#"{"severity":"info","message":"ok","n":1e}"#,
            r#"{"severity":"info","message":"ok","n":1e+}"#,
            r#"{"severity":"info","message":"ok","n":1abc}"#,
        ] {
            for redirect in ["", " >&2"] {
                let body = if redirect.is_empty() {
                    "cat \"${0%/*}/lean-output\" || exit $?"
                } else {
                    "cat \"${0%/*}/lean-output\" >&2 || exit $?"
                };
                let result = bound_lean_result_with_payload(body, &format!("{record}\n"));
                let output = format!("{record}\n");
                let (stdout, stderr) = if redirect.is_empty() {
                    (output.as_str(), "")
                } else {
                    ("", output.as_str())
                };
                common::execution::assert_lean(
                    &result,
                    stdout,
                    stderr,
                    "malformed number Lean fixture",
                );
                assert_eq!(result.status, ExecutionStatus::Failure, "{record}");
                assert!(!result.is_trusted_success(), "{record}");
                let output = result.lean_output.as_ref().expect("parsed lean output");
                assert_eq!(output.malformed_count(), 1, "{record}");
                assert_eq!(output.error_count(), 1, "{record}");
                assert_eq!(
                    result.certificate_for(0, &goal("law")),
                    Err(karpal_verify::TrustError::NotChecking),
                    "{record}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------- fixtures

#[cfg(unix)]
static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);

#[cfg(unix)]
struct TempRoot(common::fixture::OwnedFixtureDir);

#[cfg(unix)]
impl TempRoot {
    fn new(label: &str) -> Self {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let root = common::fixture::claim_unique("transcript_grammar", |attempt| {
            let base = format!("karpal-verify-u27-{label}-{pid}-{id}");
            std::env::temp_dir().join(common::fixture::candidate_name(&base, attempt))
        });
        Self(root)
    }

    fn path(&self) -> &std::path::Path {
        self.0.path()
    }
}

#[cfg(unix)]
fn write_tool(root: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    use std::{fs, io::Write};
    fs::create_dir_all(root).expect("tool dir");
    let path = root.join(name);
    let mut file = fs::File::create(&path).expect("tool create");
    write!(
        file,
        "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}\n"
    )
    .expect("tool write");
    drop(file);
    let mut permissions = fs::metadata(&path).expect("meta").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
fn bound_lean_result(lean_body: &str) -> ExecutionResult {
    bound_lean_result_inner(lean_body, None)
}

#[cfg(unix)]
fn bound_lean_result_with_payload(lean_body: &str, payload: &str) -> ExecutionResult {
    bound_lean_result_inner(lean_body, Some(payload))
}

#[cfg(unix)]
fn bound_lean_result_inner(lean_body: &str, payload: Option<&str>) -> ExecutionResult {
    use karpal_verify::{
        ArtifactLayout, LeanConfig, LocalProcessRunner, ObligationBundle, SmtConfig,
        VerifierRunner, write_bundle_artifacts,
    };
    let root = TempRoot::new("bound");
    let smt_tool = write_tool(
        root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0",
    );
    let lean_tool = write_tool(
        root.path(),
        "lean-tool.sh",
        &format!("cat \"$1\" >/dev/null || exit $?\n{lean_body}\nexit 0"),
    );
    if let Some(payload) = payload {
        std::fs::write(lean_tool.with_file_name("lean-output"), payload)
            .expect("lean fixture payload should be written");
    }
    let origin = Origin::new("karpal-verify-tests", "u27");
    let obligation = goal("law");
    let bundle = ObligationBundle::new("u27", origin).with(obligation);
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        "M",
        &SmtConfig::new(smt_tool.to_str().expect("smt path")),
        &LeanConfig::new(lean_tool.to_str().expect("lean path")),
    )
    .expect("bound artifacts");
    let plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("lean module plan")
        .clone();
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(
        result.exit_code,
        Some(0),
        "Lean fixture must read its input and exit cleanly: {:?}",
        result.stderr
    );
    result
}

#[cfg(unix)]
fn run_lean_report_fixture(
    names: &[&str],
    module: &str,
    lean_output_line: &str,
) -> (karpal_verify::VerificationReport, String, String) {
    use karpal_verify::{
        ArtifactLayout, LeanConfig, LocalProcessRunner, ObligationBundle, SmtConfig,
        execute_report, write_bundle_artifacts,
    };
    let root = TempRoot::new("report");
    let smt_tool = write_tool(
        root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0",
    );
    let lean_tool = write_tool(
        root.path(),
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" || exit $?\nexit 0",
    );
    std::fs::write(
        lean_tool.with_file_name("lean-output"),
        format!("{lean_output_line}\n"),
    )
    .expect("lean report fixture payload should be written");
    let origin = Origin::new("karpal-verify-tests", "u27");
    let mut bundle = ObligationBundle::new("u27", origin.clone());
    for name in names {
        bundle = bundle.with(Obligation::associativity(
            *name,
            origin.clone(),
            Sort::Int,
            "combine",
        ));
    }
    let artifacts = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        module,
        &SmtConfig::new(smt_tool.to_str().expect("smt path")),
        &LeanConfig::new(lean_tool.to_str().expect("lean path")),
    )
    .expect("report artifacts");
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let expected_stdout = format!("{lean_output_line}\n");
    let lean_trusted =
        common::execution::lean_expected_status(&expected_stdout, "") == ExecutionStatus::Success;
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
        .with_lean(
            common::execution::LeanExpectation::exact(&expected_stdout).trusted(lean_trusted),
        );
    common::execution::assert_report_execution(&report, &oracle, "fixture report");
    let json = report.to_json();
    let markdown = report.to_markdown();
    (report, json, markdown)
}
