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
    let evidence = root.to_path_buf();
    fs::create_dir_all(&evidence).expect("fixture evidence dir");
    let path = root.join("comment-aware-smt-fixture");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("python")
        .join("smt_parser.py");
    common::sh::write_committed_python_fixture(&path, "smt-comment-aware", &evidence, &source)
}

#[cfg(unix)]
fn python_records(root: &Path) -> Vec<PathBuf> {
    let mut records: Vec<PathBuf> = fs::read_dir(root)
        .expect("evidence root readable")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.starts_with(common::sh::PYTHON_FIXTURE_RECORD_PREFIX))
                .unwrap_or(false)
        })
        .collect();
    records.sort();
    records
}

#[cfg(unix)]
fn fresh_python_record(root: &Path, before: &[PathBuf], expected_status: i32, label: &str) {
    let after = python_records(root);
    let fresh: Vec<&PathBuf> = after.iter().filter(|path| !before.contains(path)).collect();
    assert_eq!(
        fresh.len(),
        1,
        "{label}: exactly one fresh python record; before={before:?} after={after:?}"
    );
    let text = fs::read_to_string(fresh[0]).expect("fresh record readable");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "{label}: record has first line and status only: {text:?}"
    );
    assert!(
        lines[0].starts_with(common::sh::PYTHON_FIXTURE_FIRST_LINE_RECORD),
        "{label}: first line record: {text:?}"
    );
    assert_eq!(
        lines[1],
        format!("status={expected_status}"),
        "{label}: fresh record intended status"
    );
}

#[cfg(unix)]
fn run_fixture(fixture: &Path, script_path: &Path, expected_status: i32) -> std::process::Output {
    let root = fixture.parent().expect("fixture root");
    let before = python_records(root);
    for attempt in 0..20 {
        match Command::new(fixture).arg(script_path).output() {
            Ok(output) => {
                fresh_python_record(root, &before, expected_status, "run_fixture");
                return output;
            }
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
        Some(3),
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
    let output = run_fixture(fixture, &script_path, 0);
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
    let fixture_evidence = fixture.parent().expect("fixture evidence root");
    let before = python_records(fixture_evidence);
    let result = LocalProcessRunner::new().run(&plan);
    let after = python_records(fixture_evidence);
    let fresh: Vec<&PathBuf> = after.iter().filter(|path| !before.contains(path)).collect();
    assert!(
        !fresh.is_empty(),
        "run_bound_smt: fresh python records for probe and run"
    );
    let mut completed = 0;
    for path in fresh {
        let text = fs::read_to_string(path).expect("fresh record readable");
        let lines: Vec<&str> = text.lines().collect();
        assert!(
            lines[0].starts_with(common::sh::PYTHON_FIXTURE_FIRST_LINE_RECORD),
            "run_bound_smt first line record"
        );
        if lines.len() == 2 {
            assert_eq!(lines[1], "status=0", "run_bound_smt fresh status");
            completed += 1;
        } else {
            // The production version probe may close the probe child once it
            // has read the version line, leaving a truncated probe record.
            assert!(lines.len() == 1, "run_bound_smt record shape: {text:?}");
        }
    }
    assert!(completed >= 1, "run_bound_smt completed status record");
    let attempts = common::sh::attempt_records(fixture_evidence).expect("attempt records");
    assert!(
        attempts
            .iter()
            .any(|line| line.contains("label=probe --version")),
        "run_bound_smt probe attempt recorded: {attempts:?}"
    );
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
        let output = run_fixture(&fixture, &script_path, 3);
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
    let output = run_fixture(&fixture, &commented_only, 0);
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
    let output = run_fixture(&fixture, &unsupported, 3);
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

#[cfg(unix)]
#[test]
fn committed_parser_probe_records_attempt_before_output_and_fresh_record() {
    let root = temp_dir("probe_attempt");
    let fixture = write_fixture(&root);
    let before = python_records(&root);
    let output = loop {
        match Command::new(&fixture).arg("--version").output() {
            Ok(output) => break output,
            Err(error) if error.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(error) => panic!("probe fixture runs: {error}"),
        }
    };
    assert_eq!(
        output.status.code(),
        Some(0),
        "probe exit code: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "karpal-comment-aware-smt-fixture 1\n"
    );
    fresh_python_record(&root, &before, 0, "parser probe");
    let attempts = common::sh::attempt_records(&root).expect("attempt records");
    assert_eq!(
        attempts,
        vec!["attempt: smt-comment-aware ordinal=1 label=probe --version".to_string()],
        "probe attempt recorded before output"
    );
    assert!(!root.join("fixture-failures.log").exists());
}

#[cfg(unix)]
#[test]
fn committed_parser_cannot_pass_without_its_wrapper() {
    let root = temp_dir("parser_direct");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("python")
        .join("smt_parser.py");
    let script = root.join("direct.smt2");
    fs::write(&script, "(set-logic ALL)\n(assert true)\n(check-sat)\n").expect("script");
    let output = Command::new("python3")
        .arg("-B")
        .arg(&source)
        .arg(&script)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .expect("direct parser run");
    assert_eq!(
        output.status.code(),
        Some(97),
        "direct parser refuses without wrapper: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("requires its typed wrapper"),
        "refusal names the wrapper"
    );
    assert!(
        python_records(&root).is_empty(),
        "direct parser leaves no fresh python record"
    );
}
