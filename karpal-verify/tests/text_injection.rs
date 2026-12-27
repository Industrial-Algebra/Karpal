// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

use std::fs;

#[cfg(unix)]
use std::{
    path::{Path, PathBuf},
    process::Command,
};

use karpal_proof::IsAssociative;
#[cfg(unix)]
use karpal_verify::ObligationBundle;
#[cfg(unix)]
use karpal_verify::export_lean_module;
#[cfg(all(unix, feature = "amari"))]
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, ExecutionStatus, LeanConfig, LocalProcessRunner,
    SmtConfig, VerifierRunner, write_bundle_artifacts,
};
use karpal_verify::{
    Obligation, Origin, Term, VerificationTier, export_kani_harness, export_smt_obligation,
};
#[cfg(unix)]
use karpal_verify::{ObligationError, export_smt_bundle};

#[cfg(unix)]
const MALICIOUS_NAME: &str = "law\n(set-logic ALL)\n(assert false)\n(check-sat)\n(exit)";

#[cfg(unix)]
const SMT_FIXTURE: &str = r##"#!/usr/bin/env python3
import sys

def fail(message):
    sys.stderr.write(message + "\n")
    sys.exit(2)

def fx(message):
    sys.stderr.write("fixture-failure: " + message + "\n")
    sys.exit(97)

if len(sys.argv) < 2:
    fx("missing script path")
if sys.argv[-1] in ("--version", "-version"):
    print("karpal-comment-aware-smt-fixture 1")
    sys.exit(0)
script_path = sys.argv[-1]
try:
    with open(script_path, "r", encoding="utf-8") as handle:
        text = handle.read()
except Exception as error:
    fx(str(error))

stripped_lines = []
for line in text.split("\n"):
    out = []
    in_bar = False
    in_string = False
    index = 0
    while index < len(line):
        ch = line[index]
        if in_string:
            out.append(ch)
            if ch == "\\" and index + 1 < len(line):
                index += 1
                out.append(line[index])
            elif ch == '"':
                in_string = False
        elif in_bar:
            out.append(ch)
            if ch == "|":
                in_bar = False
        else:
            if ch == ";":
                break
            if ch == '"':
                in_string = True
                out.append(ch)
            elif ch == "|":
                in_bar = True
                out.append(ch)
            else:
                out.append(ch)
        index += 1
    if in_string or in_bar:
        fail("unterminated literal")
    stripped_lines.append("".join(out))
clean = "\n".join(stripped_lines)

tokens = []
index = 0
while index < len(clean):
    ch = clean[index]
    if ch.isspace():
        index += 1
        continue
    if ch == "(" or ch == ")":
        tokens.append(ch)
        index += 1
        continue
    if ch == "|":
        end = clean.find("|", index + 1)
        if end < 0:
            fail("unterminated quoted symbol")
        tokens.append(clean[index:end + 1])
        index = end + 1
        continue
    if ch == '"':
        end = index + 1
        while end < len(clean):
            if clean[end] == "\\":
                end += 2
                continue
            if clean[end] == '"':
                break
            end += 1
        if end >= len(clean):
            fail("unterminated string")
        tokens.append(clean[index:end + 1])
        index = end + 1
        continue
    end = index
    while end < len(clean) and not clean[end].isspace() and clean[end] not in "()":
        end += 1
    tokens.append(clean[index:end])
    index = end

def parse(position):
    if position >= len(tokens):
        fail("unexpected end of input")
    token = tokens[position]
    if token != "(":
        if token == ")":
            fail("unexpected close paren")
        return token, position + 1
    position += 1
    items = []
    while True:
        if position >= len(tokens):
            fail("unclosed list")
        if tokens[position] == ")":
            return items, position + 1
        item, position = parse(position)
        items.append(item)

expressions = []
position = 0
while position < len(tokens):
    expression, position = parse(position)
    expressions.append(expression)

def boolean_value(expression):
    if expression == "true":
        return True
    if expression == "false":
        return False
    if isinstance(expression, list) and expression:
        head = expression[0]
        if head == "not" and len(expression) == 2:
            return not boolean_value(expression[1])
        if head == "and":
            values = [boolean_value(item) for item in expression[1:]]
            return all(values)
        if head == "or":
            values = [boolean_value(item) for item in expression[1:]]
            return any(values)
    fail("unsupported boolean expression: " + repr(expression))

seen_logic = False
seen_assert = False
all_assertions_true = True
for expression in expressions:
    if not isinstance(expression, list) or not expression:
        fail("unsupported top-level expression")
    head = expression[0]
    if head == "set-logic":
        if len(expression) != 2 or expression[1] != "ALL" or seen_logic:
            fail("unsupported set-logic")
        seen_logic = True
    elif head == "assert":
        if not seen_logic or len(expression) != 2:
            fail("unsupported assert")
        seen_assert = True
        if not boolean_value(expression[1]):
            all_assertions_true = False
    elif head == "check-sat":
        if len(expression) != 1 or not seen_logic or not seen_assert:
            fail("unsupported check-sat")
        if all_assertions_true:
            print("sat")
            print("(model")
            print("  (define-fun x () Int 1)")
            print(")")
        else:
            print("unsat")
        sys.exit(0)
    else:
        fail("unsupported directive: " + repr(head))

fail("missing check-sat")
"##;

fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("text_injection", |id| {
        std::env::temp_dir().join(format!("karpal_verify_text_injection_{label}_{pid}_{id}"))
    })
}

#[cfg(unix)]
#[test]
fn fixture_root_preserves_preexisting_sentinel() {
    if std::env::var_os("KARPAL_FIXTURE_SENTINEL_CHILD").is_some() {
        let label = std::env::var("KARPAL_FIXTURE_SENTINEL_LABEL").expect("sentinel child label");
        let root = temp_dir(&label);
        let owned = root.to_path_buf();
        fs::write(root.join("owned-marker"), b"owned").expect("owned marker should write");
        println!("KARPAL_SENTINEL_OWNED_ROOT={}", owned.display());
        drop(root);
        if common::fixture::cleanup_supported() {
            assert!(
                !owned.exists(),
                "owned fixture root should be removed on drop"
            );
        } else {
            assert!(
                owned.is_dir(),
                "unsupported platforms must preserve the claimed root"
            );
        }
        return;
    }
    common::fixture::verify_preexisting_sentinel_survives(
        "fixture_root_preserves_preexisting_sentinel",
        "sentinel",
        "karpal_verify_text_injection_sentinel_$$_0",
    );
}

#[test]
fn fixture_root_claims_and_cleans_owned_root() {
    let root = temp_dir("control");
    let path = root.to_path_buf();
    assert!(path.is_dir(), "owned root should be created");
    let marker = root.marker_path().to_path_buf();
    assert!(marker.is_file(), "ownership marker should exist");
    assert_eq!(
        fs::read_to_string(&marker).expect("ownership marker readable"),
        root.token()
    );
    fs::write(root.join("owned-file"), b"owned").expect("owned file should write");
    drop(root);
    if common::fixture::cleanup_supported() {
        assert!(!path.exists(), "owned root should be removed on drop");
        assert!(
            !marker.exists(),
            "ownership marker should be removed on drop"
        );
    } else {
        assert!(path.is_dir(), "unsupported platforms must fail closed");
        assert!(marker.is_file(), "ownership marker must be preserved");
    }
}

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "text_injection")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::Emergent,
        conclusion,
    )
}

#[cfg(unix)]
fn is_prohibited_control(ch: char) -> bool {
    matches!(
        ch,
        '\u{0000}'..='\u{001F}'
            | '\u{007F}'..='\u{009F}'
            | '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(unix)]
fn non_comment_directives(script: &str) -> Vec<String> {
    let clean = script
        .split('\n')
        .map(|line| line.split(';').next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut directives = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in clean.chars() {
        match ch {
            '(' => {
                if depth == 0 {
                    current.clear();
                }
                current.push(ch);
                depth += 1;
            }
            ')' => {
                assert!(depth > 0, "unbalanced close paren in:\n{clean}");
                depth -= 1;
                current.push(ch);
                if depth == 0 {
                    directives.push(current.split_whitespace().collect::<Vec<_>>().join(" "));
                    current.clear();
                }
            }
            ch if depth > 0 => current.push(ch),
            _ => {}
        }
    }
    assert_eq!(depth, 0, "unbalanced script:\n{clean}");
    directives
}

#[cfg(unix)]
fn assert_declaration_free_script(script: &str, conclusion: bool) {
    let lines: Vec<&str> = script.split('\n').collect();
    assert_eq!(
        lines.len(),
        8,
        "unexpected physical script lines:\n{script}"
    );
    for line in &lines {
        assert!(
            line.chars().all(|ch| !is_prohibited_control(ch)),
            "raw prohibited character survived in line {line:?}:\n{script}"
        );
    }
    assert!(lines[0].starts_with("; obligation: "));
    assert!(lines[1].starts_with("; property: "));
    assert!(lines[2].starts_with("; origin: "));
    assert_eq!(lines[3], "(set-logic ALL)");
    assert_eq!(lines[4], "; ask the solver for a counterexample to the law");
    let expected_assertion = if conclusion {
        "(assert (not true))"
    } else {
        "(assert (not false))"
    };
    assert_eq!(lines[5], expected_assertion);
    assert_eq!(lines[6], "(check-sat)");
    assert_eq!(lines[7], "(get-model)");
    let expected = vec![
        "(set-logic ALL)".to_string(),
        expected_assertion.to_string(),
        "(check-sat)".to_string(),
        "(get-model)".to_string(),
    ];
    assert_eq!(non_comment_directives(script), expected);
}

#[cfg(unix)]
fn write_fixture(root: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let path = root.join("comment-aware-smt-fixture");
    fs::write(&path, SMT_FIXTURE).expect("fixture write");
    let mut permissions = fs::metadata(&path).expect("fixture metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("fixture chmod");
    path
}

#[cfg(unix)]
fn run_fixture(fixture: &Path, script_path: &Path) -> std::process::Output {
    for attempt in 0..20 {
        match Command::new(fixture).arg(script_path).output() {
            Ok(output) => return output,
            Err(error) if error.raw_os_error() == Some(26) && attempt < 19 => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(error) => panic!("run comment-aware fixture (requires Python 3 on PATH): {error}"),
        }
    }
    unreachable!("fixture retry loop exhausted")
}

#[cfg(unix)]
fn assert_fixture_refusal(output: &std::process::Output, expected_message: &str, label: &str) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "fixture {label} refusal exit code: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        output.stdout,
        b"",
        "fixture {label} refusal must write no stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!("{expected_message}\n"),
        "fixture {label} exact refusal stderr"
    );
}

#[cfg(unix)]
fn evaluate_fixture(fixture: &Path, script: &str, root: &Path, label: &str) -> String {
    let script_path = root.join(format!("{label}.smt2"));
    fs::write(&script_path, script).expect("fixture script write");
    let output = run_fixture(fixture, &script_path);
    assert_eq!(
        output.status.code(),
        Some(0),
        "fixture {label} exit code (stderr={})",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stderr, b"", "fixture {label} stderr");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let status = stdout.lines().next().unwrap_or("").trim();
    let expected_stdout = match status {
        "sat" => "sat\n(model\n  (define-fun x () Int 1)\n)\n",
        "unsat" => "unsat\n",
        other => panic!("unexpected fixture status {other:?}: stdout={stdout:?}"),
    };
    assert_eq!(stdout, expected_stdout, "fixture {label} exact stdout");
    status.to_string()
}

#[cfg(all(unix, feature = "amari"))]
fn run_bound_smt(
    bundle: &karpal_verify::ObligationBundle,
    root: &Path,
    fixture: &Path,
) -> (
    karpal_verify::ExecutionResult,
    karpal_verify::ObligationReport,
    karpal_verify::VerificationReport,
) {
    let batch = write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root),
        "KarpalVerify",
        &SmtConfig::new(fixture.to_str().expect("fixture path utf8")),
        &LeanConfig::default(),
    )
    .expect("bound artifacts write");
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("bound SMT plan")
        .clone();
    let result = LocalProcessRunner::new().run(&plan);
    let obligation = bundle.obligations()[0].clone();
    let certificate = result.certificate_for(0, &obligation).unwrap_or_else(|error| {
        panic!(
            "bound result must be inspectable: {error}; stdout={:?}; stderr={:?}; requires Python 3 on PATH",
            result.stdout, result.stderr
        )
    });
    let artifact_path = batch
        .record(ArtifactKind::Smt, 0)
        .map(|record| record.path.clone());
    let row = karpal_verify::ObligationReport {
        obligation_id: 0,
        obligation: obligation.clone(),
        obligation_name: obligation.name.clone(),
        summary: obligation.summary(),
        artifact_path,
        lean_theorem_ref: None,
        lean_diagnostics: Vec::new(),
        result: Some(result.clone()),
        certificate,
        kani_result: None,
        kani_certificate: None,
        lean_certificate: None,
    };
    let report = karpal_verify::VerificationReport {
        bundle_name: bundle.name.clone(),
        root: root.display().to_string(),
        obligations: vec![row.clone()],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    (result, row, report)
}

#[cfg(unix)]
#[test]
fn comment_aware_fixture_rejects_short_circuit_unsupported_operands() {
    let root = temp_dir("short_circuit_unsupported");
    let fixture = write_fixture(&root);
    for (label, expression) in [
        ("and_false_unsupported", "and false unsupported_atom"),
        ("or_true_unsupported", "or true unsupported_atom"),
        ("and_unsupported_false", "and unsupported_atom false"),
        ("or_unsupported_true", "or unsupported_atom true"),
    ] {
        let script =
            format!("(set-logic ALL)\n(assert ({expression}))\n(check-sat)\n(get-model)\n");
        let script_path = root.join(format!("{label}.smt2"));
        fs::write(&script_path, &script).expect("write unsupported fixture");
        let output = run_fixture(&fixture, &script_path);
        assert_fixture_refusal(
            &output,
            "unsupported boolean expression: 'unsupported_atom'",
            label,
        );
    }
}

#[cfg(unix)]
#[test]
fn smt_metadata_cannot_inject_directives_or_promote_false() {
    let root = temp_dir("smt_injection");
    let fixture = write_fixture(&root);

    let controls = [
        ("malicious_false", MALICIOUS_NAME, false),
        ("malicious_true", MALICIOUS_NAME, true),
        ("ordinary_false", "law", false),
        ("ordinary_true", "law", true),
    ];

    #[cfg(feature = "amari")]
    {
        for (label, name, conclusion) in controls {
            let obligation = goal(name, Term::bool(conclusion));
            let bundle = ObligationBundle::new("bound_bundle", origin()).with(obligation.clone());
            let (result, row, report) = run_bound_smt(&bundle, &root.join(label), &fixture);
            if conclusion {
                common::execution::assert_smt(
                    &result,
                    ExecutionStatus::Unsat,
                    common::execution::SMT_UNSAT,
                    "text injection unsat control",
                );
            } else {
                common::execution::assert_smt(
                    &result,
                    ExecutionStatus::Sat,
                    "sat\n(model\n  (define-fun x () Int 1)\n)\n",
                    "text injection sat control",
                );
            }
            let promotion = karpal_verify::three_tier_report(&bundle, &[], Some(&report));
            assert_eq!(promotion.obligations.len(), 1);
            let entry = &promotion.obligations[0];
            assert_eq!(entry.obligation_name, obligation.name);
            assert_eq!(entry.declared_tier, VerificationTier::Emergent);
            if conclusion {
                assert_eq!(result.status, ExecutionStatus::Unsat, "{label}");
                let certificate = result
                    .certificate_for(0, &obligation)
                    .expect("bound result inspectable")
                    .unwrap_or_else(|| panic!("{label}: true control must carry a certificate"));
                assert_eq!(
                    certificate.backend,
                    <karpal_verify::SmtCertificate as karpal_verify::VerificationBackend>::NAME
                );
                assert_eq!(certificate.obligation, obligation.summary());
                assert_eq!(
                    certificate.obligation_digest,
                    Some(obligation.digest().expect("valid digest"))
                );
                assert_eq!(certificate.artifact_path, row.artifact_path);
                assert_eq!(row.certificate.as_ref(), Some(&certificate));
                assert!(row.succeeded_for(0, &obligation), "{label}");
                assert_eq!(entry.external_success, Some(true), "{label}");
                assert_eq!(entry.evidence_tier, VerificationTier::External, "{label}");
                assert!(entry.is_verified(), "{label}");
            } else {
                assert_eq!(
                    entry.external_success,
                    Some(false),
                    "{label}: status={:?} stdout={:?}",
                    result.status,
                    result.stdout
                );
                assert_eq!(result.status, ExecutionStatus::Sat, "{label}");
                assert!(
                    result
                        .certificate_for(0, &obligation)
                        .expect("bound result inspectable")
                        .is_none(),
                    "{label}: sat must not certify"
                );
                assert!(row.certificate.is_none(), "{label}");
                assert!(!row.succeeded_for(0, &obligation), "{label}");
                assert_eq!(entry.evidence_tier, VerificationTier::Emergent, "{label}");
                assert!(!entry.is_verified(), "{label}");
            }
        }
    }

    for (label, name, conclusion) in controls {
        let obligation = goal(name, Term::bool(conclusion));
        let script = export_smt_obligation(&obligation).expect("valid obligation exports");
        assert_declaration_free_script(&script, conclusion);
        let expected = if conclusion { "unsat" } else { "sat" };
        assert_eq!(
            evaluate_fixture(&fixture, &script, &root, label),
            expected,
            "comment-aware fixture status for {label}"
        );
    }
}

#[cfg(unix)]
#[test]
fn smt_metadata_is_single_line_and_direction_safe() {
    let root = temp_dir("smt_metadata");
    let fixture = write_fixture(&root);

    let commented_only = root.join("commented_only.smt2");
    fs::write(
        &commented_only,
        "; (set-logic ALL)\n; (assert false)\n; (check-sat)\n; (exit)\n(set-logic ALL)\n(assert true)\n(check-sat)\n",
    )
    .expect("commented fixture write");
    let output = run_fixture(&fixture, &commented_only);
    assert_eq!(
        output.status.code(),
        Some(0),
        "comment lines must be ignored; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stderr, b"", "comment lines must write no stderr");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "sat\n(model\n  (define-fun x () Int 1)\n)\n",
        "comment lines exact positive stdout"
    );

    let unsupported = root.join("unsupported.smt2");
    fs::write(
        &unsupported,
        "(set-logic ALL)\n(assert unsupported_atom)\n(check-sat)\n",
    )
    .expect("unsupported fixture write");
    let output = run_fixture(&fixture, &unsupported);
    assert_fixture_refusal(
        &output,
        "unsupported boolean expression: 'unsupported_atom'",
        "unsupported",
    );

    let payloads: &[(&str, &str)] = &[
        (
            "cr",
            "bad\rname\n(set-logic ALL)\n(assert false)\n(check-sat)\n(exit)",
        ),
        (
            "lf",
            "bad\nname\n(set-logic ALL)\n(assert false)\n(check-sat)\n(exit)",
        ),
        ("nel", "bad\u{0085}name"),
        ("del", "bad\u{007F}name"),
        ("c0", "bad\u{0001}name"),
        ("c1", "bad\u{009F}name"),
        ("ls", "bad\u{2028}name"),
        ("ps", "bad\u{2029}name"),
        ("alm", "bad\u{061C}name"),
        ("lrm", "bad\u{200E}name"),
        ("rlm", "bad\u{200F}name"),
        ("lre", "bad\u{202A}name"),
        ("rle", "bad\u{202B}name"),
        ("pdf", "bad\u{202C}name"),
        ("lro", "bad\u{202D}name"),
        ("rlo", "bad\u{202E}name"),
        ("lri", "bad\u{2066}name"),
        ("rli", "bad\u{2067}name"),
        ("fsi", "bad\u{2068}name"),
        ("pdi", "bad\u{2069}name"),
    ];

    for (field, _) in [("property", 0), ("crate", 1), ("item", 2)] {
        for (payload_label, payload) in payloads {
            let mut obligation = goal("law", Term::bool(false));
            match field {
                "property" => obligation.property = payload,
                "crate" => obligation.origin.crate_name = (*payload).to_string(),
                "item" => obligation.origin.item_path = (*payload).to_string(),
                other => panic!("unexpected field {other}"),
            }
            let label = format!("{field}_{payload_label}");
            let single =
                export_smt_obligation(&obligation).expect("malicious metadata field exports");
            assert_declaration_free_script(&single, false);
            assert_eq!(
                evaluate_fixture(&fixture, &single, &root, &format!("{label}_single")),
                "sat",
                "{label}: single export"
            );

            let bundle =
                ObligationBundle::new("metadata_bundle", origin()).with(obligation.clone());
            let scripts = export_smt_bundle(&bundle).expect("malicious bundle exports");
            assert_eq!(scripts.len(), 1);
            assert_declaration_free_script(&scripts[0].1, false);
            assert_eq!(
                evaluate_fixture(&fixture, &scripts[0].1, &root, &format!("{label}_bundle")),
                "sat",
                "{label}: bundle export"
            );
        }
    }

    let ordinary_property = "ordinary λ; π → text";
    let mut ordinary = goal("law_λ;π", Term::bool(false));
    ordinary.property = ordinary_property;
    ordinary.origin = Origin::new("crate;λ", "item;π");
    let script = export_smt_obligation(&ordinary).expect("ordinary unicode/semicolon exports");
    let lines: Vec<&str> = script.split('\n').collect();
    assert_eq!(
        lines.len(),
        8,
        "ordinary metadata stays one line each:\n{script}"
    );
    assert_eq!(lines[0], "; obligation: law_λ;π");
    assert_eq!(lines[1], "; property: ordinary λ; π → text");
    assert_eq!(lines[2], "; origin: crate;λ::item;π [ordinary λ; π → text]");
    assert_declaration_free_script(&script, false);
    assert_eq!(
        evaluate_fixture(&fixture, &script, &root, "ordinary_unicode"),
        "sat"
    );

    for (label, property) in [
        ("property_cr", "line\rbreak"),
        ("property_lf", "line\nbreak"),
    ] {
        let mut obligation = goal("lean_refusal", Term::bool(true));
        obligation.property = property;
        match export_lean_module("KarpalVerify", std::slice::from_ref(&obligation)) {
            Err(ObligationError::UnsupportedExport { backend, reason }) => {
                assert_eq!(backend, "lean", "{label}");
                assert!(reason.contains("line break"), "{label}: {reason}");
            }
            other => panic!("{label}: expected Lean line-break refusal, got {other:?}"),
        }
    }
    for (label, crate_name, item_path) in [
        ("crate_cr", "crate\rbreak", "item"),
        ("crate_lf", "crate\nbreak", "item"),
        ("item_cr", "crate", "item\rbreak"),
        ("item_lf", "crate", "item\nbreak"),
    ] {
        let obligation = Obligation::for_property::<IsAssociative>(
            "lean_refusal",
            Origin::new(crate_name, item_path),
            VerificationTier::External,
            Term::bool(true),
        );
        match export_lean_module("KarpalVerify", std::slice::from_ref(&obligation)) {
            Err(ObligationError::UnsupportedExport { backend, reason }) => {
                assert_eq!(backend, "lean", "{label}");
                assert!(reason.contains("line break"), "{label}: {reason}");
            }
            other => panic!("{label}: expected Lean line-break refusal, got {other:?}"),
        }
    }
}

#[test]
fn valid_backend_output_is_stable() {
    let ordinary_false = goal("law", Term::bool(false));
    assert_eq!(
        export_smt_obligation(&ordinary_false).expect("ordinary SMT exports"),
        "; obligation: law\n\
; property: associativity\n\
; origin: karpal-verify-tests::text_injection [associativity]\n\
(set-logic ALL)\n\
; ask the solver for a counterexample to the law\n\
(assert (not false))\n\
(check-sat)\n\
(get-model)"
    );

    let ordinary_true = goal("law", Term::bool(true));
    assert_eq!(
        export_smt_obligation(&ordinary_true).expect("ordinary true SMT exports"),
        "; obligation: law\n\
; property: associativity\n\
; origin: karpal-verify-tests::text_injection [associativity]\n\
(set-logic ALL)\n\
; ask the solver for a counterexample to the law\n\
(assert (not true))\n\
(check-sat)\n\
(get-model)"
    );

    let harness = export_kani_harness(&ordinary_true).expect("ordinary Kani harness exports");
    assert_eq!(harness.obligation_name, "law");
    assert_eq!(harness.harness_name, "law");
    assert_eq!(
        harness.source,
        concat!(
            "#[kani::proof]\n",
            "fn law() {\n",
            "    // Kani backend skeleton generated from Karpal obligation IR.\n",
            "    // property: associativity\n",
            "    kani::assert(true, \"law\");\n",
            "}\n"
        )
    );
}
