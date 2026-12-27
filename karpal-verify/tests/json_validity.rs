// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

#[cfg(unix)]
use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

#[cfg(unix)]
use karpal_proof::Property;
use karpal_verify::json;
#[cfg(unix)]
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, LeanConfig, LeanManifest, LeanManifestPrelude,
    LeanManifestProject, LeanManifestTheorem, LocalProcessRunner, Obligation, ObligationBundle,
    ObligationError, ObligationReport, Origin, SmtConfig, Sort, SymbolDeclaration, Term,
    VerificationReport, VerificationSession, VerificationTier, dry_run_bundle_artifacts,
    execute_report, export_lean_module, write_bundle_artifacts,
};

#[cfg(unix)]
struct TrickyProperty;

#[cfg(unix)]
impl Property for TrickyProperty {
    const NAME: &'static str = "tricky property";
}

#[cfg(unix)]
static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

#[cfg(unix)]
fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let base = std::env::temp_dir();
    let pid = std::process::id();
    common::fixture::claim_unique("json_validity", |attempt| {
        let leaf = format!("karpal_verify_json_{label}_{pid}_{id}");
        base.join(common::fixture::candidate_name(&leaf, attempt))
    })
}

#[cfg(unix)]
fn write_tool(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).expect("fixture tool dir");
    let path = dir.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("fixture tool write");
    let mut permissions = fs::metadata(&path).expect("fixture metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("fixture chmod");
    path
}

#[cfg(unix)]
#[test]
fn control_character_manifest_round_trip_and_cr_origin_refusal() {
    let name = "tab\treturn\rnull\0quote\"backslash\\".to_string();

    let obligation = Obligation::for_property::<TrickyProperty>(
        name.clone(),
        Origin::new("karpal-verify", "manifest"),
        VerificationTier::External,
        Term::bool(true),
    );
    let report = VerificationReport {
        bundle_name: name.clone(),
        root: name.clone(),
        obligations: vec![ObligationReport {
            obligation_id: 0,
            obligation: obligation.clone(),
            obligation_name: name.clone(),
            summary: name.clone(),
            artifact_path: Some(name.clone()),
            lean_theorem_ref: Some(name.clone()),
            lean_diagnostics: vec![name.clone()],
            result: None,
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        }],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let report_json: serde_json::Value =
        serde_json::from_str(&report.to_json()).expect("report json should parse");
    assert_eq!(report_json["bundle_name"], name);
    assert_eq!(report_json["root"], name);
    assert_eq!(report_json["obligations"][0]["name"], name);
    assert_eq!(report_json["obligations"][0]["summary"], name);
    assert_eq!(report_json["obligations"][0]["artifact_path"], name);
    assert_eq!(report_json["obligations"][0]["lean_theorem_ref"], name);

    let origin = Origin::new("karpal-verify", "manifest");
    let bundle = ObligationBundle::new("manifest", origin.clone()).with(obligation.clone());
    let layout = ArtifactLayout::new("target/karpal-verify-json-validity");
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let batch_manifest_json: serde_json::Value = serde_json::from_str(
        &batch
            .lean_manifest
            .as_ref()
            .expect("lean manifest should be present")
            .to_json(),
    )
    .expect("artifact-batch manifest json should parse");
    assert_eq!(batch_manifest_json["theorems"][0]["obligation_name"], name);

    let cr_origin_obligation = Obligation::for_property::<TrickyProperty>(
        "ordinary_cr_origin",
        Origin::new("karpal-verify", "item\rpath"),
        VerificationTier::External,
        Term::bool(true),
    );
    assert_eq!(cr_origin_obligation.validate(), Ok(()));
    assert!(matches!(
        export_lean_module("KarpalVerify", std::slice::from_ref(&cr_origin_obligation)),
        Err(ObligationError::UnsupportedExport {
            backend: "lean",
            ..
        })
    ));

    let lean_manifest = LeanManifest {
        schema_version: "1".into(),
        module_name: name.clone(),
        project: LeanManifestProject {
            package_name: name.clone(),
            toolchain: name.clone(),
            requires_mathlib: false,
        },
        prelude: LeanManifestPrelude {
            imports: vec![name.clone()],
            aliases: Vec::new(),
        },
        theorems: vec![LeanManifestTheorem {
            obligation_name: name.clone(),
            theorem_name: name.clone(),
            witness_ref: name.clone(),
            declaration_start_line: 1,
            declaration_end_line: 2,
        }],
        report_files: None,
    };
    let lean_manifest_json: serde_json::Value =
        serde_json::from_str(&lean_manifest.to_json()).expect("lean manifest json should parse");
    assert_eq!(lean_manifest_json["module_name"], name);
    assert_eq!(lean_manifest_json["prelude"]["imports"][0], name);
    assert_eq!(lean_manifest_json["theorems"][0]["obligation_name"], name);
    assert_eq!(lean_manifest_json["theorems"][0]["theorem_name"], name);
    assert_eq!(lean_manifest_json["theorems"][0]["witness_ref"], name);

    let root = temp_dir("validity");
    let tools = root.join("tools");
    let smt_tool = write_tool(
        &tools,
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let lean_stdout = format!(
        "{{\"severity\":\"info\",\"message\":{}}}",
        json::string(&name)
    );
    fs::write(tools.join("lean-output.json"), &lean_stdout).expect("lean fixture stdout write");
    let lean_tool = write_tool(
        &tools,
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output.json\" || exit $?\nexit 0\n",
    );
    let session_bundle = ObligationBundle::semigroup(
        name.clone(),
        Origin::new("karpal-core", "Semigroup for Sum<i32>"),
        Sort::Int,
        "combine",
    );
    let session =
        VerificationSession::new(session_bundle, ArtifactLayout::new(&root), "KarpalVerify")
            .with_smt_config(SmtConfig::new(smt_tool.to_str().expect("utf8")))
            .with_lean_config(LeanConfig::new(lean_tool.to_str().expect("utf8")));
    let output = session
        .verify_with_ci_outputs(&LocalProcessRunner::new())
        .expect("session sidecar outputs should be written");
    common::execution::assert_report_execution(
        &output.report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(false)
            .require_lean_module(true)
            .with_lean(common::execution::LeanExpectation::exact(&lean_stdout).trusted(true)),
        "json validity session control",
    );
    assert!(
        output.report.is_success(),
        "actual checking fixture should succeed: {:?}",
        output.report.failed_backend_details()
    );
    let session_json_text =
        fs::read_to_string(&output.report_files.json_path).expect("report json should be readable");
    let session_json: serde_json::Value =
        serde_json::from_str(&session_json_text).expect("session report json should parse");
    assert_eq!(session_json["bundle_name"], name);
    let sidecar_text = fs::read_to_string(
        output
            .report_files
            .lean_diagnostics_json_path
            .as_deref()
            .expect("lean diagnostics sidecar should be present"),
    )
    .expect("sidecar json should be readable");
    let sidecar_json: serde_json::Value =
        serde_json::from_str(&sidecar_text).expect("session sidecar json should parse");
    assert_eq!(sidecar_json["module_diagnostics"][0], name);
    let manifest_text = fs::read_to_string(
        output
            .report_files
            .lean_manifest_path
            .as_deref()
            .expect("lean manifest path should be present"),
    )
    .expect("lean manifest should be readable");
    let _: serde_json::Value =
        serde_json::from_str(&manifest_text).expect("written lean manifest json should parse");
}

#[cfg(unix)]
#[test]
fn opaque_absence_is_explicit_and_defined_sessions_keep_kani_json_valid() {
    let root = temp_dir("defined");

    let opaque = ObligationBundle::semigroup(
        "opaque_json",
        Origin::new("karpal-core", "Semigroup for Sum<i32>"),
        Sort::Int,
        "combine",
    );
    let opaque_batch = dry_run_bundle_artifacts(
        &opaque,
        &ArtifactLayout::new(root.join("opaque")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque dry run artifacts should be created");
    assert!(opaque_batch.plan(CommandKind::Smt, 0).is_some());
    assert!(opaque_batch.plan(CommandKind::Kani, 0).is_none());
    assert!(opaque_batch.record(ArtifactKind::Kani, 0).is_none());
    assert!(
        opaque_batch
            .plans
            .iter()
            .any(|plan| plan.kind == CommandKind::Lean)
    );

    let tools = root.join("defined-tools");
    let smt_tool = write_tool(
        &tools,
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let lean_tool = write_tool(
        &tools,
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nexit 0\n",
    );
    let kani_tool = write_tool(
        &tools,
        "kani-tool.sh",
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let defined = ObligationBundle::new("defined_json", Origin::new("karpal-core", "Defined"))
        .with(
            Obligation::for_property::<TrickyProperty>(
                "defined_row",
                Origin::new("karpal-core", "Defined"),
                VerificationTier::External,
                Term::eq(Term::app("k", []), Term::int(1)),
            )
            .with_symbol(SymbolDeclaration::constant_defined(
                "k",
                Sort::Int,
                Term::int(1),
            )),
        );
    let mut artifacts = write_bundle_artifacts(
        &defined,
        &ArtifactLayout::new(root.join("defined")),
        "KarpalVerify",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("defined fixture artifacts should be written");
    for plan in &mut artifacts.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    let report = execute_report(&defined, &artifacts, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "defined session report control",
    );
    assert!(report.is_success());
    let report_file = root.join("defined-summary.json");
    fs::write(&report_file, report.to_json()).expect("defined report file write");
    let report_json: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&report_file).expect("defined report json file readable"),
    )
    .expect("defined report json file parses");
    assert_eq!(report_json["obligations"][0]["kani"]["status"], "success");
    let manifest_file = root.join("KarpalVerify.manifest.json");
    fs::write(
        &manifest_file,
        artifacts
            .lean_manifest
            .as_ref()
            .expect("lean manifest is present")
            .to_json(),
    )
    .expect("defined manifest file write");
    let manifest_json: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&manifest_file).expect("defined manifest file readable"),
    )
    .expect("defined manifest file parses");
    assert!(manifest_json["theorems"].is_array());
}

#[test]
fn escape_string_matches_the_json_grammar_for_every_control_character() {
    for c in 0u8..=0x1f {
        let raw = format!("a{}b", c as char);
        let parsed: String = serde_json::from_str::<String>(&json::string(&raw))
            .expect("escaped control character should parse as JSON");
        assert_eq!(parsed, raw);
    }
}

#[test]
fn strict_json_decoder_preserves_controls_and_rejects_non_json_whitespace() {
    use karpal_verify::json::{self, JsonRecordError};

    let valid = r#"{"severity":"info","message":"ok","nested":{"a":[1,2,{"b":null}]}}"#;
    assert_eq!(
        json::decode_top_level_string_field(valid, "severity"),
        Ok(Some("info".into()))
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":false}"#, "severity"),
        Err(JsonRecordError::NotDiagnostic)
    );
    assert_eq!(
        json::decode_top_level_string_field(r#"{"severity":false,"severity":"ok"}"#, "severity"),
        Err(JsonRecordError::Duplicate)
    );
    for bad in [
        "\u{00a0}{\"severity\":\"info\"}",
        r#"{"severity":"info","message":"ok","pos":-}"#,
        r#"[{"severity":"error","message":"failed"}]"#,
        "\u{feff}{\"severity\":\"error\"}",
    ] {
        let result = if bad.starts_with('[') {
            assert_eq!(
                json::decode_top_level_string_field(bad, "severity"),
                Err(JsonRecordError::NotDiagnostic)
            );
            continue;
        } else {
            json::decode_top_level_string_field(bad, "severity")
        };
        assert!(
            matches!(result, Err(JsonRecordError::Malformed { .. })),
            "expected malformed for {bad:?}: {result:?}"
        );
    }
    let escaped = format!(
        "{{\"severity\":\"info\",\"message\":{}}}",
        json::string("tab\treturn\rquote\"")
    );
    assert_eq!(
        json::decode_top_level_string_field(&escaped, "message"),
        Ok(Some("tab\treturn\rquote\"".into()))
    );
}
