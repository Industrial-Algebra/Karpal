// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[cfg(unix)]
mod common;

#[cfg(unix)]
use std::fs;

#[cfg(unix)]
use karpal_verify::{
    ArtifactBatch, ArtifactKind, ArtifactLayout, CommandKind, ExecutionStatus, LeanConfig,
    LocalProcessRunner, Obligation, ObligationBundle, Origin, SmtConfig, Sort, SymbolDeclaration,
    Term, execute_report, write_bundle_artifacts,
};

#[cfg(unix)]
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

#[cfg(unix)]
fn claimed_root(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("backend_serialization", |id| {
        let base = format!("karpal-verify-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
fn write_tool(root: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(root).expect("fixture dir");
    let path = root.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("fixture write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
fn fixture_batch(
    root: &std::path::Path,
    bundle: &ObligationBundle,
) -> karpal_verify::ArtifactBatch {
    let smt_tool = write_tool(
        root,
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let lean_tool = write_tool(
        root,
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nexit 0\n",
    );
    let kani_tool = write_tool(
        root,
        "kani-tool.sh",
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- FAILED\\n'\nexit 0\n",
    );
    let mut batch = write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        "KarpalVerify",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("artifacts should be written");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    batch
}

#[cfg(unix)]
#[test]
fn failed_and_unrun_backends_serialize_differently() {
    let bundle = bundle();
    let root = claimed_root("backend-serialization");
    let artifacts = fixture_batch(root.path(), &bundle);

    let failed = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let failed_oracle = common::execution::ReportOracle::fixture_success()
        .require_kani_rows(true)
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
                ExecutionStatus::Failure,
                common::execution::KANI_FAILED,
            )
            .trusted(false),
        )
        .with_lean(common::execution::LeanExpectation::clean().trusted(true));
    common::execution::assert_report_execution(&failed, &failed_oracle, "failed report control");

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
    let unrun = execute_report(&bundle, &without_kani, &LocalProcessRunner::new());
    let unrun_oracle = common::execution::ReportOracle {
        require_kani_rows: false,
        ..failed_oracle.clone()
    };
    common::execution::assert_report_execution(&unrun, &unrun_oracle, "unrun report control");
    assert!(unrun.obligations[0].kani_result.is_none());

    let failed_obligation_json = failed.obligations[0].to_json();
    let unrun_obligation_json = unrun.obligations[0].to_json();
    assert!(
        failed_obligation_json.contains("\"kani\":{\"status\":\"failure\",\"outcome\":\"failed\""),
        "unexpected obligation json: {failed_obligation_json}"
    );
    assert!(
        unrun_obligation_json.contains("\"kani\":{\"status\":\"unrun\",\"outcome\":\"unrun\",\"trusted\":false,\"reason\":null}"),
        "unexpected obligation json: {unrun_obligation_json}"
    );
    assert_ne!(failed_obligation_json, unrun_obligation_json);

    let failed_report_json = failed.to_json();
    let unrun_report_json = unrun.to_json();
    assert!(failed_report_json.contains("\"kani\":{\"status\":\"failure\",\"outcome\":\"failed\""));
    assert!(unrun_report_json.contains("\"kani\":{\"status\":\"unrun\",\"outcome\":\"unrun\""));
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
    let without_lean_report = execute_report(&bundle, &without_lean, &LocalProcessRunner::new());
    let without_lean_oracle = common::execution::ReportOracle {
        require_lean_module: false,
        ..failed_oracle.clone()
    };
    common::execution::assert_report_execution(
        &without_lean_report,
        &without_lean_oracle,
        "without-lean report control",
    );
    let unrun_lean_markdown = without_lean_report.to_markdown();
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

#[cfg(unix)]
#[test]
fn opaque_rows_serialize_kani_as_unrun_without_dropping_other_backends() {
    let origin = Origin::new("karpal-verify", "serialization");
    let bundle = ObligationBundle::new("opaque_serialization", origin.clone())
        .with(Obligation::associativity("x", origin, Sort::Int, "combine"));
    let root = claimed_root("backend-serialization-opaque");
    let artifacts = fixture_batch(root.path(), &bundle);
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

    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let opaque_oracle = common::execution::ReportOracle::fixture_success()
        .require_kani_rows(false)
        .require_lean_module(true)
        .with_smt(
            common::execution::ExpectedExecution::exact(
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
            )
            .trusted(true),
        )
        .with_lean(common::execution::LeanExpectation::clean().trusted(true));
    common::execution::assert_report_execution(&report, &opaque_oracle, "opaque report control");
    let row_json = report.obligations[0].to_json();
    assert!(
        row_json.contains("\"kani\":{\"status\":\"unrun\",\"outcome\":\"unrun\",\"trusted\":false,\"reason\":null}"),
        "unexpected opaque row json: {row_json}"
    );
    assert!(
        row_json
            .contains("\"smt\":{\"status\":\"unsat\",\"outcome\":\"certified\",\"trusted\":true"),
        "SMT trust must survive opaque Kani absence: {row_json}"
    );
}

#[cfg(feature = "amari")]
#[test]
fn every_emitted_json_parses_with_a_control_character_name() {
    use karpal_proof::Property;
    use karpal_verify::{
        Obligation, ObligationBundle, Origin, Term, VerificationTier, three_tier_report,
    };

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
