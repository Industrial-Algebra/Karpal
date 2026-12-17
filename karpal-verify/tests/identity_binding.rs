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
    ArtifactError, ArtifactKind, ArtifactLayout, Certificate, CommandKind, ExecutionResult,
    ExecutionResultFields, ExecutionStatus, HasIdentity, InvocationPlan, LeanConfig,
    LocalProcessRunner, Obligation, ObligationBundle, ObligationError, Origin, ProofBridge,
    ProofEvidence, SmtCertificate, SmtConfig, Sort, SymbolDeclaration, Term, TrustError,
    VerificationTier, VerifierRunner, dry_run_bundle_artifacts, execute_report, export_lean_bundle,
    hash::sha256_hex, parse_smt_output, write_bundle_artifacts,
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

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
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
    bundle: &ObligationBundle,
    root: &Path,
    module_name: &str,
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
        module_name,
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("fixture artifacts should be written");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    batch
}

#[cfg(unix)]
const SMT_OK: &str = "cat \"$1\" >/dev/null\nprintf 'unsat\\n'\nexit 0\n";
#[cfg(unix)]
const LEAN_OK: &str = "cat \"$1\" >/dev/null\nexit 0\n";
#[cfg(unix)]
const KANI_OK: &str = "cat \"$3\" >/dev/null\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n";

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

#[cfg(unix)]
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
    let batch = fixture_batch(&bundle, &root, "TwoObligation", SMT_OK, LEAN_OK, KANI_OK);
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

    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    assert!(
        report.is_success(),
        "defined mixed rows preserve trust: {:?}",
        report.failed_backend_details()
    );
    assert_eq!(report.success_count(), 2);
}

#[cfg(unix)]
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
    let root = temp_dir("module_cert");
    let batch = fixture_batch(&bundle, &root, "TwoObligation", SMT_OK, LEAN_OK, KANI_OK);
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let result = LocalProcessRunner::new().run(&lean_plan);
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

#[cfg(unix)]
#[test]
fn an_observed_digest_change_invalidates_the_receipt() {
    let bundle = bundle_of(named_goal("same", true));
    let root = temp_dir("observed_digest");
    let batch = fixture_batch(&bundle, &root, "OneObligation", SMT_OK, LEAN_OK, KANI_OK);
    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let mut result = LocalProcessRunner::new().run(&lean_plan);
    let altered = sha256_hex(b"not the module bytes");
    result.artifact_digest_at_execution = Some(altered.clone());
    assert!(!result.is_trusted_success());
    // Under the public receipt invariant an intact checking invocation always
    // carries the bound artifact digest; a pre-spawn mismatch is refused
    // before checking authority (NotChecking). Post-observation edits are
    // ExecutionChanged before any downstream digest comparison.
    assert_eq!(
        result.certificate_for(0, &bundle.obligations()[0]),
        Err(TrustError::ExecutionChanged)
    );
}

#[cfg(unix)]
#[test]
fn a_statement_mismatch_is_a_wrong_subject_failure() {
    let true_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", true))
        .with(named_goal("second", true));
    let false_bundle = ObligationBundle::new("pair", origin())
        .with(named_goal("first", false))
        .with(named_goal("second", false));
    let root = temp_dir("statement_mismatch");
    let artifacts = fixture_batch(&true_bundle, &root, "Pair", SMT_OK, LEAN_OK, KANI_OK);

    let report = execute_report(&false_bundle, &artifacts, &LocalProcessRunner::new());
    for (row, false_obligation) in report.obligations.iter().zip(false_bundle.obligations()) {
        assert!(!row.succeeded());
        assert!(row.certificate.is_none());
        assert!(row.kani_certificate.is_none());
        assert!(row.lean_certificate.is_none());
        let result = row.result.as_ref().expect("row should carry a result");
        assert!(result.is_observed());
        assert!(result.observation_matches());
        assert_eq!(result.status, ExecutionStatus::Unsat);
        assert_eq!(result.exit_code, Some(0));
        assert_eq!(result.stderr, "");
        assert_eq!(result.rejection_reason(), Some("statement"));
        assert_eq!(
            result.certificate_for(0, false_obligation),
            Err(TrustError::Rejected {
                reason: "statement".into()
            })
        );
        let kani = row.kani_result.as_ref().expect("Kani result");
        assert_eq!(kani.rejection_reason(), Some("statement"));
    }
    assert!(!report.is_success());
}

#[cfg(unix)]
#[test]
fn a_result_of_another_kind_in_a_slot_is_a_failure() {
    let bundle = bundle_of(named_goal("same", true));
    let root = temp_dir("kind_slot");
    let artifacts = fixture_batch(&bundle, &root, "OneObligation", SMT_OK, LEAN_OK, KANI_OK);
    let mut artifacts = artifacts;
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

    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let result = row.result.as_ref().expect("row should carry a result");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert!(!row.succeeded());
    assert_eq!(result.rejection_reason(), Some("kind"));
    assert!(result.certificate_for(0, &bundle.obligations()[0]).is_err());
    assert!(row.certificate.is_none());
    assert!(!report.is_success());

    // Public report consumption rejects a Kani-kind result sitting in the SMT slot.
    let normal_root = temp_dir("kind_report");
    let batch = fixture_batch(
        &bundle,
        &normal_root,
        "OneObligation",
        SMT_OK,
        LEAN_OK,
        KANI_OK,
    );
    let kani_plan = batch
        .plan(CommandKind::Kani, 0)
        .expect("Kani plan should exist")
        .clone();
    let kani_result = LocalProcessRunner::new().run(&kani_plan);
    let mut report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    report.obligations[0].result = Some(kani_result);
    report.obligations[0].kani_result = None;
    report.lean_module = None;
    assert_eq!(
        report.obligations[0].smt_check(),
        karpal_verify::report::SlotCheck::WrongSlot("kind".into())
    );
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

#[cfg(unix)]
#[test]
fn an_unbound_plan_yields_no_certificate() {
    // A synthetic safe unbound result is unobserved and can never certify.
    let obligation = named_goal("unbound", true);
    let plan = InvocationPlan::smt(&SmtConfig::default(), "never-read.smt2")
        .expect("UTF-8 path should build a plan");
    let result = ExecutionResult::from_fields(ExecutionResultFields {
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
    });
    assert!(result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    // A real unbound local invocation is observed but reaches Unbound.
    let _data = sh::acquire();
    let tool = sh::sh_tool("printf 'unsat\n'\nexit 0\n");
    let real_plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: tool.to_str().expect("fixture path UTF-8").into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: Some(0),
        binding: None,
    };
    let real = LocalProcessRunner::new().run(&real_plan);
    sh::cleanup();
    assert!(real.is_observed());
    assert!(real.is_trusted_success());
    assert_eq!(
        real.certificate_for(0, &obligation),
        Err(TrustError::Unbound)
    );
}
