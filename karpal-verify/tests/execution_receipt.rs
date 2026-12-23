// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(all(feature = "std", unix))]

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

use karpal_verify::{
    ArtifactLayout, CommandKind, DryRunner, ExecutionAuthority, ExecutionResult,
    ExecutionResultFields, ExecutionStatus, InvocationPlan, LeanConfig, LocalProcessRunner,
    OUTPUT_CAP, Obligation, ObligationBundle, ObligationReport, Origin, Parameter, SlotCheck,
    SmtConfig, Sort, SymbolDeclaration, Term, TrustError, VerificationReport, VerificationTier,
    VerifierRunner, check_slot, dry_run_bundle_artifacts, execute_report, module_check,
    parse_lean_output, parse_smt_output, write_bundle_artifacts,
};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(label: &str) -> common::fixture::OwnedFixtureDir {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let base = std::env::temp_dir();
    let base = fs::canonicalize(&base).unwrap_or(base);
    let pid = std::process::id();
    common::fixture::claim_unique("execution_receipt", |attempt| {
        let leaf = format!("karpal-verify-u24-{label}-{pid}-{id}");
        base.join(common::fixture::candidate_name(&leaf, attempt))
    })
}

fn write_executable(path: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, format!("#!/bin/sh\n{body}")).expect("fixture should be written");
    let mut permissions = fs::metadata(path)
        .expect("fixture metadata should be readable")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("fixture should be executable");
}

fn fixture(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = root.join(name);
    let script =
        format!("case \"$1\" in --version|-version) printf 'fixture 1\\n'; exit 0;; esac\n{body}");
    write_executable(&path, &script);
    path
}

fn guarded_fixture(root: &Path, name: &str, main_body: Vec<common::sh::Statement>) -> PathBuf {
    use common::sh::{FixtureKind, Predicate, Statement, Value};
    let evidence = root.join("evidence");
    fs::create_dir_all(&evidence).expect("evidence dir should be created");
    let path = root.join(name);
    let statements = vec![Statement::If {
        predicate: Predicate::ArgEquals {
            index: 1,
            value: "--version".into(),
        },
        then_body: vec![Statement::Emit {
            value: Value::Lit("fixture 1\n".into()),
            newline: false,
            stderr: false,
        }],
        else_body: vec![Statement::If {
            predicate: Predicate::ArgEquals {
                index: 1,
                value: "-version".into(),
            },
            then_body: vec![Statement::Emit {
                value: Value::Lit("fixture 1\n".into()),
                newline: false,
                stderr: false,
            }],
            else_body: main_body,
        }],
    }];
    common::sh::write_fixture(&path, FixtureKind::Probe, name, &evidence, &statements);
    path
}

fn assert_probe_evidence(root: &Path, name: &str, result: &ExecutionResult) {
    let evidence = root.join("evidence");
    assert_eq!(
        result.backend_version.as_deref(),
        Some("fixture 1"),
        "{name} retained version"
    );
    assert_eq!(
        common::sh::attempt_records(&evidence).expect("attempt records"),
        vec![format!("attempt: {name} ordinal=1 label=probe --version")]
    );
    assert_eq!(
        fs::read(evidence.join("fixture-attempts.d/1/record")).expect("attempt bytes"),
        format!("attempt: {name} ordinal=1 label=probe --version\n").into_bytes(),
        "{name} exact attempt record bytes"
    );
    assert!(
        !evidence.join("fixture-failures.log").exists(),
        "{name} probe must leave no failure record"
    );
}

fn path_string(path: &Path) -> String {
    path.to_str()
        .expect("fixture path should be UTF-8")
        .to_string()
}

fn capped_smt_stdout() -> String {
    let mut stdout = String::from("unsat\n");
    stdout.push_str(&" ".repeat(OUTPUT_CAP - 6));
    stdout
}

fn defined_associativity(name: &str, origin: Origin, tier: VerificationTier) -> Obligation {
    let combine = |left: Term, right: Term| Term::app("combine", [left, right]);
    Obligation::for_property::<karpal_proof::IsAssociative>(
        name,
        origin,
        tier,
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

fn one_bundle(name: &str) -> ObligationBundle {
    let origin = Origin::new("karpal-verify-tests", name);
    ObligationBundle::new(name, origin.clone()).with(defined_associativity(
        name,
        origin,
        VerificationTier::External,
    ))
}

fn two_bundle(names: [&str; 2], tier: VerificationTier) -> ObligationBundle {
    let origin = || Origin::new("karpal-verify-tests", "two");
    ObligationBundle::new("two", origin())
        .with(defined_associativity(names[0], origin(), tier))
        .with(defined_associativity(names[1], origin(), tier))
}

fn write_batch(
    root: &Path,
    bundle: &ObligationBundle,
    tool: &Path,
) -> karpal_verify::ArtifactBatch {
    write_bundle_artifacts(
        bundle,
        &ArtifactLayout::new(root.join("artifacts")),
        "KarpalVerify",
        &SmtConfig::new(path_string(tool)),
        &LeanConfig::new(path_string(tool)),
    )
    .expect("artifacts should be written")
}

fn plan_of_kind(batch: &karpal_verify::ArtifactBatch, kind: CommandKind) -> InvocationPlan {
    batch
        .plans
        .iter()
        .find(|plan| plan.kind == kind)
        .expect("plan should exist")
        .clone()
}

fn fields_for(
    plan: &InvocationPlan,
    status: ExecutionStatus,
    stdout: &str,
    lean_stdout: Option<&str>,
) -> ExecutionResultFields {
    let digest = plan
        .binding
        .as_ref()
        .and_then(|binding| binding.input_digests().first().cloned());
    ExecutionResultFields {
        plan: plan.clone(),
        status,
        stdout: stdout.into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: Some("fixture 1".into()),
        smt_output: (plan.kind == CommandKind::Smt).then(|| parse_smt_output(stdout, "")),
        lean_output: (plan.kind == CommandKind::Lean)
            .then(|| parse_lean_output(lean_stdout.unwrap_or(stdout), "")),
        artifact_digest_at_execution: digest,
        output_truncated: false,
    }
}

fn report_row(
    id: usize,
    name: &str,
    obligation: &Obligation,
    result: Option<ExecutionResult>,
) -> ObligationReport {
    ObligationReport {
        obligation_id: id,
        obligation: obligation.clone(),
        obligation_name: name.into(),
        summary: obligation.summary(),
        artifact_path: None,
        lean_theorem_ref: None,
        lean_diagnostics: Vec::new(),
        result,
        certificate: None,
        kani_result: None,
        kani_certificate: None,
        lean_certificate: None,
    }
}

type Mutation = (&'static str, Box<dyn Fn(&mut ExecutionResult)>, bool);

fn report_with_row(obligation: &Obligation, result: ExecutionResult) -> VerificationReport {
    VerificationReport {
        bundle_name: "receipt".into(),
        root: "target/receipt".into(),
        obligations: vec![report_row(0, &obligation.name, obligation, Some(result))],
        lean_module: None,
        additional_failures: Vec::new(),
    }
}

#[test]
fn post_execution_binding_or_digest_changes_invalidate_receipt() {
    let root = temp_dir("post-execution-binding");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let batch = write_batch(&root, &bundle, &tool);
    let plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    let result = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "post-execution SMT control",
    );
    common::execution::assert_trusted_success(&result, "post-execution SMT control");
    assert!(result.is_observed());
    assert!(result.observation_matches());
    assert_eq!(result.authority(), ExecutionAuthority::CheckingInvocation);
    assert!(
        result
            .certificate_for(0, &obligation)
            .expect("bound statement")
            .is_some(),
        "original true control still certifies"
    );

    let mut digest_changed = result.clone();
    digest_changed.artifact_digest_at_execution = Some("replaced-digest".into());
    assert!(!digest_changed.observation_matches());
    assert!(!digest_changed.is_trusted_success());
    assert_eq!(
        digest_changed.certificate_for(0, &obligation),
        Err(TrustError::ExecutionChanged)
    );
    assert_eq!(
        check_slot(
            Some(&digest_changed),
            CommandKind::Smt,
            Some(0),
            &obligation
        ),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let report = report_with_row(&obligation, digest_changed);
    assert!(!report.obligations[0].succeeded());
    assert!(report.obligations[0].certificate.is_none());
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.backend == "smt" && failure.reason == "execution changed" })
    );

    let second_bundle = one_bundle("other");
    let second_tool = fixture(
        &root,
        "smt-other.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let second_batch = write_batch(&root.join("second"), &second_bundle, &second_tool);
    let second_plan = second_batch
        .plan(CommandKind::Smt, 0)
        .expect("second SMT plan should exist")
        .clone();
    let mut binding_changed = result.clone();
    binding_changed.plan.binding = second_plan.binding.clone();
    assert!(!binding_changed.observation_matches());
    assert_eq!(
        binding_changed.certificate_for(0, &obligation),
        Err(TrustError::ExecutionChanged)
    );
    assert_eq!(
        check_slot(
            Some(&binding_changed),
            CommandKind::Smt,
            Some(0),
            &obligation
        ),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let report = report_with_row(&obligation, binding_changed);
    assert!(!report.obligations[0].succeeded());
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.reason == "execution changed" })
    );

    // The untouched original control remains certified after the mutations.
    assert!(
        result
            .certificate_for(0, &obligation)
            .expect("original control remains bound")
            .is_some()
    );
}

#[test]
fn every_observation_field_is_receipt_bound() {
    let root = temp_dir("fields");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let smt_plan = write_batch(
        &root,
        &bundle,
        &fixture(
            &root,
            "smt-ok.sh",
            "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
        ),
    )
    .plan(CommandKind::Smt, 0)
    .expect("SMT plan")
    .clone();
    let smt = LocalProcessRunner::new().run(&smt_plan);
    common::execution::assert_smt(
        &smt,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "every-field SMT control",
    );
    common::execution::assert_trusted_success(&smt, "every-field SMT control");
    assert!(smt.is_observed());
    assert!(smt.observation_matches());

    let lean_plan = plan_of_kind(
        &write_batch(
            &root.join("lean"),
            &bundle,
            &fixture(
                &root,
                "lean-ok.sh",
                "cat \"$1\" > /dev/null || exit $?\nexit 0\n",
            ),
        ),
        CommandKind::Lean,
    );
    let lean = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&lean, "", "every-field Lean control");
    common::execution::assert_trusted_success(&lean, "every-field Lean control");
    assert!(lean.is_observed());
    assert!(lean.observation_matches());

    let smt_mutations: Vec<Mutation> = vec![
        (
            "plan.kind",
            Box::new(|result| result.plan.kind = CommandKind::Lean),
            true,
        ),
        (
            "plan.executable",
            Box::new(|result| result.plan.executable = "other-tool".into()),
            true,
        ),
        (
            "plan.args",
            Box::new(|result| result.plan.args.push("--extra".into())),
            true,
        ),
        (
            "plan.working_directory",
            Box::new(|result| result.plan.working_directory = Some("elsewhere".into())),
            true,
        ),
        (
            "plan.input_files",
            Box::new(|result| result.plan.input_files.push("other.smt2".into())),
            true,
        ),
        (
            "plan.obligation_id",
            Box::new(|result| result.plan.obligation_id = Some(9)),
            true,
        ),
        (
            "plan.binding",
            Box::new(|result| result.plan.binding = None),
            true,
        ),
        (
            "status",
            Box::new(|result| result.status = ExecutionStatus::Failure),
            false,
        ),
        (
            "stdout",
            Box::new(|result| result.stdout.push_str("mutated")),
            false,
        ),
        (
            "stderr",
            Box::new(|result| result.stderr = "mutated".into()),
            false,
        ),
        (
            "exit_code",
            Box::new(|result| result.exit_code = Some(7)),
            false,
        ),
        (
            "backend_version",
            Box::new(|result| result.backend_version = Some("other version".into())),
            false,
        ),
        (
            "smt_output.status",
            Box::new(|result| {
                result.smt_output.as_mut().expect("SMT output").status =
                    Some(ExecutionStatus::Failure)
            }),
            false,
        ),
        (
            "smt_output.statuses",
            Box::new(|result| {
                result.smt_output.as_mut().expect("SMT output").statuses =
                    vec![ExecutionStatus::Sat]
            }),
            false,
        ),
        (
            "smt_output.error_lines",
            Box::new(|result| {
                result
                    .smt_output
                    .as_mut()
                    .expect("SMT output")
                    .error_lines
                    .push("error".into())
            }),
            false,
        ),
        (
            "smt_output.model",
            Box::new(|result| {
                result.smt_output.as_mut().expect("SMT output").model = Some("(model)".into())
            }),
            false,
        ),
        (
            "smt_output.reason_unknown",
            Box::new(|result| {
                result
                    .smt_output
                    .as_mut()
                    .expect("SMT output")
                    .reason_unknown = Some("timeout".into())
            }),
            false,
        ),
        (
            "smt_output.non_response_lines",
            Box::new(|result| {
                result
                    .smt_output
                    .as_mut()
                    .expect("SMT output")
                    .non_response_lines
                    .push("noise".into())
            }),
            false,
        ),
        (
            "lean_output",
            Box::new(|result| result.lean_output = Some(parse_lean_output("warning: sorry", ""))),
            false,
        ),
        (
            "artifact_digest_at_execution",
            Box::new(|result| result.artifact_digest_at_execution = Some("mutated-digest".into())),
            false,
        ),
        (
            "output_truncated",
            Box::new(|result| result.output_truncated = true),
            false,
        ),
    ];

    assert_observation_mutations(
        &smt,
        &smt_plan,
        &obligation,
        CommandKind::Smt,
        &smt_mutations,
    );

    let lean_mutations: Vec<Mutation> = vec![
        (
            "plan.kind",
            Box::new(|result| result.plan.kind = CommandKind::Smt),
            true,
        ),
        (
            "plan.binding",
            Box::new(|result| result.plan.binding = None),
            true,
        ),
        (
            "backend_version",
            Box::new(|result| result.backend_version = Some("other".into())),
            false,
        ),
        (
            "lean_output.diagnostics",
            Box::new(|result| {
                result
                    .lean_output
                    .as_mut()
                    .expect("Lean output")
                    .diagnostics
                    .push(karpal_verify::LeanDiagnostic {
                        file: Some("A.lean".into()),
                        line: Some(1),
                        column: Some(1),
                        severity: "warning".into(),
                        message: "mutated".into(),
                        theorem_hits: Vec::new(),
                    })
            }),
            false,
        ),
        (
            "lean_output.theorem_hits",
            Box::new(|result| {
                result
                    .lean_output
                    .as_mut()
                    .expect("Lean output")
                    .theorem_hits
                    .push("theorem".into())
            }),
            false,
        ),
        (
            "lean_output.sorry_count",
            Box::new(|result| {
                result
                    .lean_output
                    .as_mut()
                    .expect("Lean output")
                    .sorry_count = 1
            }),
            false,
        ),
        (
            "lean_output.malformed_lines",
            Box::new(|result| {
                result
                    .lean_output
                    .as_mut()
                    .expect("Lean output")
                    .malformed_lines
                    .push("{".into())
            }),
            false,
        ),
        (
            "smt_output",
            Box::new(|result| result.smt_output = Some(parse_smt_output("unsat", ""))),
            false,
        ),
        (
            "artifact_digest_at_execution",
            Box::new(|result| result.artifact_digest_at_execution = None),
            false,
        ),
        (
            "output_truncated",
            Box::new(|result| result.output_truncated = true),
            false,
        ),
    ];
    assert_observation_mutations(
        &lean,
        &lean_plan,
        &obligation,
        CommandKind::Lean,
        &lean_mutations,
    );
}

fn assert_observation_mutations(
    observed: &ExecutionResult,
    original_plan: &InvocationPlan,
    obligation: &Obligation,
    kind: CommandKind,
    mutations: &[Mutation],
) {
    for (label, mutate, plan_changed) in mutations {
        let mut mutated = observed.clone();
        mutate(&mut mutated);
        assert!(
            mutated.is_observed(),
            "{kind:?} {label}: receipt must remain present"
        );
        assert!(
            !mutated.observation_matches(),
            "{kind:?} {label}: public field edit must break receipt equality"
        );
        assert_eq!(
            mutated.belongs_to(original_plan),
            !*plan_changed,
            "{kind:?} {label}: belongs_to compares the public plan"
        );
        assert_eq!(
            mutated.certificate_for(0, obligation),
            Err(TrustError::ExecutionChanged),
            "{kind:?} {label}: receipt mismatch must precede all checks"
        );
        assert_eq!(
            check_slot(Some(&mutated), kind, Some(0), obligation),
            SlotCheck::WrongSlot("execution changed".into()),
            "{kind:?} {label}: check_slot reason"
        );
        let report = report_with_row(obligation, mutated);
        let details = report.failed_backend_details();
        assert!(
            details
                .iter()
                .any(|failure| failure.reason == "execution changed"),
            "{kind:?} {label}: report reason missing from {details:?}"
        );
        if kind == CommandKind::Lean {
            assert_eq!(
                module_check(
                    report.obligations[0].result.as_ref(),
                    &ObligationBundle::new("module", Origin::new("crate", "item"))
                        .with(obligation.clone())
                ),
                SlotCheck::WrongSlot("execution changed".into()),
                "{kind:?} {label}: module reason"
            );
        }
    }
}

#[test]
fn safe_unobserved_results_can_test_transcripts_but_never_certify() {
    let root = temp_dir("safe-unobserved");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("dry")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts");
    let lean_plan = plan_of_kind(&batch, CommandKind::Lean);
    let safe = ExecutionResult::from_fields(fields_for(
        &lean_plan,
        ExecutionStatus::Success,
        "",
        Some(""),
    ));
    assert!(!safe.is_observed());
    assert!(!safe.observation_matches());
    assert!(safe.is_trusted_success());
    assert_eq!(safe.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(safe.rejection_reason(), None);
    assert_eq!(
        safe.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );
    let report = report_with_row(&obligation, safe.clone());
    assert!(!report.obligations[0].succeeded());
    assert!(report.obligations[0].certificate.is_none());
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| failure.reason == "unobserved")
    );
    assert_eq!(
        module_check(Some(&safe), &bundle),
        SlotCheck::WrongSlot("unobserved".into())
    );

    let unbound_plan = InvocationPlan::smt(&SmtConfig::default(), "never-read.smt2")
        .expect("UTF-8 path should build a plan");
    let synthetic_unbound = ExecutionResult::from_fields(fields_for(
        &unbound_plan,
        ExecutionStatus::Unsat,
        "unsat",
        None,
    ));
    assert!(synthetic_unbound.is_trusted_success());
    assert_eq!(
        synthetic_unbound.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let script = root.join("unbound.smt2");
    fs::write(&script, b"(assert (not true))\n").expect("script should be written");
    let real_unbound = InvocationPlan::smt(&SmtConfig::new(path_string(&tool)), &script)
        .expect("unbound plan should build");
    assert!(real_unbound.binding.is_none());
    let result = LocalProcessRunner::new().run(&real_unbound);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "safe-unobserved SMT control",
    );
    assert!(result.is_observed());
    assert_eq!(result.authority(), ExecutionAuthority::ObservedOnly);
    assert!(result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::Unbound)
    );
}

#[test]
fn checking_authority_is_required_for_certification() {
    let root = temp_dir("checking-authority");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let batch = write_batch(&root, &bundle, &tool);
    let plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();
    let genuine = LocalProcessRunner::new().run(&plan);
    common::execution::assert_smt(
        &genuine,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "checking-authority SMT control",
    );
    common::execution::assert_trusted_success(&genuine, "checking-authority SMT control");
    assert_eq!(genuine.authority(), ExecutionAuthority::CheckingInvocation);
    assert!(
        genuine
            .certificate_for(0, &obligation)
            .expect("bound statement")
            .is_some(),
        "actual U26 checking control certifies"
    );

    let fields = genuine.fields();
    // SAFETY: `fields` are the exact fields observed by the real local run
    // above; this reconstruction only downgrades authority to `ObservedOnly`
    // and does not claim a checking invocation.
    let observed_only =
        unsafe { ExecutionResult::from_observed_fields(fields, ExecutionAuthority::ObservedOnly) };
    assert!(observed_only.is_observed());
    assert!(observed_only.observation_matches());
    assert!(observed_only.is_trusted_success());
    assert_eq!(
        observed_only.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );
    assert_eq!(
        check_slot(Some(&observed_only), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("not checking".into())
    );
    let report = report_with_row(&obligation, observed_only);
    assert!(!report.obligations[0].succeeded());
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.backend == "smt" && failure.reason == "not checking" })
    );

    // Refused outcome: the artifact is rewritten after export, so no checking
    // invocation occurs.
    let rewritten_root = temp_dir("authority-rewritten");
    let rewritten_tool = fixture(
        &rewritten_root,
        "smt-ok.sh",
        "touch 'marker' || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let rewritten_batch = write_batch(&rewritten_root, &bundle, &rewritten_tool);
    let rewritten_plan = rewritten_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let record = rewritten_batch
        .record(karpal_verify::ArtifactKind::Smt, 0)
        .expect("SMT record");
    fs::write(&record.path, "; rewritten\n").expect("artifact should be rewritten");
    let refused = LocalProcessRunner::new().run(&rewritten_plan);
    assert_eq!(refused.status, ExecutionStatus::Failure);
    assert_eq!(refused.exit_code, None);
    assert_eq!(refused.stdout, "");
    assert!(
        refused.stderr.contains("artifact changed after export"),
        "unexpected refusal stderr: {}",
        refused.stderr
    );
    assert!(refused.is_observed());
    assert_eq!(refused.authority(), ExecutionAuthority::ObservedOnly);
    assert!(!rewritten_root.join("marker").exists());
    assert_eq!(
        refused.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );

    // Partial/failure outcome: the bound process exits with a failure status.
    let failure_root = temp_dir("authority-failure");
    let failure_tool = fixture(
        &failure_root,
        "smt-fail.sh",
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nprintf 'unsat\\n' || fx printf\nexit 1\n",
    );
    let failure_batch = write_batch(&failure_root, &bundle, &failure_tool);
    let failure_plan = failure_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let failed = LocalProcessRunner::new().run(&failure_plan);
    common::execution::assert_process_failure(
        &failed,
        1,
        "unsat\n",
        ExecutionStatus::Failure,
        "checking-authority failed process",
    );
    assert!(failed.is_observed());
    assert_eq!(failed.status, ExecutionStatus::Failure);
    assert_eq!(failed.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(
        failed.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );

    // Truncated outcome: a stream past OUTPUT_CAP makes the run non-checking.
    let truncated_root = temp_dir("authority-truncated");
    let zeros = truncated_root.join("evidence").join("zeros");
    let truncated_tool = guarded_fixture(
        &truncated_root,
        "smt-trunc.sh",
        vec![
            common::sh::Statement::Emit {
                value: common::sh::Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Head)
                    .lit("-c")
                    .lit("4500000")
                    .device(common::sh::Device::DevZero)
                    .stdout(&zeros),
            ),
            common::sh::Statement::Assert {
                predicate: common::sh::Predicate::FileByteCount {
                    path: zeros.clone(),
                    count: 4_500_000,
                },
                message: "head byte count mismatch".into(),
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Tr)
                    .lit("\\0")
                    .lit(" ")
                    .stdin(&zeros),
            ),
        ],
    );
    let truncated_batch = write_batch(&truncated_root, &bundle, &truncated_tool);
    let truncated_plan = truncated_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let truncated = LocalProcessRunner::new().run(&truncated_plan);
    assert_eq!(truncated.exit_code, Some(0));
    common::execution::assert_exact_stdout(
        &truncated,
        &capped_smt_stdout(),
        "authority truncated stdout",
    );
    common::execution::assert_exact_stderr(&truncated, "", "authority truncated stderr");
    assert_eq!(truncated.status, ExecutionStatus::Failure);
    assert!(truncated.is_observed());
    assert!(truncated.output_truncated);
    assert_eq!(truncated.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(
        truncated.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );
    let produced = fs::read(&zeros).expect("zeros exact bytes readable");
    assert_eq!(produced.len(), 4_500_000, "zeros exact length");
    assert!(produced.iter().all(|b| *b == 0), "zeros exact bytes");
    assert_probe_evidence(&truncated_root, "smt-trunc.sh", &truncated);
}

#[test]
fn output_cap_plus_one_discarded_byte_is_failure_observed_only_and_not_checking() {
    let root = temp_dir("cap-plus-one");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let count = OUTPUT_CAP - 6;
    let zeros = root.join("evidence").join("zeros");
    let tool = guarded_fixture(
        &root,
        "smt-cap-plus-one.sh",
        vec![
            common::sh::Statement::Emit {
                value: common::sh::Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Head)
                    .lit("-c")
                    .lit(count.to_string())
                    .device(common::sh::Device::DevZero)
                    .stdout(&zeros),
            ),
            common::sh::Statement::Assert {
                predicate: common::sh::Predicate::FileByteCount {
                    path: zeros.clone(),
                    count: count as u64,
                },
                message: "head byte count mismatch".into(),
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Tr)
                    .lit("\\0")
                    .lit(" ")
                    .stdin(&zeros),
            ),
            common::sh::Statement::Emit {
                value: common::sh::Value::Lit("X".into()),
                newline: false,
                stderr: false,
            },
        ],
    );
    let batch = write_batch(&root, &bundle, &tool);
    let plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.exit_code, Some(0));
    let produced = fs::read(&zeros).expect("zeros exact bytes readable");
    assert_eq!(produced.len(), count, "zeros exact length");
    assert!(produced.iter().all(|b| *b == 0), "zeros exact bytes");
    common::execution::assert_exact_stdout(
        &result,
        &capped_smt_stdout(),
        "output-cap-plus-one stdout",
    );
    common::execution::assert_exact_stderr(&result, "", "output-cap-plus-one stderr");
    assert_eq!(
        result.status,
        ExecutionStatus::Failure,
        "truncated capture is a failure outcome"
    );
    assert!(result.is_observed());
    assert!(
        result.output_truncated,
        "one discarded byte must mark truncation"
    );
    assert_eq!(result.stdout.len(), OUTPUT_CAP);
    assert_eq!(result.authority(), ExecutionAuthority::ObservedOnly);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );
    assert_eq!(
        check_slot(Some(&result), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("not checking".into())
    );
    assert_probe_evidence(&root, "smt-cap-plus-one.sh", &result);
}

#[test]
fn changed_observed_failure_cannot_become_dry() {
    let root = temp_dir("changed-failure");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();

    let smt_tool = fixture(
        &root,
        "smt-fail.sh",
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nprintf 'sat\\n' || fx printf\nexit 1\n",
    );
    let smt_batch = write_batch(&root.join("smt"), &bundle, &smt_tool);
    let smt_plan = smt_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let smt_failed = LocalProcessRunner::new().run(&smt_plan);

    let lean_tool = fixture(
        &root,
        "lean-fail.sh",
        "printf 'KarpalVerify.lean:1:1: error: failed\\n'\nexit 0\n",
    );
    let lean_batch = write_batch(&root.join("lean"), &bundle, &lean_tool);
    let lean_plan = plan_of_kind(&lean_batch, CommandKind::Lean);
    let lean_failed = LocalProcessRunner::new().run(&lean_plan);

    let kani_tool = fixture(
        &root,
        "kani-fail.sh",
        "printf 'VERIFICATION:- FAILED\\n'\nexit 0\n",
    );
    let mut kani_batch = write_batch(&root.join("kani"), &bundle, &kani_tool);
    for plan in &mut kani_batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = path_string(&kani_tool);
        }
    }
    let kani_plan = kani_batch
        .plan(CommandKind::Kani, 0)
        .expect("Kani plan")
        .clone();
    let kani_failed = LocalProcessRunner::new().run(&kani_plan);
    common::execution::assert_process_failure(
        &smt_failed,
        1,
        "sat\n",
        ExecutionStatus::Failure,
        "changed-failure SMT fixture",
    );
    common::execution::assert_lean(
        &lean_failed,
        "KarpalVerify.lean:1:1: error: failed\n",
        "",
        "changed-failure Lean fixture",
    );
    common::execution::assert_kani(
        &kani_failed,
        ExecutionStatus::Failure,
        common::execution::KANI_FAILED,
        "changed-failure Kani fixture",
    );

    for (kind, failed) in [
        (CommandKind::Smt, smt_failed),
        (CommandKind::Lean, lean_failed),
        (CommandKind::Kani, kani_failed),
    ] {
        assert_eq!(failed.status, ExecutionStatus::Failure, "{kind:?}");
        assert!(failed.is_observed(), "{kind:?}");
        let mut changed = failed.clone();
        changed.status = ExecutionStatus::DryRun;
        assert!(!changed.observation_matches(), "{kind:?}");
        assert_eq!(
            changed.certificate_for(0, &obligation),
            Err(TrustError::ExecutionChanged),
            "{kind:?}: status edit must fail before dry shortcuts"
        );
        assert_eq!(
            check_slot(Some(&changed), kind, Some(0), &obligation),
            SlotCheck::WrongSlot("execution changed".into()),
            "{kind:?}: check_slot"
        );
        let report = report_with_row(&obligation, changed.clone());
        assert!(
            !report.obligations[0].unrun(),
            "{kind:?}: unrun must not read the public DryRun status"
        );
        assert!(
            report
                .failed_backend_details()
                .iter()
                .any(|failure| failure.reason == "execution changed"),
            "{kind:?}: report reason"
        );
        if kind == CommandKind::Lean {
            assert_eq!(
                module_check(Some(&changed), &bundle),
                SlotCheck::WrongSlot("execution changed".into())
            );
        }
    }

    // A synthetic observed DryRun is a status failure, not a dry row.
    let observed_dry_fields = fields_for(&smt_plan, ExecutionStatus::DryRun, "", None);
    // SAFETY: this fixture seals the exact fields it just constructed as its
    // own observation and claims only `ObservedOnly` authority.
    let observed_dry = unsafe {
        ExecutionResult::from_observed_fields(observed_dry_fields, ExecutionAuthority::ObservedOnly)
    };
    assert_eq!(
        check_slot(Some(&observed_dry), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("status".into())
    );
    assert!(!report_with_row(&obligation, observed_dry).obligations[0].unrun());

    // Genuine dry evidence from DryRunner is unobserved and remains unrun.
    let plan = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("dry")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts")
    .plan(CommandKind::Smt, 0)
    .expect("SMT plan")
    .clone();
    let genuine_dry = DryRunner.run(&plan);
    assert!(!genuine_dry.is_observed());
    assert_eq!(
        check_slot(Some(&genuine_dry), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::DryRun
    );
    assert_eq!(
        genuine_dry.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );
    assert!(report_with_row(&obligation, genuine_dry).obligations[0].unrun());

    // Changed Kani and Lean failures in their actual slots beside successful
    // SMT evidence: aggregate fails and details name each backend.
    let slot_root = temp_dir("changed-kani-lean-slots");
    let slot_bundle = one_bundle("law");
    let slot_obligation = slot_bundle.obligations()[0].clone();
    let slot_tool = fixture(
        &slot_root,
        "mixed-backends.sh",
        "if [ \"$1\" = \"--harness\" ]; then cat \"$3\" >/dev/null || exit $?; printf 'VERIFICATION:- FAILED\\n'; exit 0; fi\ncase \"$1\" in *.lean) cat \"$1\" >/dev/null || exit $?; printf 'KarpalVerify.lean:1:1: error: failed\\n'; exit 0;; *) cat \"$1\" >/dev/null || exit $?; printf 'unsat\\n'; exit 0;; esac\n",
    );
    let mut slot_batch = write_batch(&slot_root, &slot_bundle, &slot_tool);
    for plan in &mut slot_batch.plans {
        if plan.kind == CommandKind::Kani {
            plan.executable = path_string(&slot_tool);
        }
    }
    let mut slot_report = execute_report(&slot_bundle, &slot_batch, &LocalProcessRunner::new());
    let slot_smt = slot_report.obligations[0]
        .result
        .as_ref()
        .expect("slot SMT control");
    common::execution::assert_smt(
        slot_smt,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "slot SMT control",
    );
    common::execution::assert_trusted_success(slot_smt, "slot SMT control");
    let slot_kani = slot_report.obligations[0]
        .kani_result
        .as_ref()
        .expect("slot Kani control");
    common::execution::assert_kani(
        slot_kani,
        ExecutionStatus::Failure,
        common::execution::KANI_FAILED,
        "slot Kani control",
    );
    common::execution::assert_untrusted_success(slot_kani, "slot Kani control");
    let slot_lean = slot_report
        .lean_module
        .as_ref()
        .and_then(|module| module.result.as_ref())
        .expect("slot Lean control");
    common::execution::assert_lean(
        slot_lean,
        "KarpalVerify.lean:1:1: error: failed\n",
        "",
        "slot Lean control",
    );
    common::execution::assert_untrusted_success(slot_lean, "slot Lean control");
    assert!(
        slot_report.obligations[0].certificate.is_some(),
        "successful SMT evidence is certified beside failed backends"
    );
    assert!(!slot_report.is_success());
    slot_report.obligations[0]
        .kani_result
        .as_mut()
        .expect("Kani result in its slot")
        .status = ExecutionStatus::DryRun;
    slot_report
        .lean_module
        .as_mut()
        .expect("Lean module report")
        .result
        .as_mut()
        .expect("Lean result in its slot")
        .status = ExecutionStatus::DryRun;
    assert!(
        !slot_report.is_success(),
        "changed Kani/Lean failures fail the aggregate"
    );
    assert_eq!(
        slot_report.success_count(),
        0,
        "row outcomes are disjoint: a failed backend makes the row failed"
    );
    assert!(
        slot_report.obligations[0]
            .result
            .as_ref()
            .expect("SMT result")
            .certificate_for(0, &slot_obligation)
            .expect("successful SMT remains certifiable")
            .is_some()
    );
    assert_eq!(
        slot_report.obligations[0].kani_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert_eq!(
        slot_report.module_check(),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let slot_details = slot_report.failed_backend_details();
    assert!(
        slot_details.iter().any(|failure| failure.backend == "kani"
            && failure.obligation_id == Some(0)
            && failure.reason == "execution changed"),
        "unexpected Kani failure details: {slot_details:?}"
    );
    assert!(
        slot_details.iter().any(|failure| failure.backend == "lean"
            && failure.obligation_id == Some(0)
            && failure.reason == "execution changed"),
        "unexpected Lean failure details: {slot_details:?}"
    );
    assert!(
        !slot_details.iter().any(|failure| failure.backend == "smt"),
        "successful SMT evidence must not be reported as failed: {slot_details:?}"
    );

    // Mixed successful SMT controls and failure details remain intact.
    let mixed_bundle = two_bundle(["alpha", "beta"], VerificationTier::External);
    let mixed_tool = fixture(
        &root,
        "mixed-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let mut mixed_batch = write_batch(&root.join("mixed"), &mixed_bundle, &mixed_tool);
    mixed_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let mut mixed = execute_report(&mixed_bundle, &mixed_batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &mixed,
        &common::execution::ReportOracle::fixture_success()
            .require_kani_rows(false)
            .require_lean_module(false)
            .trusted(true),
        "mixed SMT report control",
    );
    assert_eq!(mixed.success_count(), 2);
    mixed.obligations[1]
        .result
        .as_mut()
        .expect("second result")
        .status = ExecutionStatus::DryRun;
    assert_eq!(mixed.success_count(), 1);
    assert_eq!(mixed.failure_count(), 1);
    assert!(mixed.obligations[0].to_json().contains("\"trusted\":true"));
    let details = mixed.failed_backend_details();
    assert!(
        details.iter().any(
            |failure| failure.obligation_id == Some(1) && failure.reason == "execution changed"
        ),
        "unexpected mixed details: {details:?}"
    );
}

#[test]
fn version_only_execution_is_observed_only_and_not_checking() {
    let root = temp_dir("version-only");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let tool = fixture(
        &root,
        "version-tool.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let batch = write_batch(&root, &bundle, &tool);
    let mut plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();
    plan.args = vec!["--version".into()];
    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
    assert_eq!(result.stderr, "the input is not the last argument");
    assert!(result.is_observed());
    assert_eq!(result.authority(), ExecutionAuthority::ObservedOnly);
    assert!(!result.is_trusted_success());
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );
    assert_eq!(
        check_slot(Some(&result), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("not checking".into())
    );
}

#[test]
fn admitted_argv_variants_with_identical_bindings_are_foreign_plans() {
    let root = temp_dir("admitted-argv-variants");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let tool = fixture(
        &root,
        "smt-both-argv.sh",
        "if [ \"$1\" = \"-smt2\" ]; then cat \"$2\" >/dev/null || exit $?; else cat \"$1\" >/dev/null || exit $?; fi\nprintf 'unsat\\n'\nexit 0\n",
    );
    let mut batch = write_batch(&root, &bundle, &tool);
    batch.plans.retain(|plan| plan.kind == CommandKind::Smt);
    let base_plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("base SMT plan")
        .clone();
    let mut flag_plan = base_plan.clone();
    flag_plan.args.insert(0, "-smt2".into());
    assert_eq!(flag_plan.binding, base_plan.binding);
    assert_eq!(base_plan.args.len(), 1);
    assert_eq!(flag_plan.args[0], "-smt2");
    assert_eq!(flag_plan.args[1], base_plan.args[0]);

    let base_result = LocalProcessRunner::new().run(&base_plan);
    let flag_result = LocalProcessRunner::new().run(&flag_plan);
    common::execution::assert_smt(
        &base_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "admitted argv base control",
    );
    common::execution::assert_smt(
        &flag_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "admitted argv flag control",
    );
    common::execution::assert_trusted_success(&base_result, "admitted argv base control");
    common::execution::assert_trusted_success(&flag_result, "admitted argv flag control");
    assert_eq!(
        base_result.authority(),
        ExecutionAuthority::CheckingInvocation
    );
    assert_eq!(
        flag_result.authority(),
        ExecutionAuthority::CheckingInvocation
    );
    assert!(
        base_result
            .certificate_for(0, &obligation)
            .expect("base bound statement")
            .is_some()
    );
    assert!(
        flag_result
            .certificate_for(0, &obligation)
            .expect("flag bound statement")
            .is_some()
    );
    assert!(flag_result.observation_matches());

    struct FixedRunner(ExecutionResult);
    impl VerifierRunner for FixedRunner {
        fn run(&self, _plan: &InvocationPlan) -> ExecutionResult {
            self.0.clone()
        }
    }

    let through_run_all =
        FixedRunner(flag_result.clone()).run_all(std::slice::from_ref(&base_plan));
    let foreign = &through_run_all[0];
    assert_eq!(
        foreign.plan, flag_plan,
        "foreign original argv plan is preserved"
    );
    assert_eq!(foreign.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        foreign.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert_eq!(
        check_slot(Some(foreign), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("foreign plan".into())
    );

    let report = execute_report(&bundle, &batch, &FixedRunner(flag_result.clone()));
    let row = report.obligations[0]
        .result
        .as_ref()
        .expect("SMT row result");
    assert_eq!(row.plan, flag_plan);
    assert_eq!(row.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        row.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert_eq!(
        check_slot(Some(row), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("foreign plan".into())
    );
    assert!(report.failed_backend_details().iter().any(|failure| {
        failure.backend == "smt"
            && failure.obligation_id == Some(0)
            && failure.reason == "foreign plan"
    }));

    // Restoration: public edits and restoration to the receipt cannot clear the
    // private ForeignPlan rejection, and direct certification stays Rejected.
    let mut edited = foreign.clone();
    edited.plan = base_plan.clone();
    assert!(!edited.observation_matches());
    assert_eq!(edited.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        edited.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    let mut restored = edited;
    restored.plan = flag_plan.clone();
    assert!(restored.observation_matches());
    assert_eq!(restored.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        restored.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
}

#[test]
fn transplanted_binding_and_digest_cannot_certify_the_replacement_subject() {
    let root = temp_dir("binding-digest-transplant");
    let bundle = two_bundle(["alpha", "beta"], VerificationTier::External);
    let alpha = bundle.obligations()[0].clone();
    let beta = bundle.obligations()[1].clone();
    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let batch = write_batch(&root, &bundle, &tool);
    let alpha_plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("alpha SMT plan")
        .clone();
    let beta_plan = batch
        .plan(CommandKind::Smt, 1)
        .expect("beta SMT plan")
        .clone();
    let alpha_result = LocalProcessRunner::new().run(&alpha_plan);
    let beta_result = LocalProcessRunner::new().run(&beta_plan);
    common::execution::assert_smt(
        &alpha_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "alpha transplant control",
    );
    common::execution::assert_smt(
        &beta_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "beta transplant control",
    );
    assert!(
        alpha_result
            .certificate_for(0, &alpha)
            .expect("alpha statement")
            .is_some()
    );
    assert!(
        beta_result
            .certificate_for(1, &beta)
            .expect("beta statement")
            .is_some()
    );

    // Exact R5 both-binding+digest transplant from the beta result into the
    // real alpha result, then request certification of the replacement subject.
    let mut transplanted = alpha_result.clone();
    transplanted.plan.binding = beta_result.plan.binding.clone();
    transplanted.artifact_digest_at_execution = beta_result.artifact_digest_at_execution.clone();
    assert!(!transplanted.observation_matches());
    assert_eq!(
        transplanted.certificate_for(1, &beta),
        Err(TrustError::ExecutionChanged),
        "transplanted binding + digest cannot mint a replacement-subject certificate"
    );
    assert_eq!(
        check_slot(Some(&transplanted), CommandKind::Smt, Some(1), &beta),
        SlotCheck::WrongSlot("execution changed".into())
    );
    let mut report = report_with_row(&alpha, transplanted);
    report.obligations[0].obligation_id = 1;
    report.obligations[0].obligation = beta.clone();
    report.obligations[0].obligation_name = beta.name.clone();
    report.obligations[0].summary = beta.summary();
    assert!(!report.obligations[0].succeeded());
    assert!(!report.obligations[0].succeeded_for(1, &beta));
    assert!(report.obligations[0].certificate.is_none());
    assert!(report.failed_backend_details().iter().any(|failure| {
        failure.backend == "smt"
            && failure.obligation_id == Some(1)
            && failure.reason == "execution changed"
    }));
}

#[test]
fn foreign_original_current_requested_and_requested_original_current_foreign() {
    let root = temp_dir("original-current-plans");
    let requested_bundle = one_bundle("alpha");
    let requested_obligation = requested_bundle.obligations()[0].clone();
    let other_bundle = one_bundle("beta");
    let other_obligation = other_bundle.obligations()[0].clone();
    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let mut requested_batch = write_batch(&root.join("requested"), &requested_bundle, &tool);
    let requested_plan = requested_batch
        .plan(CommandKind::Smt, 0)
        .expect("requested SMT plan")
        .clone();
    requested_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let other_batch = write_batch(&root.join("other"), &other_bundle, &tool);
    let other_plan = other_batch
        .plan(CommandKind::Smt, 0)
        .expect("other SMT plan")
        .clone();
    let requested_result = LocalProcessRunner::new().run(&requested_plan);
    let other_result = LocalProcessRunner::new().run(&other_plan);
    common::execution::assert_smt(
        &requested_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "requested subject control",
    );
    common::execution::assert_smt(
        &other_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "other subject control",
    );
    assert!(
        requested_result
            .certificate_for(0, &requested_obligation)
            .expect("requested subject")
            .is_some()
    );
    assert!(
        other_result
            .certificate_for(0, &other_obligation)
            .expect("other subject")
            .is_some()
    );

    struct FixedRunner(ExecutionResult);
    impl VerifierRunner for FixedRunner {
        fn run(&self, _plan: &InvocationPlan) -> ExecutionResult {
            self.0.clone()
        }
    }

    // Foreign original receipt (other), current public plan requested.
    let mut foreign_original_current_requested = other_result.clone();
    foreign_original_current_requested.plan = requested_plan.clone();
    assert!(!foreign_original_current_requested.observation_matches());
    assert_eq!(
        foreign_original_current_requested.certificate_for(0, &requested_obligation),
        Err(TrustError::ExecutionChanged),
        "direct raw recheck sees receipt mismatch before foreign rejection is attached"
    );
    let through_run_all = FixedRunner(foreign_original_current_requested.clone())
        .run_all(std::slice::from_ref(&requested_plan));
    let foreign_attached = &through_run_all[0];
    assert_eq!(foreign_attached.plan, requested_plan);
    assert_eq!(foreign_attached.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        foreign_attached.certificate_for(0, &requested_obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        }),
        "direct recheck after run_all preserves private ForeignPlan"
    );
    let foreign_report = execute_report(
        &requested_bundle,
        &requested_batch,
        &FixedRunner(foreign_original_current_requested.clone()),
    );
    let foreign_row = foreign_report.obligations[0]
        .result
        .as_ref()
        .expect("foreign row result");
    assert_eq!(foreign_row.plan, requested_plan);
    assert_eq!(foreign_row.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        foreign_row.certificate_for(0, &requested_obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert_eq!(
        check_slot(
            Some(foreign_row),
            CommandKind::Smt,
            Some(0),
            &requested_obligation
        ),
        SlotCheck::WrongSlot("foreign plan".into())
    );
    let mut restored_foreign = foreign_attached.clone();
    restored_foreign.plan = other_plan.clone();
    assert!(restored_foreign.observation_matches());
    assert_eq!(restored_foreign.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        restored_foreign.certificate_for(0, &requested_obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        }),
        "restoring fields to the receipt cannot clear private ForeignPlan"
    );

    // Requested original receipt, current public plan foreign.
    let mut requested_original_current_foreign = requested_result.clone();
    requested_original_current_foreign.plan = other_plan.clone();
    assert!(!requested_original_current_foreign.observation_matches());
    assert_eq!(
        requested_original_current_foreign.certificate_for(0, &requested_obligation),
        Err(TrustError::ExecutionChanged)
    );
    let through_run_all = FixedRunner(requested_original_current_foreign.clone())
        .run_all(std::slice::from_ref(&requested_plan));
    let changed = &through_run_all[0];
    assert_eq!(changed.plan, other_plan);
    assert_eq!(
        changed.rejection_reason(),
        None,
        "requested original receipt must not be mislabeled private ForeignPlan"
    );
    assert_eq!(
        changed.certificate_for(0, &requested_obligation),
        Err(TrustError::ExecutionChanged)
    );
    let changed_report = execute_report(
        &requested_bundle,
        &requested_batch,
        &FixedRunner(requested_original_current_foreign),
    );
    let changed_row = changed_report.obligations[0]
        .result
        .as_ref()
        .expect("changed row result");
    assert_eq!(changed_row.plan, other_plan);
    assert_eq!(changed_row.rejection_reason(), None);
    assert_eq!(
        check_slot(
            Some(changed_row),
            CommandKind::Smt,
            Some(0),
            &requested_obligation
        ),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert!(
        changed_report
            .failed_backend_details()
            .iter()
            .any(|failure| failure.backend == "smt" && failure.reason == "execution changed")
    );
    let mut restored_requested = changed.clone();
    restored_requested.plan = requested_plan.clone();
    assert!(restored_requested.observation_matches());
    assert_eq!(restored_requested.rejection_reason(), None);
    assert!(
        restored_requested
            .certificate_for(0, &requested_obligation)
            .expect("restored requested subject")
            .is_some(),
        "restoring the public plan to the intact requested receipt re-enables certification"
    );
}

#[test]
fn module_certificates_require_checking_authority() {
    let root = temp_dir("module-authority");
    let bundle = one_bundle("law");

    let lean_tool = fixture(
        &root,
        "lean-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nexit 0\n",
    );
    let mut batch = write_batch(&root, &bundle, &lean_tool);
    batch.plans.retain(|plan| plan.kind == CommandKind::Lean);
    let lean_plan = plan_of_kind(&batch, CommandKind::Lean);

    let unobserved = ExecutionResult::from_fields(fields_for(
        &lean_plan,
        ExecutionStatus::Success,
        "",
        Some(""),
    ));
    assert_eq!(
        module_check(Some(&unobserved), &bundle),
        SlotCheck::WrongSlot("unobserved".into())
    );

    let observed_only = unsafe {
        // SAFETY: these fields faithfully describe the synthetic Lean success
        // fixture; this only downgrades authority to `ObservedOnly`.
        ExecutionResult::from_observed_fields(
            fields_for(&lean_plan, ExecutionStatus::Success, "", Some("")),
            ExecutionAuthority::ObservedOnly,
        )
    };
    assert_eq!(
        module_check(Some(&observed_only), &bundle),
        SlotCheck::WrongSlot("not checking".into())
    );

    let mut changed = unsafe {
        // SAFETY: these fields faithfully describe the synthetic Lean success
        // fixture; this only downgrades authority to `ObservedOnly`.
        ExecutionResult::from_observed_fields(
            fields_for(&lean_plan, ExecutionStatus::Success, "", Some("")),
            ExecutionAuthority::ObservedOnly,
        )
    };
    changed.status = ExecutionStatus::Failure;
    assert_eq!(
        module_check(Some(&changed), &bundle),
        SlotCheck::WrongSlot("execution changed".into())
    );

    let genuine = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&genuine, "", "module-authority Lean control");
    common::execution::assert_trusted_success(&genuine, "module-authority Lean control");
    assert_eq!(genuine.authority(), ExecutionAuthority::CheckingInvocation);
    let certified = module_check(Some(&genuine), &bundle);
    assert!(
        matches!(certified, SlotCheck::Certified(_)),
        "genuine checking Lean control must certify module: {certified:?}"
    );

    for (label, result, expected_reason) in [
        ("unobserved", unobserved.clone(), "unobserved"),
        ("observed-only", observed_only.clone(), "not checking"),
        ("changed", changed.clone(), "execution changed"),
    ] {
        let report = execute_report(&bundle, &batch, &StaticResultRunner { result });
        let module = report.lean_module.as_ref().expect("module report");
        assert!(
            module.certificate.is_none(),
            "{label}: attached module certificate must be absent"
        );
        assert_eq!(
            report.module_check(),
            SlotCheck::WrongSlot(expected_reason.into()),
            "{label}: report.module_check"
        );
        assert!(!report.is_success(), "{label}: report success");
        assert_eq!(
            module_check(module.result.as_ref(), &bundle),
            SlotCheck::WrongSlot(expected_reason.into()),
            "{label}: public module API"
        );
    }

    let genuine_report = execute_report(&bundle, &batch, &LocalProcessRunner::new());
    common::execution::assert_report_execution(
        &genuine_report,
        &common::execution::ReportOracle::fixture_success()
            .require_smt_rows(false)
            .require_kani_rows(false)
            .require_lean_module(true)
            .with_lean(common::execution::LeanExpectation::clean().trusted(true)),
        "genuine Lean report control",
    );
    let module = genuine_report.lean_module.as_ref().expect("module report");
    assert!(
        module.certificate.is_some(),
        "genuine checking control attaches module certificate"
    );
    assert!(
        matches!(genuine_report.module_check(), SlotCheck::Certified(_)),
        "genuine report.module_check certifies"
    );
    assert!(matches!(
        module_check(module.result.as_ref(), &bundle),
        SlotCheck::Certified(_)
    ));
}

struct StaticResultRunner {
    result: ExecutionResult,
}

impl VerifierRunner for StaticResultRunner {
    fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
        assert_eq!(plan, &self.result.plan);
        self.result.clone()
    }
}

#[test]
fn foreign_and_wrong_subject_reasons_survive_rechecks() {
    let root = temp_dir("foreign-wrong-subject");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let mut batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("dry")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts");
    batch.plans.retain(|plan| plan.kind == CommandKind::Smt);
    let requested = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();

    let mut wrong_plan = requested.clone();
    wrong_plan.args.push("--foreign".into());
    let foreign_fields = fields_for(&wrong_plan, ExecutionStatus::Failure, "", None);
    assert_eq!(
        foreign_fields.exit_code,
        Some(0),
        "fixture starts from a complete field set"
    );
    let mut foreign_fields = foreign_fields;
    foreign_fields.exit_code = Some(1);
    let foreign_unobserved = ExecutionResult::from_fields(foreign_fields.clone());
    assert!(!foreign_unobserved.is_observed());
    assert_eq!(
        foreign_unobserved.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    struct ResultRunner(ExecutionResult);
    impl VerifierRunner for ResultRunner {
        fn run(&self, _plan: &InvocationPlan) -> ExecutionResult {
            self.0.clone()
        }
    }
    let runner = ResultRunner(foreign_unobserved.clone());
    let results = runner.run_all(std::slice::from_ref(&requested));
    assert_eq!(results.len(), 1);
    let foreign = &results[0];
    assert_eq!(
        foreign.plan, wrong_plan,
        "original foreign fields preserved"
    );
    assert_eq!(foreign.status, ExecutionStatus::Failure);
    assert_eq!(foreign.exit_code, Some(1));
    assert_eq!(foreign.stderr, "");
    assert_eq!(foreign.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        foreign.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );

    let report = execute_report(&bundle, &batch, &ResultRunner(foreign_unobserved.clone()));
    let row_result = report.obligations[0]
        .result
        .as_ref()
        .expect("row result attached");
    assert_eq!(row_result.plan, wrong_plan);
    assert_eq!(row_result.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        row_result.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert_eq!(
        check_slot(Some(row_result), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("foreign plan".into())
    );
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.backend == "smt" && failure.reason == "foreign plan" })
    );

    // Public-field edits cannot clear the private rejection.
    let mut edited = foreign.clone();
    edited.plan = requested.clone();
    edited.status = ExecutionStatus::Unsat;
    edited.stdout = "unsat".into();
    edited.exit_code = Some(0);
    edited.stderr = "restored".into();
    assert_eq!(edited.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        edited.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );

    // Intact observed same-subject/different-argv stays ForeignPlan even with
    // matching receipt equality.
    let same_subject_fields = fields_for(&wrong_plan, ExecutionStatus::Failure, "", None);
    let intact_foreign = unsafe {
        // SAFETY: this fixture seals the exact fields it constructed as an
        // intact observed external-runner refusal and claims `ObservedOnly`.
        ExecutionResult::from_observed_fields(same_subject_fields, ExecutionAuthority::ObservedOnly)
    };
    assert!(intact_foreign.is_observed());
    assert!(intact_foreign.observation_matches());
    let results = ResultRunner(intact_foreign).run_all(std::slice::from_ref(&requested));
    assert_eq!(results[0].plan, wrong_plan);
    assert_eq!(results[0].rejection_reason(), Some("foreign plan"));
    assert_eq!(
        results[0].certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );

    // Initially altered foreign returns stay rejected after fields are restored.
    let mut altered_fields = fields_for(&wrong_plan, ExecutionStatus::Failure, "", None);
    altered_fields.exit_code = Some(1);
    let mut initially_altered = unsafe {
        // SAFETY: this fixture seals the exact fields it constructed as an
        // observed foreign refusal and claims `ObservedOnly`.
        ExecutionResult::from_observed_fields(
            altered_fields.clone(),
            ExecutionAuthority::ObservedOnly,
        )
    };
    initially_altered.stderr = "tampered".into();
    let results = ResultRunner(initially_altered).run_all(std::slice::from_ref(&requested));
    let restored_source = &results[0];
    assert_eq!(restored_source.plan, wrong_plan);
    assert_eq!(restored_source.rejection_reason(), Some("foreign plan"));
    assert!(restored_source.is_observed());
    assert!(!restored_source.observation_matches());
    let mut restored = restored_source.clone();
    restored.stderr = String::new();
    assert!(restored.observation_matches());
    assert_eq!(restored.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        restored.certificate_for(0, &obligation),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );

    // Changed same-plan yields ExecutionChanged, not ForeignPlan.
    let changed_fields = fields_for(&requested, ExecutionStatus::Unsat, "sat", None);
    let mut changed = unsafe {
        // SAFETY: this fixture seals the exact fields it constructed as its
        // own observation and claims `ObservedOnly`.
        ExecutionResult::from_observed_fields(changed_fields, ExecutionAuthority::ObservedOnly)
    };
    changed.stdout = "unsat".into();
    let results = ResultRunner(changed.clone()).run_all(std::slice::from_ref(&requested));
    let changed_result = &results[0];
    assert_eq!(changed_result.rejection_reason(), None);
    assert_eq!(
        changed_result.certificate_for(0, &obligation),
        Err(TrustError::ExecutionChanged)
    );
    let changed_report = execute_report(&bundle, &batch, &ResultRunner(changed));
    let changed_row = changed_report.obligations[0]
        .result
        .as_ref()
        .expect("changed row");
    assert_eq!(changed_row.rejection_reason(), None);
    assert_eq!(
        check_slot(Some(changed_row), CommandKind::Smt, Some(0), &obligation),
        SlotCheck::WrongSlot("execution changed".into())
    );
    assert!(
        changed_report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.reason == "execution changed" })
    );

    // Preflight refuses the wrong-statement plan before invocation: the row
    // is an unobserved failure carrying the public refusal reason and no exit
    // code, while its original plan is preserved.
    let true_bundle = one_bundle("law");
    let origin = Origin::new("karpal-verify-tests", "law");
    let false_bundle = ObligationBundle::new("law", origin.clone()).with(defined_associativity(
        "law",
        origin,
        VerificationTier::External,
    ));
    let mut false_obligation = false_bundle.obligations()[0].clone();
    false_obligation.conclusion = Term::bool(false);
    let tool = fixture(
        &root,
        "smt-statement.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let mut real_batch = write_batch(&root.join("statement"), &true_bundle, &tool);
    real_batch
        .plans
        .retain(|plan| plan.kind == CommandKind::Smt);
    let real_plan = real_batch
        .plan(CommandKind::Smt, 0)
        .expect("real SMT plan")
        .clone();
    let wrong_subject_report = execute_report(
        &ObligationBundle::new("law", Origin::new("karpal-verify-tests", "false"))
            .with(false_obligation.clone()),
        &real_batch,
        &LocalProcessRunner::new(),
    );
    let wrong_row = wrong_subject_report.obligations[0]
        .result
        .as_ref()
        .expect("wrong-subject row");
    // Preflight refuses the wrong-statement plan before invocation.
    assert!(!wrong_row.is_observed());
    assert_eq!(wrong_row.status, ExecutionStatus::Failure);
    assert_eq!(wrong_row.exit_code, None);
    assert_eq!(wrong_row.plan, real_plan);
    assert_eq!(wrong_row.rejection_reason(), Some("statement"));
    assert_eq!(
        wrong_row.certificate_for(0, &false_obligation),
        Err(TrustError::Rejected {
            reason: "statement".into()
        })
    );
    assert_eq!(
        check_slot(
            Some(wrong_row),
            CommandKind::Smt,
            Some(0),
            &false_obligation
        ),
        SlotCheck::WrongSlot("statement".into())
    );
    let mut cleared = wrong_row.clone();
    cleared.stderr = "public edit".into();
    assert_eq!(cleared.rejection_reason(), Some("statement"));
    assert_eq!(
        cleared.certificate_for(0, &false_obligation),
        Err(TrustError::Rejected {
            reason: "statement".into()
        })
    );
}

#[cfg(feature = "amari")]
#[test]
fn amari_promotion_uses_requested_position_and_obligation() {
    let root = temp_dir("amari-position");
    let bundle = two_bundle(["a", "b"], VerificationTier::Emergent);
    let obligation_a = bundle.obligations()[0].clone();
    let obligation_b = bundle.obligations()[1].clone();
    let tool = fixture(
        &root,
        "smt-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let batch = write_batch(&root, &bundle, &tool);
    let result_a =
        LocalProcessRunner::new().run(batch.plan(CommandKind::Smt, 0).expect("row 0 SMT plan"));
    let result_b =
        LocalProcessRunner::new().run(batch.plan(CommandKind::Smt, 1).expect("row 1 SMT plan"));
    common::execution::assert_smt(
        &result_a,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "amari row 0 control",
    );
    common::execution::assert_smt(
        &result_b,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "amari row 1 control",
    );
    assert!(matches!(
        check_slot(Some(&result_a), CommandKind::Smt, Some(0), &obligation_a),
        SlotCheck::Certified(_)
    ));
    assert!(matches!(
        check_slot(Some(&result_b), CommandKind::Smt, Some(1), &obligation_b),
        SlotCheck::Certified(_)
    ));

    let external = VerificationReport {
        bundle_name: "external".into(),
        root: "target/external".into(),
        obligations: vec![
            report_row(0, "a", &obligation_a, Some(result_a.clone())),
            report_row(1, "b", &obligation_b, Some(result_b.clone())),
        ],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let matching = karpal_verify::three_tier_report(&bundle, &[], Some(&external));
    assert_eq!(
        matching
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![Some(true), Some(true)]
    );
    assert_eq!(matching.verified_count(), 2);
    assert_eq!(matching.external_count(), 2);

    let reordered_bundle = ObligationBundle::new("two", Origin::new("karpal-verify-tests", "two"))
        .with(obligation_b.clone())
        .with(obligation_a.clone());
    let reordered = karpal_verify::three_tier_report(&reordered_bundle, &[], Some(&external));
    assert_eq!(
        reordered
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![Some(false), Some(false)]
    );
    assert_eq!(reordered.verified_count(), 0);

    let sorted_external = VerificationReport {
        obligations: vec![
            report_row(1, "b", &obligation_b, Some(result_b.clone())),
            report_row(0, "a", &obligation_a, Some(result_a.clone())),
        ],
        ..external.clone()
    };
    let sorted = karpal_verify::three_tier_report(&bundle, &[], Some(&sorted_external));
    assert_eq!(
        sorted
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![Some(true), Some(true)]
    );

    let sparse_external = VerificationReport {
        obligations: vec![report_row(1, "b", &obligation_b, Some(result_b.clone()))],
        ..external.clone()
    };
    let sparse = karpal_verify::three_tier_report(&bundle, &[], Some(&sparse_external));
    assert_eq!(
        sparse
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![None, Some(true)]
    );

    let duplicate_one = VerificationReport {
        obligations: vec![
            report_row(1, "b", &obligation_b, Some(result_b.clone())),
            report_row(1, "b", &obligation_b, Some(result_b.clone())),
        ],
        ..external.clone()
    };
    let duplicate = karpal_verify::three_tier_report(&bundle, &[], Some(&duplicate_one));
    assert_eq!(
        duplicate
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![None, Some(false)]
    );

    let empty_external = VerificationReport {
        obligations: Vec::new(),
        ..external.clone()
    };
    let zero = karpal_verify::three_tier_report(&bundle, &[], Some(&empty_external));
    assert_eq!(
        zero.obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![None, None]
    );

    // Same digest at a different position, relabelled to the requested ID,
    // still fails because the bound position does not match.
    let duplicate_bundle = ObligationBundle::new("same", Origin::new("karpal-verify-tests", "two"))
        .with(obligation_a.clone())
        .with(obligation_a.clone());
    let relabelled = VerificationReport {
        obligations: vec![report_row(1, "a", &obligation_a, Some(result_a.clone()))],
        ..external.clone()
    };
    let relabelled_report =
        karpal_verify::three_tier_report(&duplicate_bundle, &[], Some(&relabelled));
    assert_eq!(
        relabelled_report
            .obligations
            .iter()
            .map(|row| row.external_success)
            .collect::<Vec<_>>(),
        vec![None, Some(false)]
    );

    // Wrong candidate NAME metadata is irrelevant when requested evidence is
    // intact; candidate obligation/name metadata and bare certificates are not
    // evidence on their own.
    let wrong_name = VerificationReport {
        obligations: vec![report_row(
            0,
            "not-the-requested-name",
            &obligation_b,
            Some(result_a.clone()),
        )],
        ..external.clone()
    };
    let promoted =
        karpal_verify::three_tier_report(&two_single(&obligation_a), &[], Some(&wrong_name));
    assert_eq!(promoted.obligations[0].external_success, Some(true));
    assert_eq!(promoted.verified_count(), 1);

    let bare_certificate = VerificationReport {
        obligations: vec![ObligationReport {
            certificate: Some(karpal_verify::Certificate::new("smtlib2", "law", "witness")),
            ..report_row(0, "a", &obligation_a, None)
        }],
        ..external.clone()
    };
    let bare =
        karpal_verify::three_tier_report(&two_single(&obligation_a), &[], Some(&bare_certificate));
    assert_eq!(bare.obligations[0].external_success, Some(false));
    assert_eq!(bare.verified_count(), 0);

    // Emergent same-name same-index true-to-false nonpromotion.
    let true_ob = defined_associativity(
        "same",
        Origin::new("karpal-verify-tests", "amari-same"),
        VerificationTier::Emergent,
    );
    let mut false_ob = true_ob.clone();
    false_ob.conclusion = Term::bool(false);
    let true_bundle =
        ObligationBundle::new("same", Origin::new("karpal-verify-tests", "amari-same"))
            .with(true_ob.clone());
    let false_bundle =
        ObligationBundle::new("same", Origin::new("karpal-verify-tests", "amari-same"))
            .with(false_ob.clone());
    let true_root = root.join("same-name");
    let batch = write_batch(&true_root, &true_bundle, &tool);
    let true_plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("true SMT plan")
        .clone();
    let true_result = LocalProcessRunner::new().run(&true_plan);
    common::execution::assert_smt(
        &true_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "amari true subject control",
    );
    common::execution::assert_trusted_success(&true_result, "amari true subject control");
    assert!(
        true_result
            .certificate_for(0, &true_ob)
            .expect("true statement")
            .is_some()
    );
    let same_name_report = VerificationReport {
        bundle_name: "same".into(),
        root: "target/same".into(),
        obligations: vec![report_row(0, "same", &true_ob, Some(true_result.clone()))],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let candidate_verified =
        karpal_verify::three_tier_report(&true_bundle, &[], Some(&same_name_report));
    assert_eq!(
        candidate_verified.obligations[0].external_success,
        Some(true),
        "untouched candidate true obligation succeeds for itself"
    );
    assert_eq!(candidate_verified.verified_count(), 1);
    let nonpromoted = karpal_verify::three_tier_report(&false_bundle, &[], Some(&same_name_report));
    assert_eq!(nonpromoted.obligations[0].external_success, Some(false));
    assert_eq!(nonpromoted.verified_count(), 0);
    assert_eq!(
        nonpromoted.obligations[0].evidence_tier,
        VerificationTier::Emergent
    );

    // Changed-receipt nonpromotion: same requested name/index, but the
    // observed result's public fields no longer match its receipt.
    let mut changed_receipt = true_result;
    changed_receipt.stdout = "changed".into();
    assert!(!changed_receipt.observation_matches());
    assert_eq!(
        changed_receipt.certificate_for(0, &true_ob),
        Err(TrustError::ExecutionChanged)
    );
    let changed_report = VerificationReport {
        bundle_name: "same".into(),
        root: "target/same-changed".into(),
        obligations: vec![report_row(0, "same", &true_ob, Some(changed_receipt))],
        lean_module: None,
        additional_failures: Vec::new(),
    };
    let changed = karpal_verify::three_tier_report(&true_bundle, &[], Some(&changed_report));
    assert_eq!(changed.obligations[0].external_success, Some(false));
    assert_eq!(changed.verified_count(), 0);
    assert_eq!(
        changed.obligations[0].evidence_tier,
        VerificationTier::Emergent
    );
}

#[cfg(feature = "amari")]
fn two_single(obligation: &Obligation) -> ObligationBundle {
    ObligationBundle::new("single", Origin::new("karpal-verify-tests", "two"))
        .with(obligation.clone())
}

#[test]
fn external_runner_public_api_witness_compiles() {
    struct PublicApiRunner;

    impl VerifierRunner for PublicApiRunner {
        fn run(&self, plan: &InvocationPlan) -> ExecutionResult {
            let fields = ExecutionResultFields {
                plan: plan.clone(),
                status: ExecutionStatus::Unsat,
                stdout: "unsat".into(),
                stderr: String::new(),
                exit_code: Some(0),
                backend_version: Some("external 1".into()),
                smt_output: Some(parse_smt_output("unsat", "")),
                lean_output: None,
                artifact_digest_at_execution: plan
                    .binding
                    .as_ref()
                    .and_then(|binding| binding.input_digests().first().cloned()),
                output_truncated: false,
            };
            // SAFETY: this downstream fixture runner returns the exact fields
            // of its own decision and claims only `ObservedOnly` authority,
            // never `CheckingInvocation`.
            unsafe {
                ExecutionResult::from_observed_fields(fields, ExecutionAuthority::ObservedOnly)
            }
        }
    }

    let obligation = defined_associativity(
        "law",
        Origin::new("karpal-verify-tests", "api"),
        VerificationTier::External,
    );
    let bundle = ObligationBundle::new("api", Origin::new("karpal-verify-tests", "api"))
        .with(obligation.clone());
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(temp_dir("api").join("dry")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts");
    let plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();
    let result = PublicApiRunner.run(&plan);
    assert!(result.is_observed());
    assert!(result.observation_matches());
    assert_eq!(result.authority(), ExecutionAuthority::ObservedOnly);
    assert_eq!(result.rejection_reason(), None);
    assert_eq!(result.plan, plan);
    assert_eq!(result.status, ExecutionStatus::Unsat);
    assert_eq!(result.fields().stdout, "unsat");
    assert_eq!(
        result.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );

    let safe_fields = fields_for(&plan, ExecutionStatus::Unsat, "unsat", None);
    let safe = ExecutionResult::from_fields(safe_fields);
    assert!(!safe.is_observed());
    assert_eq!(
        safe.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );
}

#[test]
fn existing_transcript_and_serialization_regressions_remain() {
    let root = temp_dir("transcript-regressions");
    let bundle = one_bundle("law");
    let obligation = bundle.obligations()[0].clone();
    let batch = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("dry")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry run artifacts");
    let plan = batch.plan(CommandKind::Smt, 0).expect("SMT plan").clone();

    // Parser/cache/status mutants still fail trusted-success after receipt
    // integrity passes.
    let stale_cache = ExecutionResult::from_fields(ExecutionResultFields {
        plan: plan.clone(),
        status: ExecutionStatus::Unsat,
        stdout: "unsat".into(),
        stderr: String::new(),
        exit_code: Some(0),
        backend_version: None,
        smt_output: Some(parse_smt_output("sat", "")),
        lean_output: None,
        artifact_digest_at_execution: plan
            .binding
            .as_ref()
            .and_then(|binding| binding.input_digests().first().cloned()),
        output_truncated: false,
    });
    assert!(!stale_cache.is_trusted_success());

    let status_mismatch = ExecutionResult::from_fields(ExecutionResultFields {
        status: ExecutionStatus::Failure,
        ..stale_cache.fields()
    });
    assert!(!status_mismatch.is_trusted_success());

    let truncated_synthetic = ExecutionResult::from_fields(ExecutionResultFields {
        status: ExecutionStatus::Unsat,
        smt_output: Some(parse_smt_output("unsat", "")),
        output_truncated: true,
        ..stale_cache.fields()
    });
    assert!(!truncated_synthetic.is_trusted_success());
    assert_eq!(
        truncated_synthetic.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    // Bound local truncated result is NotChecking, not Ok(None).
    let truncated_root = temp_dir("matrix-truncated");
    let zeros = truncated_root.join("evidence").join("zeros");
    let truncated_tool = guarded_fixture(
        &truncated_root,
        "smt-trunc.sh",
        vec![
            common::sh::Statement::Emit {
                value: common::sh::Value::Lit("unsat\n".into()),
                newline: false,
                stderr: false,
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Head)
                    .lit("-c")
                    .lit("4500000")
                    .device(common::sh::Device::DevZero)
                    .stdout(&zeros),
            ),
            common::sh::Statement::Assert {
                predicate: common::sh::Predicate::FileByteCount {
                    path: zeros.clone(),
                    count: 4_500_000,
                },
                message: "head byte count mismatch".into(),
            },
            common::sh::Statement::Run(
                common::sh::CommandInvocation::new(common::sh::CommandName::Tr)
                    .lit("\\0")
                    .lit(" ")
                    .stdin(&zeros),
            ),
        ],
    );
    let truncated_batch = write_batch(&truncated_root, &bundle, &truncated_tool);
    let truncated_plan = truncated_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let truncated_local = LocalProcessRunner::new().run(&truncated_plan);
    assert_eq!(truncated_local.exit_code, Some(0));
    common::execution::assert_exact_stdout(
        &truncated_local,
        &capped_smt_stdout(),
        "matrix truncated stdout",
    );
    common::execution::assert_exact_stderr(&truncated_local, "", "matrix truncated stderr");
    assert_eq!(truncated_local.status, ExecutionStatus::Failure);
    assert!(truncated_local.output_truncated);
    assert_eq!(
        truncated_local.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );
    let produced = fs::read(&zeros).expect("zeros exact bytes readable");
    assert_eq!(produced.len(), 4_500_000, "zeros exact length");
    assert!(produced.iter().all(|b| *b == 0), "zeros exact bytes");
    assert_probe_evidence(&truncated_root, "smt-trunc.sh", &truncated_local);

    // Valid complete SMT Sat/Unknown checking outcome is the intended Ok(None)
    // classification control.
    for stdout in ["sat", "unknown"] {
        let ok_root = temp_dir("matrix-sat-unknown");
        let answer_body = if stdout == "sat" {
            "cat \"$1\" > /dev/null || exit $?\nprintf 'sat\\n'\nexit 0\n"
        } else {
            "cat \"$1\" > /dev/null || exit $?\nprintf 'unknown\\n'\nexit 0\n"
        };
        let ok_tool = fixture(&ok_root, "smt-answer.sh", answer_body);
        let ok_batch = write_batch(&ok_root, &bundle, &ok_tool);
        let ok_plan = ok_batch
            .plan(CommandKind::Smt, 0)
            .expect("SMT plan")
            .clone();
        let answer = LocalProcessRunner::new().run(&ok_plan);
        let expected_status = if stdout == "sat" {
            ExecutionStatus::Sat
        } else {
            ExecutionStatus::Unknown
        };
        let expected_stdout = format!("{stdout}\n");
        common::execution::assert_smt(
            &answer,
            expected_status,
            &expected_stdout,
            "matrix sat/unknown control",
        );
        assert_eq!(answer.authority(), ExecutionAuthority::CheckingInvocation);
        assert_eq!(
            answer.certificate_for(0, &obligation),
            Ok(None),
            "{stdout} is a genuine checking outcome with no certificate"
        );
        assert_eq!(
            check_slot(Some(&answer), CommandKind::Smt, Some(0), &obligation),
            SlotCheck::Untrusted
        );
    }

    // Pre-spawn rewritten artifact: NotChecking and no execution.
    let rewritten_root = temp_dir("matrix-rewritten");
    let marker = rewritten_root.join("marker");
    let rewritten_tool = fixture(
        &rewritten_root,
        "smt-ok.sh",
        "touch \"${0%/*}/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let rewritten_batch = write_batch(&rewritten_root, &bundle, &rewritten_tool);
    let rewritten_plan = rewritten_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let record = rewritten_batch
        .record(karpal_verify::ArtifactKind::Smt, 0)
        .expect("SMT record");
    fs::write(&record.path, "; rewritten\n").expect("artifact rewritten");
    let rewritten = LocalProcessRunner::new().run(&rewritten_plan);
    assert_eq!(rewritten.status, ExecutionStatus::Failure);
    assert_eq!(rewritten.exit_code, None);
    assert_eq!(rewritten.stdout, "");
    assert!(rewritten.stderr.contains("artifact changed after export"));
    assert!(!marker.exists());
    assert_eq!(
        rewritten.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );

    // Local failed check: NotChecking when no checking authority.
    let failed_root = temp_dir("matrix-failed");
    let failed_tool = fixture(
        &failed_root,
        "smt-fail.sh",
        "fx() { echo \"fixture-failure: $1\" >&2; exit 97; }\nprintf 'unsat\\n' || fx printf\nexit 1\n",
    );
    let failed_batch = write_batch(&failed_root, &bundle, &failed_tool);
    let failed_plan = failed_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let failed = LocalProcessRunner::new().run(&failed_plan);
    common::execution::assert_process_failure(
        &failed,
        1,
        "unsat\n",
        ExecutionStatus::Failure,
        "matrix failed process",
    );
    assert_eq!(
        failed.certificate_for(0, &obligation),
        Err(TrustError::NotChecking)
    );

    // Safe edits on independent inputs can certify; a post-observation edit is
    // ExecutionChanged. And an unobserved synthetic unbound result is
    // Unobserved while a real unbound invocation is Unbound.
    let success_root = temp_dir("matrix-success");
    let success_tool = fixture(
        &success_root,
        "smt-ok.sh",
        "cat \"$1\" > /dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n",
    );
    let success_batch = write_batch(&success_root, &bundle, &success_tool);
    let success_plan = success_batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan")
        .clone();
    let success = LocalProcessRunner::new().run(&success_plan);
    common::execution::assert_smt(
        &success,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "matrix success control",
    );
    common::execution::assert_trusted_success(&success, "matrix success control");
    assert!(
        success
            .certificate_for(0, &obligation)
            .expect("bound")
            .is_some()
    );
    let mut post_edit = success.clone();
    post_edit.stdout.push(' ');
    assert_eq!(
        post_edit.certificate_for(0, &obligation),
        Err(TrustError::ExecutionChanged)
    );

    let unbound_synthetic = ExecutionResult::from_fields(ExecutionResultFields {
        plan: InvocationPlan {
            kind: CommandKind::Smt,
            executable: "tool".into(),
            args: Vec::new(),
            working_directory: None,
            input_files: Vec::new(),
            obligation_id: Some(0),
            binding: None,
        },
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
    assert_eq!(
        unbound_synthetic.certificate_for(0, &obligation),
        Err(TrustError::Unobserved)
    );

    // Serialization still distinguishes failed/unrun and renders rechecked
    // rows deterministically.
    let dry = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(root.join("dry-serialization")),
        "KarpalVerify",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("dry artifacts");
    let dry_report = execute_report(&bundle, &dry, &DryRunner);
    let json = dry_report.obligations[0].to_json();
    assert!(json.contains("\"status\":\"dryrun\""));
    assert!(json.contains("\"trusted\":false"));
}
