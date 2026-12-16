// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

use std::fs;

use karpal_verify::{
    ArtifactLayout, CommandKind, ExecutionResult, ExecutionStatus, InvocationPlan, LeanConfig,
    LocalProcessRunner, Obligation, ObligationBundle, Origin, SmtConfig, Sort, TrustError,
    VerifierRunner, dry_run_bundle_artifacts, execute_report, hash::sha256_hex,
    write_bundle_artifacts,
};

fn digest(obligation: &Obligation) -> String {
    sha256_hex(obligation.canonical().as_bytes())
}

fn one_obligation_bundle(name: &str) -> ObligationBundle {
    ObligationBundle::new(name, Origin::new("karpal-verify", name)).with(Obligation::associativity(
        name,
        Origin::new("karpal-verify", name),
        Sort::Int,
        "combine",
    ))
}

#[test]
fn plans_carry_statement_and_artifact_digests() {
    let bundle = ObligationBundle::monoid(
        "sum_monoid",
        Origin::new("karpal-core", "Monoid for Sum<i32>"),
        Sort::Int,
        "combine",
        "e",
    );
    let root = std::env::temp_dir().join(format!(
        "karpal_verify_plan_binding_digests_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let layout = ArtifactLayout::new(&root);
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");

    let mut smt_or_kani = 0usize;
    let mut lean_plans = 0usize;
    for plan in &batch.plans {
        match plan.kind {
            CommandKind::Smt | CommandKind::Kani => {
                let id = plan.obligation_id.expect("plan carries obligation id");
                let obligation = &bundle.obligations()[id];
                assert_eq!(
                    plan.statement_digest.as_deref(),
                    Some(digest(obligation).as_str())
                );
                let bytes = fs::read(&plan.input_files[0]).expect("artifact should be readable");
                assert_eq!(
                    plan.artifact_digest.as_deref(),
                    Some(sha256_hex(&bytes).as_str())
                );
                smt_or_kani += 1;
            }
            CommandKind::Lean => {
                assert_eq!(plan.statement_digest, None);
                let source = fs::read_to_string(&plan.input_files[0])
                    .expect("lean module artifact should be readable");
                assert_eq!(
                    plan.artifact_digest.as_deref(),
                    Some(sha256_hex(source.as_bytes()).as_str())
                );
                assert_eq!(
                    plan.theorem_digests,
                    bundle.obligations().iter().map(digest).collect::<Vec<_>>()
                );
                lean_plans += 1;
            }
        }
    }
    assert_eq!(
        smt_or_kani, 6,
        "three SMT plans and three Kani plans expected"
    );
    assert_eq!(lean_plans, 1);

    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_rewritten_artifact_is_not_executed() {
    let _data = sh::acquire();
    let bundle = one_obligation_bundle("x");
    let root = std::env::temp_dir().join(format!(
        "karpal_verify_plan_binding_rewritten_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root should be created");
    let marker = root.join("marker");
    let script = format!("touch '{}'\nprintf 'unsat\\n'\nexit 0\n", marker.display());
    let tool = sh::sh_tool(&script);
    let smt = SmtConfig::new(tool.to_str().expect("fixture path is UTF-8"));
    let layout = ArtifactLayout::new(&root);
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &smt,
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");
    let record = batch
        .record(karpal_verify::ArtifactKind::Smt, 0)
        .expect("SMT record should exist");
    assert!(record.path.ends_with("0000-x.smt2"));
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();

    fs::write(&record.path, "; rewritten after export\n").expect("artifact should be rewritten");
    let _ = fs::remove_file(&marker);

    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(
        result.stderr.contains("artifact changed after export"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert!(
        !marker.exists(),
        "the fixture must not have been spawned after the artifact changed"
    );
    let obligation = &bundle.obligations()[0];
    assert!(matches!(
        result.certificate_for(obligation),
        Err(TrustError::ArtifactMismatch { .. })
    ));

    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_certificate_is_served_only_for_the_bound_statement() {
    let _data = sh::acquire();
    let bundle = one_obligation_bundle("bound");
    let bound = bundle.obligations()[0].clone();
    let other = Obligation::associativity(
        "other",
        Origin::new("karpal-verify", "other"),
        Sort::Int,
        "combine",
    );
    let root = std::env::temp_dir().join(format!(
        "karpal_verify_plan_binding_certificate_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    let tool = sh::sh_tool("printf 'unsat\\n'\nexit 0\n");
    let smt = SmtConfig::new(tool.to_str().expect("fixture path is UTF-8"));
    let layout = ArtifactLayout::new(&root);
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &smt,
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();

    let result = LocalProcessRunner::new().run(&plan);
    assert!(result.is_trusted_success());

    let cert = result
        .certificate_for(&bound)
        .expect("bound statement should not error")
        .expect("trusted success should serve a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(digest(&bound).as_str())
    );

    let error = result
        .certificate_for(&other)
        .expect_err("a different statement must be refused");
    assert_eq!(
        error,
        TrustError::Mismatch {
            expected: digest(&other),
            found: Some(digest(&bound)),
        }
    );

    let kani_result = ExecutionResult {
        plan: InvocationPlan {
            kind: CommandKind::Kani,
            executable: "kani".into(),
            args: Vec::new(),
            working_directory: None,
            input_files: Vec::new(),
            obligation_id: Some(0),
            statement_digest: Some(digest(&bound)),
            artifact_digest: Some("kani-harness-digest-under-test".into()),
            theorem_digests: Vec::new(),
        },
        status: ExecutionStatus::Success,
        stdout: "VERIFICATION:- SUCCESSFUL".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: Some("kani-harness-digest-under-test".into()),
        output_truncated: false,
    };
    assert!(
        kani_result
            .certificate_for(&bound)
            .expect("bound statement should not error")
            .is_some()
    );
    let kani_error = kani_result
        .certificate_for(&other)
        .expect_err("a Kani plan bound to another statement must be refused");
    assert_eq!(
        kani_error,
        TrustError::Mismatch {
            expected: digest(&other),
            found: Some(digest(&bound)),
        }
    );

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_free_label_lookup_is_gone() {
    let source = include_str!("../src/runner.rs");
    assert!(
        !source.contains("fn certificate_for_obligation(&self, obligation: &str)"),
        "the free-label certificate lookup must not remain in runner.rs"
    );
}

#[test]
fn a_result_for_another_plan_is_failure() {
    let bundle = one_obligation_bundle("x");
    let layout = ArtifactLayout::new("target/karpal-verify-plan-binding-foreign");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let requested = artifacts
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();

    struct ForeignPlanRunner;

    impl VerifierRunner for ForeignPlanRunner {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            let mut wrong = plan.clone();
            wrong.args.push("--foreign".into());
            ExecutionResult {
                plan: wrong,
                status: ExecutionStatus::Failure,
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(1),
                backend_version: None,
                smt_output: None,
                lean_output: None,
                artifact_digest_at_execution: None,
                output_truncated: false,
            }
        }
    }

    let report = execute_report(&bundle, &artifacts, &ForeignPlanRunner);
    let result = report.obligations[0]
        .result
        .as_ref()
        .expect("SMT result should be attached");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(
        result.stderr,
        "runner returned a result for a different plan"
    );
    assert_eq!(result.plan, requested);
}
