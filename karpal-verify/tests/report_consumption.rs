// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;

#[cfg(unix)]
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[cfg(unix)]
use karpal_verify::{
    ArtifactBatch, ArtifactKind, ArtifactLayout, BackendFailure, ExecutionAuthority, LeanConfig,
    LeanDriver, LocalProcessRunner, SlotCheck, SmtConfig, TrustError, VerifierRunner, check_slot,
    dry_run_bundle_artifacts, execute_report, module_check, parse_lean_output,
    write_bundle_artifacts,
};
use karpal_verify::{
    Certificate, CommandKind, ExecutionResult, ExecutionResultFields, ExecutionStatus,
    InvocationPlan, Obligation, ObligationBundle, ObligationReport, Origin, Parameter, Sort,
    SymbolDeclaration, Term, VerificationReport, VerificationTier,
};

#[cfg(unix)]
use common::execution::{
    KANI_SUCCESS, ReportOracle, assert_kani, assert_lean, assert_lean_stdout,
    assert_present_report_execution, assert_report_execution, assert_trusted_success,
};
use common::execution::{SMT_UNSAT, assert_smt, assert_smt_with_stderr, test_support_smt_result};

#[cfg(unix)]
fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("report-consumption", |id| {
        let base = format!("karpal-verify-consumption-{label}-{pid}");
        std::env::temp_dir().join(common::fixture::candidate_name(&base, id))
    })
}

fn origin() -> Origin {
    Origin::new("karpal-verify-tests", "report_consumption")
}

fn defined_associativity(name: &str, origin: Origin) -> Obligation {
    let combine = |left: Term, right: Term| Term::app("combine", [left, right]);
    Obligation::for_property::<karpal_proof::IsAssociative>(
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

#[cfg(unix)]
fn bundle_with(names: &[&str]) -> ObligationBundle {
    let o = origin();
    let mut bundle = ObligationBundle::new("demo", o.clone());
    for name in names {
        bundle = bundle.with(defined_associativity(name, o.clone()));
    }
    bundle
}

fn truth_bundle(name: &str, value: bool) -> ObligationBundle {
    let o = origin();
    let obligation = Obligation::for_property::<karpal_verify::HasIdentity>(
        name,
        o.clone(),
        VerificationTier::External,
        Term::bool(value),
    );
    ObligationBundle::new(name, o).with(obligation)
}

#[cfg(unix)]
fn write_tool(root: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(root).expect("tool dir");
    let path = root.join(name);
    fs::write(
        &path,
        format!(
            "#!/bin/sh\nset -e\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("tool write");
    let mut permissions = fs::metadata(&path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&path, permissions).expect("chmod");
    path
}

#[cfg(unix)]
fn overwrite_tool(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(
        path,
        format!(
            "#!/bin/sh\nset -e\ncase \"$1\" in --version|-version) echo 'fixture 1'; exit 0;; esac\n{body}"
        ),
    )
    .expect("rewrite tool");
    let mut permissions = fs::metadata(path).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("chmod");
}

#[cfg(unix)]
fn fixture_batch(bundle: &ObligationBundle, root: &Path, module_name: &str) -> ArtifactBatch {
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
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    let mut batch = write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        module_name,
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")),
    )
    .expect("write artifacts");
    for plan in &mut batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = kani_tool.to_str().expect("utf8").into();
        }
    }
    batch
}

#[cfg(unix)]
type CallRecord = (CommandKind, Option<usize>, Vec<String>);

#[cfg(unix)]
struct CountingRunner<R> {
    inner: R,
    calls: Mutex<Vec<CallRecord>>,
}

#[cfg(unix)]
impl<R> CountingRunner<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<CallRecord> {
        self.calls.lock().expect("calls lock").clone()
    }

    fn count_kind(&self, kind: CommandKind) -> usize {
        self.calls()
            .iter()
            .filter(|(call_kind, _, _)| *call_kind == kind)
            .count()
    }
}

#[cfg(unix)]
impl<R: VerifierRunner> VerifierRunner for CountingRunner<R> {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        self.calls.lock().expect("calls lock").push((
            plan.kind,
            plan.obligation_id,
            plan.input_files.clone(),
        ));
        self.inner.run(plan)
    }
}

#[cfg(unix)]
fn parsed_json(value: &str) -> serde_json::Value {
    serde_json::from_str(value).expect("valid json")
}

#[cfg(unix)]
fn details(report: &VerificationReport) -> Vec<(String, Option<usize>, String, String)> {
    report
        .failed_backend_details()
        .into_iter()
        .map(|failure| {
            (
                failure.backend.to_string(),
                failure.obligation_id,
                failure.name,
                failure.reason,
            )
        })
        .collect()
}

#[cfg(unix)]
fn details_without_name(report: &VerificationReport) -> Vec<(String, Option<usize>, String)> {
    report
        .failed_backend_details()
        .into_iter()
        .map(|failure| {
            (
                failure.backend.to_string(),
                failure.obligation_id,
                failure.reason,
            )
        })
        .collect()
}

#[cfg(unix)]
fn row_tuple(report: &VerificationReport) -> (usize, usize, usize, usize, bool) {
    (
        report.executed_count(),
        report.success_count(),
        report.failure_count(),
        report.unrun_count(),
        report.is_success(),
    )
}

#[cfg(unix)]
fn observed_fixture(
    plan: &InvocationPlan,
    status: ExecutionStatus,
    stdout: &str,
    lean_stdout: Option<&str>,
    authority: ExecutionAuthority,
) -> ExecutionResult {
    let digest = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned());
    let fields = ExecutionResultFields {
        plan: plan.clone(),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: Some("fixture 1".into()),
        smt_output: (plan.kind == CommandKind::Smt)
            .then(|| karpal_verify::parse_smt_output(stdout, "")),
        lean_output: (plan.kind == CommandKind::Lean)
            .then(|| parse_lean_output(lean_stdout.unwrap_or(stdout), "")),
        artifact_digest_at_execution: digest,
        output_truncated: false,
    };
    // SAFETY: the fixture seals exactly the fields it describes and states the
    // authority explicitly for the behavior under test.
    unsafe { ExecutionResult::from_observed_fields(fields, authority) }
}

fn lean_certificate_for(bundle: &ObligationBundle, index: usize, witness: &str) -> Certificate {
    let obligation = &bundle.obligations()[index];
    let digest = obligation.digest().expect("valid obligation");
    let mut cert =
        Certificate::from_obligation::<karpal_verify::LeanCertificate>(obligation, witness)
            .expect("certificate");
    cert.obligation_digest = Some(digest);
    cert
}

// 1. Exact R5 #3.
#[cfg(unix)]
#[test]
fn bare_lean_certificate_is_not_execution_evidence() {
    let bundle = bundle_with(&["alpha"]);
    let root = temp_dir("bare-lean");
    let artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path()),
        "M",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let metadata = lean_certificate_for(&bundle, 0, "M.alpha");

    let mut without_module = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    without_module.obligations[0].lean_certificate = Some(metadata.clone());
    without_module.lean_module = None;
    assert_eq!(
        without_module.obligations[0].lean_check(),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    assert_eq!(
        without_module.lean_check_for(&without_module.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    assert_eq!(without_module.failure_count(), 1);
    let json = parsed_json(&without_module.to_json());
    assert_eq!(json["obligations"][0]["lean"]["outcome"], "failed");
    assert_eq!(json["obligations"][0]["lean"]["reason"], "bare certificate");
    assert_eq!(json["obligations"][0]["lean"]["trusted"], false);
    assert_eq!(json["obligations"][0]["outcome"], "failed");
    assert_eq!(json["lean_module"], serde_json::Value::Null);
    assert!(!without_module.is_success());

    let mut after_module_error = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    after_module_error.obligations[0].lean_certificate = Some(metadata);
    let module = after_module_error.lean_module.as_mut().expect("module");
    module.result = Some(ExecutionResult::from_fields(ExecutionResultFields {
        plan: artifacts
            .plans
            .iter()
            .find(|plan| plan.kind == CommandKind::Lean)
            .expect("lean plan")
            .clone(),
        status: ExecutionStatus::Failure,
        stdout: String::new(),
        stderr: "lean error".into(),
        exit_code: Some(1),
        backend_version: None,
        smt_output: None,
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    }));
    assert!(!matches!(
        after_module_error.lean_check_for(&after_module_error.obligations[0]),
        SlotCheck::Absent | SlotCheck::Certified(_)
    ));
    assert_eq!(after_module_error.failure_count(), 1);
    let json = parsed_json(&after_module_error.to_json());
    assert_eq!(json["obligations"][0]["outcome"], "failed");
    assert_ne!(json["obligations"][0]["lean"]["outcome"], "unrun");
    assert!(!after_module_error.is_success());

    // Dry metadata must match expected subject/identity; genuine dry remains
    // DryRun, wrong metadata is a bare-certificate failure.
    let dry_artifacts = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.path().join("dry-meta")),
        "M",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let dry_report = execute_report(&bundle, &dry_artifacts, &karpal_verify::DryRunner);
    assert_eq!(
        dry_report.lean_check_for(&dry_report.obligations[0]),
        SlotCheck::DryRun
    );
    let valid_cert = lean_certificate_for(&bundle, 0, "M.alpha");
    let mut valid_dry = dry_report.clone();
    valid_dry.obligations[0].lean_certificate = Some(valid_cert.clone());
    assert_eq!(
        valid_dry.lean_check_for(&valid_dry.obligations[0]),
        SlotCheck::DryRun
    );
    assert_eq!(row_tuple(&valid_dry), (0, 0, 0, 1, false));

    let mut wrong_identity = dry_report.clone();
    let mut cert = valid_cert.clone();
    cert.witness_ref = "Other.alpha".into();
    wrong_identity.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        wrong_identity.lean_check_for(&wrong_identity.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    assert_eq!(wrong_identity.failure_count(), 1);

    let mut wrong_subject = dry_report.clone();
    let mut cert = valid_cert.clone();
    cert.obligation = "wrong subject".into();
    wrong_subject.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        wrong_subject.lean_check_for(&wrong_subject.obligations[0]),
        SlotCheck::WrongSlot("statement".into())
    );

    let mut wrong_backend = dry_report.clone();
    let mut cert = valid_cert.clone();
    cert.backend = "smtlib2";
    wrong_backend.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        wrong_backend.lean_check_for(&wrong_backend.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );

    let mut wrong_artifact = dry_report.clone();
    let mut cert = valid_cert.clone();
    cert.artifact_path = Some("elsewhere/M.lean".into());
    wrong_artifact.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        wrong_artifact.lean_check_for(&wrong_artifact.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );

    // Row-specific theorem identity: alpha vs beta and bare `M.` are rejected.
    let mut wrong_row_theorem = dry_report.clone();
    let mut cert = valid_cert.clone();
    cert.witness_ref = "M.beta".into();
    wrong_row_theorem.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        wrong_row_theorem.lean_check_for(&wrong_row_theorem.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
    let mut bare_prefix = dry_report.clone();
    let mut cert = valid_cert;
    cert.witness_ref = "M.".into();
    bare_prefix.obligations[0].lean_certificate = Some(cert);
    assert_eq!(
        bare_prefix.lean_check_for(&bare_prefix.obligations[0]),
        SlotCheck::WrongSlot("bare certificate".into())
    );
}

// 2. Exact R5 #4.
#[cfg(unix)]
#[test]
fn failed_lean_row_is_failed_in_every_representation() {
    let bundle = bundle_with(&["alpha"]);
    let root = temp_dir("failed-lean-row");
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    overwrite_tool(
        &root.path().join("lean-tool.sh"),
        "cat \"$1\" >/dev/null || exit $?\nprintf 'M.lean:1:1: error: failed\\n'\nexit 0\n",
    );
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    let row = &report.obligations[0];
    let smt_result = row.result.as_ref().expect("SMT control result");
    assert_smt(
        smt_result,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "failed Lean row SMT control",
    );
    assert_trusted_success(smt_result, "failed Lean row SMT control");
    let kani_result = row.kani_result.as_ref().expect("Kani control result");
    assert_kani(
        kani_result,
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "failed Lean row Kani control",
    );
    assert_trusted_success(kani_result, "failed Lean row Kani control");
    let lean_result = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("Lean control result");
    assert_lean(
        lean_result,
        "M.lean:1:1: error: failed\n",
        "",
        "failed Lean row control",
    );
    assert!(!lean_result.is_trusted_success());
    assert_eq!(
        report.lean_check_for(row),
        SlotCheck::WrongSlot("not checking".into())
    );
    assert_eq!(report.failure_count(), 1);
    assert_eq!(row_tuple(&report), (1, 0, 1, 0, false));

    let json = parsed_json(&report.to_json());
    let lean = &json["obligations"][0]["lean"];
    assert_eq!(lean["status"], "failure");
    assert_eq!(lean["outcome"], "failed");
    assert_eq!(lean["trusted"], false);
    assert_eq!(lean["reason"], "not checking");
    assert_eq!(json["obligations"][0]["outcome"], "failed");
    assert_eq!(json["failure_count"], 1);
    assert_eq!(json["executed_count"], 1);
    assert_eq!(json["success_count"], 0);
    assert_eq!(json["unrun_count"], 0);
    assert_eq!(json["is_success"], false);

    let markdown = report.to_markdown();
    let header = markdown
        .lines()
        .find(|line| line.starts_with("| Obligation |"))
        .expect("table header");
    let columns: Vec<&str> = header
        .split('|')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    assert_eq!(columns.len(), 10);
    assert_eq!(columns[7], "Lean backend");
    let row_line = markdown
        .lines()
        .find(|line| line.contains("alpha"))
        .expect("row line");
    let cells: Vec<&str> = row_line
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert_eq!(cells.len(), 10);
    assert!(
        cells[7].contains("failure")
            && cells[7].contains("trusted=false")
            && cells[7].contains("reason=not checking"),
        "Lean backend cell must carry failed status/trust/reason: {}",
        cells[7]
    );
    assert!(!cells[7].contains("certificate"));
    assert_ne!(cells[7], "-");

    // Receipt/subject failure precedes metadata fallback: attaching metadata to
    // the failed row must not turn it into a bare-certificate decision.
    let mut with_metadata = report.clone();
    with_metadata.obligations[0].lean_certificate =
        Some(lean_certificate_for(&bundle, 0, "M.alpha"));
    assert_eq!(
        with_metadata.lean_check_for(&with_metadata.obligations[0]),
        SlotCheck::WrongSlot("not checking".into())
    );

    // A wrong-digest detached metadata keeps the original statement reason.
    let mut wrong_digest = ObligationReport {
        obligation_id: 0,
        obligation: bundle.obligations()[0].clone(),
        obligation_name: "alpha".into(),
        summary: bundle.obligations()[0].summary(),
        artifact_path: None,
        lean_theorem_ref: None,
        lean_diagnostics: Vec::new(),
        result: None,
        certificate: None,
        kani_result: None,
        kani_certificate: None,
        lean_certificate: Some(lean_certificate_for(
            &truth_bundle("other", true),
            0,
            "M.other",
        )),
    };
    assert_eq!(
        wrong_digest.lean_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    let mut wrong_report = report.clone();
    wrong_report.lean_module = None;
    wrong_report.obligations[0].lean_certificate = wrong_digest.lean_certificate.take();
    assert_eq!(
        wrong_report.lean_check_for(&wrong_report.obligations[0]),
        SlotCheck::WrongSlot("statement".into())
    );
    let json = parsed_json(&wrong_report.to_json());
    assert_eq!(json["obligations"][0]["lean"]["outcome"], "failed");
    assert_eq!(json["obligations"][0]["lean"]["reason"], "statement");
    assert!(wrong_report.to_markdown().contains("reason=statement"));
}

// 3. Exact R5 #5.
#[cfg(unix)]
#[test]
fn changed_plan_kind_is_a_failure_not_an_absent_slot() {
    let bundle = bundle_with(&["alpha"]);
    let root = temp_dir("changed-kind");
    let base = fixture_batch(&bundle, root.path(), "M");

    let all_kinds = [CommandKind::Smt, CommandKind::Lean, CommandKind::Kani];
    for sealed in all_kinds {
        for changed in all_kinds {
            if sealed == changed {
                continue;
            }
            let mut artifacts = base.clone();
            artifacts
                .plans
                .retain(|plan| plan.kind == sealed && plan.binding.is_some());
            assert_eq!(artifacts.plans.len(), 1, "one sealed plan for {sealed:?}");
            artifacts.plans[0].kind = changed;
            let runner = CountingRunner::new(LocalProcessRunner::new());
            let report = execute_report(&bundle, &artifacts, &runner);
            assert!(
                runner.calls().is_empty(),
                "{sealed:?}->{changed:?}: refused plan must execute zero times"
            );
            if sealed == CommandKind::Lean {
                assert_eq!(report.failure_count(), 0, "{sealed:?}->{changed:?}");
                assert_eq!(report.unrun_count(), 1, "{sealed:?}->{changed:?}");
            } else {
                assert_eq!(report.failure_count(), 1, "{sealed:?}->{changed:?}");
            }
            assert_eq!(report.success_count(), 0, "{sealed:?}->{changed:?}");
            assert!(!report.is_success(), "{sealed:?}->{changed:?}");
            let all_details = details(&report);
            assert!(
                all_details.iter().any(|(_, _, _, reason)| reason == "kind"),
                "{sealed:?}->{changed:?}: exact kind reason missing: {all_details:?}"
            );
            if sealed == CommandKind::Lean {
                assert_eq!(
                    report.module_check(),
                    SlotCheck::WrongSlot("kind".into()),
                    "{sealed:?}->{changed:?}: module check"
                );
                assert_eq!(
                    all_details
                        .iter()
                        .find(|(backend, id, _, _)| backend == "lean" && id.is_none())
                        .map(|(_, _, _, reason)| reason.as_str()),
                    Some("kind"),
                    "{sealed:?}->{changed:?}: module detail"
                );
            } else {
                let backend = match sealed {
                    CommandKind::Smt => "smt",
                    CommandKind::Kani => "kani",
                    CommandKind::Lean => unreachable!(),
                };
                assert!(
                    all_details.iter().any(|(b, id, name, reason)| {
                        b == backend && *id == Some(0) && name == "alpha" && reason == "kind"
                    }),
                    "{sealed:?}->{changed:?}: claimed row detail: {all_details:?}"
                );
                assert_eq!(
                    report.obligations[0].smt_check(),
                    if sealed == CommandKind::Smt {
                        SlotCheck::WrongSlot("kind".into())
                    } else {
                        SlotCheck::Absent
                    }
                );
                assert_eq!(
                    report.obligations[0].kani_check(),
                    if sealed == CommandKind::Kani {
                        SlotCheck::WrongSlot("kind".into())
                    } else {
                        SlotCheck::Absent
                    }
                );
            }
        }
    }

    // Positive control per production: unchanged kinds execute once each and certify.
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &base, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "changed plan kind positive control",
    );
    assert!(report.is_success());
    assert_eq!(runner.count_kind(CommandKind::Smt), 1);
    assert_eq!(runner.count_kind(CommandKind::Kani), 1);
    assert_eq!(runner.count_kind(CommandKind::Lean), 1);
}

// 4. Exact R5 #6.
#[cfg(unix)]
#[test]
fn module_identity_follows_bound_source_not_path_or_label() {
    let bundle = bundle_with(&["alpha"]);
    let root = temp_dir("module-identity");
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let lean_index = artifacts
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Lean)
        .expect("lean plan");
    let module_binding = artifacts.plans[lean_index]
        .binding
        .as_ref()
        .expect("bound module");
    assert_eq!(module_binding.module(), Some("M"));

    // Genuine M control certifies through both module APIs.
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "genuine module identity control",
    );
    assert!(report.is_success());
    assert!(matches!(report.module_check(), SlotCheck::Certified(_)));
    assert!(matches!(
        module_check(
            report.lean_module.as_ref().and_then(|m| m.result.as_ref()),
            &bundle
        ),
        SlotCheck::Certified(_)
    ));
    assert!(
        report
            .lean_module
            .as_ref()
            .and_then(|m| m.certificate.as_ref())
            .is_some()
    );

    // Copy identical bytes to Other.lean and edit input/final operand; the bound
    // module identity is still M, so the plan is refused rather than relabelled.
    let module_path = PathBuf::from(&artifacts.plans[lean_index].input_files[0]);
    let other_path = module_path.with_file_name("Other.lean");
    fs::copy(&module_path, &other_path).expect("copy module bytes");
    let mut renamed = artifacts.clone();
    renamed.plans[lean_index].input_files[0] = other_path.to_string_lossy().into_owned();
    let last = renamed.plans[lean_index]
        .args
        .last_mut()
        .expect("final operand");
    *last = "Other.lean".into();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &renamed, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "renamed module identity",
    );
    assert_eq!(
        runner.count_kind(CommandKind::Lean),
        0,
        "renamed path plan must not execute"
    );
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    assert!(
        report
            .lean_module
            .as_ref()
            .and_then(|m| m.certificate.as_ref())
            .is_none(),
        "rejected rename must not mint a live witness"
    );
    assert!(report.obligations[0].lean_certificate.is_none());
    assert!(!report.is_success());

    // Path conflict alone.
    let mut path_only = artifacts.clone();
    path_only.plans[lean_index].input_files[0] = other_path.to_string_lossy().into_owned();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &path_only, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "path-only module identity",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    // Final-operand conflict alone.
    let mut operand_only = artifacts.clone();
    *operand_only.plans[lean_index]
        .args
        .last_mut()
        .expect("final operand") = "Other.lean".into();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &operand_only, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "operand-only module identity",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    // Report label conflict.
    let mut label_report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &label_report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "label report control",
    );
    label_report
        .lean_module
        .as_mut()
        .expect("module")
        .module_name = "Other".into();
    assert_eq!(
        label_report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    assert!(!label_report.is_success());

    // Record metadata conflict.
    let mut record_conflict = artifacts.clone();
    let module_record = record_conflict
        .records
        .iter_mut()
        .find(|record| record.kind == ArtifactKind::Lean && record.name == "M")
        .expect("module record");
    module_record.name = "Other".into();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &record_conflict, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "record-conflict module identity",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    // Empty report label is a module-name failure, not a skipped check.
    let mut empty_label = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &empty_label,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "empty-label control",
    );
    empty_label
        .lean_module
        .as_mut()
        .expect("module")
        .module_name = String::new();
    assert_eq!(
        empty_label.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    assert_eq!(
        empty_label.lean_check_for(&empty_label.obligations[0]),
        SlotCheck::WrongSlot("module name".into())
    );

    // Artifact path must correspond exactly to the bound input path.
    let mut artifact_mismatch = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &artifact_mismatch,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "artifact-mismatch control",
    );
    artifact_mismatch
        .lean_module
        .as_mut()
        .expect("module")
        .artifact_path = Some(other_path.to_string_lossy().into_owned());
    assert_eq!(
        artifact_mismatch.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    assert_eq!(
        artifact_mismatch.lean_check_for(&artifact_mismatch.obligations[0]),
        SlotCheck::WrongSlot("module name".into())
    );

    // Subdirectory / elsewhere operands refuse before execution even when the
    // bound input bytes are unchanged.
    for operand in [
        "sub/M.lean",
        "../M.lean",
        other_path.to_str().expect("utf8"),
    ] {
        let mut bad_operand = artifacts.clone();
        *bad_operand.plans[lean_index]
            .args
            .last_mut()
            .expect("final operand") = operand.into();
        let runner = CountingRunner::new(LocalProcessRunner::new());
        let report = execute_report(&bundle, &bad_operand, &runner);
        assert_report_execution(
            &report,
            &ReportOracle::fixture_success()
                .require_kani_rows(true)
                .trusted(true),
            &format!("bad operand {operand}"),
        );
        assert_eq!(
            runner.count_kind(CommandKind::Lean),
            0,
            "operand {operand} must refuse before execution"
        );
        assert_eq!(
            report.module_check(),
            SlotCheck::WrongSlot("module name".into()),
            "operand {operand}"
        );
    }

    // LakeEnv driver-relative operand: an elsewhere path refuses preflight.
    let lake_root = temp_dir("lake-module-identity");
    let smt_tool = write_tool(
        lake_root.path(),
        "smt-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let lean_tool = write_tool(
        lake_root.path(),
        "lean-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nexit 0\n",
    );
    let mut lake_batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(lake_root.path().join("artifacts")),
        "M",
        &SmtConfig::new(smt_tool.to_str().expect("utf8")),
        &LeanConfig::new(lean_tool.to_str().expect("utf8")).with_driver(LeanDriver::LakeEnv),
    )
    .expect("lake artifacts");
    lake_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Lean);
    let lake_lean_index = lake_batch
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Lean)
        .expect("lake lean plan");
    lake_batch.plans[lake_lean_index].args[2] = "elsewhere/M.lean".into();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &lake_batch, &runner);
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    // Invalid Other sibling cannot poison the selected valid M descriptor.
    let other_root = temp_dir("other-sibling");
    let other_artifacts = fixture_batch(&bundle, other_root.path(), "Other");
    let other_lean_plan = other_artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("other lean plan")
        .clone();
    let mut poisoned = artifacts.clone();
    poisoned.plans.insert(0, other_lean_plan);
    let report = execute_report(&bundle, &poisoned, &LocalProcessRunner::new());
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "poisoned sibling report control",
    );
    let module = report.lean_module.as_ref().expect("selected module");
    assert_eq!(module.module_name, "M");
    assert!(
        matches!(report.module_check(), SlotCheck::Certified(_)),
        "valid M must still certify: {:?}",
        report.module_check()
    );
    assert_eq!(module.module_failure, None);
    assert!(
        report.obligations[0]
            .lean_theorem_ref
            .as_deref()
            .is_some_and(|witness| witness.starts_with("«M»."))
    );
    assert!(
        report.additional_failures.iter().any(|failure| {
            failure.backend == "lean" && failure.name == "Other" && failure.reason == "module name"
        }),
        "invalid sibling must be attributed to Other: {:?}",
        report.additional_failures
    );

    // Unrelated root lakefile/lean-toolchain records do not collide with a
    // module whose bound source is named lakefile.
    let lakefile_root = temp_dir("module-named-lakefile");
    let lakefile_batch = fixture_batch(&bundle, lakefile_root.path(), "lakefile");
    let lakefile_report = execute_report(&bundle, &lakefile_batch, &LocalProcessRunner::new());
    assert_report_execution(
        &lakefile_report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "lakefile report control",
    );
    assert_eq!(
        lakefile_report
            .lean_module
            .as_ref()
            .map(|module| module.module_name.as_str()),
        Some("lakefile")
    );
    assert!(
        matches!(lakefile_report.module_check(), SlotCheck::Certified(_)),
        "module named lakefile must certify: {:?}",
        lakefile_report.module_check()
    );

    // Consumption rechecks: missing/relabelled IDs and renamed identical-byte
    // Lean plans fail; receipt mismatch still precedes position/identity.
    let smt_plan = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Smt)
        .expect("smt plan")
        .clone();
    let obligation = &bundle.obligations()[0];
    for obligation_id in [None, Some(1)] {
        let mut plan = smt_plan.clone();
        plan.obligation_id = obligation_id;
        let result = LocalProcessRunner::new().run(&plan);
        assert!(result.is_observed(), "fixture run observed");
        assert_smt(
            &result,
            ExecutionStatus::Unsat,
            SMT_UNSAT,
            &format!("obligation_id {obligation_id:?}"),
        );
        assert_eq!(
            check_slot(Some(&result), CommandKind::Smt, Some(0), obligation),
            SlotCheck::WrongSlot("position".into()),
            "obligation_id {obligation_id:?}"
        );
    }
    let mut genuine_smt = LocalProcessRunner::new().run(&smt_plan);
    assert_smt(
        &genuine_smt,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "genuine SMT recheck",
    );
    assert_trusted_success(&genuine_smt, "genuine SMT recheck");
    genuine_smt.plan.obligation_id = Some(1);
    assert_eq!(
        check_slot(Some(&genuine_smt), CommandKind::Smt, Some(0), obligation),
        SlotCheck::WrongSlot("execution changed".into())
    );

    let mut renamed_plan = artifacts.plans[lean_index].clone();
    renamed_plan.input_files[0] = other_path.to_string_lossy().into_owned();
    *renamed_plan.args.last_mut().expect("operand") = "Other.lean".into();
    let renamed_result = LocalProcessRunner::new().run(&renamed_plan);
    assert!(
        renamed_result.is_observed(),
        "copied identical bytes still run"
    );
    assert_lean_stdout(&renamed_result, "", "renamed Lean control");
    assert_eq!(
        check_slot(
            Some(&renamed_result),
            CommandKind::Lean,
            Some(0),
            obligation
        ),
        SlotCheck::WrongSlot("module name".into())
    );
    let genuine_lean = LocalProcessRunner::new().run(&artifacts.plans[lean_index]);
    assert_lean_stdout(&genuine_lean, "", "genuine Lean control");
    assert_eq!(
        check_slot(Some(&genuine_lean), CommandKind::Lean, None, obligation),
        SlotCheck::WrongSlot("position".into())
    );

    // Genuine M control still certifies after rejected cases.
    let control = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &control,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "module identity control",
    );
    assert!(control.is_success());
    assert!(matches!(control.module_check(), SlotCheck::Certified(_)));

    // Module replacement: a Lean module result whose public obligation_id is
    // Some(row) fails BOTH shared module consumption and lean_check_for after
    // receipt precedence, and cannot yield is_success or a module certificate.
    let mut row_claim_plan = artifacts.plans[lean_index].clone();
    row_claim_plan.obligation_id = Some(0);
    let row_claim_result = LocalProcessRunner::new().run(&row_claim_plan);
    assert!(row_claim_result.is_observed());
    assert_lean_stdout(&row_claim_result, "", "row-claim Lean control");
    let mut module_replaced = control.clone();
    module_replaced.lean_module.as_mut().expect("module").result = Some(row_claim_result);
    assert_eq!(
        module_replaced.module_check(),
        SlotCheck::WrongSlot("position".into())
    );
    assert_eq!(
        module_replaced.lean_check_for(&module_replaced.obligations[0]),
        SlotCheck::WrongSlot("position".into())
    );
    assert!(
        module_replaced
            .lean_module
            .as_ref()
            .and_then(|module| module.certificate.as_ref())
            .is_none()
            || !matches!(module_replaced.module_check(), SlotCheck::Certified(_))
    );
    assert!(!module_replaced.is_success());

    // Current result integrity precedes stored module-failure metadata, while
    // the independent stored refusal remains separately attributed.
    let mut stored_failure = control.clone();
    stored_failure
        .lean_module
        .as_mut()
        .expect("module")
        .module_failure = Some("module name".into());
    assert_eq!(
        stored_failure.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    assert!(!stored_failure.is_success());
    let mut changed_with_stored = stored_failure.clone();
    changed_with_stored
        .lean_module
        .as_mut()
        .and_then(|module| module.result.as_mut())
        .expect("module result")
        .stdout = "tampered".into();
    assert_eq!(
        changed_with_stored.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(
        changed_with_stored.lean_check_for(&changed_with_stored.obligations[0]),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let stored_details = details(&changed_with_stored);
    assert!(
        stored_details.iter().any(|(backend, id, _, reason)| {
            backend == "lean" && *id == Some(0) && reason == "execution changed"
        }),
        "current integrity failure missing: {stored_details:?}"
    );
    assert!(
        stored_details.iter().any(|(backend, id, _, reason)| {
            backend == "lean" && id.is_none() && reason == "module name"
        }),
        "independent stored refusal attribution missing: {stored_details:?}"
    );
}

// 5. Exact R5 #26.
#[cfg(unix)]
#[test]
fn wrong_statement_plan_executes_zero_times() {
    let root = temp_dir("wrong-statement");
    let true_bundle = truth_bundle("law", true);
    let false_bundle = truth_bundle("law", false);
    let artifacts = fixture_batch(&true_bundle, root.path(), "M");

    for kind in [CommandKind::Smt, CommandKind::Kani] {
        let mut batch = artifacts.clone();
        batch.plans.retain(|plan| plan.kind == kind);
        let runner = CountingRunner::new(LocalProcessRunner::new());
        let report = execute_report(&false_bundle, &batch, &runner);
        assert!(
            runner.calls().is_empty(),
            "{kind:?}: wrong-statement plan must execute zero times"
        );
        let row = &report.obligations[0];
        let slot = if kind == CommandKind::Smt {
            row.smt_check()
        } else {
            row.kani_check()
        };
        assert_eq!(slot, SlotCheck::WrongSlot("statement".into()), "{kind:?}");
        let detail = report
            .failed_backend_details()
            .into_iter()
            .find(|failure| {
                failure.backend
                    == match kind {
                        CommandKind::Smt => "smt",
                        CommandKind::Kani => "kani",
                        CommandKind::Lean => unreachable!(),
                    }
            })
            .expect("exact backend detail");
        assert_eq!(detail.obligation_id, Some(0));
        assert_eq!(detail.reason, "statement");

        // Positive matching control per production.
        let mut positive = artifacts.clone();
        positive.plans.retain(|plan| plan.kind == kind);
        let control = CountingRunner::new(LocalProcessRunner::new());
        let report = execute_report(&true_bundle, &positive, &control);
        assert_report_execution(
            &report,
            &ReportOracle::fixture_success()
                .require_smt_rows(kind == CommandKind::Smt)
                .require_kani_rows(kind == CommandKind::Kani)
                .require_lean_module(false)
                .trusted(true),
            "wrong-statement positive control",
        );
        assert_eq!(control.count_kind(kind), 1);
        assert_eq!(report.success_count(), 1);
        assert!(report.is_success());
    }

    // Lean vector mismatch at a noninitial position (row 0 prefix matches).
    let origin = origin();
    let same0 = defined_associativity("same0", origin.clone());
    let mut bundle_a = ObligationBundle::new("two", origin.clone()).with(same0.clone());
    bundle_a = bundle_a.with(defined_associativity("row1", origin.clone()));
    let mut false_row1 = defined_associativity("row1", origin.clone());
    false_row1.conclusion = Term::bool(false);
    let mut bundle_b = ObligationBundle::new("two", origin.clone()).with(same0);
    bundle_b = bundle_b.with(false_row1);
    let two_root = temp_dir("wrong-statement-lean-vector");
    let two_artifacts = fixture_batch(&bundle_a, two_root.path(), "M");
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle_b, &two_artifacts, &runner);
    let mismatch_row = &report.obligations[0];
    assert_smt(
        mismatch_row
            .result
            .as_ref()
            .expect("matching Lean-prefix SMT control"),
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "wrong-statement Lean vector SMT prefix",
    );
    assert_trusted_success(
        mismatch_row
            .result
            .as_ref()
            .expect("matching Lean-prefix SMT control"),
        "wrong-statement Lean vector SMT prefix",
    );
    assert_kani(
        mismatch_row
            .kani_result
            .as_ref()
            .expect("matching Lean-prefix Kani control"),
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "wrong-statement Lean vector Kani prefix",
    );
    assert_trusted_success(
        mismatch_row
            .kani_result
            .as_ref()
            .expect("matching Lean-prefix Kani control"),
        "wrong-statement Lean vector Kani prefix",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert!(
        runner
            .calls()
            .iter()
            .all(|(kind, _, _)| *kind != CommandKind::Lean)
    );
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    let row0_smt_calls = runner
        .calls()
        .iter()
        .filter(|(kind, id, _)| *kind == CommandKind::Smt && *id == Some(0))
        .count();
    let row1_smt_calls = runner
        .calls()
        .iter()
        .filter(|(kind, id, _)| *kind == CommandKind::Smt && *id == Some(1))
        .count();
    assert_eq!(row0_smt_calls, 1, "row 0 matching prefix executes");
    assert_eq!(
        row1_smt_calls, 0,
        "row 1 mismatched statement never executes"
    );
    assert_eq!(
        report.obligations[1].smt_check(),
        SlotCheck::WrongSlot("statement".into())
    );

    let control = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle_a, &two_artifacts, &control);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "wrong-statement full positive control",
    );
    assert_eq!(control.count_kind(CommandKind::Lean), 1);
    assert_eq!(control.count_kind(CommandKind::Smt), 2);
    assert_eq!(control.count_kind(CommandKind::Kani), 2);
    assert!(report.is_success());
}

// 6. Total routing and preflight.
#[cfg(unix)]
#[test]
fn routing_is_total_and_preflight_executes_zero_refused_plans() {
    let bundle = bundle_with(&["alpha", "beta"]);
    let root = temp_dir("routing");
    let artifacts = fixture_batch(&bundle, root.path(), "M");

    // Out-of-range SMT/Kani refusal retains its sealed backend and independently
    // blocks aggregate success even when all valid siblings certify.
    for kind in [CommandKind::Smt, CommandKind::Kani] {
        let mut batch = artifacts.clone();
        let mut extra = batch
            .plans
            .iter()
            .find(|plan| plan.kind == kind && plan.obligation_id == Some(0))
            .expect("row 0 plan")
            .clone();
        extra.obligation_id = Some(99);
        batch.plans.push(extra);
        let runner = CountingRunner::new(LocalProcessRunner::new());
        let report = execute_report(&bundle, &batch, &runner);
        assert_present_report_execution(&report, "out-of-range sibling report");
        assert_eq!(runner.count_kind(kind), 2, "only valid row plans execute");
        assert!(runner.calls().iter().all(|(_, id, _)| *id != Some(99)));
        assert!(
            report.additional_failures.iter().any(|failure| {
                failure.backend
                    == match kind {
                        CommandKind::Smt => "smt",
                        CommandKind::Kani => "kani",
                        CommandKind::Lean => unreachable!(),
                    }
                    && failure.obligation_id == Some(99)
                    && failure.reason == "position"
            }),
            "out-of-range detail missing: {:?}",
            report.additional_failures
        );
        assert!(
            !report.is_success(),
            "{kind:?}: out-of-range blocks success"
        );
        assert_eq!(report.failure_count(), 0);
    }

    // Missing public ID uses sealed position only for failure attribution.
    let mut missing_id = artifacts.clone();
    missing_id
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(1));
    missing_id.plans[0].obligation_id = None;
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &missing_id, &runner);
    assert!(runner.calls().is_empty());
    assert_eq!(
        report.obligations[1].smt_check(),
        SlotCheck::WrongSlot("position".into())
    );
    assert!(report.obligations[0].result.is_none());
    assert!(details(&report).iter().any(|(backend, id, name, reason)| {
        backend == "smt" && *id == Some(1) && name == "beta" && reason == "position"
    }));

    // Unbound-without-ID is a module-global Unbound failure with no execution.
    let mut unbound_global = artifacts.clone();
    unbound_global
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0));
    unbound_global.plans[0].binding = None;
    unbound_global.plans[0].obligation_id = None;
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &unbound_global, &runner);
    assert!(runner.calls().is_empty());
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| failure.reason == "unbound" && failure.obligation_id.is_none()),
        "unbound-without-id must be global: {:?}",
        report.failed_backend_details()
    );
    assert!(!report.is_success());

    // Row-0 plan relabelled row 1 fails row 1 and leaves row 0 absent.
    let mut relabelled = artifacts.clone();
    relabelled
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0));
    relabelled.plans[0].obligation_id = Some(1);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &relabelled, &runner);
    assert!(runner.calls().is_empty());
    assert!(report.obligations[0].result.is_none());
    assert_eq!(report.obligations[0].smt_check(), SlotCheck::Absent);
    assert_eq!(
        report.obligations[1].smt_check(),
        SlotCheck::WrongSlot("position".into())
    );
    assert!(details(&report).iter().any(|(backend, id, name, reason)| {
        backend == "smt" && *id == Some(1) && name == "beta" && reason == "position"
    }));

    // Two valid duplicates: first executes, second is refused as duplicate plan
    // and the row fails despite the valid execution.
    let mut duplicates = artifacts.clone();
    duplicates
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0));
    let duplicate = duplicates.plans[0].clone();
    duplicates.plans.push(duplicate);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &duplicates, &runner);
    assert_present_report_execution(&report, "duplicate plan report");
    assert_eq!(runner.calls().len(), 1, "first duplicate executes once");
    assert_smt(
        report.obligations[0]
            .result
            .as_ref()
            .expect("duplicate valid SMT control"),
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "duplicate valid SMT control",
    );
    assert_trusted_success(
        report.obligations[0]
            .result
            .as_ref()
            .expect("duplicate valid SMT control"),
        "duplicate valid SMT control",
    );
    assert!(matches!(
        report.obligations[0].smt_check(),
        SlotCheck::Certified(_)
    ));
    assert_eq!(report.failure_count(), 1);
    assert!(!report.is_success());
    assert!(details(&report).iter().any(|(backend, id, name, reason)| {
        backend == "smt" && *id == Some(0) && name == "alpha" && reason == "duplicate plan"
    }));

    // Duplicate-before-valid: invalid first plan is refused while the valid
    // sibling still executes; the row fails.
    let mut invalid_first = artifacts.clone();
    invalid_first
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt && plan.obligation_id == Some(0));
    let mut bad = invalid_first.plans[0].clone();
    bad.kind = CommandKind::Kani;
    let good = invalid_first.plans[0].clone();
    invalid_first.plans = vec![bad, good];
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &invalid_first, &runner);
    assert_present_report_execution(&report, "duplicate-before-valid report");
    assert_smt(
        report.obligations[0]
            .result
            .as_ref()
            .expect("valid sibling SMT control"),
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "duplicate-before-valid SMT control",
    );
    assert_trusted_success(
        report.obligations[0]
            .result
            .as_ref()
            .expect("valid sibling SMT control"),
        "duplicate-before-valid SMT control",
    );
    assert_eq!(runner.calls().len(), 1, "valid sibling executes");
    assert_eq!(runner.calls()[0].0, CommandKind::Smt);
    assert_eq!(report.failure_count(), 1);
    assert!(
        details(&report)
            .iter()
            .any(|(_, id, _, reason)| { *id == Some(0) && reason == "kind" })
    );
    assert!(
        details(&report).iter().any(|(backend, id, _, reason)| {
            backend == "smt" && *id == Some(0) && reason == "duplicate plan"
        }) || details(&report)
            .iter()
            .filter(|(_, id, _, _)| *id == Some(0))
            .count()
            >= 1
    );

    // Missing, reordered and duplicated bound-module records.
    let mut reordered = artifacts.clone();
    reordered.records.reverse();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &reordered, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "reordered records control",
    );
    assert!(
        report.is_success(),
        "reordered records still select bound module"
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 1);

    let mut missing_record = artifacts.clone();
    missing_record
        .records
        .retain(|record| !(record.kind == ArtifactKind::Lean && record.name == "M"));
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &missing_record, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "missing module record siblings",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    let mut duplicate_record = artifacts.clone();
    let module_record = duplicate_record
        .records
        .iter()
        .find(|record| record.kind == ArtifactKind::Lean && record.name == "M")
        .expect("module record")
        .clone();
    duplicate_record.records.push(module_record);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &duplicate_record, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "duplicate module record siblings",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );

    // Lean Some(_) is a malformed position: it fails the claimed row with zero
    // invocations and never authorizes execution.
    let mut malformed_lean = artifacts.clone();
    malformed_lean
        .plans
        .retain(|plan| plan.kind == CommandKind::Lean);
    malformed_lean.plans[0].obligation_id = Some(0);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &malformed_lean, &runner);
    assert!(runner.calls().is_empty());
    assert_eq!(report.failure_count(), 1);
    assert_eq!(report.obligations[0].smt_check(), SlotCheck::Absent);
    assert!(details(&report).iter().any(|(backend, id, name, reason)| {
        backend == "lean" && *id == Some(0) && name == "alpha" && reason == "position"
    }));
    assert!(!report.is_success());

    // Nonzero-position valid control: both rows execute and certify.
    let control = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &artifacts, &control);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "routing full control",
    );
    assert_eq!(control.count_kind(CommandKind::Smt), 2);
    assert_eq!(control.count_kind(CommandKind::Kani), 2);
    assert_eq!(control.count_kind(CommandKind::Lean), 1);
    assert!(report.is_success());
}

// 7. Exact R5 #27.
#[cfg(unix)]
#[test]
fn unrelated_failure_does_not_suppress_module_failure() {
    // Adapted genuine #27 probe: a genuine SMT execution is mutated after the
    // fact (execution changed), while an independent module vector failure
    // must still be listed with its own backend.
    let root = temp_dir("dedup-27");
    let two = bundle_with(&["a", "b"]);
    let artifacts = fixture_batch(&two, root.path(), "M");
    let mut single_artifacts = artifacts.clone();
    single_artifacts.plans.retain(|plan| {
        plan.kind == CommandKind::Lean
            || matches!(plan.kind, CommandKind::Smt | CommandKind::Kani)
                && plan.obligation_id == Some(0)
    });
    let one = bundle_with(&["a"]);
    let mut report = execute_report(&one, &single_artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "unrelated single-row control",
    );
    report.obligations[0]
        .result
        .as_mut()
        .expect("genuine SMT result")
        .stdout = "tampered".into();
    assert_eq!(
        details(&report),
        vec![
            (
                "smt".to_string(),
                Some(0),
                "a".to_string(),
                "execution changed".to_string()
            ),
            (
                "lean".to_string(),
                None,
                "M".to_string(),
                "statement".to_string()
            ),
        ],
        "exact adapted #27 details"
    );

    // Shared Lean execution failure: row Lean failure represents the same
    // originating module failure, so the module detail is not repeated.
    let one_root = temp_dir("dedup-shared-one");
    let one_artifacts = fixture_batch(&one, one_root.path(), "M");
    let mut shared = execute_report(&one, &one_artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &shared,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "shared Lean failure control",
    );
    shared
        .lean_module
        .as_mut()
        .expect("module")
        .result
        .as_mut()
        .expect("module result")
        .stdout = "tampered".into();
    let lean_details: Vec<_> = details(&shared)
        .into_iter()
        .filter(|(backend, _, _, _)| backend == "lean")
        .collect();
    assert_eq!(
        lean_details,
        vec![(
            "lean".to_string(),
            Some(0),
            "a".to_string(),
            "execution changed".to_string()
        )],
        "shared Lean module failure must not be duplicated"
    );

    // Equal-text independent failures are both retained.
    // Preflight already made the Lean module fail with statement; the SMT
    // genuine result is also statement after the row's obligation changes.
    let mut equal_artifacts = artifacts.clone();
    equal_artifacts.plans.retain(|plan| {
        plan.kind == CommandKind::Lean
            || (plan.kind == CommandKind::Smt && plan.obligation_id == Some(0))
    });
    let mut equal_text = execute_report(&one, &equal_artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &equal_text,
        &ReportOracle::fixture_success()
            .require_kani_rows(false)
            .require_lean_module(false)
            .trusted(true),
        "equal-text SMT control",
    );
    equal_text.obligations[0].obligation.conclusion = Term::bool(false);
    let text = details_without_name(&equal_text);
    assert!(
        text.iter().any(|(backend, id, reason)| {
            backend == "smt" && *id == Some(0) && reason == "statement"
        }),
        "SMT statement detail missing: {text:?}"
    );
    assert!(
        text.iter().any(|(backend, id, reason)| {
            backend == "lean" && id.is_none() && reason == "statement"
        }),
        "module statement detail missing: {text:?}"
    );

    // Global-vector-only failure with a valid row prefix is always included.
    let prefix_bundle = bundle_with(&["alpha", "beta"]);
    let prefix_root = temp_dir("prefix");
    let prefix_artifacts = fixture_batch(&prefix_bundle, prefix_root.path(), "M");
    let mut prefix_report = execute_report(
        &prefix_bundle,
        &prefix_artifacts,
        &LocalProcessRunner::new(),
    );
    assert_report_execution(
        &prefix_report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "prefix control",
    );
    assert_eq!(
        prefix_report.module_check(),
        SlotCheck::Certified(
            prefix_report
                .lean_module
                .as_ref()
                .unwrap()
                .certificate
                .clone()
                .unwrap()
        )
    );
    prefix_report.obligations.truncate(1);
    assert!(
        matches!(
            prefix_report.lean_check_for(&prefix_report.obligations[0]),
            SlotCheck::Certified(_)
        ),
        "row 0 digest matches the valid prefix"
    );
    assert_eq!(
        prefix_report.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );
    let prefix_module: Vec<_> = details(&prefix_report)
        .into_iter()
        .filter(|(backend, id, _, reason)| {
            backend == "lean" && id.is_none() && reason == "statement"
        })
        .collect();
    assert_eq!(
        prefix_module.len(),
        1,
        "valid-prefix global failure retained"
    );
}

// 8. Exact R5 #28.
#[cfg(unix)]
#[test]
fn row_outcomes_are_disjoint_and_consistent() {
    let root = temp_dir("outcomes");
    let one = bundle_with(&["alpha"]);
    let artifacts = fixture_batch(&one, root.path(), "M");

    // Sole failed row -> (1, 0, 1, 0, false).
    let mut failed_only = artifacts.clone();
    failed_only
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    failed_only.plans[0].kind = CommandKind::Kani;
    let report = execute_report(&one, &failed_only, &LocalProcessRunner::new());
    let refused = report.obligations[0]
        .result
        .as_ref()
        .expect("refused row result");
    assert_eq!(refused.status, ExecutionStatus::Failure);
    assert_eq!(refused.exit_code, None);
    assert_eq!(refused.stdout, "");
    assert_eq!(refused.plan.kind, CommandKind::Kani);
    assert_eq!(refused.stderr, "wrong subject: kind");
    assert_eq!(row_tuple(&report), (1, 0, 1, 0, false));
    assert_eq!(
        report.executed_count(),
        report.success_count() + report.failure_count()
    );
    assert_eq!(
        report.unrun_count(),
        report.obligation_count() - report.executed_count()
    );

    // Certified row with independent module failure -> (1, 1, 0, 0, false).
    let two = bundle_with(&["alpha", "beta"]);
    let two_root = temp_dir("outcomes-two");
    let two_artifacts = fixture_batch(&two, two_root.path(), "M");
    let mut module_failure = two_artifacts.clone();
    module_failure.plans.retain(|plan| {
        plan.kind == CommandKind::Lean
            || (plan.obligation_id == Some(0) && plan.kind != CommandKind::Lean)
    });
    let report = execute_report(&one, &module_failure, &LocalProcessRunner::new());
    assert_present_report_execution(&report, "module-failure row outcome control");
    assert_eq!(row_tuple(&report), (1, 1, 0, 0, false));
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("statement".into())
    );

    // Genuinely dry singleton -> (0, 0, 0, 1, false).
    let dry = dry_run_bundle_artifacts(
        &one,
        &ArtifactLayout::new(root.path().join("dry")),
        "M",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let report = karpal_verify::dry_run_report(&one, &dry);
    assert_eq!(row_tuple(&report), (0, 0, 0, 1, false));
    let json = parsed_json(&report.to_json());
    assert_eq!(json["obligations"][0]["outcome"], "dryrun");
    assert_eq!(json["obligations"][0]["smt"]["outcome"], "dryrun");
    assert_eq!(json["obligations"][0]["smt"]["status"], "dryrun");

    // Optional backend-only success: Kani slot alone certifies the row while
    // the SMT-specific promotion contract `succeeded()` stays false.
    let mut kani_only = artifacts.clone();
    kani_only
        .plans
        .retain(|plan| plan.kind == CommandKind::Kani);
    kani_only
        .records
        .retain(|record| record.kind != ArtifactKind::Lean);
    let report = execute_report(&one, &kani_only, &LocalProcessRunner::new());
    assert_present_report_execution(&report, "Kani-only row outcome control");
    assert!(!report.obligations[0].succeeded());
    assert_eq!(row_tuple(&report), (1, 1, 0, 0, true));
    assert!(matches!(
        report.obligations[0].kani_check(),
        SlotCheck::Certified(_)
    ));
    assert!(
        !report.obligations[0].unrun(),
        "Kani-only certified row is not unrun"
    );

    let dry_report_for_unrun = karpal_verify::dry_run_report(&one, &dry);
    let mut dry_wrong_backend = dry_report_for_unrun.obligations[0].clone();
    let mut cert = lean_certificate_for(&one, 0, "M.alpha");
    cert.backend = "smtlib2";
    dry_wrong_backend.lean_certificate = Some(cert);
    assert!(
        !dry_wrong_backend.unrun(),
        "dry SMT plus wrong-backend metadata is not unrun"
    );

    // Genuine dry plus certified success -> certified, counts disjoint.
    struct DrySmtRealKani;
    impl VerifierRunner for DrySmtRealKani {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            if plan.kind == CommandKind::Smt {
                karpal_verify::DryRunner.run(plan)
            } else {
                LocalProcessRunner::new().run(plan)
            }
        }
    }
    let mut mixed = artifacts.clone();
    mixed
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt || plan.kind == CommandKind::Kani);
    mixed
        .records
        .retain(|record| record.kind != ArtifactKind::Lean);
    let report = execute_report(&one, &mixed, &DrySmtRealKani);
    assert_kani(
        report.obligations[0]
            .kani_result
            .as_ref()
            .expect("mixed report Kani fixture result"),
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "mixed dry-SMT real-Kani control",
    );
    assert_eq!(row_tuple(&report), (1, 1, 0, 0, true));
    assert_eq!(report.obligations[0].smt_check(), SlotCheck::DryRun);
    assert!(matches!(
        report.obligations[0].kani_check(),
        SlotCheck::Certified(_)
    ));

    // Genuine dry plus failed backend -> failed dominates dry.
    let mut dry_failed = artifacts.clone();
    dry_failed
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt || plan.kind == CommandKind::Kani);
    dry_failed
        .records
        .retain(|record| record.kind != ArtifactKind::Lean);
    let kani_index = dry_failed
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Kani)
        .expect("kani plan");
    dry_failed.plans[kani_index].kind = CommandKind::Smt;
    let report = execute_report(&one, &dry_failed, &DrySmtRealKani);
    assert_eq!(row_tuple(&report), (1, 0, 1, 0, false));
    assert_eq!(report.obligations[0].smt_check(), SlotCheck::DryRun);
    assert!(matches!(
        report.obligations[0].kani_check(),
        SlotCheck::WrongSlot(_)
    ));

    // Empty report is never success and all counts are zero.
    let empty = VerificationReport {
        bundle_name: "empty".into(),
        root: "root".into(),
        obligations: Vec::new(),
        lean_module: None,
        additional_failures: Vec::new(),
    };
    assert_eq!(row_tuple(&empty), (0, 0, 0, 0, false));
    let json = parsed_json(&empty.to_json());
    assert_eq!(json["is_success"], false);
    assert_eq!(json["executed_count"], 0);
    assert_eq!(json["success_count"], 0);
    assert_eq!(json["failure_count"], 0);
    assert_eq!(json["unrun_count"], 0);

    // Per-row digest collection: row-0 valid siblings still execute while the
    // invalid-digest row-1 fails, with exact tuple.
    let valid_two = bundle_with(&["alpha", "beta"]);
    let digest_root = temp_dir("invalid-digest-sibling");
    let digest_artifacts = fixture_batch(&valid_two, digest_root.path(), "M");
    let mut invalid_beta = defined_associativity("beta", origin());
    invalid_beta.conclusion = Term::var("undeclared");
    let invalid_bundle = ObligationBundle::new("demo", origin())
        .with(defined_associativity("alpha", origin()))
        .with(invalid_beta);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&invalid_bundle, &digest_artifacts, &runner);
    assert_smt(
        report.obligations[0]
            .result
            .as_ref()
            .expect("invalid-digest row 0 SMT result"),
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "invalid-digest row 0 SMT control",
    );
    assert_kani(
        report.obligations[0]
            .kani_result
            .as_ref()
            .expect("invalid-digest row 0 Kani result"),
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "invalid-digest row 0 Kani control",
    );
    if let Some(lean_result) = report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
    {
        assert_lean_stdout(lean_result, "", "invalid-digest Lean control");
    }
    for refused in [
        report.obligations[1].result.as_ref(),
        report.obligations[1].kani_result.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        assert_eq!(refused.status, ExecutionStatus::Failure);
        assert_eq!(refused.exit_code, None);
        assert_eq!(refused.stdout, "");
    }
    assert_eq!(row_tuple(&report), (2, 1, 1, 0, false));
    let row0_smt_calls = runner
        .calls()
        .iter()
        .filter(|(kind, id, _)| *kind == CommandKind::Smt && *id == Some(0))
        .count();
    let row1_smt_calls = runner
        .calls()
        .iter()
        .filter(|(kind, id, _)| *kind == CommandKind::Smt && *id == Some(1))
        .count();
    assert_eq!(row0_smt_calls, 1, "valid row 0 sibling executes");
    assert_eq!(row1_smt_calls, 0, "invalid-digest row 1 never executes");
    assert!(
        matches!(
            &report.obligations[1].smt_check(),
            SlotCheck::WrongSlot(reason) if reason.starts_with("invalid:")
        ),
        "row 1 must carry explicit invalid digest failure: {:?}",
        report.obligations[1].smt_check()
    );

    // Contextual row membership: moved/replaced historical rows and cleared
    // reports cannot certify.
    let two_report = execute_report(&two, &two_artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &two_report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "two-row contextual membership control",
    );
    assert!(two_report.is_success());
    let historical_row0 = two_report.obligations[0].clone();
    let mut moved = two_report.clone();
    moved.obligations[0] = moved.obligations[1].clone();
    assert!(!matches!(
        moved.lean_check_for(&moved.obligations[0]),
        SlotCheck::Certified(_)
    ));
    let mut replaced = two_report.clone();
    let mut replacement = replaced.obligations[0].obligation.clone();
    replacement.conclusion = Term::bool(false);
    replaced.obligations[0].obligation = replacement;
    assert_eq!(
        replaced.lean_check_for(&replaced.obligations[0]),
        SlotCheck::WrongSlot("statement".into())
    );
    let mut cleared = two_report.clone();
    cleared.obligations.clear();
    assert_eq!(
        cleared.lean_check_for(&historical_row0),
        SlotCheck::WrongSlot("position".into())
    );
}

// 9. Exact R5 #29.
#[cfg(unix)]
#[test]
fn rendered_diagnostics_follow_current_transcript_and_mapping() {
    let root = temp_dir("diagnostics");
    let bundle = bundle_with(&["alpha", "beta"]);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let alpha_line = artifacts
        .lean_export
        .as_ref()
        .and_then(|export| export.theorem_for_obligation("alpha"))
        .map(|theorem| theorem.declaration_start_line)
        .expect("alpha span");
    let current = format!("M.lean:{alpha_line}:2: warning: alpha warning\n");
    fs::write(root.path().join("lean-output"), &current)
        .expect("lean fixture output should be written");
    overwrite_tool(
        &root.path().join("lean-tool.sh"),
        "cat \"$1\" >/dev/null || exit $?\ncat \"${0%/*}/lean-output\" || exit $?\nexit 0\n",
    );
    let report = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .with_lean(common::execution::LeanExpectation::exact(&current))
            .trusted(true),
        "rendered diagnostics control",
    );
    report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("module result");
    assert!(report.is_success());
    let json = parsed_json(&report.to_json());
    assert_eq!(json["obligations"][0]["lean_diagnostic_count"], 1);
    assert_eq!(
        json["obligations"][0]["lean_diagnostics"][0],
        "alpha warning"
    );
    assert_eq!(json["lean_module"]["diagnostic_count"], 1);
    assert_eq!(json["lean_module"]["diagnostics"][0], "alpha warning");
    assert_eq!(
        json["lean_module"]["theorem_failures"][0],
        json["obligations"][0]["lean_theorem_ref"]
    );
    assert_eq!(json["obligations"][1]["lean_diagnostic_count"], 0);

    // Cache-only edit (transcript unchanged) does not change rendered content.
    let mut cache_only = report.clone();
    cache_only
        .lean_module
        .as_mut()
        .and_then(|m| m.result.as_mut())
        .expect("module result")
        .lean_output = Some(parse_lean_output("M.lean:1:1: error: stale cache", ""));
    let json_cache = parsed_json(&cache_only.to_json());
    assert_eq!(json_cache["lean_module"]["diagnostics"][0], "alpha warning");
    assert_eq!(
        json_cache["obligations"][0]["lean_diagnostics"][0],
        "alpha warning"
    );
    assert!(cache_only.to_markdown().contains("alpha warning"));
    assert!(!cache_only.to_markdown().contains("stale cache"));
    assert!(
        !cache_only
            .lean_module
            .as_ref()
            .and_then(|module| module.result.as_ref())
            .expect("module result")
            .observation_matches(),
        "cache mutation is a real receipt mutation"
    );
    assert_eq!(
        cache_only.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(
        cache_only.lean_check_for(&cache_only.obligations[0]),
        SlotCheck::WrongSlot("execution changed".into())
    );

    // Transcript add / change / remove are reflected in rendered diagnostics.
    let mut added = report.clone();
    added
        .lean_module
        .as_mut()
        .and_then(|m| m.result.as_mut())
        .expect("module result")
        .stdout = format!("{current}M.lean:{alpha_line}:3: warning: added warning\n");
    let json_added = parsed_json(&added.to_json());
    assert_eq!(json_added["lean_module"]["diagnostic_count"], 2);
    assert_eq!(json_added["obligations"][0]["lean_diagnostic_count"], 2);
    assert_eq!(
        json_added["obligations"][0]["lean_diagnostics"][1],
        "added warning"
    );

    let mut changed = report.clone();
    changed
        .lean_module
        .as_mut()
        .and_then(|m| m.result.as_mut())
        .expect("module result")
        .stdout = format!("M.lean:{alpha_line}:2: warning: changed warning\n");
    let json_changed = parsed_json(&changed.to_json());
    assert_eq!(json_changed["lean_module"]["diagnostic_count"], 1);
    assert_eq!(
        json_changed["lean_module"]["diagnostics"][0],
        "changed warning"
    );
    assert_eq!(
        json_changed["obligations"][0]["lean_diagnostics"][0],
        "changed warning"
    );

    let mut removed = report.clone();
    removed
        .lean_module
        .as_mut()
        .and_then(|m| m.result.as_mut())
        .expect("module result")
        .stdout = String::new();
    let json_removed = parsed_json(&removed.to_json());
    assert_eq!(json_removed["lean_module"]["diagnostic_count"], 0);
    assert_eq!(json_removed["obligations"][0]["lean_diagnostic_count"], 0);
    assert!(
        json_removed["lean_module"]["theorem_failures"]
            .as_array()
            .expect("array")
            .is_empty()
    );

    // Receipt-bound transcript mutation yields `execution changed`, never a
    // bare certificate/module name/position error.
    let mut receipt_bound = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &receipt_bound,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .with_lean(common::execution::LeanExpectation::exact(&current))
            .trusted(true),
        "receipt-bound control",
    );
    receipt_bound
        .lean_module
        .as_mut()
        .and_then(|m| m.result.as_mut())
        .expect("module result")
        .stdout = format!("M.lean:{alpha_line}:2: warning: mutated\n");
    assert_eq!(
        receipt_bound.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(
        receipt_bound.lean_check_for(&receipt_bound.obligations[0]),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let json_receipt = parsed_json(&receipt_bound.to_json());
    assert_eq!(
        json_receipt["obligations"][0]["lean"]["reason"],
        "execution changed"
    );
    assert_eq!(
        json_receipt["obligations"][0]["lean_diagnostics"][0],
        "mutated"
    );

    // Substituting public ArtifactBatch.lean_export theorems is validated
    // against the bound export and never changes attribution.
    let mut substituted = artifacts.clone();
    substituted.lean_export.as_mut().expect("export").theorems[0].theorem_name = "forged".into();
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let report = execute_report(&bundle, &substituted, &runner);
    assert_report_execution(
        &report,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .trusted(true),
        "substituted mapping siblings",
    );
    assert_eq!(runner.count_kind(CommandKind::Lean), 0);
    assert_eq!(
        report.module_check(),
        SlotCheck::WrongSlot("artifact".into())
    );
    let json_sub = parsed_json(&report.to_json());
    assert!(
        !json_sub["obligations"][0]["lean_theorem_ref"]
            .as_str()
            .unwrap_or("")
            .contains("forged"),
        "substituted mapping must not mint a witness: {json_sub}"
    );
}

// 10. Exact R5 #39.
#[test]
fn markdown_cells_round_trip_deterministically() {
    fn decode_cell(text: &str) -> String {
        let mut out = String::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '&' {
                let mut end = i + 1;
                while end < chars.len() && chars[end] != ';' && end - i < 10 {
                    end += 1;
                }
                if end < chars.len() && chars[end] == ';' {
                    let entity: String = chars[i + 1..end].iter().collect();
                    let decoded = match entity.as_str() {
                        "amp" => Some('&'),
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        _ if entity.starts_with('#') => {
                            entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                        i = end + 1;
                        continue;
                    }
                }
            }
            if chars[i] == '<'
                && i + 3 < chars.len()
                && chars[i..i + 4].iter().collect::<String>() == "<br>"
            {
                out.push('\n');
                i += 4;
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    let obligation = defined_associativity("alpha", origin());
    let adversarial = " a|b *law* [law](x) law \\| ``` \r\n<br> & <tag> # - + ! ~ _ > ";
    let expected_normalized = adversarial.replace("\r\n", "\n").replace('\r', "\n");
    let report = VerificationReport {
        bundle_name: "esc".into(),
        root: "root".into(),
        obligations: vec![ObligationReport {
            obligation_id: 0,
            obligation: obligation.clone(),
            obligation_name: adversarial.into(),
            summary: adversarial.into(),
            artifact_path: Some(adversarial.into()),
            lean_theorem_ref: Some(adversarial.into()),
            lean_diagnostics: vec![adversarial.into()],
            result: Some(ExecutionResult::from_fields(ExecutionResultFields {
                plan: InvocationPlan {
                    kind: CommandKind::Smt,
                    executable: "tool".into(),
                    args: Vec::new(),
                    working_directory: None,
                    input_files: vec![adversarial.into()],
                    obligation_id: Some(0),
                    binding: None,
                },
                status: ExecutionStatus::Failure,
                stdout: String::new(),
                stderr: String::new(),
                exit_code: Some(1),
                backend_version: None,
                smt_output: None,
                lean_output: None,
                artifact_digest_at_execution: None,
                output_truncated: false,
            })),
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        }],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let markdown = report.to_markdown();
    let header = markdown
        .lines()
        .find(|line| line.starts_with("| Obligation |"))
        .expect("header");
    let header_cells: Vec<&str> = header
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert_eq!(header_cells.len(), 10);
    assert_eq!(header_cells[4], "Lean diagnostics");
    assert_eq!(header_cells[7], "Lean backend");
    let row_line = markdown
        .lines()
        .find(|line| {
            line.starts_with('|') && !line.contains("Obligation |") && !line.starts_with("|---")
        })
        .expect("row");
    let cells: Vec<&str> = row_line
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert_eq!(
        cells.len(),
        10,
        "row must keep exact ten columns: {row_line}"
    );
    assert!(
        !row_line.contains('`'),
        "no backtick delimiter strategy: {row_line}"
    );
    for cell in &cells {
        for banned in ["*law*", "[law](x)", "\\|", "```"] {
            assert!(!cell.contains(banned), "raw active content leaked: {cell}");
        }
    }
    assert_eq!(
        cells[0],
        "&#32;a&#124;b &#42;law&#42; &#91;law&#93;(x) law &#92;&#124; &#96;&#96;&#96; <br>&lt;br&gt; &amp; &lt;tag&gt; &#35; &#45; &#43; &#33; &#126; &#95; &gt;&#32;"
    );
    assert_eq!(decode_cell(cells[0]), expected_normalized);
    assert_eq!(decode_cell(cells[2]), expected_normalized);
    assert_eq!(decode_cell(cells[3]), expected_normalized);
    assert_eq!(decode_cell(cells[4]), expected_normalized);
    assert!(decode_cell(cells[8]).contains(expected_normalized.as_str()));
    assert!(!cells[7].contains("certificate"));

    // Final-column sentinel is unchanged after adversarial cells.
    let sentinel = "FINALCOLUMNSENTINEL";
    let mut sentinel_report = report.clone();
    let kani_plan = sentinel_report.obligations[0]
        .result
        .as_ref()
        .expect("result")
        .plan
        .clone();
    let mut kani_plan = kani_plan;
    kani_plan.kind = CommandKind::Kani;
    kani_plan.input_files = vec![sentinel.into()];
    sentinel_report.obligations[0].kani_result =
        Some(ExecutionResult::from_fields(ExecutionResultFields {
            plan: kani_plan,
            status: ExecutionStatus::Failure,
            stdout: String::new(),
            stderr: String::new(),
            exit_code: Some(1),
            backend_version: None,
            smt_output: None,
            lean_output: None,
            artifact_digest_at_execution: None,
            output_truncated: false,
        }));
    let markdown = sentinel_report.to_markdown();
    let row_line = markdown
        .lines()
        .find(|line| {
            line.starts_with('|') && !line.contains("Obligation |") && !line.starts_with("|---")
        })
        .expect("row");
    let cells: Vec<&str> = row_line
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert_eq!(cells.len(), 10);
    assert!(cells[9].starts_with("unobserved") || cells[9].contains("unobserved"));
    assert!(
        cells[9].contains(sentinel),
        "final column sentinel truncated: {}",
        cells[9]
    );

    // Equal-summary controls differing only in failed reason differ in the
    // exact Lean backend cell.
    let base_report = VerificationReport {
        bundle_name: "same".into(),
        root: "root".into(),
        obligations: vec![ObligationReport {
            obligation_id: 0,
            obligation: obligation.clone(),
            obligation_name: "same".into(),
            summary: "same summary".into(),
            artifact_path: None,
            lean_theorem_ref: None,
            lean_diagnostics: Vec::new(),
            result: None,
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        }],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let mut wrong_digest = base_report.clone();
    wrong_digest.obligations[0].lean_certificate = Some(lean_certificate_for(
        &truth_bundle("other", true),
        0,
        "M.other",
    ));
    let mut wrong_backend = base_report.clone();
    let mut bad_cert =
        Certificate::from_obligation::<karpal_verify::LeanCertificate>(&obligation, "M.alpha")
            .expect("certificate");
    bad_cert.backend = "smtlib2";
    wrong_backend.obligations[0].lean_certificate = Some(bad_cert);
    let cell = |r: &VerificationReport, index: usize| {
        let md = r.to_markdown();
        let line = md
            .lines()
            .find(|line| {
                line.starts_with('|') && !line.contains("Obligation |") && !line.starts_with("|---")
            })
            .expect("row");
        let cells: Vec<String> = line
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .map(String::from)
            .collect();
        cells[index].clone()
    };
    let a = cell(&wrong_digest, 7);
    let b = cell(&wrong_backend, 7);
    assert_ne!(
        a, b,
        "equal-summary controls must differ in Lean backend cell"
    );
    assert!(a.contains("reason=statement"), "unexpected cell: {a}");
    assert!(
        b.contains("reason=bare certificate"),
        "unexpected cell: {b}"
    );
}

// 11. U24 reasons preserved.
#[cfg(unix)]
#[test]
fn receipt_and_authority_reasons_are_preserved() {
    let root = temp_dir("reasons");
    let bundle = truth_bundle("law", true);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let obligation = bundle.obligations()[0].clone();
    let smt_plan = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Smt)
        .expect("smt plan")
        .clone();

    // Unobserved.
    let unobserved = ExecutionResult::from_fields(ExecutionResultFields {
        plan: smt_plan.clone(),
        status: ExecutionStatus::Unsat,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(karpal_verify::parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    });
    assert_eq!(
        check_slot(Some(&unobserved), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("unobserved".into())
    );
    let report = VerificationReport {
        bundle_name: "receipt".into(),
        root: "target".into(),
        obligations: vec![ObligationReport {
            obligation_id: 0,
            obligation: obligation.clone(),
            obligation_name: "law".into(),
            summary: obligation.summary(),
            artifact_path: None,
            lean_theorem_ref: None,
            lean_diagnostics: Vec::new(),
            result: Some(unobserved),
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        }],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    assert_eq!(details(&report)[0].3, "unobserved");

    // NotChecking.
    let observed_only = observed_fixture(
        &smt_plan,
        ExecutionStatus::Unsat,
        "unsat",
        None,
        ExecutionAuthority::ObservedOnly,
    );
    assert_eq!(
        check_slot(Some(&observed_only), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("not checking".into())
    );
    let mut not_checking_report = report.clone();
    not_checking_report.obligations[0].result = Some(observed_only);
    assert_eq!(details(&not_checking_report)[0].3, "not checking");

    // ExecutionChanged from a genuine local checking invocation.
    let mut changed = LocalProcessRunner::new().run(&smt_plan);
    assert_smt(
        &changed,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "genuine local SMT control",
    );
    assert_trusted_success(&changed, "genuine local SMT control");
    assert_eq!(changed.authority(), ExecutionAuthority::CheckingInvocation);
    changed.stdout = "tampered".into();
    assert_eq!(
        check_slot(Some(&changed), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let mut changed_report = report.clone();
    changed_report.obligations[0].result = Some(changed);
    assert_eq!(details(&changed_report)[0].3, "execution changed");

    // Unbound.
    let mut unbound_fields = ExecutionResultFields {
        plan: smt_plan.clone(),
        status: ExecutionStatus::Unsat,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(karpal_verify::parse_smt_output("unsat", "")),
        lean_output: None,
        artifact_digest_at_execution: None,
        output_truncated: false,
    };
    unbound_fields.plan.binding = None;
    // SAFETY: this fixture seals exactly the fields it constructed.
    let unbound = unsafe {
        ExecutionResult::from_observed_fields(unbound_fields, ExecutionAuthority::ObservedOnly)
    };
    assert_eq!(
        check_slot(Some(&unbound), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::Unbound
    );
    let mut unbound_report = report.clone();
    unbound_report.obligations[0].result = Some(unbound);
    assert_eq!(details(&unbound_report)[0].3, "unbound");

    // Rejected carries its reason on the certificate error, and the report
    // detail carries that exact reason rather than a rewritten prefix.
    let true_artifacts = artifacts.clone();
    let false_bundle = truth_bundle("law", false);
    let mut only_smt = true_artifacts.clone();
    only_smt.plans.retain(|plan| plan.kind == CommandKind::Smt);
    let runner = CountingRunner::new(LocalProcessRunner::new());
    let rejected_report = execute_report(&false_bundle, &only_smt, &runner);
    assert!(runner.calls().is_empty());
    let rejected = rejected_report.obligations[0]
        .result
        .as_ref()
        .expect("synthetic rejected row");
    assert_eq!(
        rejected.certificate_for(0, &false_bundle.obligations()[0]),
        Err(TrustError::Rejected {
            reason: "statement".into()
        })
    );
    assert_eq!(
        check_slot(
            Some(rejected),
            CommandKind::Smt,
            Some(0),
            &false_bundle.obligations()[0]
        ),
        SlotCheck::WrongSlot("statement".into())
    );
    assert_eq!(details(&rejected_report)[0].3, "statement");

    // Foreign plan reason survives the runner boundary exactly.
    struct ForeignRunner;
    impl VerifierRunner for ForeignRunner {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            let mut wrong = plan.clone();
            wrong.args.push("--foreign".into());
            ExecutionResult::from_fields(ExecutionResultFields {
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
            })
        }
    }
    let foreign_report = execute_report(&false_bundle, &only_smt, &ForeignRunner);
    let foreign = foreign_report.obligations[0]
        .result
        .as_ref()
        .expect("foreign result");
    assert_eq!(
        foreign.certificate_for(0, &false_bundle.obligations()[0]),
        Err(TrustError::Rejected {
            reason: "statement".into()
        })
    );
    // Note: preflight rejects the wrong-statement artifact before ForeignRunner
    // is invoked, so exercise a foreign runner on the matching bundle instead.
    let foreign_runner = ForeignRunner;
    let foreign_plan_report = execute_report(&bundle, &only_smt, &foreign_runner);
    let foreign_plan = foreign_plan_report.obligations[0]
        .result
        .as_ref()
        .expect("foreign plan result");
    assert_eq!(
        foreign_plan.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert_eq!(details(&foreign_plan_report)[0].3, "foreign plan");
}

#[cfg(unix)]
#[test]
fn additional_refusals_reach_markdown_cells_and_backend_json_is_escaped() {
    let root = temp_dir("markdown-additional");
    let bundle = bundle_with(&["alpha"]);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let mut duplicated = artifacts.clone();
    duplicated
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let extra = duplicated.plans[0].clone();
    duplicated.plans.push(extra);
    let report = execute_report(&bundle, &duplicated, &LocalProcessRunner::new());
    assert_present_report_execution(&report, "additional-refusals control");
    assert_eq!(report.failure_count(), 1);
    assert!(
        report
            .additional_failures
            .iter()
            .any(|failure| { failure.backend == "smt" && failure.reason == "duplicate plan" })
    );
    let markdown = report.to_markdown();
    let row_line = markdown
        .lines()
        .find(|line| {
            line.starts_with('|') && !line.contains("Obligation |") && !line.starts_with("|---")
        })
        .expect("row");
    let cells: Vec<&str> = row_line
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert_eq!(cells.len(), 10);
    let smt_cell = cells[8];
    assert!(
        smt_cell.contains("unsat"),
        "valid raw status must be retained: {smt_cell}"
    );
    assert!(
        smt_cell.contains("outcome=failed") && smt_cell.contains("reason=duplicate plan"),
        "additional refusal must appear in the SMT backend cell: {smt_cell}"
    );

    // JSON uses the same effective backend decision: raw status preserved,
    // failed outcome, trusted=false, certificate absent, ordered detail.
    let mut ordered = report.clone();
    ordered.additional_failures.push(BackendFailure {
        backend: "smt",
        obligation_id: Some(0),
        name: "alpha".into(),
        reason: "second detail".into(),
    });
    let json = parsed_json(&ordered.to_json());
    let smt_json = &json["obligations"][0]["smt"];
    assert_eq!(smt_json["status"], "unsat");
    assert_eq!(smt_json["outcome"], "failed");
    assert_eq!(smt_json["trusted"], false);
    assert_eq!(smt_json["reason"], "duplicate plan; second detail");
    assert_eq!(
        json["obligations"][0]["certificate"],
        serde_json::Value::Null
    );
    assert_eq!(json["obligations"][0]["outcome"], "failed");
    let markdown = ordered.to_markdown();
    let row_line = markdown
        .lines()
        .find(|line| {
            line.starts_with('|') && !line.contains("Obligation |") && !line.starts_with("|---")
        })
        .expect("row");
    let cells: Vec<&str> = row_line
        .split('|')
        .map(str::trim)
        .filter(|cell| !cell.is_empty())
        .collect();
    assert!(cells[8].contains("unsat"));
    assert!(cells[8].contains("outcome=failed"));
    assert!(cells[8].contains("reason=duplicate plan; second detail"));

    let mut escaped = report.clone();
    escaped.additional_failures.push(BackendFailure {
        backend: "bad\"|\\backend",
        obligation_id: None,
        name: "name\"|".into(),
        reason: "reason\"|\\".into(),
    });
    let parsed = parsed_json(&escaped.to_json());
    let entries = parsed["failed_backend_details"]
        .as_array()
        .expect("details array");
    let detail = entries
        .iter()
        .find(|entry| entry["backend"] == "bad\"|\\backend")
        .expect("escaped backend should round-trip through JSON");
    assert_eq!(detail["name"], "name\"|");
    assert_eq!(detail["reason"], "reason\"|\\");
}

#[cfg(unix)]
#[test]
fn global_refusals_are_rendered_outside_table_with_markdown_escaping() {
    let root = temp_dir("markdown-global-refusals");
    let bundle = bundle_with(&["row0"]);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let lean_plan = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("lean plan")
        .clone();
    let mut refused_smt = artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Smt)
        .expect("smt plan")
        .clone();
    refused_smt.obligation_id = Some(99);
    let refused_smt_name = refused_smt.input_files.first().cloned().expect("smt input");
    let mut batch = artifacts;
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    batch.plans.push(lean_plan);
    batch.plans.push(refused_smt);
    let report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    assert_lean_stdout(
        report
            .lean_module
            .as_ref()
            .and_then(|module| module.result.as_ref())
            .expect("global-refusals Lean fixture result"),
        "",
        "global-refusals Lean control",
    );
    assert_eq!(report.executed_count(), 1);
    assert_eq!(report.success_count(), 1);
    assert_eq!(report.failure_count(), 0);
    assert_eq!(report.unrun_count(), 0);
    assert!(!report.is_success());
    assert_eq!(
        details(&report),
        vec![
            (
                "lean".to_string(),
                None,
                "M".to_string(),
                "duplicate plan".to_string()
            ),
            (
                "smt".to_string(),
                Some(99),
                refused_smt_name,
                "position".to_string()
            ),
        ]
    );
    let markdown = report.to_markdown();
    assert!(markdown.contains("- Successes: 1"));
    assert!(markdown.contains("- Failures: 0"));
    assert!(markdown.contains("- unrun=0"));
    assert!(markdown.contains("- is_success=false"));
    let table_rows: Vec<&str> = markdown
        .lines()
        .filter(|line| line.starts_with('|') && !line.starts_with("|---"))
        .collect();
    assert_eq!(table_rows.len(), 2, "header plus one row: {markdown}");
    for row in table_rows {
        let columns = row
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty())
            .count();
        assert_eq!(columns, 10, "table row must keep ten columns: {row}");
    }
    let section: Vec<&str> = markdown
        .lines()
        .skip_while(|line| *line != "Global refusals:")
        .collect();
    assert_eq!(section.len(), 3, "two global refusals: {markdown}");
    assert!(section[1].contains("backend=lean; obligation=none; name=M; reason=duplicate plan"));
    assert!(section[2].contains("backend=smt; obligation=99; name="));
    assert!(section[2].ends_with("; reason=position"));

    let mut escaped = report.clone();
    escaped.additional_failures.push(BackendFailure {
        backend: "other|`*",
        obligation_id: None,
        name: "name | *law* [x](y) `code` \\\n<br> <tag>".into(),
        reason: " reason | `x` *em* <br> \r\n tail ".into(),
    });

    let markdown = escaped.to_markdown();
    let section: Vec<&str> = markdown
        .lines()
        .skip_while(|line| *line != "Global refusals:")
        .skip(1)
        .collect();
    assert_eq!(section.len(), 3, "escaped refusal order: {markdown}");
    let expected = "- backend=other&#124;&#96;&#42;; obligation=none; name=name &#124; &#42;law&#42; &#91;x&#93;(y) &#96;code&#96; &#92;<br>&lt;br&gt; &lt;tag&gt;; reason=&#32;reason &#124; &#96;x&#96; &#42;em&#42; &lt;br&gt; <br> tail&#32;";
    assert_eq!(section[2], expected);
    assert!(!section[2].contains('`'));
    assert!(!section[2].contains('|'));
}

#[cfg(unix)]
#[test]
fn stored_module_refusal_reaches_markdown_global_refusals_without_duplication() {
    let root = temp_dir("markdown-stored-refusal");
    let bundle = bundle_with(&["row0"]);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let mut batch = artifacts;
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    let mut result = LocalProcessRunner::new().run(&batch.plans[0]);
    assert_lean_stdout(&result, "", "stored-refusal Lean control");
    assert_trusted_success(&result, "stored-refusal Lean control");
    assert!(result.observation_matches());
    batch.plans[0].kind = CommandKind::Smt;
    let mut report = execute_report(&bundle, &batch, &karpal_verify::DryRunner);
    let preflight_markdown = report.to_markdown();
    assert!(preflight_markdown.contains("reason=kind"));
    assert!(!preflight_markdown.contains("Global refusals:"));
    assert_eq!(preflight_markdown.matches("reason=kind").count(), 1);

    result.stdout = "mutated".into();
    report.lean_module.as_mut().expect("module").result = Some(result);
    assert_eq!(
        details(&report),
        vec![
            (
                "lean".to_string(),
                Some(0),
                "row0".to_string(),
                "execution changed".to_string()
            ),
            (
                "lean".to_string(),
                None,
                "M".to_string(),
                "kind".to_string()
            ),
        ]
    );
    let markdown = report.to_markdown();
    assert_eq!(markdown.matches("reason=kind").count(), 1);
    let section: Vec<&str> = markdown
        .lines()
        .skip_while(|line| *line != "Global refusals:")
        .collect();
    assert_eq!(section.len(), 2, "stored refusal section: {markdown}");
    assert_eq!(
        section[1],
        "- backend=lean; obligation=none; name=M; reason=kind"
    );
    let json = parsed_json(&report.to_json());
    assert_eq!(
        json["lean_module"]["reason"], "execution changed",
        "current result precedence must remain in the module line/JSON"
    );
    assert_eq!(report.to_json().matches("\"reason\":\"kind\"").count(), 1);

    // Equal reason text from a distinct stored origin is not deduplicated.
    let mut same_text = report.clone();
    same_text
        .lean_module
        .as_mut()
        .expect("module")
        .module_failure = Some("execution changed".into());
    let markdown = same_text.to_markdown();
    let section: Vec<&str> = markdown
        .lines()
        .skip_while(|line| *line != "Global refusals:")
        .collect();
    assert_eq!(section.len(), 2, "origin-based section: {markdown}");
    assert_eq!(
        section[1],
        "- backend=lean; obligation=none; name=M; reason=execution changed"
    );
}

#[cfg(unix)]
#[test]
fn module_stored_refusal_origin_is_not_deduplicated_by_reason_text() {
    let root = temp_dir("stored-refusal-origin");
    let bundle = bundle_with(&["alpha"]);
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let lean_index = artifacts
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Lean)
        .expect("lean plan");
    let module_path = PathBuf::from(&artifacts.plans[lean_index].input_files[0]);
    let other_path = module_path.with_file_name("Other.lean");
    fs::copy(&module_path, &other_path).expect("copy module bytes");

    // Preflight-refused Lean plan (kind) plus a genuine SMT result inserted
    // into the module slot: both independent `kind` origins must be listed.
    let mut kind_batch = artifacts.clone();
    kind_batch.plans[lean_index].kind = CommandKind::Smt;
    let kind_report = execute_report(&bundle, &kind_batch, &LocalProcessRunner::new());
    assert_present_report_execution(&kind_report, "stored-refusal kind siblings control");
    assert_eq!(
        kind_report.module_check(),
        SlotCheck::WrongSlot("kind".into())
    );
    let smt_result = kind_report.obligations[0]
        .result
        .clone()
        .expect("genuine SMT row result");
    assert_smt(
        &smt_result,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "genuine SMT control",
    );
    assert_trusted_success(&smt_result, "genuine SMT control");
    assert!(smt_result.is_observed());
    let kind_kani = kind_report.obligations[0]
        .kani_result
        .as_ref()
        .expect("genuine Kani control result");
    assert_kani(
        kind_kani,
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "genuine Kani control",
    );
    assert_trusted_success(kind_kani, "genuine Kani control");
    let mut kind_replaced = kind_report;
    kind_replaced.lean_module.as_mut().expect("module").result = Some(smt_result);
    let entries = details(&kind_replaced);
    assert!(
        entries.contains(&(
            "lean".to_string(),
            Some(0),
            "alpha".to_string(),
            "kind".to_string()
        )),
        "row current kind detail missing: {entries:?}"
    );
    assert!(
        entries.contains(&(
            "lean".to_string(),
            None,
            "M".to_string(),
            "kind".to_string()
        )),
        "stored refusal kind detail missing: {entries:?}"
    );

    // Equal `module name` origins: preflight module-name refusal plus a
    // genuine renamed-Lean result whose current identity check also fails
    // with `module name`.
    let mut name_batch = artifacts.clone();
    *name_batch.plans[lean_index]
        .args
        .last_mut()
        .expect("final operand") = "Other.lean".into();
    let name_report = execute_report(&bundle, &name_batch, &LocalProcessRunner::new());
    assert_present_report_execution(&name_report, "stored-refusal name siblings control");
    assert_eq!(
        name_report.module_check(),
        SlotCheck::WrongSlot("module name".into())
    );
    let name_smt = name_report.obligations[0]
        .result
        .as_ref()
        .expect("genuine renamed SMT control");
    assert_smt(
        name_smt,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "genuine renamed SMT control",
    );
    assert_trusted_success(name_smt, "genuine renamed SMT control");
    let name_kani = name_report.obligations[0]
        .kani_result
        .as_ref()
        .expect("genuine renamed Kani control");
    assert_kani(
        name_kani,
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "genuine renamed Kani control",
    );
    assert_trusted_success(name_kani, "genuine renamed Kani control");
    let mut renamed_plan = artifacts.plans[lean_index].clone();
    renamed_plan.input_files[0] = other_path.to_string_lossy().into_owned();
    *renamed_plan.args.last_mut().expect("final operand") = "Other.lean".into();
    let renamed_result = LocalProcessRunner::new().run(&renamed_plan);
    assert_lean_stdout(&renamed_result, "", "genuine renamed Lean control");
    assert_trusted_success(&renamed_result, "genuine renamed Lean control");
    assert!(
        renamed_result.is_observed(),
        "genuine renamed identical-byte Lean result"
    );
    let mut name_replaced = name_report;
    name_replaced.lean_module.as_mut().expect("module").result = Some(renamed_result);
    let entries = details(&name_replaced);
    assert!(
        entries.contains(&(
            "lean".to_string(),
            Some(0),
            "alpha".to_string(),
            "module name".to_string()
        )),
        "row current module-name detail missing: {entries:?}"
    );
    assert!(
        entries.contains(&(
            "lean".to_string(),
            None,
            "M".to_string(),
            "module name".to_string()
        )),
        "stored refusal module-name detail missing: {entries:?}"
    );

    // Genuinely shared execution failure still deduplicates against the row,
    // while the stored refusal remains separately attributed.
    let mut shared = execute_report(&bundle, &artifacts, &LocalProcessRunner::new());
    assert_report_execution(
        &shared,
        &ReportOracle::fixture_success()
            .require_kani_rows(true)
            .require_lean_module(true)
            .trusted(true),
        "stored-refusal shared control",
    );
    let shared_smt = shared.obligations[0]
        .result
        .as_ref()
        .expect("shared SMT control");
    assert_smt(
        shared_smt,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "shared SMT control",
    );
    assert_trusted_success(shared_smt, "shared SMT control");
    let shared_kani = shared.obligations[0]
        .kani_result
        .as_ref()
        .expect("shared Kani control");
    assert_kani(
        shared_kani,
        ExecutionStatus::Success,
        KANI_SUCCESS,
        "shared Kani control",
    );
    assert_trusted_success(shared_kani, "shared Kani control");
    let shared_lean = shared
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("shared Lean control");
    assert_lean_stdout(shared_lean, "", "shared Lean control");
    assert_trusted_success(shared_lean, "shared Lean control");
    shared.lean_module.as_mut().expect("module").module_failure = Some("kind".into());
    shared
        .lean_module
        .as_mut()
        .and_then(|module| module.result.as_mut())
        .expect("module result")
        .stdout = "tampered".into();
    let entries = details(&shared);
    assert!(
        entries.iter().any(|(backend, id, _, reason)| {
            backend == "lean" && *id == Some(0) && reason == "execution changed"
        }),
        "shared row execution failure missing: {entries:?}"
    );
    assert!(
        entries.iter().any(|(backend, id, _, reason)| {
            backend == "lean" && id.is_none() && reason == "kind"
        }),
        "independent stored refusal missing: {entries:?}"
    );
    assert!(
        !entries.iter().any(|(backend, id, _, reason)| {
            backend == "lean" && id.is_none() && reason == "execution changed"
        }),
        "shared module execution failure must deduplicate: {entries:?}"
    );
}

#[cfg(unix)]
fn assert_module_name_mismatch(
    error: TrustError,
    expected_module: &str,
    actual_input: &str,
    actual_operand: &str,
    context: &str,
) {
    match error {
        TrustError::Mismatch { expected, found } => {
            assert!(
                expected.contains("module name"),
                "{context}: expected classification must remain module name, got {expected:?}"
            );
            assert!(
                expected.contains(expected_module),
                "{context}: expected detail must name binding module {expected_module:?}, got {expected:?}"
            );
            let found = found.expect("{context}: found detail");
            assert!(
                found.contains("module name"),
                "{context}: found classification must remain module name, got {found:?}"
            );
            assert!(
                found.contains(actual_input),
                "{context}: found detail must name actual input {actual_input:?}, got {found:?}"
            );
            assert!(
                found.contains(actual_operand),
                "{context}: found detail must name actual operand {actual_operand:?}, got {found:?}"
            );
            assert_ne!(
                expected, found,
                "{context}: details must not be identical labels"
            );
        }
        other => panic!("{context}: expected module-name Mismatch, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn direct_certificate_requires_lean_module_identity() {
    let bundle = bundle_with(&["alpha"]);
    let obligation = &bundle.obligations()[0];
    let root = temp_dir("direct-lean-module");
    let artifacts = fixture_batch(&bundle, root.path(), "M");
    let lean_index = artifacts
        .plans
        .iter()
        .position(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan");
    let m_plan = artifacts.plans[lean_index].clone();

    // Original M.lean control certifies direct, slot and module APIs.
    let m_result = LocalProcessRunner::new().run(&m_plan);
    assert_lean_stdout(&m_result, "", "direct Lean module control");
    assert_trusted_success(&m_result, "direct Lean module control");
    let cert = m_result
        .certificate_for(0, obligation)
        .expect("matching Lean module identity")
        .expect("M.lean control certificate");
    assert_eq!(cert.backend, "lean4");
    assert!(cert.witness_ref.ends_with(":0"));
    assert!(matches!(
        check_slot(Some(&m_result), CommandKind::Lean, Some(0), obligation),
        SlotCheck::Certified(_)
    ));
    assert!(matches!(
        module_check(Some(&m_result), &bundle),
        SlotCheck::Certified(_)
    ));

    // Copy identical bytes to Other.lean and edit input/final operand before
    // running. The bound module identity is still M, so direct issuance and
    // both consumption APIs reject with module name.
    let module_path = PathBuf::from(&m_plan.input_files[0]);
    let other_path = module_path.with_file_name("Other.lean");
    fs::copy(&module_path, &other_path).expect("copy identical module bytes");
    let mut renamed = m_plan.clone();
    renamed.input_files[0] = other_path.to_string_lossy().into_owned();
    *renamed.args.last_mut().expect("final operand") = "Other.lean".into();
    let renamed_result = LocalProcessRunner::new().run(&renamed);
    assert_lean_stdout(&renamed_result, "", "renamed direct Lean control");
    assert_trusted_success(&renamed_result, "renamed direct Lean control");
    assert!(renamed_result.is_observed());
    assert_module_name_mismatch(
        renamed_result
            .certificate_for(0, obligation)
            .expect_err("Other.lean must not receive a direct certificate"),
        "M",
        other_path.to_str().expect("Other path UTF-8"),
        "Other.lean",
        "Other.lean direct issuance",
    );
    assert_eq!(
        check_slot(
            Some(&renamed_result),
            CommandKind::Lean,
            Some(0),
            obligation
        ),
        SlotCheck::WrongSlot("module name".into())
    );
    assert_eq!(
        module_check(Some(&renamed_result), &bundle),
        SlotCheck::WrongSlot("module name".into())
    );

    // Matching-ID Lean controls: both positions are None and the requested
    // index selects the ordered theorem digest.
    let two = bundle_with(&["alpha", "beta"]);
    let two_root = temp_dir("direct-lean-two");
    let two_artifacts = fixture_batch(&two, two_root.path(), "M");
    let two_plan = two_artifacts
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("two-row Lean plan")
        .clone();
    let two_result = LocalProcessRunner::new().run(&two_plan);
    assert_lean_stdout(&two_result, "", "two-row direct Lean control");
    assert_trusted_success(&two_result, "two-row direct Lean control");
    assert!(
        two_result
            .certificate_for(0, &two.obligations()[0])
            .expect("alpha row 0")
            .is_some()
    );
    assert!(
        two_result
            .certificate_for(1, &two.obligations()[1])
            .expect("beta row 1")
            .is_some()
    );
    assert!(matches!(
        two_result.certificate_for(1, &two.obligations()[0]),
        Err(TrustError::Mismatch { .. })
    ));

    // A Lean plan whose positions are not both None cannot issue a direct
    // certificate even when the theorem digest would otherwise match.
    let mut positional = two_plan.clone();
    positional.obligation_id = Some(0);
    let positional_result = LocalProcessRunner::new().run(&positional);
    assert_lean_stdout(&positional_result, "", "positional direct Lean control");
    assert_trusted_success(&positional_result, "positional direct Lean control");
    assert!(positional_result.is_observed());
    match positional_result
        .certificate_for(0, &two.obligations()[0])
        .expect_err("Lean Some position must be refused")
    {
        TrustError::Mismatch { expected, found } => {
            assert!(expected.to_ascii_lowercase().contains("position"));
            assert!(
                found
                    .as_deref()
                    .is_some_and(|value| value.to_ascii_lowercase().contains("position"))
            );
        }
        other => panic!("expected position Mismatch, got {other:?}"),
    }
    assert_eq!(
        check_slot(
            Some(&positional_result),
            CommandKind::Lean,
            Some(0),
            &two.obligations()[0]
        ),
        SlotCheck::WrongSlot("position".into())
    );

    // LakeEnv relative module and three ordered inputs are validated by direct
    // issuance via the same module path/operand seam.
    let lake_root = temp_dir("direct-lean-lake");
    let lake_tool = write_tool(
        lake_root.path(),
        "lake-lean-tool.sh",
        "cat \"$3\" lakefile.lean lean-toolchain >/dev/null || exit $?\nexit 0\n",
    );
    let lake_tool = lake_tool.to_str().expect("lake tool UTF-8").to_string();
    let lake_config = LeanConfig {
        executable: "lean".into(),
        args: Vec::new(),
        driver: LeanDriver::LakeEnv,
        lake_executable: lake_tool.clone(),
        lake_args: Vec::new(),
    };
    let lake_batch = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(lake_root.path().join("artifacts")),
        "M",
        &SmtConfig::new(&lake_tool),
        &lake_config,
    )
    .expect("lake artifacts");
    let lake_plan = lake_batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("LakeEnv Lean plan")
        .clone();
    assert_eq!(lake_plan.input_files.len(), 3);
    assert_eq!(lake_plan.args, ["env", "lean", "lean/M.lean"]);
    let lake_result = LocalProcessRunner::new().run(&lake_plan);
    assert_lean_stdout(&lake_result, "", "LakeEnv Lean control");
    assert_trusted_success(&lake_result, "LakeEnv Lean control");
    assert!(
        lake_result
            .certificate_for(0, obligation)
            .expect("matching LakeEnv identity")
            .is_some(),
        "genuine LakeEnv control certifies"
    );
}

#[test]
fn shared_execution_oracle_rejects_wrong_exit_stdout_stderr_and_status() {
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let good = test_support_smt_result(SMT_UNSAT, ExecutionStatus::Unsat);
    assert_smt(
        &good,
        ExecutionStatus::Unsat,
        SMT_UNSAT,
        "shared oracle positive control",
    );

    let mut wrong_exit = good.clone();
    wrong_exit.exit_code = Some(1);
    assert!(
        catch_unwind(AssertUnwindSafe(|| assert_smt(
            &wrong_exit,
            ExecutionStatus::Unsat,
            SMT_UNSAT,
            "wrong exit"
        )))
        .is_err(),
        "oracle must reject a non-zero exit"
    );

    // Same parsed status (`Unsat`) with different bytes: removing only the
    // exact-stdout equality check must still be detectable.
    let mut wrong_stdout = good.clone();
    wrong_stdout.stdout = "unsat \n".into();
    wrong_stdout.smt_output = Some(karpal_verify::parse_smt_output("unsat \n", ""));
    assert_eq!(
        wrong_stdout.status,
        ExecutionStatus::Unsat,
        "mutated transcript keeps the same parsed status"
    );
    assert!(
        catch_unwind(AssertUnwindSafe(|| assert_smt(
            &wrong_stdout,
            ExecutionStatus::Unsat,
            SMT_UNSAT,
            "wrong stdout"
        )))
        .is_err(),
        "oracle must reject non-exact stdout"
    );

    // Same good result and a passing expectation, changing only the expected
    // stderr to a non-empty string: removing only the exact-stderr equality
    // check must still be detectable even though stdout, parsed status and the
    // cached parse all match.
    assert!(
        catch_unwind(AssertUnwindSafe(|| assert_smt_with_stderr(
            &good,
            ExecutionStatus::Unsat,
            SMT_UNSAT,
            "unexpected diagnostic\n",
            "wrong stderr"
        )))
        .is_err(),
        "oracle must reject non-exact stderr"
    );

    let mut wrong_status = good.clone();
    wrong_status.status = ExecutionStatus::Sat;
    assert!(
        catch_unwind(AssertUnwindSafe(|| assert_smt(
            &wrong_status,
            ExecutionStatus::Unsat,
            SMT_UNSAT,
            "wrong status"
        )))
        .is_err(),
        "oracle must reject a wrong parsed status"
    );
}
