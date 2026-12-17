// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use karpal_verify::{
    ArtifactBatch, ArtifactKind, ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus,
    InvocationPlan, LeanConfig, LeanOutput, Obligation, ObligationBundle, Origin, SmtConfig,
    SmtOutput, Sort, SymbolDeclaration, Term, VerifierRunner, dry_run_bundle_artifacts,
    execute_report,
};

fn bundle() -> ObligationBundle {
    let origin = Origin::new("karpal-verify", "serialization");
    ObligationBundle::new("serialization", origin.clone()).with(
        Obligation::for_property::<karpal_proof::IsAssociative>(
            "x",
            origin,
            karpal_verify::VerificationTier::External,
            Term::eq(Term::app("k", []), Term::int(1)),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            "k",
            Sort::Int,
            Term::int(1),
        )),
    )
}

struct KaniFailureStub;

impl VerifierRunner for KaniFailureStub {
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
            CommandKind::Lean => ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Success,
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(0),
                backend_version: None,
                smt_output: None,
                lean_output: Some(LeanOutput {
                    diagnostics: Vec::new(),
                    theorem_hits: Vec::new(),
                    sorry_count: 0,
                    malformed_lines: Vec::new(),
                }),
                artifact_digest_at_execution: plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned()),
                output_truncated: false,
            },
            CommandKind::Kani => ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Failure,
                stdout: String::new(),
                stderr: "failed".into(),
                exit_code: Some(1),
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
fn failed_and_unrun_backends_serialize_differently() {
    let bundle = bundle();
    let layout = ArtifactLayout::new("target/karpal-verify-backend-serialization");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let failed = execute_report(&bundle, &artifacts, &KaniFailureStub);

    let mut without_kani = ArtifactBatch {
        root: artifacts.root.clone(),
        records: artifacts.records.clone(),
        plans: artifacts.plans.clone(),
        lean_export: artifacts.lean_export.clone(),
        lean_project: artifacts.lean_project.clone(),
        lean_manifest: artifacts.lean_manifest.clone(),
    };
    without_kani
        .plans
        .retain(|plan| plan.kind != CommandKind::Kani);
    without_kani
        .records
        .retain(|record| record.kind != ArtifactKind::Kani);
    let unrun = execute_report(&bundle, &without_kani, &KaniFailureStub);

    let failed_obligation_json = failed.obligations[0].to_json();
    let unrun_obligation_json = unrun.obligations[0].to_json();
    assert!(
        failed_obligation_json.contains("\"kani\":{\"status\":\"failure\""),
        "unexpected obligation json: {failed_obligation_json}"
    );
    assert!(
        unrun_obligation_json.contains("\"kani\":{\"status\":\"unrun\"}"),
        "unexpected obligation json: {unrun_obligation_json}"
    );
    assert_ne!(failed_obligation_json, unrun_obligation_json);

    let failed_report_json = failed.to_json();
    let unrun_report_json = unrun.to_json();
    assert!(failed_report_json.contains("\"kani\":{\"status\":\"failure\""));
    assert!(unrun_report_json.contains("\"kani\":{\"status\":\"unrun\"}"));
    assert_ne!(failed_report_json, unrun_report_json);

    let failed_obligation_markdown = failed.obligations[0].to_markdown();
    let unrun_obligation_markdown = unrun.obligations[0].to_markdown();
    assert_ne!(failed_obligation_markdown, unrun_obligation_markdown);
    // The report-level markdown renders the Lean backend line through the
    // same renderer; a batch without the Lean plan is the `unrun` witness.
    let mut without_lean = ArtifactBatch {
        root: artifacts.root.clone(),
        records: artifacts.records.clone(),
        plans: artifacts.plans.clone(),
        lean_export: artifacts.lean_export.clone(),
        lean_project: artifacts.lean_project.clone(),
        lean_manifest: artifacts.lean_manifest.clone(),
    };
    without_lean
        .plans
        .retain(|plan| plan.kind != CommandKind::Lean);
    let unrun_lean_markdown =
        execute_report(&bundle, &without_lean, &KaniFailureStub).to_markdown();
    assert!(
        unrun_lean_markdown.contains("Lean backend: unrun"),
        "unexpected markdown: {unrun_lean_markdown}"
    );
    assert!(
        failed.to_markdown().contains("Lean backend: success"),
        "unexpected markdown: {}",
        failed.to_markdown()
    );
}

#[test]
fn opaque_rows_serialize_kani_as_unrun_without_dropping_other_backends() {
    let origin = Origin::new("karpal-verify", "serialization");
    let bundle = ObligationBundle::new("opaque_serialization", origin.clone())
        .with(Obligation::associativity("x", origin, Sort::Int, "combine"));
    let layout = ArtifactLayout::new("target/karpal-verify-backend-serialization-opaque");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque dry run artifacts should be created");
    assert!(artifacts.plan(CommandKind::Smt, 0).is_some());
    assert!(artifacts.plan(CommandKind::Kani, 0).is_none());
    assert!(artifacts.record(ArtifactKind::Smt, 0).is_some());
    assert!(artifacts.record(ArtifactKind::Kani, 0).is_none());
    assert!(
        artifacts
            .plans
            .iter()
            .any(|plan| plan.kind == CommandKind::Lean)
    );

    let report = execute_report(&bundle, &artifacts, &KaniFailureStub);
    let row_json = report.obligations[0].to_json();
    assert!(
        row_json.contains("\"kani\":{\"status\":\"unrun\"}"),
        "unexpected opaque row json: {row_json}"
    );
    assert!(
        row_json.contains("\"smt\":{\"status\":\"unsat\",\"trusted\":true"),
        "SMT trust must survive opaque Kani absence: {row_json}"
    );
}

#[cfg(feature = "amari")]
#[test]
fn every_emitted_json_parses_with_a_control_character_name() {
    use karpal_proof::Property;
    use karpal_verify::{ObligationBundle, Term, VerificationTier, three_tier_report};

    struct TrickyProperty;

    impl Property for TrickyProperty {
        const NAME: &'static str = "tricky property";
    }

    let name = "tab\treturn\rnull\0quote\"backslash\\".to_string();
    let obligation = Obligation::for_property::<TrickyProperty>(
        name.clone(),
        Origin::new("karpal-verify", name.clone()),
        VerificationTier::External,
        Term::bool(true),
    );
    let bundle = ObligationBundle::new(name.clone(), Origin::new("karpal-verify", name.clone()))
        .with(obligation);
    let report = three_tier_report(&bundle, &[], None);
    let raw = report.to_json();
    let parsed: serde_json::Value =
        serde_json::from_str(&raw).expect("three-tier sidecar json should parse");
    assert_eq!(parsed["bundle_name"], name);
    assert_eq!(parsed["obligations"][0]["name"], name);
}
