// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::{fs, path::Path};

use karpal_proof::{IsAssociative, Property};
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, DryRunner, ExecutionResult, ExecutionStatus,
    InvocationPlan, LeanConfig, LeanOutput, Obligation, ObligationBundle, Origin, Parameter,
    SmtConfig, SmtOutput, Sort, SymbolDeclaration, Term, VerificationTier, VerifierRunner,
    dry_run_bundle_artifacts, execute_report, write_bundle_artifacts,
};

struct SameProperty;

impl Property for SameProperty {
    const NAME: &'static str = "same property";
}

fn defined_associativity(name: &str, origin: Origin) -> Obligation {
    let combine = |left: Term, right: Term| Term::app("combine", [left, right]);
    Obligation::for_property::<IsAssociative>(
        name,
        origin,
        VerificationTier::External,
        Term::eq(
            combine(combine(Term::var("x"), Term::var("y")), Term::var("z")),
            combine(Term::var("x"), combine(Term::var("y"), Term::var("z"))),
        ),
    )
    .with_symbol(SymbolDeclaration::function_defined(
        "combine",
        vec![
            Parameter {
                name: "a".into(),
                sort: Sort::Int,
            },
            Parameter {
                name: "b".into(),
                sort: Sort::Int,
            },
        ],
        Sort::Int,
        Term::add(Term::var("a"), Term::var("b")),
    ))
    .with_variable("x", Sort::Int)
    .with_variable("y", Sort::Int)
    .with_variable("z", Sort::Int)
}

fn bundle_with_same_named_obligations() -> ObligationBundle {
    let origin = Origin::new("karpal-verify", "same named obligations");
    ObligationBundle::new("dupes", origin.clone())
        .with(Obligation::for_property::<SameProperty>(
            "same_one",
            origin.clone(),
            VerificationTier::External,
            Term::bool(false),
        ))
        .with(Obligation::for_property::<SameProperty>(
            "same_two",
            origin,
            VerificationTier::External,
            Term::bool(true),
        ))
}

struct FailingBackendsStub;

impl VerifierRunner for FailingBackendsStub {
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
            CommandKind::Lean | CommandKind::Kani => ExecutionResult {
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

struct SuccessStub;

impl VerifierRunner for SuccessStub {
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

struct OneSatStub;

impl VerifierRunner for OneSatStub {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        if plan.kind == CommandKind::Smt {
            ExecutionResult {
                plan: plan.clone(),
                status: ExecutionStatus::Sat,
                stdout: "sat".into(),
                stderr: String::new(),
                exit_code: Some(0),
                backend_version: None,
                smt_output: Some(SmtOutput {
                    status: Some(ExecutionStatus::Sat),
                    statuses: vec![ExecutionStatus::Sat],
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
            }
        } else {
            SuccessStub.run(plan)
        }
    }
}

#[test]
fn same_named_obligations_get_distinct_artifacts_and_results() {
    let bundle = bundle_with_same_named_obligations();
    let root = std::env::temp_dir().join(format!(
        "karpal_verify_artifact_identity_{}",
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

    let smt_records = batch
        .records
        .iter()
        .filter(|record| record.kind == ArtifactKind::Smt)
        .collect::<Vec<_>>();
    assert_eq!(smt_records.len(), 2);
    assert_eq!(smt_records[0].id, Some(0));
    assert_eq!(smt_records[1].id, Some(1));
    assert!(smt_records[0].path.ends_with("0000-same_one.smt2"));
    assert!(smt_records[1].path.ends_with("0001-same_two.smt2"));

    let first = fs::read_to_string(&smt_records[0].path).expect("first script readable");
    let second = fs::read_to_string(&smt_records[1].path).expect("second script readable");
    assert!(first.contains("(not false)"));
    assert!(second.contains("(not true)"));

    let report = execute_report(&bundle, &batch, &DryRunner);
    assert!(
        report.obligations[0]
            .artifact_path
            .as_deref()
            .is_some_and(|path| path.ends_with("0000-same_one.smt2"))
    );
    assert!(
        report.obligations[1]
            .artifact_path
            .as_deref()
            .is_some_and(|path| path.ends_with("0001-same_two.smt2"))
    );
    for (index, obligation) in report.obligations.iter().enumerate() {
        assert_eq!(obligation.obligation_id, index);
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn plans_carry_their_obligation_id() {
    let bundle = ObligationBundle::monoid(
        "sum_monoid",
        Origin::new("karpal-core", "Monoid for Sum<i32>"),
        karpal_verify::Sort::Int,
        "combine",
        "e",
    );
    let layout = ArtifactLayout::new(Path::new("target/karpal-verify-plan-id-test"));
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let mut checked_smt_kani = 0usize;
    for plan in &batch.plans {
        match plan.kind {
            CommandKind::Smt | CommandKind::Kani => {
                let record = batch
                    .records
                    .iter()
                    .find(|record| plan.input_files.iter().any(|file| file == &record.path))
                    .expect("every plan should have a matching record");
                assert!(plan.obligation_id.is_some());
                assert_eq!(plan.obligation_id, record.id);
                checked_smt_kani += 1;
            }
            CommandKind::Lean => assert_eq!(plan.obligation_id, None),
        }
    }
    assert!(checked_smt_kani > 0);
    assert!(
        batch
            .plans
            .iter()
            .all(|plan| plan.kind != CommandKind::Kani),
        "opaque monoid rows must leave no Kani plans"
    );
    assert!(
        batch
            .records
            .iter()
            .all(|record| record.kind != ArtifactKind::Kani),
        "opaque monoid rows must leave no Kani records"
    );
}

#[test]
fn defined_rows_carry_their_obligation_id_across_all_backends() {
    let origin = || Origin::new("karpal-core", "Semigroup for i32");
    let bundle = ObligationBundle::new("defined_semigroup", origin())
        .with(defined_associativity("alpha", origin()))
        .with(defined_associativity("beta", origin()));
    assert_eq!(bundle.validate(), Ok(()));
    let layout = ArtifactLayout::new(Path::new("target/karpal-verify-plan-id-defined-test"));
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("defined dry run artifacts should be created");

    let mut kani_ids = Vec::new();
    let mut checked_smt_kani = 0usize;
    for plan in &batch.plans {
        match plan.kind {
            CommandKind::Smt | CommandKind::Kani => {
                let record = batch
                    .records
                    .iter()
                    .find(|record| plan.input_files.iter().any(|file| file == &record.path))
                    .expect("every plan should have a matching record");
                assert!(plan.obligation_id.is_some());
                assert_eq!(plan.obligation_id, record.id);
                if plan.kind == CommandKind::Kani {
                    kani_ids.push(plan.obligation_id.expect("Kani plan id"));
                    let binding = plan.binding.as_ref().expect("Kani plan is bound");
                    assert_eq!(binding.position(), plan.obligation_id);
                }
                checked_smt_kani += 1;
            }
            CommandKind::Lean => assert_eq!(plan.obligation_id, None),
        }
    }
    assert_eq!(checked_smt_kani, 4, "two SMT and two Kani plans");
    assert_eq!(kani_ids, vec![0, 1]);
}

#[test]
fn aggregate_success_requires_every_executed_backend() {
    let origin = Origin::new("karpal-core", "Semigroup for Sum<i32>");
    let bundle = ObligationBundle::new("sum_semigroup", origin.clone())
        .with(defined_associativity("associativity", origin));
    let layout = ArtifactLayout::new(Path::new("target/karpal-verify-aggregate-test"));
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let failed = execute_report(&bundle, &artifacts, &FailingBackendsStub);
    assert!(!failed.is_success());
    let failed_backends = failed.failed_backends();
    assert_eq!(failed_backends.len(), 2);
    assert!(
        failed_backends
            .iter()
            .any(|entry| entry.starts_with("lean:"))
    );
    assert!(
        failed_backends
            .iter()
            .any(|entry| entry.starts_with("kani:"))
    );

    let succeeded = execute_report(&bundle, &artifacts, &SuccessStub);
    assert!(succeeded.is_success());
    assert!(succeeded.failed_backends().is_empty());
}

#[test]
fn an_obligation_failure_fails_the_aggregate() {
    let origin = Origin::new("karpal-core", "Semigroup for Sum<i32>");
    let bundle = ObligationBundle::new("sum_semigroup", origin.clone())
        .with(defined_associativity("associativity", origin));
    let layout = ArtifactLayout::new(Path::new("target/karpal-verify-one-sat-test"));
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let report = execute_report(&bundle, &artifacts, &OneSatStub);
    assert!(!report.is_success());
}

#[test]
fn a_name_with_a_slash_writes_one_file() {
    let obligation = Obligation::associativity(
        "a/b",
        Origin::new("karpal-verify", "slash name"),
        karpal_verify::Sort::Int,
        "combine",
    );
    let bundle =
        ObligationBundle::new("slash", Origin::new("karpal-verify", "slash")).with(obligation);
    let root =
        std::env::temp_dir().join(format!("karpal_verify_slash_name_{}", std::process::id()));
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

    let smt_records = batch
        .records
        .iter()
        .filter(|record| record.kind == ArtifactKind::Smt)
        .collect::<Vec<_>>();
    assert_eq!(smt_records.len(), 1);
    assert!(smt_records[0].path.ends_with("0000-a_b.smt2"));
    assert_eq!(smt_records[0].name, "a/b");

    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn a_non_utf8_root_is_refused() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let bundle = ObligationBundle::semigroup(
        "sum_semigroup",
        Origin::new("karpal-core", "Semigroup for Sum<i32>"),
        karpal_verify::Sort::Int,
        "combine",
    );
    let bad_root =
        std::env::temp_dir().join(OsString::from_vec(b"karpal-verify-non-utf8-\xff".to_vec()));
    let layout = ArtifactLayout::new(&bad_root);
    let result = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(
        result,
        Err(karpal_verify::ArtifactError::NonUtf8Root)
    ));

    let sibling_root = std::env::temp_dir().join("karpal-verify-non-utf8-\u{fffd}");
    let sibling_layout = ArtifactLayout::new(&sibling_root);
    assert!(
        dry_run_bundle_artifacts(
            &bundle,
            &sibling_layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        )
        .is_ok(),
        "the valid UTF-8 sibling root is accepted"
    );
}
