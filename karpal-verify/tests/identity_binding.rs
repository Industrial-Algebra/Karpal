// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

#[path = "common/sh.rs"]
mod sh;

use std::{
    fs,
    ops::Deref,
    path::{Path, PathBuf},
};

use karpal_verify::{
    ArtifactError, ArtifactKind, ArtifactLayout, Certificate, CommandKind, DryRunner,
    ExecutionResult, ExecutionStatus, HasIdentity, InvocationPlan, LeanConfig, LeanOutput,
    LocalProcessRunner, Obligation, ObligationBundle, ObligationError, Origin, ProofBridge,
    ProofEvidence, SmtCertificate, SmtConfig, Sort, SymbolDeclaration, Term, TrustError,
    VerificationTier, VerifierRunner, dry_run_bundle_artifacts, dry_run_report, execute_report,
    export_lean_bundle, hash::sha256_hex, parse_lean_output, parse_smt_output,
    write_bundle_artifacts,
};

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "identity_binding")
}

fn goal(value: bool) -> Obligation {
    Obligation::for_property::<HasIdentity>(
        "same",
        origin(),
        VerificationTier::External,
        Term::bool(value),
    )
}

fn named_goal(name: &str, value: bool) -> Obligation {
    Obligation::for_property::<HasIdentity>(
        name,
        origin(),
        VerificationTier::External,
        Term::bool(value),
    )
}

fn bundle_of(obligation: Obligation) -> ObligationBundle {
    ObligationBundle::new("bundle", origin()).with(obligation)
}

fn wide(value: bool, leaves: usize) -> Obligation {
    let mut terms = Vec::with_capacity(leaves);
    terms.resize(leaves, Term::bool(value));
    goal(value).with_conclusion(Term::and(terms))
}

trait WithConclusion {
    fn with_conclusion(self, term: Term) -> Self;
}

impl WithConclusion for Obligation {
    fn with_conclusion(mut self, term: Term) -> Self {
        self.conclusion = term;
        self
    }
}

struct TempDir(PathBuf);

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp_dir(name: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!("karpal-verify-u10-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temporary directory should be created");
    TempDir(dir)
}

struct TrustedStub;

impl VerifierRunner for TrustedStub {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        let (status, stdout) = match plan.kind {
            CommandKind::Smt => (ExecutionStatus::Unsat, "unsat"),
            CommandKind::Lean => (ExecutionStatus::Success, ""),
            CommandKind::Kani => (ExecutionStatus::Success, "VERIFICATION:- SUCCESSFUL\n"),
        };
        ExecutionResult {
            plan: plan.clone(),
            status,
            stdout: stdout.into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: Some("stub 1.0".into()),
            smt_output: (plan.kind == CommandKind::Smt).then(|| parse_smt_output("unsat", "")),
            lean_output: (plan.kind == CommandKind::Lean).then(|| parse_lean_output("", "")),
            artifact_digest_at_execution: plan
                .binding
                .as_ref()
                .and_then(|binding| binding.input_digests().first().cloned()),
            output_truncated: false,
        }
    }
}

fn trusted_lean_result(plan: &InvocationPlan) -> ExecutionResult {
    ExecutionResult {
        plan: plan.clone(),
        status: ExecutionStatus::Success,
        stdout: String::new(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: Some("lean 4".into()),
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
    }
}

#[test]
fn distinct_oversized_obligations_have_distinct_canonical_bytes() {
    let true_over = wide(true, 65_536);
    let false_over = wide(false, 65_536);
    let true_canonical = true_over.canonical();
    let false_canonical = false_over.canonical();
    assert_ne!(true_canonical, false_canonical);
    assert!(true_canonical.starts_with("karpal-obligation 2"));
    assert!(false_canonical.starts_with("karpal-obligation 2"));
    assert!(!true_canonical.contains("budget-exceeded"));
    assert!(!false_canonical.contains("budget-exceeded"));
}

#[test]
fn an_invalid_obligation_has_no_digest() {
    let undeclared = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        undeclared.digest(),
        Err(ObligationError::UndeclaredVariable { .. })
    ));
    let over_budget = wide(true, 65_536);
    assert_eq!(
        over_budget.digest().map(|_| ()),
        Err(ObligationError::TermBudgetExceeded { nodes: 65_537 })
    );
}

#[test]
fn certificates_require_a_validated_obligation() {
    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        Certificate::from_obligation::<SmtCertificate>(&invalid, "w"),
        Err(ObligationError::UndeclaredVariable { .. })
    ));
    assert!(matches!(
        ProofBridge::certificate(&invalid, ProofEvidence::passed_tests("t::a", 1)),
        Err(ObligationError::UndeclaredVariable { .. })
    ));

    let valid = goal(true);
    assert!(Certificate::from_obligation::<SmtCertificate>(&valid, "w").is_ok());
    assert!(ProofBridge::certificate(&valid, ProofEvidence::passed_tests("t::a", 1)).is_ok());
}

#[test]
fn a_certificate_cannot_be_matched_to_an_invalid_obligation() {
    let valid = goal(true);
    let cert = Certificate::from_obligation::<SmtCertificate>(&valid, "w")
        .unwrap_or_else(|error| panic!("valid obligation: {error}"));
    assert_eq!(cert.matches_obligation(&valid), Ok(()));

    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    assert!(matches!(
        cert.matches_obligation(&invalid),
        Err(TrustError::Invalid(_))
    ));
}

#[test]
fn artifact_batches_refuse_an_invalid_bundle() {
    let invalid = Obligation::for_property::<HasIdentity>(
        "invalid",
        origin(),
        VerificationTier::External,
        Term::var("undeclared"),
    );
    let invalid_bundle = bundle_of(invalid);
    let root = temp_dir("artifact_invalid");
    let layout = ArtifactLayout::new(&root);

    let dry = dry_run_bundle_artifacts(
        &invalid_bundle,
        &layout,
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(dry, Err(ArtifactError::Invalid(_))));
    assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);

    let written = write_bundle_artifacts(
        &invalid_bundle,
        &layout,
        "Demo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    );
    assert!(matches!(written, Err(ArtifactError::Invalid(_))));
    assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_module_plan_carries_its_module_digest_and_theorem_digests() {
    let first = Obligation::associativity("zeta", origin(), Sort::Int, "combine");
    let second = Obligation::associativity("alpha", origin(), Sort::Int, "combine");
    let mut ordered = [first, second];
    if ordered[0].digest().expect("valid") < ordered[1].digest().expect("valid") {
        ordered.reverse();
    }
    let digests = [
        ordered[0].digest().expect("valid"),
        ordered[1].digest().expect("valid"),
    ];
    assert!(digests[0] > digests[1]);
    let bundle = ObligationBundle::new("two", origin())
        .with(ordered[0].clone())
        .with(ordered[1].clone());
    let root = temp_dir("module_plan");
    let layout = ArtifactLayout::new(&root);
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "TwoObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");

    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean module plan should exist");
    let source = &batch
        .lean_export
        .as_ref()
        .expect("lean export should exist")
        .source;
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    assert_eq!(lean_binding.backend(), CommandKind::Lean);
    assert_eq!(lean_binding.position(), None);
    assert_eq!(lean_binding.statement_digests(), digests.as_slice());
    assert_eq!(
        lean_binding.input_digests(),
        [sha256_hex(source.as_bytes())]
    );

    for (index, digest) in digests.iter().enumerate() {
        let smt = batch
            .plan(CommandKind::Smt, index)
            .expect("SMT plan for each row");
        let binding = smt.binding.as_ref().expect("SMT plan is bound");
        assert_eq!(binding.backend(), CommandKind::Smt);
        assert_eq!(binding.position(), Some(index));
        assert_eq!(binding.statement_digests(), std::slice::from_ref(digest));
        assert_eq!(binding.input_digests().len(), 1);
        assert!(
            batch.plan(CommandKind::Kani, index).is_none(),
            "opaque rows leave no Kani plan at original index {index}"
        );
        assert!(
            batch.record(ArtifactKind::Kani, index).is_none(),
            "opaque rows leave no Kani record at original index {index}"
        );
    }
}

#[test]
fn defined_module_plan_binds_all_backends_with_stable_positions_and_trust() {
    let defined = |name: &str, symbol: &str, value: i64| {
        Obligation::for_property::<HasIdentity>(
            name,
            origin(),
            VerificationTier::External,
            Term::eq(Term::app(symbol, []), Term::int(value)),
        )
        .with_symbol(SymbolDeclaration::constant_defined(
            symbol,
            Sort::Int,
            Term::int(value),
        ))
    };
    let bundle = ObligationBundle::new("defined_two", origin())
        .with(defined("zeta", "k_zeta", 3))
        .with(defined("alpha", "k_alpha", 4));
    assert_eq!(bundle.validate(), Ok(()));
    let root = temp_dir("defined_module_plan");
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "TwoObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("defined artifacts should be written");
    let expected = bundle
        .obligations()
        .iter()
        .map(|obligation| obligation.digest().expect("valid digest"))
        .collect::<Vec<_>>();

    for (index, expected_digest) in expected.iter().enumerate() {
        for kind in [CommandKind::Smt, CommandKind::Kani] {
            let plan = batch
                .plan(kind, index)
                .unwrap_or_else(|| panic!("{kind:?} plan for row {index}"));
            let binding = plan.binding.as_ref().expect("statement plan is bound");
            assert_eq!(binding.backend(), kind);
            assert_eq!(binding.position(), Some(index));
            assert_eq!(
                binding.statement_digests(),
                std::slice::from_ref(expected_digest)
            );
            let bytes = fs::read(&plan.input_files[0]).expect("written artifact readable");
            assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
        }
    }
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean module plan exists");
    let lean_binding = lean_plan.binding.as_ref().expect("Lean plan is bound");
    assert_eq!(lean_binding.statement_digests(), expected.as_slice());

    let report = execute_report(&bundle, &batch, &TrustedStub);
    assert!(
        report.is_success(),
        "defined mixed rows preserve trust: {report:?}"
    );
    assert_eq!(report.success_count(), 2);
}

#[test]
fn a_module_certificate_is_served_only_for_a_theorem_in_the_plan() {
    let bundle = ObligationBundle::new("two", origin())
        .with(Obligation::associativity(
            "one",
            origin(),
            Sort::Int,
            "combine",
        ))
        .with(Obligation::associativity(
            "two",
            origin(),
            Sort::Int,
            "combine",
        ));
    let layout = ArtifactLayout::new(temp_dir("module_cert"));
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "TwoObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let result = trusted_lean_result(&lean_plan);
    let first = &bundle.obligations()[0];
    let cert = result
        .certificate_for(0, first)
        .expect("listed theorem should not error")
        .expect("listed theorem should receive a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(first.digest().expect("valid").as_str())
    );

    let other = Obligation::associativity("other", Origin::new("other", "other"), Sort::Int, "op");
    assert!(matches!(
        result.certificate_for(0, &other),
        Err(TrustError::Mismatch { .. })
    ));
}

#[test]
fn an_observed_digest_mismatch_refuses_the_certificate() {
    let bundle = bundle_of(named_goal("same", true));
    let layout = ArtifactLayout::new(temp_dir("observed_digest"));
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "OneObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let mut result = trusted_lean_result(&lean_plan);
    let altered = sha256_hex(b"not the module bytes");
    result.artifact_digest_at_execution = Some(altered.clone());
    assert!(result.is_trusted_success());
    match result.certificate_for(0, &bundle.obligations()[0]) {
        Err(TrustError::ArtifactMismatch { expected, found }) => {
            assert_eq!(
                Some(expected),
                lean_plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned())
            );
            assert_eq!(found, Some(altered));
        }
        other => panic!("expected ArtifactMismatch, got {other:?}"),
    }
}

#[test]
fn a_statement_mismatch_is_a_wrong_subject_failure() {
    let true_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", true))
        .with(named_goal("second", true));
    let false_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", false))
        .with(named_goal("second", false));
    let root = temp_dir("statement_mismatch");
    let layout = ArtifactLayout::new(&root);
    let artifacts = write_bundle_artifacts(
        &true_bundle,
        &layout,
        "Pair",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");

    let report = execute_report(&false_bundle, &artifacts, &TrustedStub);
    for row in &report.obligations {
        assert!(!row.succeeded());
        assert!(row.certificate.is_none());
        assert!(row.kani_certificate.is_none());
        assert!(row.lean_certificate.is_none());
        let result = row.result.as_ref().expect("row should carry a result");
        assert_eq!(result.status, ExecutionStatus::Failure);
        assert!(
            result.stderr.contains("wrong subject: statement"),
            "unexpected stderr: {}",
            result.stderr
        );
    }
    assert!(!report.is_success());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_result_of_another_kind_in_a_slot_is_a_failure() {
    let bundle = bundle_of(named_goal("same", true));
    let layout = ArtifactLayout::new(temp_dir("kind_slot"));
    let mut artifacts = dry_run_bundle_artifacts(
        &bundle,
        &layout,
        "OneObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let smt_index = artifacts
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0))
        .expect("SMT slot should exist");
    let kani_plan = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Kani && plan.obligation_id == Some(0))
        .expect("Kani plan should exist")
        .clone();
    artifacts.plans[smt_index] = kani_plan;

    let report = execute_report(&bundle, &artifacts, &TrustedStub);
    let row = &report.obligations[0];
    let result = row.result.as_ref().expect("row should carry a result");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!row.succeeded());
    assert!(result.stderr.contains("wrong subject: kind"));
    assert!(row.certificate.is_none());
    assert!(!report.is_success());

    // Public report consumption rejects a Kani-kind result sitting in the SMT slot.
    let normal_batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(temp_dir("kind_report")),
        "OneObligation",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts should be created");
    let plan = normal_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    let mut report = dry_run_report(&bundle, &normal_batch);
    let mut misplaced = DryRunner.run(&plan);
    misplaced.plan.kind = CommandKind::Kani;
    misplaced.status = ExecutionStatus::Success;
    misplaced.stdout = "VERIFICATION:- SUCCESSFUL".into();
    misplaced.exit_code = Some(0);
    report.obligations[0].result = Some(misplaced);
    report.obligations[0].kani_result = None;
    report.lean_module = None;
    assert!(!report.obligations[0].succeeded());
    assert!(!report.is_success());
}

#[test]
fn the_executed_bytes_are_the_hashed_bytes() {
    let _data = sh::acquire();
    let root = temp_dir("hashed_bytes");
    let input = root.join("input.smt2");
    let alternative = root.join("alternative.smt2");
    let marker = root.join("marker");
    let bytes = b"(assert (not true))\n";
    fs::write(&input, bytes).expect("input should be written");
    fs::write(&alternative, b"(assert (not false))\n").expect("alternative should be written");
    let script = format!("touch '{}'\nprintf 'unsat\\n'\nexit 0\n", marker.display());
    let tool = sh::sh_tool(&script);
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: vec![alternative.to_str().expect("alternative path UTF-8").into()],
        working_directory: None,
        input_files: vec![input.to_str().expect("input path UTF-8").into()],
        obligation_id: Some(0),
        binding: None,
    };
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(
        result.stderr.contains("plan does not pass its input file"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert!(!marker.exists(), "the fixture must not have been spawned");
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
#[test]
fn the_runner_executes_a_snapshot_of_the_hashed_bytes() {
    let _data = sh::acquire();
    let root = temp_dir("snapshot");
    let record = root.join("recorded_path");
    let script = format!(
        "if [ \"$1\" = \"--version\" ]; then echo 'fixture 1'; exit 0; fi\n\
         printf '%s\\n' \"$1\" > '{}'\n\
         cat \"$1\" > /dev/null\n\
         printf 'rewritten by solver\\n' > \"$1\"\n\
         printf 'unsat\\n'\n\
         exit 0\n",
        record.display()
    );
    let tool = sh::sh_tool(&script);
    let smt = SmtConfig::new(tool.to_str().expect("fixture path UTF-8"));
    let bundle = bundle_of(named_goal("same", true));
    let batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "Snapshot",
        &smt,
        &LeanConfig::default(),
    )
    .expect("artifacts should be written");
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    let input = PathBuf::from(&plan.input_files[0]);
    let original = fs::read(&input).expect("input should be readable");
    let expected = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned())
        .expect("plan is bound");
    assert_eq!(expected, sha256_hex(&original));
    let result = LocalProcessRunner::new().run(&plan);

    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert!(result.is_trusted_success());
    assert_eq!(
        result.artifact_digest_at_execution.as_deref(),
        Some(expected.as_str())
    );
    assert_eq!(
        result
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first()),
        Some(&expected)
    );
    let recorded = fs::read_to_string(&record)
        .expect("solver should record the path it was given")
        .trim()
        .to_string();
    let original_string = input.to_str().expect("input path UTF-8");
    assert_ne!(recorded, original_string);
    assert_eq!(fs::read(&input).expect("original still readable"), original);
    assert!(!PathBuf::from(&recorded).exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn the_version_probe_cannot_change_the_executed_bytes() {
    let _data = sh::acquire();
    let root = temp_dir("version_window");
    let layout = ArtifactLayout::new(&root);
    let true_bundle = bundle_of(named_goal("same", true));
    let false_bundle = bundle_of(named_goal("same", false));

    let true_batch = write_bundle_artifacts(
        &true_bundle,
        &layout,
        "TrueDemo",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("true artifacts should be written");
    let target = true_batch
        .record(ArtifactKind::Smt, 0)
        .expect("true SMT record")
        .path
        .clone();
    let true_copy = layout.smt_dir.join("true_copy.smt2");
    fs::copy(&target, &true_copy).expect("true script copy should succeed");

    let script = format!(
        "if [ \"$1\" = \"--version\" ]; then cp '{}' '{}'; echo fixture; exit 0; fi\n\
         if grep -q '(assert (not true))' \"$1\"; then echo unsat; else echo sat; fi\n",
        true_copy.display(),
        target
    );
    let tool = sh::sh_tool(&script);
    let smt = SmtConfig::new(tool.to_str().expect("fixture path UTF-8"));

    let mut false_batch = write_bundle_artifacts(
        &false_bundle,
        &layout,
        "FalseDemo",
        &smt,
        &LeanConfig::default(),
    )
    .expect("false artifacts should be written");
    false_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let false_report = execute_report(&false_bundle, &false_batch, &LocalProcessRunner::new());
    let false_row = &false_report.obligations[0];
    let false_result = false_row.result.as_ref().expect("false row result");
    assert!(!false_result.is_trusted_success());
    assert!(false_row.certificate.is_none());
    assert!(!false_row.succeeded());

    let mut true_artifacts = write_bundle_artifacts(
        &true_bundle,
        &layout,
        "TrueDemo",
        &smt,
        &LeanConfig::default(),
    )
    .expect("true artifacts should be written");
    true_artifacts
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let true_report = execute_report(&true_bundle, &true_artifacts, &LocalProcessRunner::new());
    let true_row = &true_report.obligations[0];
    let true_result = true_row.result.as_ref().expect("true row result");
    assert!(true_result.is_trusted_success());
    assert_eq!(
        true_result.artifact_digest_at_execution.as_deref(),
        true_result
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first())
            .map(String::as_str)
    );
    let cert = true_row
        .certificate
        .as_ref()
        .expect("true statement should receive a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(
            true_bundle.obligations()[0]
                .digest()
                .expect("valid")
                .as_str()
        )
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_missing_input_is_a_failure_not_a_run() {
    let _data = sh::acquire();
    let root = temp_dir("missing_input");
    let missing = root.join("missing.smt2");
    let marker = root.join("marker");
    let script = format!("touch '{}'\nprintf 'unsat\\n'\nexit 0\n", marker.display());
    let tool = sh::sh_tool(&script);
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: vec![missing.to_str().expect("missing path UTF-8").into()],
        working_directory: None,
        input_files: vec![missing.to_str().expect("missing path UTF-8").into()],
        obligation_id: Some(0),
        binding: None,
    };
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(
        result.stderr.contains("artifact missing"),
        "unexpected stderr: {}",
        result.stderr
    );
    assert!(!marker.exists(), "the fixture must not have been spawned");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_lean_module_name_is_one_path_component() {
    for (index, name) in ["A/B", "../Other", ".", ""].iter().enumerate() {
        let root = temp_dir(&format!("module_name_{index}"));
        let layout = ArtifactLayout::new(&root);
        let bundle = bundle_of(named_goal("same", true));
        let result = write_bundle_artifacts(
            &bundle,
            &layout,
            name,
            &SmtConfig::default(),
            &LeanConfig::default(),
        );
        assert!(
            matches!(result, Err(ArtifactError::InvalidModuleName(_))),
            "module name {name:?} should be refused, got {result:?}"
        );
        assert!(!root.join("Other.lean").exists());
        assert_eq!(fs::read_dir(&root).expect("root readable").count(), 0);
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn the_report_has_no_module_fallback() {
    let _data = sh::acquire();
    let root = temp_dir("module_fallback");
    let layout = ArtifactLayout::new(&root);
    let false_bundle = bundle_of(named_goal("same", false));
    let true_bundle = bundle_of(named_goal("same", true));
    let tool = sh::sh_tool(
        "if [ \"$1\" = \"--version\" ]; then echo fixture; exit 0; fi\n\
         if grep -q ' : True := by' \"$1\"; then exit 0; else echo 'error: false theorem'; exit 1; fi\n",
    );
    let lean = LeanConfig::new(tool.to_str().expect("fixture path UTF-8"));
    let mut batch =
        write_bundle_artifacts(&false_bundle, &layout, "Demo", &SmtConfig::default(), &lean)
            .expect("false artifacts should be written");
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    let module_path = batch
        .records
        .iter()
        .find(|record| record.path.ends_with("Demo.lean"))
        .expect("module record should exist")
        .path
        .clone();

    let first = execute_report(&false_bundle, &batch, &LocalProcessRunner::new());
    let first_lean = first
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("lean module should have a result");
    assert_eq!(first_lean.status, ExecutionStatus::Failure);
    assert!(!first_lean.is_trusted_success());
    assert!(first.obligations[0].lean_certificate.is_none());
    assert!(
        first
            .lean_module
            .as_ref()
            .and_then(|module| module.certificate.as_ref())
            .is_none()
    );

    let true_source = export_lean_bundle("Demo", &true_bundle).expect("true bundle exports");
    fs::write(&module_path, true_source).expect("module should be rewritten");

    let second = execute_report(&false_bundle, &batch, &LocalProcessRunner::new());
    let second_lean = second
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("lean module should have a result");
    assert_eq!(second_lean.status, ExecutionStatus::Failure);
    assert!(!second_lean.is_trusted_success());
    assert_ne!(
        second_lean.artifact_digest_at_execution.as_deref(),
        second_lean
            .plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first())
            .map(String::as_str)
    );
    assert!(second.obligations[0].lean_certificate.is_none());
    assert!(
        second
            .lean_module
            .as_ref()
            .and_then(|module| module.certificate.as_ref())
            .is_none()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_unbound_plan_yields_no_certificate() {
    // A plan that binds no artifact certifies nothing, however trusted its
    // transcript: no bytes were ever hashed.
    let obligation = named_goal("unbound", true);
    let plan = InvocationPlan::smt(&SmtConfig::default(), "never-read.smt2")
        .expect("UTF-8 path should build a plan");
    let result = ExecutionResult {
        plan,
        status: ExecutionStatus::Unsat,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    };
    assert!(result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unbound)
    );
}
