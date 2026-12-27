// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

use std::{fs, path::Path};

use karpal_proof::{IsAssociative, Property};
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, DryRunner, LeanConfig, Obligation, ObligationBundle,
    Origin, Parameter, SmtConfig, Sort, SymbolDeclaration, Term, VerificationTier,
    dry_run_bundle_artifacts, execute_report, write_bundle_artifacts,
};
#[cfg(unix)]
use karpal_verify::{ExecutionStatus, LocalProcessRunner};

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

fn claimed_root(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("artifact_identity", |id| {
        let base = format!("karpal-verify-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> std::path::PathBuf {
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
    let mut permissions = fs::metadata(&path).expect("fixture metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("fixture chmod");
    path
}

#[cfg(unix)]
fn fixture_batch(
    root: &Path,
    bundle: &ObligationBundle,
    smt_body: &str,
    lean_body: &str,
    kani_body: &str,
) -> karpal_verify::ArtifactBatch {
    let smt_tool = write_tool(root, "smt-tool.sh", smt_body);
    let lean_tool = write_tool(root, "lean-tool.sh", lean_body);
    let kani_tool = write_tool(root, "kani-tool.sh", kani_body);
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

#[test]
fn same_named_obligations_get_distinct_artifacts_and_results() {
    let bundle = bundle_with_same_named_obligations();
    let root = claimed_root("artifact-identity");
    let layout = ArtifactLayout::new(root.path());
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

#[cfg(unix)]
#[test]
fn aggregate_success_requires_every_executed_backend() {
    let origin = Origin::new("karpal-core", "Semigroup for Sum<i32>");
    let bundle = ObligationBundle::new("sum_semigroup", origin.clone())
        .with(defined_associativity("associativity", origin));
    let smt_ok = "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let lean_ok = "cat \"$1\" >/dev/null || exit $?\nexit 0\n";
    let kani_ok =
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n";
    let lean_fail = "printf 'KarpalVerify.lean:1:1: error: failed\\n'\nexit 0\n";
    let kani_fail = "printf 'VERIFICATION:- FAILED\\n'\nexit 0\n";

    let failed_root = claimed_root("aggregate-failed");
    let failed_batch = fixture_batch(failed_root.path(), &bundle, smt_ok, lean_fail, kani_fail);
    let failed = execute_report(&bundle, &failed_batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &failed,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .with_smt(common::execution::ExpectedExecution::exact(
                ExecutionStatus::Unsat,
                common::execution::SMT_UNSAT,
            ))
            .with_kani(
                common::execution::ExpectedExecution::exact(
                    ExecutionStatus::Failure,
                    common::execution::KANI_FAILED,
                )
                .trusted(false),
            )
            .with_lean(common::execution::LeanExpectation::exact(
                "KarpalVerify.lean:1:1: error: failed\n",
            )),
        "aggregate failed report control",
    );
    assert!(!failed.is_success());
    assert_eq!(
        failed.obligations[0].status(),
        Some(ExecutionStatus::Unsat),
        "SMT control must actually execute and prove unsat"
    );
    let failed_smt = failed.obligations[0]
        .result
        .as_ref()
        .expect("failed aggregate SMT control");
    assert_eq!(failed_smt.exit_code, Some(0));
    assert_eq!(failed_smt.stdout, "unsat\n");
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

    let succeeded_root = claimed_root("aggregate-succeeded");
    let succeeded_batch = fixture_batch(succeeded_root.path(), &bundle, smt_ok, lean_ok, kani_ok);
    let succeeded = execute_report(&bundle, &succeeded_batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &succeeded,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "aggregate succeeded report control",
    );
    assert!(
        succeeded.is_success(),
        "successful actual checking fixture should pass: {:?}",
        succeeded.failed_backend_details()
    );
    assert!(succeeded.failed_backends().is_empty());
}

#[cfg(unix)]
#[test]
fn an_obligation_failure_fails_the_aggregate() {
    let origin = Origin::new("karpal-core", "Semigroup for Sum<i32>");
    let bundle = ObligationBundle::new("sum_semigroup", origin.clone())
        .with(defined_associativity("associativity", origin));
    let root = claimed_root("one-sat");
    let batch = fixture_batch(
        root.path(),
        &bundle,
        "cat \"$1\" >/dev/null || exit $?\nprintf 'sat\\n'\nexit 0\n",
        "cat \"$1\" >/dev/null || exit $?\nexit 0\n",
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &report,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .with_smt(
                common::execution::ExpectedExecution::exact(
                    ExecutionStatus::Sat,
                    common::execution::SMT_SAT,
                )
                .trusted(false),
            )
            .with_kani(
                common::execution::ExpectedExecution::exact(
                    ExecutionStatus::Success,
                    common::execution::KANI_SUCCESS,
                )
                .trusted(true),
            ),
        "obligation failure report control",
    );
    assert!(!report.is_success());
    let row = &report.obligations[0];
    assert_eq!(
        row.status(),
        Some(ExecutionStatus::Sat),
        "the failing backend must be the intended Sat SMT control"
    );
    let smt = row.result.as_ref().expect("Sat SMT result");
    assert_eq!(smt.exit_code, Some(0));
    assert_eq!(smt.stdout, "sat\n");
    assert!(!smt.is_trusted_success());
    let kani = row
        .kani_result
        .as_ref()
        .expect("successful Kani control must execute");
    assert_eq!(kani.status, ExecutionStatus::Success);
    assert_eq!(kani.exit_code, Some(0));
    assert!(kani.stdout.contains("VERIFICATION:- SUCCESSFUL"));
    assert!(kani.is_trusted_success());
    let lean = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("successful Lean control must execute");
    assert_eq!(lean.status, ExecutionStatus::Success);
    assert_eq!(lean.exit_code, Some(0));
    assert!(lean.is_trusted_success());
    let failures = report.failed_backends();
    assert_eq!(
        failures.len(),
        1,
        "only the Sat SMT row may fail: {failures:?}"
    );
    assert!(failures[0].starts_with("smt:"));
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
    let root = claimed_root("slash-name");
    let layout = ArtifactLayout::new(root.path());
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

    let pid = std::process::id();
    let sibling_root = common::fixture::claim_unique("artifact-identity-non-utf8", |id| {
        let base = format!("karpal-verify-non-utf8-\u{fffd}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    });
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
