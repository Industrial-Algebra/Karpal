// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[cfg(unix)]
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(unix)]
use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, HasIdentity, InvocationPlan, LeanConfig,
    LeanDiagnostic, LeanOutput, LocalProcessRunner, Obligation, ObligationBundle, Origin,
    SmtConfig, Term, VerificationReport, VerificationSession, VerificationTier, VerifierRunner,
    execute_report, export_lean_bundle_structured, write_bundle_artifacts,
};

use karpal_verify::parse_lean_output;

#[cfg(unix)]
static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

#[cfg(unix)]
struct TempDir(PathBuf);

#[cfg(unix)]
impl TempDir {
    fn new(label: &str) -> Self {
        let base = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        for attempt in 0..1024 {
            let id = base + attempt;
            let root = std::env::temp_dir().join(format!(
                "karpal-verify-diagnostic-source-{label}-{pid}-{id}"
            ));
            match fs::create_dir(&root) {
                Ok(()) => return Self(root),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("diagnostic source temp root {}: {error}", root.display()),
            }
        }
        panic!("could not claim diagnostic source temp root for {label}");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(unix)]
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn two_row_bundle() -> ObligationBundle {
    let origin = Origin::new("karpal-verify-tests", "u38");
    let law = |name: &str| {
        Obligation::for_property::<HasIdentity>(
            name,
            origin.clone(),
            VerificationTier::External,
            Term::bool(true),
        )
    };
    ObligationBundle::new("u38", origin.clone())
        .with(law("alpha"))
        .with(law("beta"))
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
    .expect("fixture tool write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
fn shell_quote(value: &str) -> String {
    value.replace('\'', "'\\''")
}

#[cfg(unix)]
struct Fixture {
    _root: TempDir,
    report: VerificationReport,
    alpha_line: usize,
    alpha_witness: String,
    source_digest: String,
}

#[cfg(unix)]
fn fixture_with_digest<F>(label: &str, make_output: F) -> Fixture
where
    F: FnOnce(usize, usize, &str) -> String,
{
    let root = TempDir::new(label);
    let bundle = two_row_bundle();
    let export = export_lean_bundle_structured("M", &bundle).expect("canonical export");
    let alpha = export
        .theorem_for_obligation("alpha")
        .expect("alpha theorem");
    let beta = export.theorem_for_obligation("beta").expect("beta theorem");
    let alpha_line = alpha.declaration_start_line;
    let beta_line = beta.declaration_start_line;
    let alpha_witness = alpha.witness_ref("M");

    let smt_tool = write_tool(
        root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null\nprintf 'unsat\\n'\nexit 0\n",
    );
    let lean_tool = root.path().join("lean-tool.sh");
    write_tool(
        root.path(),
        "lean-tool.sh",
        "cat \"$1\" >/dev/null\nprintf 'pending\\n'\nexit 0\n",
    );
    let kani_tool = write_tool(
        root.path(),
        "kani-tool.sh",
        "cat \"$3\" >/dev/null\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let mut artifacts = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("artifacts")),
        "M",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("write artifacts");
    for plan in &mut artifacts.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    let lean_plan = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan");
    let source_digest = lean_plan
        .binding
        .as_ref()
        .expect("Lean binding")
        .input_digests()[0]
        .clone();
    let lean_stdout = make_output(alpha_line, beta_line, &source_digest);
    write_tool(
        root.path(),
        "lean-tool.sh",
        &format!(
            "cat \"$1\" >/dev/null\nprintf '%s\\n' '{}'\nexit 0\n",
            shell_quote(&lean_stdout)
        ),
    );
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    Fixture {
        _root: root,
        report,
        alpha_line,
        alpha_witness,
        source_digest,
    }
}

#[cfg(unix)]
struct FixtureRunner {
    kani: String,
}

#[cfg(unix)]
impl VerifierRunner for FixtureRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        let local = LocalProcessRunner::new();
        if plan.kind != CommandKind::Kani {
            return local.run(plan);
        }
        let mut redirected = plan.clone();
        redirected.executable = self.kani.clone();
        let observed = local.run(&redirected);
        let mut fields = observed.fields();
        fields.plan = plan.clone();
        ExecutionResult::from_fields(fields)
    }
}

#[cfg(unix)]
fn parsed_json(value: &str) -> serde_json::Value {
    serde_json::from_str(value).expect("valid report json")
}

#[cfg(unix)]
#[test]
fn foreign_module_diagnostic_is_retained_but_not_attributed() {
    let fixture = fixture_with_digest("r7-foreign", |alpha, _, _| {
        format!("N.lean:{alpha}:1: error: type mismatch")
    });
    assert_eq!(fixture.alpha_line, 5, "contract alpha physical line");
    let report = &fixture.report;
    let module = report.lean_module.as_ref().expect("module");
    assert_eq!(
        module.diagnostics,
        vec!["type mismatch".to_string()],
        "raw foreign module diagnostic must remain visible"
    );
    for row in &report.obligations {
        assert!(
            row.lean_diagnostics.is_empty(),
            "foreign file diagnostic must not attach to row: {:?}",
            row.lean_diagnostics
        );
    }
    assert!(
        module.theorem_failures.is_empty(),
        "foreign file diagnostic must not list a theorem failure: {:?}",
        module.theorem_failures
    );

    let json = parsed_json(&report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], "type mismatch");
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("theorem failures array")
            .is_empty()
    );
    for index in 0..2 {
        assert_eq!(json["obligations"][index]["lean_diagnostic_count"], 0);
        assert!(
            json["obligations"][index]["lean_diagnostics"]
                .as_array()
                .expect("row diagnostics array")
                .is_empty(),
            "row {index} must have zero attributed diagnostics"
        );
    }

    let markdown = report.to_markdown();
    assert!(markdown.contains("Lean diagnostics: 1"));
    assert!(markdown.contains("Lean theorem failures: 0"));
    assert!(
        !markdown.contains("type mismatch"),
        "foreign diagnostic must not appear in row markdown"
    );
}

#[cfg(unix)]
#[test]
fn foreign_diagnostic_sidecar_is_not_attributed() {
    let root = TempDir::new("sidecar");
    let bundle = two_row_bundle();
    let smt_tool = write_tool(
        root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null\nprintf 'unsat\\n'\nexit 0\n",
    );
    let kani_tool = write_tool(
        root.path(),
        "kani-tool.sh",
        "cat \"$3\" >/dev/null\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let line = "N.lean:5:1: error: type mismatch";
    let lean_tool = write_tool(
        root.path(),
        "lean-tool.sh",
        &format!(
            "cat \"$1\" >/dev/null\nprintf '%s\\n' '{}'\nexit 0\n",
            shell_quote(line)
        ),
    );
    let session = VerificationSession::new(
        bundle,
        ArtifactLayout::new(root.path().join("artifacts")),
        "M",
    )
    .with_smt_config(SmtConfig::new(smt_tool.to_str().expect("utf8")))
    .with_lean_config(LeanConfig::new(lean_tool.to_str().expect("utf8")));
    let runner = FixtureRunner {
        kani: kani_tool.to_str().expect("utf8").to_string(),
    };
    let output = session
        .verify_with_ci_outputs(&runner)
        .expect("foreign verification session");
    let report = &output.report;
    let module = report.lean_module.as_ref().expect("module");
    assert_eq!(module.diagnostics, vec!["type mismatch".to_string()]);
    assert!(module.theorem_failures.is_empty());
    for row in &report.obligations {
        assert!(row.lean_diagnostics.is_empty());
    }
    let sidecar_path = output
        .report_files
        .lean_diagnostics_json_path
        .as_deref()
        .expect("sidecar path");
    let sidecar = parsed_json(&fs::read_to_string(sidecar_path).expect("sidecar readable"));
    assert_eq!(sidecar["module_diagnostics"][0], "type mismatch");
    assert!(
        sidecar["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for entry in sidecar["obligations"]
        .as_array()
        .expect("obligations array")
    {
        assert!(
            entry["diagnostics"].as_array().expect("array").is_empty(),
            "constructed sidecar row must have zero diagnostics"
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_direct_paths_attribute() {
    for (label, file) in [
        ("bare", "M.lean"),
        ("relative", "lean/M.lean"),
        ("curdir", "./M.lean"),
        ("absolute", "/project/lean/M.lean"),
        ("bracket", "[M.lean]"),
        ("bracket-relative", "[lean/M.lean]"),
    ] {
        let fixture = fixture_with_digest(&format!("valid-{label}"), |alpha, _, _| {
            format!("{file}:{alpha}:1: warning: type mismatch")
        });
        assert!(
            fixture.report.is_success(),
            "{label}: valid warning control remains a success"
        );
        assert_eq!(
            fixture.report.obligations[0].lean_diagnostics,
            vec!["type mismatch".to_string()],
            "{label}: construction row diagnostic"
        );
        assert!(
            fixture.report.obligations[1].lean_diagnostics.is_empty(),
            "{label}: unrelated row"
        );
        assert_eq!(
            fixture
                .report
                .lean_module
                .as_ref()
                .expect("module")
                .theorem_failures,
            vec![fixture.alpha_witness.clone()],
            "{label}: construction theorem failure"
        );
        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(
            json["obligations"][0]["lean_diagnostics"][0], "type mismatch",
            "{label}: json row diagnostic"
        );
        assert_eq!(
            json["lean_module"]["theorem_failures"][0], fixture.alpha_witness,
            "{label}: json theorem failure"
        );
        let markdown = fixture.report.to_markdown();
        assert!(markdown.contains("type mismatch"), "{label}: markdown row");
        assert!(
            markdown.contains("Lean theorem failures: 1"),
            "{label}: markdown theorem failures"
        );
    }
}

#[cfg(unix)]
#[test]
fn digest_matching_snapshot_aliases_attribute() {
    let fixture = fixture_with_digest("snapshot-valid", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!("snapshot-{prefix}.lean:{alpha}:1: warning: type mismatch")
    });
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    assert_eq!(
        fixture
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![fixture.alpha_witness.clone()]
    );
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(
        json["obligations"][0]["lean_diagnostics"][0],
        "type mismatch"
    );
    assert_eq!(
        json["lean_module"]["theorem_failures"][0],
        fixture.alpha_witness
    );

    let full = fixture_with_digest("snapshot-full", |alpha, _, digest| {
        format!("/tmp/snapshots/snapshot-{digest}.lean:{alpha}:1: warning: type mismatch")
    });
    assert_eq!(
        full.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );

    let runner_style = fixture_with_digest("snapshot-runner", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!(
            "karpal-verify-snapshot-12345-67890-0-{prefix}.lean:{alpha}:1: warning: type mismatch"
        )
    });
    assert_eq!(
        runner_style.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );

    let bracketed = fixture_with_digest("snapshot-bracket", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!("[snapshot-{prefix}.lean]:{alpha}:1: warning: type mismatch")
    });
    assert_eq!(
        bracketed.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );

    let nonce = fixture_with_digest("snapshot-nonce", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!("snapshot-{prefix}-1.lean:{alpha}:1: warning: type mismatch")
    });
    assert_eq!(
        nonce.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );

    let runner_nonce = fixture_with_digest("snapshot-runner-nonce", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!(
            "karpal-verify-snapshot-12345-67890-0-{prefix}-1.lean:{alpha}:1: warning: type mismatch"
        )
    });
    assert_eq!(
        runner_nonce.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );

    let short_valid = fixture_with_digest("snapshot-short-valid", |alpha, _, digest| {
        let prefix = &digest[..8];
        format!("snapshot-{prefix}.lean:{alpha}:1: warning: type mismatch")
    });
    assert_eq!(
        short_valid.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    let _ = fixture.source_digest;
}

#[cfg(unix)]
#[test]
fn wrong_digest_and_foreign_snapshot_aliases_do_not_attribute() {
    let other_digest = karpal_verify::hash::sha256_hex(b"foreign module N source");
    for (label, file) in [
        (
            "wrong-prefix",
            format!("snapshot-{}.lean", &other_digest[..16]),
        ),
        ("wrong-full", format!("snapshot-{other_digest}.lean")),
        ("missing-digest", "snapshot-without-digest.lean".to_string()),
        ("short-digest", "snapshot-1234.lean".to_string()),
        ("foreign-snapshot", "foreign-snapshot.lean".to_string()),
    ] {
        let fixture = fixture_with_digest(&format!("snapshot-negative-{label}"), |alpha, _, _| {
            format!("{file}:{alpha}:1: error: type mismatch")
        });
        assert_ne!(
            fixture.source_digest, other_digest,
            "fixture digest must differ from foreign source"
        );
        let module = fixture.report.lean_module.as_ref().expect("module");
        assert_eq!(
            module.diagnostics,
            vec!["type mismatch".to_string()],
            "{label}: raw diagnostic retained"
        );
        for row in &fixture.report.obligations {
            assert!(
                row.lean_diagnostics.is_empty(),
                "{label}: wrong/missing alias must not attribute row"
            );
        }
        assert!(
            module.theorem_failures.is_empty(),
            "{label}: wrong/missing alias must not attribute theorem failure"
        );
        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(
            json["lean_module"]["theorem_failure_count"], 0,
            "{label}: json theorem failures"
        );
        assert_eq!(
            json["lean_module"]["diagnostics"][0], "type mismatch",
            "{label}: raw json diagnostic retained"
        );
    }
}

#[cfg(unix)]
#[test]
fn snapshot_alias_grammar_rejects_digest_tokens_elsewhere_and_short_matching_prefix() {
    let fixture = fixture_with_digest("snapshot-grammar", |alpha, _, digest| {
        let good = &digest[..16];
        let short = &digest[..4];
        let foreign = karpal_verify::hash::sha256_hex(b"foreign module N source");
        let foreign_prefix = &foreign[..16];
        let files = [
            format!("snapshot-{short}.lean"),
            format!("snapshot-{good}-extra.lean"),
            format!("snapshot-{good}-deadbeef.lean"),
            format!("snapshot-{good}-1-2.lean"),
            format!("snapshot-deadbeefdeadbeef-{good}.lean"),
            format!("snapshot-{foreign_prefix}-{good}.lean"),
            format!("foreign-{good}-snapshot.lean"),
            format!("foreign-snapshot-{good}.lean"),
            format!("{good}-snapshot.lean"),
            format!("N-{good}-snapshot.lean"),
            format!("snapshot-without-digest-{good}.lean"),
            format!("karpal-verify-snapshot-23-555-0-deadbeefdeadbeef-{good}.lean"),
            format!("karpal-verify-snapshot-deadbeefdeadbeef-{good}.lean"),
            format!("snapshot-{good}-snapshot.lean"),
            format!("snapshot-{foreign_prefix}.lean"),
        ];
        files
            .iter()
            .enumerate()
            .map(|(index, file)| format!("{file}:{alpha}:1: error: snapshot negative {index}"))
            .collect::<Vec<_>>()
            .join("\n")
    });
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(
        module.diagnostics.len(),
        15,
        "raw foreign diagnostics remain visible"
    );
    for row in &fixture.report.obligations {
        assert!(
            row.lean_diagnostics.is_empty(),
            "unrecognized snapshot alias must not attribute row: {:?}",
            row.lean_diagnostics
        );
    }
    assert!(
        module.theorem_failures.is_empty(),
        "unrecognized snapshot alias must not attribute theorem failure"
    );
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 15);
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert_eq!(json["obligations"][0]["lean_diagnostic_count"], 0);
}

#[cfg(unix)]
#[test]
fn colon_bearing_paths_and_directory_shapes() {
    let fixture =
        fixture_with_digest("colon-and-dirs", |alpha, _, _| {
            let positive = [
                "./a:b/M.lean",
                "build:debug/M.lean",
                "[./a:b/M.lean]",
                "[build:debug/M.lean]",
            ];
            let negative = [
                "M.lean:5:1:N.lean",
                "M.lean:5:1/N.lean",
                "M.lean/",
                "M.lean/.",
                "M.lean/..",
                "[M.lean/]",
                "[M.lean/.]",
                "N.lean",
            ];
            positive
                .iter()
                .enumerate()
                .map(|(index, file)| format!("{file}:{alpha}:1: error: colon positive {index}"))
                .chain(negative.iter().enumerate().map(|(index, file)| {
                    format!("{file}:{alpha}:1: error: colon negative {index}")
                }))
                .collect::<Vec<_>>()
                .join("\n")
        });
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec![
            "colon positive 0".to_string(),
            "colon positive 1".to_string(),
            "colon positive 2".to_string(),
            "colon positive 3".to_string(),
        ]
    );
    assert!(
        fixture.report.obligations[1].lean_diagnostics.is_empty(),
        "unrelated row"
    );
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(module.theorem_failures, vec![fixture.alpha_witness.clone()]);
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 12);
    assert_eq!(
        json["obligations"][0]["lean_diagnostics"],
        serde_json::json!([
            "colon positive 0",
            "colon positive 1",
            "colon positive 2",
            "colon positive 3"
        ])
    );
    assert_eq!(json["lean_module"]["theorem_failure_count"], 1);
    let markdown = fixture.report.to_markdown();
    assert!(markdown.contains("colon positive 0"));
    assert!(markdown.contains("colon positive 3"));
    assert!(!markdown.contains("colon negative"));
}

#[cfg(unix)]
#[test]
fn same_severity_error_positive_controls_attribute() {
    let fixture = fixture_with_digest("same-severity-positive", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!(
            "M.lean:{alpha}:1: error: direct error positive\nsnapshot-{prefix}.lean:{alpha}:1: error: snapshot error positive\n./a:b/M.lean:{alpha}:1: error: colon error positive"
        )
    });
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec![
            "direct error positive".to_string(),
            "snapshot error positive".to_string(),
            "colon error positive".to_string(),
        ]
    );
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(module.theorem_failures, vec![fixture.alpha_witness.clone()]);
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(json["obligations"][0]["lean_diagnostic_count"], 3);
    assert_eq!(json["lean_module"]["theorem_failure_count"], 1);
    assert!(
        fixture
            .report
            .to_markdown()
            .contains("snapshot error positive")
    );
}

#[cfg(unix)]
#[test]
fn unknown_file_line_fallback_is_refused_and_explicit_references_remain() {
    let bundle = two_row_bundle();
    let export = export_lean_bundle_structured("M", &bundle).expect("canonical export");
    let alpha = export
        .theorem_for_obligation("alpha")
        .expect("alpha theorem");
    let alpha_line = alpha.declaration_start_line;
    let alpha_witness = alpha.witness_ref("M");

    let unknown = LeanOutput {
        diagnostics: vec![LeanDiagnostic {
            file: None,
            line: Some(alpha_line),
            column: Some(1),
            severity: "error".into(),
            message: "type mismatch".into(),
            theorem_hits: Vec::new(),
        }],
        theorem_hits: Vec::new(),
        standalone_theorem_hits: Vec::new(),
        sorry_count: 0,
        malformed_lines: Vec::new(),
    };
    assert!(
        unknown.theorem_diagnostics_in_module("M", alpha).is_empty(),
        "unknown file cannot use line-only fallback"
    );
    assert!(!unknown.has_theorem_failure_in_module("M", alpha));
    assert!(
        unknown.theorem_diagnostics(alpha).is_empty(),
        "legacy line fallback also refuses unknown file"
    );

    let explicit = fixture_with_digest("explicit-foreign-reference", |line, _, _| {
        format!("N.lean:{line}:1: warning: theorem «M».«alpha» failed")
    });
    assert_eq!(
        explicit.report.obligations[0].lean_diagnostics,
        vec!["theorem «M».«alpha» failed".to_string()]
    );
    assert_eq!(
        explicit
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![alpha_witness]
    );

    let parsed = parse_lean_output(
        &format!("N.lean:{alpha_line}:1: error: theorem «M».«alpha» failed"),
        "",
    );
    assert_eq!(parsed.theorem_diagnostics_in_module("M", alpha).len(), 1);
    assert!(parsed.has_theorem_failure_in_module("M", alpha));
}

#[cfg(unix)]
#[test]
fn restored_mapping_and_corrected_transcript_render_fresh_attribution() {
    let fixture = fixture_with_digest("restored-transcript", |alpha, _, _| {
        format!("N.lean:{alpha}:1: error: type mismatch")
    });
    let alpha_line = fixture.alpha_line;
    let alpha_witness = fixture.alpha_witness.clone();
    let mut report = fixture.report.clone();

    let canon = report
        .lean_module
        .as_ref()
        .expect("module")
        .theorems
        .clone();
    report
        .lean_module
        .as_mut()
        .expect("module")
        .theorems
        .swap(0, 1);
    let swapped = parsed_json(&report.to_json());
    assert_eq!(swapped["lean_module"]["theorem_failure_count"], 0);
    assert!(
        swapped["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    report.lean_module.as_mut().expect("module").theorems = canon;
    let restored_foreign = parsed_json(&report.to_json());
    assert_eq!(restored_foreign["lean_module"]["theorem_failure_count"], 0);
    assert!(
        restored_foreign["obligations"][0]["lean_diagnostics"]
            .as_array()
            .expect("array")
            .is_empty()
    );

    let corrected = format!("M.lean:{alpha_line}:1: warning: corrected alpha failure");
    report
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .as_mut()
        .expect("result")
        .stdout = corrected;
    assert!(
        report.obligations[0].lean_diagnostics.is_empty(),
        "construction-time stored rows are not a live view"
    );
    let json = parsed_json(&report.to_json());
    assert_eq!(
        json["obligations"][0]["lean_diagnostics"][0],
        "corrected alpha failure"
    );
    assert_eq!(json["lean_module"]["theorem_failures"][0], alpha_witness);
    assert_eq!(
        json["lean_module"]["diagnostics"][0],
        "corrected alpha failure"
    );
    let markdown = report.to_markdown();
    assert!(markdown.contains("corrected alpha failure"));
    assert!(markdown.contains("Lean theorem failures: 1"));

    let snapshot_alias = fixture_with_digest("restored-transcript-alias", |alpha, _, digest| {
        let prefix = &digest[..16];
        format!("snapshot-{prefix}.lean:{alpha}:1: warning: corrected via alias")
    });
    let alias_json = parsed_json(&snapshot_alias.report.to_json());
    assert_eq!(
        alias_json["obligations"][0]["lean_diagnostics"][0],
        "corrected via alias"
    );
    assert_eq!(
        alias_json["lean_module"]["theorem_failures"][0],
        snapshot_alias.alpha_witness
    );
}

#[cfg(unix)]
#[test]
fn colon_space_and_severity_like_directories_preserve_attribution() {
    let fixture = fixture_with_digest("colon-space", |alpha, _, _| {
        format!(
            "build: debug/M.lean:{alpha}:1: warning: direct\n./build: debug/M.lean:{alpha}:1: warning: dot-relative\n[build: debug/M.lean]:{alpha}:1: warning: bracket\nM.lean:{alpha}:1: errors/N.lean:{alpha}:1: error: foreign"
        )
    });
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec![
            "direct".to_string(),
            "dot-relative".to_string(),
            "bracket".to_string()
        ]
    );
    assert_eq!(module.diagnostics.len(), 4);
    assert!(
        module
            .diagnostics
            .iter()
            .any(|message| message == "s/N.lean:5:1: error: foreign"),
        "baseline legacy message for the competing nested error boundary remains visible"
    );
    assert!(
        !module
            .diagnostics
            .iter()
            .any(|message| message == "foreign"),
        "nested boundary must not replace the legacy outer message"
    );
    assert_eq!(module.theorem_failures, vec![fixture.alpha_witness.clone()]);
}

#[cfg(unix)]
#[test]
fn nested_location_text_rejects_foreign_attribution() {
    let fixture = fixture_with_digest("foreign-nested", |alpha, _, _| {
        format!("M.lean:{alpha}:1: errors/N.lean:{alpha}:1: error: type mismatch")
    });
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(
        module.diagnostics,
        vec!["s/N.lean:5:1: error: type mismatch".to_string()]
    );
    assert!(fixture.report.obligations[0].lean_diagnostics.is_empty());
    assert!(module.theorem_failures.is_empty());
    let parsed = parse_lean_output(
        &module.result.as_ref().expect("result").stdout,
        &module.result.as_ref().expect("result").stderr,
    );
    assert_eq!(parsed.diagnostics.len(), 1);
    let diagnostic = &parsed.diagnostics[0];
    assert_eq!(diagnostic.file, None);
    assert_eq!(diagnostic.line, None);
    assert_eq!(diagnostic.column, None);
    assert_eq!(diagnostic.severity, "error");
    assert_eq!(diagnostic.message, "s/N.lean:5:1: error: type mismatch");
    assert!(diagnostic.theorem_hits.is_empty());
}

#[cfg(unix)]
#[test]
fn snapshot_under_colon_space_temp_directory_attributes() {
    let fixture = fixture_with_digest("snapshot-colon-space", |alpha, _, digest| {
        let prefix = &digest[..16];
        let path = std::env::temp_dir()
            .join("temp: dir")
            .join(format!("snapshot-{prefix}.lean"));
        format!(
            "{}:{alpha}:1: warning: snapshot colon space",
            path.display()
        )
    });
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec!["snapshot colon space".to_string()]
    );
    assert_eq!(
        fixture
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![fixture.alpha_witness.clone()]
    );
}

#[cfg(unix)]
#[test]
fn snapshot_under_severity_like_temp_directory_attributes() {
    let fixture = fixture_with_digest("snapshot-severity-directory", |alpha, _, digest| {
        let prefix = &digest[..16];
        let path = std::env::temp_dir()
            .join("temp: warning: path")
            .join(format!("snapshot-{prefix}.lean"));
        format!("{}:{alpha}:1: error type mismatch", path.display())
    });
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    assert_eq!(
        fixture
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![fixture.alpha_witness.clone()]
    );
}

#[cfg(unix)]
#[test]
fn nested_open_bracket_in_foreign_location_fails_closed() {
    let fixture = fixture_with_digest("nested-open-bracket", |alpha, _, _| {
        format!("M.lean:{alpha}:1: error: see [a[b/N.lean]:{alpha}:1: warning: inner")
    });
    assert!(fixture.report.obligations[0].lean_diagnostics.is_empty());
    assert!(
        fixture
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn unclosed_bracket_and_coded_nested_boundaries_fail_closed() {
    for (label, line) in [
        (
            "unclosed-bracket",
            "M.lean:5:1: error: dir/[a/N.lean:5:1: error: foreign",
        ),
        (
            "coded-severity",
            "M.lean:5:1: error: dir/a/N.lean:5:1: error(lean.unknownIdentifier): foreign",
        ),
        (
            "overflow-bracket-suffix",
            "M.lean:5:1: error: dir/[a/N.lean:5:1: warning: nested [b]:1:18446744073709551616: info: ordinary",
        ),
        (
            "incomplete-coded-path",
            "M.lean:5:1: error(code)/N.lean:5:1: error:foreign",
        ),
        (
            "incomplete-coded-prefix-path",
            "M.lean:5:1: error(code)/N.lean:5:1: errors found",
        ),
        (
            "unclosed-coded-path",
            "M.lean:5:1: error(/N.lean:5:1: type mismatch",
        ),
        (
            "spaced-coded-path",
            "M.lean:5:1: error(code with spaces)/N.lean:5:1: type mismatch",
        ),
        (
            "spaced-bracket-coded-path",
            "M.lean:5:1: error[code with spaces]/N.lean:5:1: type mismatch",
        ),
        (
            "foreign-close-in-coded-path",
            "M.lean:5:1: error(/N.lean:5:1: type mismatch (expected Bool)",
        ),
        (
            "foreign-bracket-close-in-coded-path",
            "M.lean:5:1: error[/N.lean:5:1: type mismatch [expected Bool]",
        ),
    ] {
        let fixture = fixture_with_digest(label, |_, _, _| line.to_string());
        assert!(fixture.report.obligations[0].lean_diagnostics.is_empty());
        assert!(
            fixture
                .report
                .lean_module
                .as_ref()
                .expect("module")
                .theorem_failures
                .is_empty()
        );
    }

    let long_code = "x".repeat(300);
    let fixture = fixture_with_digest("long-coded-severity", |_, _, _| {
        format!("M.lean:5:1: error: dir/a/N.lean:5:1: error(lean.{long_code}): foreign")
    });
    assert!(fixture.report.obligations[0].lean_diagnostics.is_empty());
    assert!(
        fixture
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures
            .is_empty()
    );

    let parsed = parse_lean_output(
        "build: debug/M.lean:5:1: errors/N.lean:5:1: error: type mismatch",
        "",
    );
    assert_eq!(parsed.diagnostics[0].message, "type mismatch");

    let parsed = parse_lean_output(
        "build: debug/M.lean:5:1: error(/N.lean:5:1: warning: type mismatch (expected Bool)",
        "",
    );
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "warning");
    assert_eq!(parsed.diagnostics[0].file, None);
    assert_eq!(
        parsed.diagnostics[0].message,
        "type mismatch (expected Bool)"
    );
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());

    let parsed = parse_lean_output(
        "build: warning(/N.lean:5:1: error(lean.typeMismatch): type mismatch",
        "",
    );
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "warning");
    assert_eq!(parsed.error_count(), 0);
    assert_eq!(parsed.diagnostics[0].file, None);
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());

    for location in ["5:x", "5:18446744073709551616", "?:?", ":"] {
        let parsed = parse_lean_output(
            &format!("build: debug/N.lean:{location}: error: see /src/M.lean:5:1: error: inner"),
            "",
        );
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].severity, "error");
        assert_eq!(parsed.diagnostics[0].file, None);
        assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    }

    for header in ["N.lean:5:", "N.lean:"] {
        let parsed = parse_lean_output(
            &format!("{header} error: see /src/M.lean:5:1: error: inner"),
            "",
        );
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].file, None);
        assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    }

    let parsed = parse_lean_output("error: see /src/M.lean:5:1: error: inner", "");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "error");
    assert_eq!(parsed.diagnostics[0].file, None);
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());

    for severity in ["error", "warning", "info"] {
        let parsed = parse_lean_output(&format!("{severity}: theorem «M».«same» failed"), "");
        assert!(parsed.theorem_hits.iter().any(|hit| hit == "«M».«same»"));
        if severity == "error" {
            assert!(
                parsed.diagnostics[0]
                    .theorem_hits
                    .iter()
                    .any(|hit| hit == "«M».«same»")
            );
        } else {
            assert!(parsed.diagnostics.is_empty());
        }
    }
    for outer in ["ERROR", "error(lean.unknownIdentifier)"] {
        let parsed = parse_lean_output(&format!("{outer}: see /src/M.lean:5:1: error: inner"), "");
        assert_eq!(parsed.diagnostics[0].file, None);
        assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    }
    for (outer, nested) in [
        ("error(lean.unknownIdentifier)", "warning"),
        ("error budget", "warning"),
        ("warning", "error(lean.unknownIdentifier)"),
        ("error budget", "error(lean.typeMismatch)"),
    ] {
        let parsed = parse_lean_output(
            &format!("{outer}: see /src/M.lean:5:1: {nested}: inner"),
            "",
        );
        assert_eq!(parsed.error_count(), 0);
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].severity, "warning");
        assert_eq!(parsed.diagnostics[0].file, None);
    }
    for (line, expect_error) in [
        (
            "warning(1)/N.lean:5:1: error(lean.typeMismatch): outer",
            true,
        ),
        ("error N.lean:5:1: error type mismatch", true),
        (
            "N.lean:5:x: error(lean.typeMismatch): see /src/M.lean:5:1: warning: inner",
            true,
        ),
        (
            "N.lean:5:1: ERROR type mismatch; see /src/M.lean:5:1: warning: inner",
            false,
        ),
        (
            "warning:\tN.lean:5:1: errors found; see /src/M.lean:5:1: warning: inner",
            true,
        ),
        (
            "N.lean:5:1: error(lean.unknownIdentifier):see /src/M.lean:5:1: warning: inner",
            true,
        ),
        (
            "N.lean:5:1:  error: see /src/M.lean:5:1: warning: inner",
            false,
        ),
        (
            "N.lean:5:1:warning: see /src/M.lean:5:1: error: inner",
            true,
        ),
        (
            "note: see N.lean:5:1: error(lean.foo): see /src/M.lean:5:1: warning: inner",
            false,
        ),
        ("note: see N.lean:5:1: error(lean.foo): inner", false),
        (
            "build: warning(/tmp): see /src/N.lean:5:1: error(lean.foo): inner",
            false,
        ),
    ] {
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.error_count() > 0, expect_error, "{line:?}");
        assert!(
            parsed.diagnostics.iter().all(|diagnostic| {
                diagnostic.file.is_none() && diagnostic.theorem_hits.is_empty()
            }),
            "{line:?}"
        );
    }

    let parsed = parse_lean_output(
        "warning N.lean:5:1: errors found; see /src/M.lean:5:1: warning: inner",
        "",
    );
    assert!(parsed.error_count() > 0);
    assert_eq!(parsed.diagnostics[0].file, None);
    for outer in [
        "N.lean:5:1: Error:",
        "N.lean:5:1:\terror:",
        "N.lean:5:1:  error:",
        "error:\t",
        "error:",
    ] {
        let parsed = parse_lean_output(&format!("{outer} see /src/M.lean:5:1: error: inner"), "");
        assert_eq!(parsed.diagnostics[0].file, None);
        assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    }

    let parsed = parse_lean_output(
        "N.lean:5: error: see /src/M.lean:5:1: error: inner /src/M.lean:5:1: error: more",
        "",
    );
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].file, None);
    assert_eq!(
        parsed.diagnostics[0].message,
        "see /src/M.lean:5:1: error: inner /src/M.lean:5:1: error: more"
    );
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());

    let parsed = parse_lean_output("build: warning[y]/M.lean:5:1: error: here", "");
    assert_eq!(parsed.diagnostics[0].file, None);
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    let parsed = parse_lean_output(
        "build: error(code)logs x:debug/M.lean:5:1: error: mismatch",
        "",
    );
    assert!(
        parsed.diagnostics[0]
            .file
            .as_ref()
            .is_some_and(|file| file.ends_with("M.lean"))
    );
    assert_eq!(parsed.diagnostics[0].line, Some(5));

    let delimiter_free = format!("M.lean:5:1: error: {}", "x".repeat(1024 * 1024));
    let parsed = parse_lean_output(&delimiter_free, "");
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].message.len(), 1024 * 1024);
}

#[cfg(unix)]
#[test]
fn ambiguous_location_boundaries_fail_closed_with_complete_outer_message() {
    let fixture = fixture_with_digest("ambiguous-foreign-outer", |alpha, _, _| {
        format!("N.lean:{alpha}:1: error: see /src/M.lean:{alpha}:1: error: inner text")
    });
    assert_eq!(fixture.alpha_line, 5);
    let outer_message = "see /src/M.lean:5:1: error: inner text";
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(
        module.diagnostics,
        vec![outer_message.to_string()],
        "complete outer message must remain visible"
    );
    assert!(!fixture.report.is_success());
    for row in &fixture.report.obligations {
        assert!(
            row.lean_diagnostics.is_empty(),
            "ambiguous boundary must not attribute a row: {:?}",
            row.lean_diagnostics
        );
    }
    assert!(
        module.theorem_failures.is_empty(),
        "ambiguous boundary must not record a theorem failure: {:?}",
        module.theorem_failures
    );
    let parsed = parse_lean_output(
        &module.result.as_ref().expect("result").stdout,
        &module.result.as_ref().expect("result").stderr,
    );
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.diagnostics[0].file, None);
    assert_eq!(parsed.diagnostics[0].line, None);
    assert_eq!(parsed.diagnostics[0].column, None);
    assert_eq!(parsed.diagnostics[0].severity, "error");
    assert_eq!(parsed.diagnostics[0].message, outer_message);
    assert!(parsed.diagnostics[0].theorem_hits.is_empty());
    assert!(parsed.theorem_hits.is_empty());
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], outer_message);
    assert_eq!(json["lean_module"]["theorem_failure_count"], 0);
    assert!(
        json["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );
    for index in 0..2 {
        assert_eq!(json["obligations"][index]["lean_diagnostic_count"], 0);
    }
    let markdown = fixture.report.to_markdown();
    assert!(markdown.contains("Lean diagnostics: 1"));
    assert!(markdown.contains("Lean theorem failures: 0"));
    assert!(!markdown.contains(outer_message));

    let nested_warning = fixture_with_digest("ambiguous-inner-warning", |alpha, _, _| {
        format!("N.lean:{alpha}:1: error: see /src/M.lean:{alpha}:1: warning: inner text")
    });
    let warning_outer = "see /src/M.lean:5:1: warning: inner text";
    let warning_module = nested_warning.report.lean_module.as_ref().expect("module");
    assert_eq!(warning_module.diagnostics, vec![warning_outer.to_string()]);
    for row in &nested_warning.report.obligations {
        assert!(row.lean_diagnostics.is_empty());
    }
    assert!(warning_module.theorem_failures.is_empty());

    let checked_outer = fixture_with_digest("ambiguous-checked-outer", |alpha, _, _| {
        format!("M.lean:{alpha}:1: error: see /src/N.lean:{alpha}:1: error: inner text")
    });
    let checked_outer_message = format!(
        "see /src/N.lean:{}:1: error: inner text",
        checked_outer.alpha_line
    );
    let checked_module = checked_outer.report.lean_module.as_ref().expect("module");
    assert_eq!(
        checked_module.diagnostics,
        vec![checked_outer_message.clone()]
    );
    for row in &checked_outer.report.obligations {
        assert!(
            row.lean_diagnostics.is_empty(),
            "checked outer file must still fail closed on nested ambiguity"
        );
    }
    assert!(
        checked_module.theorem_failures.is_empty(),
        "checked outer file must not record a theorem failure on nested ambiguity"
    );
    assert_eq!(
        checked_outer.report.obligations[0].lean_diagnostics,
        Vec::<String>::new()
    );
    let checked_json = parsed_json(&checked_outer.report.to_json());
    assert_eq!(checked_json["obligations"][0]["lean_diagnostic_count"], 0);
    assert_eq!(checked_json["lean_module"]["theorem_failure_count"], 0);
    assert_eq!(
        checked_json["lean_module"]["diagnostics"][0],
        checked_outer_message
    );
}

#[cfg(unix)]
#[test]
fn unique_location_boundary_preserves_full_severity_like_message() {
    let fixture = fixture_with_digest("unique-boundary", |alpha, _, _| {
        format!("M.lean:{alpha}:1: error: reported: warning: foo: info: inner text")
    });
    let message = "reported: warning: foo: info: inner text";
    let module = fixture.report.lean_module.as_ref().expect("module");
    assert_eq!(module.diagnostics, vec![message.to_string()]);
    assert_eq!(
        fixture.report.obligations[0].lean_diagnostics,
        vec![message.to_string()]
    );
    assert!(fixture.report.obligations[1].lean_diagnostics.is_empty());
    assert_eq!(module.theorem_failures, vec![fixture.alpha_witness.clone()]);
    let json = parsed_json(&fixture.report.to_json());
    assert_eq!(json["obligations"][0]["lean_diagnostics"][0], message);
    assert_eq!(
        json["lean_module"]["theorem_failures"][0],
        fixture.alpha_witness
    );
}

#[cfg(unix)]
#[test]
fn legacy_severity_without_colon_preserves_messages_and_source_attribution() {
    for (label, line, severity, message, success) in [
        (
            "legacy-error-message",
            "N.lean:5:1: error type mismatch",
            "error",
            "type mismatch",
            false,
        ),
        (
            "legacy-error-empty",
            "N.lean:5:1: error",
            "error",
            "",
            false,
        ),
        (
            "legacy-warning-message",
            "N.lean:5:1: warning type mismatch",
            "warning",
            "type mismatch",
            true,
        ),
        (
            "legacy-warning-empty",
            "N.lean:5:1: warning",
            "warning",
            "",
            true,
        ),
        (
            "legacy-info-message",
            "N.lean:5:1: info type mismatch",
            "info",
            "type mismatch",
            true,
        ),
        ("legacy-info-empty", "N.lean:5:1: info", "info", "", true),
    ] {
        let fixture = fixture_with_digest(label, |_, _, _| line.to_string());
        let module = fixture.report.lean_module.as_ref().expect("module");
        assert_eq!(module.diagnostics, vec![message.to_string()], "{label}");
        assert_eq!(fixture.report.is_success(), success, "{label}");
        for row in &fixture.report.obligations {
            assert!(
                row.lean_diagnostics.is_empty(),
                "{label}: foreign source must not attribute row"
            );
        }
        assert!(
            module.theorem_failures.is_empty(),
            "{label}: foreign source must not record theorem failure"
        );
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.diagnostics.len(), 1, "{label}");
        assert_eq!(
            parsed.error_count(),
            usize::from(severity == "error"),
            "{label}"
        );
        assert_eq!(parsed.malformed_count(), 0, "{label}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file.as_deref(), Some("N.lean"), "{label}");
        assert_eq!(diagnostic.line, Some(5), "{label}");
        assert_eq!(diagnostic.column, Some(1), "{label}");
        assert_eq!(diagnostic.severity, severity, "{label}");
        assert_eq!(diagnostic.message, message, "{label}");
        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(json["lean_module"]["diagnostic_count"], 1, "{label}");
        assert_eq!(json["lean_module"]["diagnostics"][0], message, "{label}");
        assert_eq!(json["lean_module"]["theorem_failure_count"], 0, "{label}");
        assert_eq!(
            json["obligations"][0]["lean_diagnostic_count"], 0,
            "{label}"
        );
        let markdown = fixture.report.to_markdown();
        assert!(markdown.contains("Lean diagnostics: 1"), "{label}");
        assert!(markdown.contains("Lean theorem failures: 0"), "{label}");
        if !message.is_empty() {
            assert!(!markdown.contains(message), "{label}");
        }
    }

    let checked_error = fixture_with_digest("legacy-checked-error", |alpha, _, _| {
        format!("M.lean:{alpha}:1: error type mismatch")
    });
    assert!(!checked_error.report.is_success());
    assert_eq!(
        checked_error.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    assert_eq!(
        checked_error
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![checked_error.alpha_witness.clone()]
    );
    let checked_json = parsed_json(&checked_error.report.to_json());
    assert_eq!(checked_json["obligations"][0]["lean_diagnostic_count"], 1);
    assert_eq!(checked_json["lean_module"]["theorem_failure_count"], 1);
    let checked_markdown = checked_error.report.to_markdown();
    assert!(checked_markdown.contains("type mismatch"));
    assert!(checked_markdown.contains("Lean theorem failures: 1"));

    let checked_warning = fixture_with_digest("legacy-checked-warning", |alpha, _, _| {
        format!("M.lean:{alpha}:1: warning type mismatch")
    });
    assert!(checked_warning.report.is_success());
    assert_eq!(
        checked_warning.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    assert_eq!(
        checked_warning
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![checked_warning.alpha_witness.clone()]
    );
}

#[test]
fn severity_like_message_text_retries_earlier_delimiter_candidates() {
    let parsed = parse_lean_output(
        "M.lean:5:1: error: reported: warning: inner text\nM.lean:5:1: error: error: nested",
        "",
    );
    assert_eq!(parsed.diagnostics.len(), 2);
    let outer = &parsed.diagnostics[0];
    assert_eq!(outer.file.as_deref(), Some("M.lean"));
    assert_eq!(outer.line, Some(5));
    assert_eq!(outer.column, Some(1));
    assert_eq!(outer.severity, "error");
    assert_eq!(outer.message, "reported: warning: inner text");
    let nested = &parsed.diagnostics[1];
    assert_eq!(nested.file.as_deref(), Some("M.lean"));
    assert_eq!(nested.line, Some(5));
    assert_eq!(nested.column, Some(1));
    assert_eq!(nested.severity, "error");
    assert_eq!(nested.message, "error: nested");
}

#[cfg(unix)]
#[test]
fn baseline_plain_diagnostic_corpus_preserves_behavior_except_foreign_attribution() {
    for (label, line, success, severity, message, expected_file, row_messages, failed) in [
        (
            "baseline-tab-error-n",
            "N.lean:5:1: error\ttype mismatch",
            false,
            "error",
            "type mismatch",
            Some("N.lean"),
            Vec::<String>::new(),
            false,
        ),
        (
            "baseline-tab-error-m",
            "M.lean:5:1: error\ttype mismatch",
            false,
            "error",
            "type mismatch",
            Some("M.lean"),
            vec!["type mismatch".to_string()],
            true,
        ),
        (
            "baseline-space-error-n",
            "N.lean:5:1: error type mismatch",
            false,
            "error",
            "type mismatch",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-tab-warning-n",
            "N.lean:5:1: warning\ttype mismatch",
            true,
            "warning",
            "type mismatch",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-warning-space-n",
            "N.lean:5:1: warning: ",
            true,
            "warning",
            "",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-info-space-n",
            "N.lean:5:1: info: ",
            true,
            "info",
            "",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-warning-n",
            "N.lean:5:1: warning",
            true,
            "warning",
            "",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-warning-tab-n",
            "N.lean:5:1: warning:\t",
            true,
            "warning",
            "",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-error-n",
            "N.lean:5:1: error",
            false,
            "error",
            "",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-empty-warning-m",
            "M.lean:5:1: warning: ",
            true,
            "warning",
            "",
            Some("M.lean"),
            vec![String::new()],
            true,
        ),
        (
            "baseline-complex-error-n",
            "N.lean:5:1: error: reported: warning: inner text",
            false,
            "error",
            "reported: warning: inner text",
            Some("N.lean"),
            Vec::new(),
            false,
        ),
        (
            "baseline-complex-error-m",
            "M.lean:5:1: error: reported: warning: foo: info: inner text",
            false,
            "error",
            "reported: warning: foo: info: inner text",
            Some("M.lean"),
            vec!["reported: warning: foo: info: inner text".to_string()],
            true,
        ),
        (
            "baseline-legacy-tab-nested-n",
            "N.lean:5:1: error\tsee /src/M.lean:5:1: warning: inner",
            false,
            "error",
            "see /src/M.lean:5:1: warning: inner",
            None,
            Vec::new(),
            false,
        ),
    ] {
        let fixture = fixture_with_digest(label, |_, _, _| line.to_string());
        assert_eq!(fixture.alpha_line, 5, "{label}");
        let module = fixture.report.lean_module.as_ref().expect("module");
        assert_eq!(fixture.report.is_success(), success, "{label}");
        assert_eq!(
            module.diagnostics,
            vec![message.to_string()],
            "{label}: raw module diagnostic"
        );
        let raw_messages = vec![message.to_string()];
        assert_eq!(
            fixture.report.obligations[0].lean_diagnostics, row_messages,
            "{label}: row attribution"
        );
        assert!(
            fixture.report.obligations[1].lean_diagnostics.is_empty(),
            "{label}: unrelated row"
        );
        let expected_failures = if failed {
            vec![fixture.alpha_witness.clone()]
        } else {
            Vec::new()
        };
        assert_eq!(
            module.theorem_failures, expected_failures,
            "{label}: theorem failures"
        );

        let result = module.result.as_ref().expect("result");
        let parsed = parse_lean_output(&result.stdout, &result.stderr);
        assert_eq!(parsed.diagnostics.len(), 1, "{label}; line={line:?}");
        assert_eq!(
            parsed.error_count(),
            usize::from(severity == "error"),
            "{label}"
        );
        assert_eq!(parsed.malformed_count(), 0, "{label}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file.as_deref(), expected_file, "{label}");
        assert_eq!(diagnostic.severity, severity, "{label}");
        assert_eq!(diagnostic.message, message, "{label}");

        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(
            json["lean_module"]["diagnostics"],
            serde_json::json!(raw_messages),
            "{label}: JSON raw diagnostic"
        );
        assert_eq!(
            json["lean_module"]["theorem_failure_count"],
            usize::from(failed),
            "{label}: JSON theorem failure count"
        );
        assert_eq!(
            json["obligations"][0]["lean_diagnostics"],
            serde_json::json!(row_messages),
            "{label}: JSON row diagnostics"
        );
        let markdown = fixture.report.to_markdown();
        assert!(markdown.contains("Lean diagnostics: 1"), "{label}");
        assert!(
            markdown.contains(&format!("Lean theorem failures: {}", usize::from(failed))),
            "{label}"
        );
    }
}

#[cfg(unix)]
#[test]
fn nested_empty_warning_boundaries_preserve_complete_outer_message() {
    for (label, line, message) in [
        (
            "nested-empty-warning-m-trailing",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning: ",
            "see /src/N.lean:5:1: warning: ",
        ),
        (
            "nested-empty-warning-m-colon",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning:",
            "see /src/N.lean:5:1: warning:",
        ),
        (
            "nested-empty-warning-m-end",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning",
            "see /src/N.lean:5:1: warning",
        ),
        (
            "nested-empty-warning-n-trailing",
            "N.lean:5:1: error: see /src/M.lean:5:1: warning: ",
            "see /src/M.lean:5:1: warning: ",
        ),
        (
            "nested-empty-warning-tab",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning:\t",
            "see /src/N.lean:5:1: warning:\t",
        ),
        (
            "nested-empty-warning-bracket",
            "[M.lean]:5:1: error: see /src/N.lean:5:1: warning: ",
            "see /src/N.lean:5:1: warning: ",
        ),
        (
            "nested-warning-message",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning: x",
            "see /src/N.lean:5:1: warning: x",
        ),
        (
            "nested-warning-whitespace",
            "M.lean:5:1: error: see /src/N.lean:5:1: warning inner",
            "see /src/N.lean:5:1: warning inner",
        ),
    ] {
        let fixture = fixture_with_digest(label, |_, _, _| line.to_string());
        assert_eq!(fixture.alpha_line, 5, "{label}");
        let module = fixture.report.lean_module.as_ref().expect("module");
        assert!(!fixture.report.is_success(), "{label}");
        assert_eq!(
            module.diagnostics,
            vec![message.to_string()],
            "{label}: complete outer raw diagnostic"
        );
        for row in &fixture.report.obligations {
            assert!(
                row.lean_diagnostics.is_empty(),
                "{label}: ambiguous boundary must not attribute a row"
            );
        }
        assert!(
            module.theorem_failures.is_empty(),
            "{label}: ambiguous boundary must not record a theorem failure"
        );

        let result = module.result.as_ref().expect("result");
        let parsed = parse_lean_output(&result.stdout, &result.stderr);
        assert_eq!(parsed.diagnostics.len(), 1, "{label}");
        assert_eq!(parsed.error_count(), 1, "{label}");
        assert_eq!(parsed.malformed_count(), 0, "{label}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file, None, "{label}");
        assert_eq!(diagnostic.line, None, "{label}");
        assert_eq!(diagnostic.column, None, "{label}");
        assert_eq!(diagnostic.severity, "error", "{label}");
        assert_eq!(diagnostic.message, message, "{label}");
        assert!(diagnostic.theorem_hits.is_empty(), "{label}");
        assert!(parsed.theorem_hits.is_empty(), "{label}");

        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(
            json["lean_module"]["diagnostics"],
            serde_json::json!([message]),
            "{label}: JSON raw diagnostic"
        );
        assert_eq!(
            json["lean_module"]["theorem_failure_count"], 0,
            "{label}: JSON theorem failure count"
        );
        for index in 0..2 {
            assert_eq!(
                json["obligations"][index]["lean_diagnostic_count"], 0,
                "{label}: JSON row {index}"
            );
        }
        let markdown = fixture.report.to_markdown();
        assert!(markdown.contains("Lean diagnostics: 1"), "{label}");
        assert!(markdown.contains("Lean theorem failures: 0"), "{label}");
    }

    let outer_warning = fixture_with_digest("nested-empty-error-outer-warning", |_, _, _| {
        "M.lean:5:1: warning: see /src/N.lean:5:1: error: ".to_string()
    });
    let module = outer_warning.report.lean_module.as_ref().expect("module");
    assert!(!outer_warning.report.is_success());
    assert_eq!(
        module.diagnostics,
        vec![
            "see /src/N.lean:5:1: error: ".to_string(),
            "M.lean:5:1: warning: see /src/N.lean:5:1: error:".to_string(),
        ]
    );
    for row in &outer_warning.report.obligations {
        assert!(row.lean_diagnostics.is_empty());
    }
    assert!(module.theorem_failures.is_empty());
    let parsed = parse_lean_output(
        &module.result.as_ref().expect("result").stdout,
        &module.result.as_ref().expect("result").stderr,
    );
    assert_eq!(parsed.diagnostics.len(), 2);
    assert_eq!(parsed.error_count(), 1);
    assert_eq!(parsed.diagnostics[0].severity, "warning");
    assert_eq!(
        parsed.diagnostics[0].message,
        "see /src/N.lean:5:1: error: "
    );
    assert_eq!(parsed.diagnostics[1].severity, "error");
    assert_eq!(
        parsed.diagnostics[1].message,
        "M.lean:5:1: warning: see /src/N.lean:5:1: error:"
    );
    assert!(parsed.diagnostics.iter().all(|diagnostic| {
        diagnostic.file.is_none() && diagnostic.line.is_none() && diagnostic.column.is_none()
    }));
}

#[cfg(unix)]
#[test]
fn invalid_coordinates_preserve_baseline_fields_without_physical_attribution() {
    for (label, line, expected_line, expected_column, message) in [
        (
            "invalid-column",
            "M.lean:5:x: error: type mismatch",
            Some(5),
            None,
            "type mismatch",
        ),
        (
            "overflow-column",
            "M.lean:5:18446744073709551616: error: type mismatch",
            Some(5),
            None,
            "type mismatch",
        ),
        (
            "invalid-line",
            "M.lean:+5:1: error: type mismatch",
            None,
            Some(1),
            "type mismatch",
        ),
    ] {
        let fixture = fixture_with_digest(label, |_, _, _| line.to_string());
        let module = fixture.report.lean_module.as_ref().expect("module");
        assert!(!fixture.report.is_success(), "{label}");
        assert_eq!(module.diagnostics, vec![message.to_string()], "{label}");
        for row in &fixture.report.obligations {
            assert!(
                row.lean_diagnostics.is_empty(),
                "{label}: invalid coordinates must not attribute a row: {:?}",
                row.lean_diagnostics
            );
        }
        assert!(
            module.theorem_failures.is_empty(),
            "{label}: invalid coordinates must not attribute a theorem failure"
        );
        let result = module.result.as_ref().expect("result");
        let parsed = parse_lean_output(&result.stdout, &result.stderr);
        assert_eq!(parsed.diagnostics.len(), 1, "{label}");
        assert_eq!(parsed.error_count(), 1, "{label}");
        assert_eq!(parsed.malformed_count(), 0, "{label}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file.as_deref(), Some("M.lean"), "{label}");
        assert_eq!(diagnostic.line, expected_line, "{label}");
        assert_eq!(diagnostic.column, expected_column, "{label}");
        assert_eq!(diagnostic.severity, "error", "{label}");
        assert_eq!(diagnostic.message, message, "{label}");
        let json = parsed_json(&fixture.report.to_json());
        assert_eq!(json["lean_module"]["diagnostic_count"], 1, "{label}");
        assert_eq!(json["lean_module"]["theorem_failure_count"], 0, "{label}");
        assert_eq!(
            json["obligations"][0]["lean_diagnostic_count"], 0,
            "{label}"
        );
    }

    let control = fixture_with_digest("valid-coordinate-control", |_, _, _| {
        "M.lean:5:1: error: type mismatch".to_string()
    });
    assert_eq!(
        control.report.obligations[0].lean_diagnostics,
        vec!["type mismatch".to_string()]
    );
    assert_eq!(
        control
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![control.alpha_witness.clone()]
    );
}

#[cfg(unix)]
#[test]
fn baseline_severity_forms_attribute_only_with_valid_source_coordinates() {
    let foreign = fixture_with_digest("baseline-severity-foreign", |_, _, _| {
        "N.lean:5:1: error(lean.unknownIdentifier): Unknown identifier `x`".to_string()
    });
    let module = foreign.report.lean_module.as_ref().expect("module");
    assert!(!foreign.report.is_success());
    assert_eq!(
        module.diagnostics,
        vec!["(lean.unknownIdentifier): Unknown identifier `x`".to_string()]
    );
    assert!(foreign.report.obligations[0].lean_diagnostics.is_empty());
    assert!(module.theorem_failures.is_empty());

    let checked = fixture_with_digest("baseline-severity-checked", |_, _, _| {
        "M.lean:5:1: error(lean.unknownIdentifier): Unknown identifier `x`".to_string()
    });
    assert_eq!(
        checked.report.obligations[0].lean_diagnostics,
        vec!["(lean.unknownIdentifier): Unknown identifier `x`".to_string()]
    );
    assert_eq!(
        checked
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures,
        vec![checked.alpha_witness.clone()]
    );
}

#[cfg(unix)]
#[test]
fn baseline_recognition_corpus_preserves_pre_u38_plain_and_bracket_outcomes() {
    for (line, errors, malformed, file, line_number, column, severity, message) in [
        (
            "N.lean:5:1: errors found",
            1usize,
            0usize,
            Some("N.lean"),
            Some(5usize),
            Some(1usize),
            "error",
            "s found",
        ),
        (
            "N.lean:5:1: errorCode: failed",
            1,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "error",
            "Code: failed",
        ),
        (
            "N.lean:5:1: error123: type mismatch",
            1,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "error",
            "123: type mismatch",
        ),
        (
            "N.lean:5:1: error(lean.unknownIdentifier): Unknown identifier `x`",
            1,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "error",
            "(lean.unknownIdentifier): Unknown identifier `x`",
        ),
        (
            "N.lean:5:x: error type mismatch",
            1,
            0,
            Some("N.lean"),
            Some(5),
            None,
            "error",
            "type mismatch",
        ),
        (
            "N.lean:5:18446744073709551616: error type mismatch",
            1,
            0,
            Some("N.lean"),
            Some(5),
            None,
            "error",
            "type mismatch",
        ),
        (
            "N.lean:5:1: error\ttype mismatch",
            1,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "error",
            "type mismatch",
        ),
        (
            "N.lean:5:1: warning: ",
            0,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "warning",
            "",
        ),
        (
            "N.lean:5:1: info: ",
            0,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "info",
            "",
        ),
        (
            "N.lean:5:1: warning",
            0,
            0,
            Some("N.lean"),
            Some(5),
            Some(1),
            "warning",
            "",
        ),
        (
            "M.lean:5:x: error: type mismatch",
            1,
            0,
            Some("M.lean"),
            Some(5),
            None,
            "error",
            "type mismatch",
        ),
        (
            "M.lean:5:18446744073709551616: error: type mismatch",
            1,
            0,
            Some("M.lean"),
            Some(5),
            None,
            "error",
            "type mismatch",
        ),
        (
            "M.lean:5:1: error: reported: warning: inner text",
            1,
            0,
            Some("M.lean"),
            Some(5),
            Some(1),
            "error",
            "reported: warning: inner text",
        ),
    ] {
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.error_count(), errors, "{line:?}");
        assert_eq!(parsed.malformed_count(), malformed, "{line:?}");
        assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file.as_deref(), file, "{line:?}");
        assert_eq!(diagnostic.line, line_number, "{line:?}");
        assert_eq!(diagnostic.column, column, "{line:?}");
        assert_eq!(diagnostic.severity, severity, "{line:?}");
        assert_eq!(diagnostic.message, message, "{line:?}");
    }

    for line in [
        "[N.lean]:5:18446744073709551616: warning: see M.lean:5:1: warning: nested",
        "[N.lean]:18446744073709551616:1: info: see M.lean:5:1: info: nested",
        "[N.lean]:5:18446744073709551616: warning: normal",
    ] {
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.diagnostics.len(), 0, "{line:?}");
        assert_eq!(parsed.error_count(), 1, "{line:?}");
        assert_eq!(parsed.malformed_count(), 1, "{line:?}");
    }

    for (line, severity, message) in [
        (
            "M.lean:5:1: error(lean.unknownIdentifier): see /src/N.lean:5:1: warning: inner",
            "error",
            "(lean.unknownIdentifier): see /src/N.lean:5:1: warning: inner",
        ),
        (
            "N.lean:5:1: error(lean.unknownIdentifier): see /src/M.lean:5:1: warning: x /src/N.lean:5:1: warning: y",
            "error",
            "(lean.unknownIdentifier): see /src/M.lean:5:1: warning: x /src/N.lean:5:1: warning: y",
        ),
        (
            "M.lean:5:1: error/N.lean:5:1: warning: type mismatch",
            "error",
            "/N.lean:5:1: warning: type mismatch",
        ),
        (
            "M.lean:5:1: error: see /src/N.lean:5:1: warning: ",
            "error",
            "see /src/N.lean:5:1: warning: ",
        ),
        (
            "[M.lean]:5:1: error: see /src/N.lean:5:1: warning: ",
            "error",
            "see /src/N.lean:5:1: warning: ",
        ),
    ] {
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file, None, "{line:?}");
        assert_eq!(diagnostic.line, None, "{line:?}");
        assert_eq!(diagnostic.column, None, "{line:?}");
        assert_eq!(diagnostic.severity, severity, "{line:?}");
        assert_eq!(diagnostic.message, message, "{line:?}");
        assert!(diagnostic.theorem_hits.is_empty(), "{line:?}");
        assert!(parsed.theorem_hits.is_empty(), "{line:?}");
    }

    for (line, severity, message) in [
        (
            "M.lean:5:1: error/N.lean:5:1: type mismatch",
            "error",
            "/N.lean:5:1: type mismatch",
        ),
        (
            "M.lean:5:1: errors/N.lean:5:1: type mismatch",
            "error",
            "s/N.lean:5:1: type mismatch",
        ),
    ] {
        let parsed = parse_lean_output(line, "");
        assert_eq!(parsed.diagnostics.len(), 1, "{line:?}");
        let diagnostic = &parsed.diagnostics[0];
        assert_eq!(diagnostic.file, None, "{line:?}");
        assert_eq!(diagnostic.line, None, "{line:?}");
        assert_eq!(diagnostic.column, None, "{line:?}");
        assert_eq!(diagnostic.severity, severity, "{line:?}");
        assert_eq!(diagnostic.message, message, "{line:?}");
        assert!(diagnostic.theorem_hits.is_empty(), "{line:?}");
    }

    for (line, severity, message) in [
        (
            "build: error/M.lean:5:1: error: type mismatch",
            "error",
            "type mismatch",
        ),
        (
            "build: warning/M.lean:5:1: warning: direct",
            "warning",
            "direct",
        ),
    ] {
        let parsed = parse_lean_output(line, "");
        let diagnostic = &parsed.diagnostics[0];
        assert!(
            diagnostic
                .file
                .as_ref()
                .is_some_and(|file| file.ends_with("M.lean"))
        );
        assert_eq!(diagnostic.line, Some(5));
        assert_eq!(diagnostic.column, Some(1));
        assert_eq!(diagnostic.severity, severity);
        assert_eq!(diagnostic.message, message);
    }

    let bracketed_path = parse_lean_output("[build: error/M.lean]:5:1: error: type mismatch", "");
    assert_eq!(bracketed_path.diagnostics.len(), 1);
    assert_eq!(
        bracketed_path.diagnostics[0].file.as_deref(),
        Some("[build: error/M.lean]")
    );
    assert_eq!(bracketed_path.diagnostics[0].line, Some(5));
    assert_eq!(bracketed_path.diagnostics[0].column, Some(1));
    assert_eq!(bracketed_path.diagnostics[0].severity, "error");
    assert_eq!(bracketed_path.diagnostics[0].message, "type mismatch");

    let foreign = fixture_with_digest("baseline-foreign-suppression", |_, _, _| {
        "N.lean:5:1: errors found\nN.lean:5:1: errorCode: failed\nN.lean:5:1: error123: type mismatch".to_string()
    });
    assert_eq!(
        foreign
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .diagnostics,
        vec![
            "s found".to_string(),
            "Code: failed".to_string(),
            "123: type mismatch".to_string(),
        ]
    );
    assert!(
        foreign
            .report
            .obligations
            .iter()
            .all(|row| row.lean_diagnostics.is_empty())
    );
    assert!(
        foreign
            .report
            .lean_module
            .as_ref()
            .expect("module")
            .theorem_failures
            .is_empty()
    );
}
