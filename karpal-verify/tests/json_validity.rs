// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::fs;

use karpal_proof::Property;
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan,
    LeanConfig, LeanManifest, LeanManifestPrelude, LeanManifestProject, LeanManifestTheorem,
    Obligation, ObligationBundle, ObligationError, ObligationReport, Origin, SmtConfig, SmtOutput,
    Sort, SymbolDeclaration, Term, VerificationReport, VerificationSession, VerificationTier,
    VerifierRunner, dry_run_bundle_artifacts, export_lean_module, json, parse_lean_output,
};

struct TrickyProperty;

impl Property for TrickyProperty {
    const NAME: &'static str = "tricky property";
}

struct DiagnosticRunner {
    message: String,
}

impl VerifierRunner for DiagnosticRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        match plan.kind {
            CommandKind::Smt => ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Unsat,
                stdout: "unsat".into(),
                stderr: String::new(),
                exit_code: Some(0),
                backend_version: None,
                smt_output: Some(SmtOutput {
                    status: Some(ExecutionStatus::Unsat),
                    statuses: vec![ExecutionStatus::Unsat],
                    error_lines: Vec::new(),
                    model: None,
                    reason_unknown: None,
                    non_response_lines: Vec::new(),
                }),
                lean_output: None,
                artifact_digest_at_execution: plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned()),
                output_truncated: false,
            },
            CommandKind::Lean => {
                let stdout = format!(
                    "{{\"severity\":\"info\",\"message\":{}}}",
                    json::string(&self.message)
                );
                let lean_output = parse_lean_output(&stdout, "");
                ExecutionResult {
                    plan: plan.clone(),
                    status: ExecutionStatus::Success,
                    stdout,
                    stderr: String::new(),
                    exit_code: Some(0),
                    backend_version: None,
                    smt_output: None,
                    lean_output: Some(lean_output),
                    artifact_digest_at_execution: plan
                        .binding
                        .as_ref()
                        .and_then(|binding| binding.input_digests().first().cloned()),
                    output_truncated: false,
                }
            }
            CommandKind::Kani => ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Success,
                stdout: "VERIFICATION:- SUCCESSFUL".into(),
                stderr: String::new(),
                exit_code: Some(0),
                backend_version: None,
                smt_output: None,
                lean_output: None,
                artifact_digest_at_execution: plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned()),
                output_truncated: false,
            },
        }
    }
}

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

    let root = std::env::temp_dir().join(format!(
        "karpal_verify_json_validity_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let session_bundle = ObligationBundle::semigroup(
        name.clone(),
        Origin::new("karpal-core", "Semigroup for Sum<i32>"),
        Sort::Int,
        "combine",
    );
    let session =
        VerificationSession::new(session_bundle, ArtifactLayout::new(&root), "KarpalVerify")
            .with_smt_config(SmtConfig::default())
            .with_lean_config(LeanConfig::default());
    let output = session
        .verify_with_ci_outputs(&DiagnosticRunner {
            message: name.clone(),
        })
        .expect("session sidecar outputs should be written");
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

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn opaque_absence_is_explicit_and_defined_sessions_keep_kani_json_valid() {
    let name = "defined-json".to_string();
    let root =
        std::env::temp_dir().join(format!("karpal_verify_json_defined_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);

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
    let output = VerificationSession::new(
        defined,
        ArtifactLayout::new(root.join("defined")),
        "KarpalVerify",
    )
    .with_report_stem("summary")
    .verify_with_ci_outputs(&DiagnosticRunner {
        message: name.clone(),
    })
    .expect("defined session should write JSON");
    assert!(output.report.is_success());
    let report_json: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&output.report_files.json_path).expect("defined report json readable"),
    )
    .expect("defined report json parses");
    assert_eq!(report_json["obligations"][0]["kani"]["status"], "success");
    let manifest_text = fs::read_to_string(
        output
            .report_files
            .lean_manifest_path
            .as_deref()
            .expect("lean manifest path is present"),
    )
    .expect("defined manifest readable");
    let _: serde_json::Value =
        serde_json::from_str(&manifest_text).expect("defined manifest json parses");
    let _ = fs::remove_dir_all(&root);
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
