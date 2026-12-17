// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

use std::fs;

use karpal_proof::IsAssociative;
use karpal_verify::{
    AlgebraicSignature, ArtifactError, ArtifactKind, ArtifactLayout, CommandKind, LeanConfig,
    Obligation, ObligationBundle, ObligationError, Origin, SmtConfig, Sort, SymbolDeclaration,
    Term, VerificationTier, dry_run_bundle_artifacts, export_kani_bundle, export_kani_harness,
    export_smt_obligation, hash::sha256_hex, write_bundle_artifacts,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "artifact_backend_support")
}

fn goal(name: &str, conclusion: Term) -> Obligation {
    Obligation::for_property::<IsAssociative>(
        name,
        origin(),
        VerificationTier::External,
        conclusion,
    )
}

fn digest(obligation: &Obligation) -> String {
    sha256_hex(obligation.canonical().as_bytes())
}

fn temp_root(label: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "karpal_verify_backend_support_{label}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    root
}

fn opaque_row(name: &str, symbol: &str) -> Obligation {
    goal(name, Term::eq(Term::app(symbol, []), Term::int(0)))
        .with_symbol(SymbolDeclaration::constant(symbol, Sort::Int))
}

fn defined_row(name: &str, symbol: &str, value: i64) -> Obligation {
    goal(name, Term::eq(Term::app(symbol, []), Term::int(value))).with_symbol(
        SymbolDeclaration::constant_defined(symbol, Sort::Int, Term::int(value)),
    )
}

fn mixed_bundle() -> ObligationBundle {
    ObligationBundle::new("mixed", origin())
        .with(opaque_row("opaque_row", "opaque_k"))
        .with(defined_row("supported_row", "defined_k", 7))
}

fn assert_statement_bindings(bundle: &ObligationBundle, written: &karpal_verify::ArtifactBatch) {
    let mut seen_ids: Vec<(CommandKind, usize)> = Vec::new();
    for plan in &written.plans {
        match plan.kind {
            CommandKind::Smt | CommandKind::Kani => {
                let id = plan.obligation_id.expect("statement plan carries an id");
                assert!(!seen_ids.contains(&(plan.kind, id)));
                seen_ids.push((plan.kind, id));
                let binding = plan.binding.as_ref().expect("statement plan is bound");
                assert_eq!(binding.backend(), plan.kind);
                assert_eq!(binding.position(), Some(id));
                assert_eq!(
                    binding.statement_digests(),
                    [digest(&bundle.obligations()[id])].as_slice()
                );
                let bytes =
                    fs::read(&plan.input_files[0]).expect("bound artifact should be readable");
                assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
                assert_eq!(plan.input_files.len(), 1);
                let record = written
                    .record(
                        match plan.kind {
                            CommandKind::Smt => ArtifactKind::Smt,
                            CommandKind::Kani => ArtifactKind::Kani,
                            CommandKind::Lean => unreachable!(),
                        },
                        id,
                    )
                    .expect("plan must have its record");
                assert_eq!(record.path, plan.input_files[0]);
                let file_name = std::path::Path::new(&record.path)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .expect("record path has a file name");
                assert!(
                    file_name.starts_with(&format!("{id:04}-")),
                    "record path must keep original index {id}: {file_name}"
                );
            }
            CommandKind::Lean => {
                let binding = plan.binding.as_ref().expect("Lean plan is bound");
                assert_eq!(binding.backend(), CommandKind::Lean);
                assert_eq!(binding.position(), None);
                let expected = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
                assert_eq!(binding.statement_digests(), expected.as_slice());
                let bytes = fs::read(&plan.input_files[0]).expect("Lean module should be readable");
                assert_eq!(binding.input_digests()[0], sha256_hex(&bytes));
            }
        }
    }
}

#[test]
fn unsupported_kani_rows_are_absent_without_renumbering() {
    let bundle = mixed_bundle();
    assert_eq!(bundle.validate(), Ok(()));
    let root = temp_root("mixed");
    let layout = ArtifactLayout::new(&root);
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("mixed bundle writes supported rows");
    assert_statement_bindings(&bundle, &written);

    assert!(written.plan(CommandKind::Kani, 0).is_none());
    assert!(written.record(ArtifactKind::Kani, 0).is_none());
    let kani_record = written
        .record(ArtifactKind::Kani, 1)
        .expect("supported row keeps Kani record at original index 1");
    assert_eq!(kani_record.id, Some(1));
    assert!(kani_record.path.ends_with("kani/0001-supported_row.rs"));

    let kani_plan = written
        .plan(CommandKind::Kani, 1)
        .expect("supported row keeps Kani plan at original index 1");
    assert_eq!(kani_plan.obligation_id, Some(1));
    let binding = kani_plan.binding.as_ref().expect("Kani plan is bound");
    assert_eq!(binding.position(), Some(1));
    assert_eq!(
        binding.statement_digests(),
        [digest(&bundle.obligations()[1])].as_slice()
    );
    let kani_bytes = fs::read(&kani_plan.input_files[0]).expect("Kani artifact readable");
    assert_eq!(
        binding.input_digests(),
        [sha256_hex(&kani_bytes)].as_slice()
    );

    assert!(written.plan(CommandKind::Smt, 0).is_some());
    assert!(written.plan(CommandKind::Smt, 1).is_some());
    assert!(written.record(ArtifactKind::Smt, 0).is_some());
    assert!(written.record(ArtifactKind::Smt, 1).is_some());
    assert!(
        written
            .records
            .iter()
            .any(|record| record.kind == ArtifactKind::Lean)
    );
    let lean_plan = written
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean module plan remains");
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    let expected = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
    assert_eq!(lean_binding.statement_digests(), expected.as_slice());

    let dry = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry-run mixed bundle plans supported rows");
    assert_eq!(dry, written, "dry run and written batches must agree");
    assert!(dry.plan(CommandKind::Kani, 0).is_none());
    assert!(dry.plan(CommandKind::Kani, 1).is_some());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_bundle_with_only_unsupported_kani_rows_has_no_kani_artifacts() {
    let signature = AlgebraicSignature::monoid(Sort::Int, "combine", "e");
    let bundle = ObligationBundle::monoid_in(
        "sum_monoid",
        Origin::new("karpal-core", "Monoid for Sum<i32>"),
        &signature,
    )
    .expect("roles should resolve");
    assert_eq!(bundle.validate(), Ok(()));

    let root = temp_root("only-opaque");
    let layout = ArtifactLayout::new(&root);
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque monoid still writes SMT and Lean");
    assert_eq!(written.records.len(), 7, "4 Lean + 3 SMT records");
    assert_eq!(written.plans.len(), 4, "3 SMT + 1 Lean plans");
    assert!(
        written
            .records
            .iter()
            .all(|record| record.kind != ArtifactKind::Kani)
    );
    assert!(
        written
            .plans
            .iter()
            .all(|plan| plan.kind != CommandKind::Kani)
    );
    assert_statement_bindings(&bundle, &written);

    let smt_records = written
        .records
        .iter()
        .filter(|record| record.kind == ArtifactKind::Smt)
        .count();
    assert_eq!(smt_records, 3);
    let lean_plan = written
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan remains");
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    let expected = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
    assert_eq!(lean_binding.statement_digests(), expected.as_slice());
    assert_eq!(written.lean_export.as_ref().unwrap().theorems.len(), 3);

    let dry = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry-run opaque monoid writes no Kani");
    assert_eq!(dry, written);
    assert_eq!(dry.records.len(), 7);
    assert_eq!(dry.plans.len(), 4);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn public_mixed_bundle_export_and_error_precedence_are_preserved() {
    let mixed = mixed_bundle();
    match export_kani_bundle(&mixed) {
        Err(ObligationError::UnsupportedExport { backend, reason }) => {
            assert_eq!(backend, "kani");
            assert!(!reason.is_empty());
        }
        other => panic!("public mixed Kani export must refuse typed, got {other:?}"),
    }

    let malformed = ObligationBundle::new("malformed", origin())
        .with(goal("duplicate", Term::bool(true)))
        .with(goal("duplicate", Term::bool(false)));
    match export_kani_bundle(&malformed) {
        Err(ObligationError::DuplicateDeclaration { name }) => assert_eq!(name, "duplicate"),
        other => panic!("malformed bundle validation must win, got {other:?}"),
    }
    let malformed_root = temp_root("malformed");
    let malformed_layout = ArtifactLayout::new(&malformed_root);
    let malformed_dry = dry_run_bundle_artifacts(
        &malformed,
        &malformed_layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(
        malformed_dry,
        Err(ArtifactError::Invalid(
            ObligationError::DuplicateDeclaration { .. }
        ))
    ));
    let malformed_written = write_bundle_artifacts(
        &malformed,
        &malformed_layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(
        malformed_written,
        Err(ArtifactError::Invalid(
            ObligationError::DuplicateDeclaration { .. }
        ))
    ));
    let _ = fs::remove_dir_all(&malformed_root);

    let competing = ObligationBundle::new("competing_malformed", origin())
        .with(
            goal(
                "duplicate",
                Term::eq(Term::app("k|k", []), Term::app("k_k", [])),
            )
            .with_symbol(SymbolDeclaration::constant("k|k", Sort::Int))
            .with_symbol(SymbolDeclaration::constant("k_k", Sort::Int)),
        )
        .with(goal("duplicate", Term::bool(true)));
    match export_kani_bundle(&competing) {
        Err(ObligationError::DuplicateDeclaration { name }) => assert_eq!(name, "duplicate"),
        other => panic!("DuplicateDeclaration must win over Kani/SMT refusal, got {other:?}"),
    }
    let competing_root = temp_root("competing-malformed");
    let competing_layout = ArtifactLayout::new(&competing_root);
    let competing_dry = dry_run_bundle_artifacts(
        &competing,
        &competing_layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    match competing_dry {
        Err(ArtifactError::Invalid(ObligationError::DuplicateDeclaration { name })) => {
            assert_eq!(name, "duplicate")
        }
        other => {
            panic!("dry writer DuplicateDeclaration must win over Kani/SMT refusal, got {other:?}")
        }
    }
    let competing_written = write_bundle_artifacts(
        &competing,
        &competing_layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    match competing_written {
        Err(ArtifactError::Invalid(ObligationError::DuplicateDeclaration { name })) => {
            assert_eq!(name, "duplicate")
        }
        other => panic!(
            "write writer DuplicateDeclaration must win over Kani/SMT refusal, got {other:?}"
        ),
    }
    let _ = fs::remove_dir_all(&competing_root);

    for (label, sort) in [
        ("real", Sort::Real),
        ("named", Sort::Named("Carrier".into())),
    ] {
        let obligation = goal("unsupported_sort", Term::eq(Term::var("x"), Term::var("x")))
            .with_variable("x", sort);
        assert_eq!(obligation.validate(), Ok(()), "{label} fixture validates");
        match export_kani_harness(&obligation) {
            Err(ObligationError::UnsupportedExport { backend, .. }) => {
                assert_eq!(backend, "kani", "{label}: direct Kani backend")
            }
            other => panic!("{label}: direct Kani must refuse, got {other:?}"),
        }
        let bundle = ObligationBundle::new(label, origin()).with(obligation);
        match export_kani_bundle(&bundle) {
            Err(ObligationError::UnsupportedExport { backend, .. }) => {
                assert_eq!(backend, "kani", "{label}: public bundle backend")
            }
            other => panic!("{label}: public bundle must refuse, got {other:?}"),
        }
        let root = temp_root(&format!("sort-{label}"));
        let layout = ArtifactLayout::new(&root);
        let dry = dry_run_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(
                dry,
                Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                    backend: "lean",
                    ..
                }))
            ),
            "{label}: dry writer must reject with Lean backend: {dry:?}"
        );
        let written = write_bundle_artifacts(
            &bundle,
            &layout,
            "KarpalVerify",
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(
                written,
                Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                    backend: "lean",
                    ..
                }))
            ),
            "{label}: write writer must reject with Lean backend: {written:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    let collision_bundle = ObligationBundle::new("smt_collision", origin()).with(
        goal(
            "collision_row",
            Term::eq(Term::app("k|k", []), Term::app("k_k", [])),
        )
        .with_symbol(SymbolDeclaration::constant("k|k", Sort::Int))
        .with_symbol(SymbolDeclaration::constant("k_k", Sort::Int)),
    );
    assert_eq!(collision_bundle.validate(), Ok(()));
    let root = temp_root("smt-collision");
    let layout = ArtifactLayout::new(&root);
    let dry = dry_run_bundle_artifacts(
        &collision_bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(
        matches!(
            dry,
            Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "smt",
                ..
            }))
        ),
        "SMT collision must stay ArtifactError::Invalid: {dry:?}"
    );
    let written = write_bundle_artifacts(
        &collision_bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(
        matches!(
            written,
            Err(ArtifactError::Invalid(ObligationError::UnsupportedExport {
                backend: "smt",
                ..
            }))
        ),
        "SMT collision must stay ArtifactError::Invalid: {written:?}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn dry_and_written_supported_bindings_are_identical() {
    let bundle = mixed_bundle();
    assert_eq!(bundle.validate(), Ok(()));
    let root = temp_root("dry-write");
    let layout = ArtifactLayout::new(&root);
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("mixed bundle writes");
    let dry = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("mixed bundle dry-run");

    assert_eq!(dry, written, "every plan, record and binding must match");

    for plan in &written.plans {
        match plan.kind {
            CommandKind::Smt => {
                let id = plan.obligation_id.expect("SMT plan id");
                let bytes = fs::read(&plan.input_files[0]).expect("SMT bytes readable");
                assert_eq!(
                    bytes,
                    export_smt_obligation(&bundle.obligations()[id])
                        .expect("SMT row exports")
                        .into_bytes()
                );
                let binding = plan.binding.as_ref().expect("SMT plan bound");
                assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
                assert_eq!(
                    binding.statement_digests(),
                    [digest(&bundle.obligations()[id])].as_slice()
                );
            }
            CommandKind::Kani => {
                let id = plan.obligation_id.expect("Kani plan id");
                assert_eq!(id, 1, "only the defined row has Kani artifacts");
                let bytes = fs::read(&plan.input_files[0]).expect("Kani bytes readable");
                let expected = export_kani_harness(&bundle.obligations()[1])
                    .expect("supported Kani row exports");
                assert_eq!(bytes, expected.source.as_bytes());
                let binding = plan.binding.as_ref().expect("Kani plan bound");
                assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
                assert_eq!(
                    binding.statement_digests(),
                    [digest(&bundle.obligations()[1])].as_slice()
                );
            }
            CommandKind::Lean => {
                let binding = plan.binding.as_ref().expect("Lean plan bound");
                let expected_theorems = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
                assert_eq!(binding.statement_digests(), expected_theorems.as_slice());
                assert_eq!(binding.input_digests().len(), 1);
                let module = fs::read(&plan.input_files[0]).expect("Lean module readable");
                assert_eq!(binding.input_digests()[0], sha256_hex(&module));
                assert_eq!(
                    module,
                    written
                        .lean_export
                        .as_ref()
                        .expect("Lean export present")
                        .source
                        .as_bytes()
                );
            }
        }
    }

    let _ = fs::remove_dir_all(&root);
}
