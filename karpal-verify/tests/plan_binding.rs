// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

#![cfg(feature = "std")]

mod common;
#[cfg(unix)]
use common::sh;

#[cfg(unix)]
fn legacy_tool(script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = sh::fixture_tool_path("legacy_tool");
    std::fs::write(&path, format!("#!/bin/sh\n{script}")).expect("legacy tool write");
    let mut permissions = std::fs::metadata(&path)
        .expect("legacy tool metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&path, permissions).expect("legacy tool chmod");
    path
}

use std::fs;

#[cfg(unix)]
use karpal_verify::{ArtifactError, HasIdentity, LocalProcessRunner};
use karpal_verify::{
    ArtifactKind, ArtifactLayout, CommandKind, ExecutionResult, ExecutionResultFields,
    ExecutionStatus, InvocationError, InvocationPlan, LeanConfig, LeanDriver, Obligation,
    ObligationBundle, ObligationReport, Origin, Parameter, SmtConfig, Sort, SymbolDeclaration,
    Term, TrustError, VerificationTier, VerifierRunner, dry_run_bundle_artifacts, execute_report,
    hash::sha256_hex, parse_lean_output, parse_smt_output, write_bundle_artifacts,
};

fn digest(obligation: &Obligation) -> String {
    sha256_hex(obligation.canonical().as_bytes())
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

fn one_obligation_bundle(name: &str) -> ObligationBundle {
    let origin = Origin::new("karpal-verify", name);
    ObligationBundle::new(name, origin.clone()).with(defined_associativity(name, origin))
}

fn two_row_bundle() -> ObligationBundle {
    let origin = || Origin::new("karpal-verify", "plan_binding");
    ObligationBundle::new("two_rows", origin())
        .with(defined_associativity("alpha", origin()))
        .with(defined_associativity("beta", origin()))
}

#[cfg(unix)]
fn truth_bundle(name: &str, value: bool) -> ObligationBundle {
    let origin = Origin::new("karpal-verify", name);
    ObligationBundle::new(name, origin.clone()).with(Obligation::for_property::<HasIdentity>(
        name,
        origin,
        VerificationTier::External,
        Term::bool(value),
    ))
}

fn temp_root(label: &str) -> common::fixture::OwnedFixtureDir {
    let pid = std::process::id();
    common::fixture::claim_unique("plan_binding", |id| {
        let base = format!("karpal_verify_plan_binding_{label}_{pid}");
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
    bundle: &ObligationBundle,
    root: &std::path::Path,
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
const SMT_OK: &str = "cat \"$1\" >/dev/null || exit $?\nprintf 'unsat\\n'\nexit 0\n";
#[cfg(unix)]
const LEAN_OK: &str = "cat \"$1\" >/dev/null || exit $?\nexit 0\n";
#[cfg(unix)]
const KANI_OK: &str =
    "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n";

#[test]
fn plans_carry_statement_and_artifact_digests() {
    let origin = || Origin::new("karpal-core", "Monoid for Sum<i32>");
    let bundle = ObligationBundle::new("sum_monoid", origin())
        .with(defined_associativity("associativity", origin()))
        .with(defined_associativity("left_identity", origin()))
        .with(defined_associativity("right_identity", origin()));
    let root = temp_root("digests");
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
        let binding = plan.binding.as_ref().expect("plan is bound");
        match plan.kind {
            CommandKind::Smt | CommandKind::Kani => {
                let id = plan.obligation_id.expect("plan carries obligation id");
                let obligation = &bundle.obligations()[id];
                assert_eq!(binding.backend(), plan.kind);
                assert_eq!(binding.position(), Some(id));
                assert_eq!(binding.statement_digests(), [digest(obligation)].as_slice());
                let bytes = fs::read(&plan.input_files[0]).expect("artifact should be readable");
                assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
                smt_or_kani += 1;
            }
            CommandKind::Lean => {
                assert_eq!(binding.backend(), CommandKind::Lean);
                assert_eq!(binding.position(), None);
                let expected = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
                assert_eq!(binding.statement_digests(), expected.as_slice());
                let source = fs::read(&plan.input_files[0])
                    .expect("lean module artifact should be readable");
                assert_eq!(binding.input_digests(), [sha256_hex(&source)].as_slice());
                lean_plans += 1;
            }
        }
    }
    assert_eq!(
        smt_or_kani, 6,
        "three SMT plans and three Kani plans expected"
    );
    assert_eq!(lean_plans, 1);
}

#[test]
fn the_binding_records_the_written_bytes_and_the_position() {
    let bundle = two_row_bundle();
    let expected_theorems = vec![
        digest(&bundle.obligations()[0]),
        digest(&bundle.obligations()[1]),
    ];
    for driver in [LeanDriver::Direct, LeanDriver::LakeEnv] {
        let label = match driver {
            LeanDriver::Direct => "direct",
            LeanDriver::LakeEnv => "lake_env",
            LeanDriver::LakeBuild => "lake_build",
        };
        let root = temp_root(&format!("records_{label}"));
        let layout = ArtifactLayout::new(&root);
        let lean_config = LeanConfig::default().with_driver(driver);
        let batch = write_bundle_artifacts(
            &bundle,
            &layout,
            "TwoRows",
            &SmtConfig::default(),
            &lean_config,
        )
        .expect("artifacts should be written");

        let mut smt_or_kani = 0usize;
        let mut lean_plans = 0usize;
        for plan in &batch.plans {
            let binding = plan.binding.as_ref().expect("plan is bound");
            match plan.kind {
                CommandKind::Smt | CommandKind::Kani => {
                    let id = plan.obligation_id.expect("plan carries obligation id");
                    assert_eq!(binding.backend(), plan.kind);
                    assert_eq!(binding.position(), Some(id));
                    assert_eq!(
                        binding.statement_digests(),
                        [digest(&bundle.obligations()[id])].as_slice()
                    );
                    let bytes =
                        fs::read(&plan.input_files[0]).expect("artifact should be readable");
                    assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
                    smt_or_kani += 1;
                }
                CommandKind::Lean => {
                    assert_eq!(binding.backend(), CommandKind::Lean);
                    assert_eq!(binding.position(), None);
                    assert_eq!(
                        binding.statement_digests(),
                        expected_theorems.as_slice(),
                        "the module binding lists theorem digests in bundle order"
                    );
                    let module_bytes =
                        fs::read(&plan.input_files[0]).expect("lean module should be readable");
                    assert_eq!(
                        binding.input_digests()[0],
                        sha256_hex(&module_bytes),
                        "module digest is the first input digest"
                    );
                    match driver {
                        LeanDriver::Direct => assert_eq!(binding.input_digests().len(), 1),
                        LeanDriver::LakeEnv => {
                            assert_eq!(binding.input_digests().len(), 3);
                            let lakefile = fs::read(&plan.input_files[1])
                                .expect("lakefile should be readable");
                            let toolchain = fs::read(&plan.input_files[2])
                                .expect("lean-toolchain should be readable");
                            assert_eq!(binding.input_digests()[1], sha256_hex(&lakefile));
                            assert_eq!(binding.input_digests()[2], sha256_hex(&toolchain));
                        }
                        LeanDriver::LakeBuild => unreachable!("LakeBuild cannot bind"),
                    }
                    lean_plans += 1;
                }
            }
        }
        assert_eq!(smt_or_kani, 4, "two SMT and two Kani plans expected");
        assert_eq!(lean_plans, 1);

        let dry = dry_run_bundle_artifacts(
            &bundle,
            &ArtifactLayout::new(root.join("dry")),
            "TwoRows",
            &SmtConfig::default(),
            &lean_config,
        )
        .expect("dry run artifacts should be created");
        assert_eq!(dry.plans.len(), batch.plans.len());
        for (written, planned) in batch.plans.iter().zip(&dry.plans) {
            assert_eq!(written.kind, planned.kind);
            assert_eq!(written.obligation_id, planned.obligation_id);
            assert_eq!(
                planned.binding, written.binding,
                "dry run must bind the bytes it would write"
            );
        }
    }
}

#[test]
fn a_binding_cannot_be_built_by_a_caller() {
    // The struct literal below compiles with binding: None, but a caller cannot
    // construct a PlanBinding at all (see the compile_fail doc test on
    // PlanBinding in command.rs).
    let plan = InvocationPlan {
        kind: CommandKind::Smt,
        executable: "z3".into(),
        args: Vec::new(),
        working_directory: None,
        input_files: Vec::new(),
        obligation_id: None,
        binding: None,
    };
    assert_eq!(plan.binding, None);
}

#[test]
fn a_hand_built_plan_certifies_nothing() {
    let obligation = Obligation::associativity(
        "law",
        Origin::new("karpal-verify", "plan_binding"),
        Sort::Int,
        "combine",
    );
    for kind in [CommandKind::Smt, CommandKind::Lean, CommandKind::Kani] {
        let plan = InvocationPlan {
            kind,
            executable: "tool".into(),
            args: vec!["input".into()],
            working_directory: None,
            input_files: vec!["input".into()],
            obligation_id: Some(0),
            binding: None,
        };
        let (status, stdout, smt_output, lean_output) = match kind {
            CommandKind::Smt => (
                ExecutionStatus::Unsat,
                "unsat",
                Some(parse_smt_output("unsat", "")),
                None,
            ),
            CommandKind::Lean => (
                ExecutionStatus::Success,
                "",
                None,
                Some(parse_lean_output("", "")),
            ),
            CommandKind::Kani => (
                ExecutionStatus::Success,
                "VERIFICATION:- SUCCESSFUL",
                None,
                None,
            ),
        };
        let result = ExecutionResult::from_fields(ExecutionResultFields {
            plan,
            status,
            stdout: stdout.into(),
            stderr: String::new(),
            exit_code: Some(0),
            backend_version: None,
            smt_output,
            lean_output,
            artifact_digest_at_execution: None,
            output_truncated: false,
        });
        assert!(
            result.is_trusted_success(),
            "{kind:?} transcript should be trusted"
        );
        assert_eq!(
            result.certificate_for(0, &obligation),
            Err(TrustError::Unobserved),
            "{kind:?} synthetic unbound plan is unobserved and certifies nothing"
        );
        let report = ObligationReport {
            obligation_id: 0,
            obligation: obligation.clone(),
            obligation_name: "law".into(),
            summary: obligation.summary(),
            artifact_path: None,
            lean_theorem_ref: None,
            lean_diagnostics: Vec::new(),
            result: Some(result),
            certificate: None,
            kani_result: None,
            kani_certificate: None,
            lean_certificate: None,
        };
        assert!(
            !report.succeeded(),
            "{kind:?} unbound row must not be promoted by succeeded()"
        );
    }
}

#[cfg(unix)]
#[test]
fn certificate_for_matches_the_position_not_membership() {
    let bundle = two_row_bundle();
    let root = temp_root("position_not_membership");
    let batch = fixture_batch(&bundle, &root, "TwoRows", SMT_OK, LEAN_OK, KANI_OK);
    let alpha = &bundle.obligations()[0];
    let beta = &bundle.obligations()[1];

    let lean_plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    let lean_result = LocalProcessRunner::new().run(&lean_plan);
    common::execution::assert_lean_stdout(&lean_result, "", "plan binding Lean control");
    common::execution::assert_trusted_success(&lean_result, "plan binding Lean control");
    assert!(matches!(
        lean_result.certificate_for(1, alpha),
        Err(TrustError::Mismatch { .. })
    ));
    assert!(matches!(
        lean_result.certificate_for(2, alpha),
        Err(TrustError::Mismatch { .. })
    ));
    let cert = lean_result
        .certificate_for(0, alpha)
        .expect("alpha at position 0 should not error")
        .expect("alpha at position 0 should receive a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(digest(alpha).as_str())
    );
    assert!(
        cert.witness_ref.ends_with(":0"),
        "module witness should carry the theorem index: {}",
        cert.witness_ref
    );

    let beta_plan = batch
        .plan(CommandKind::Smt, 1)
        .expect("SMT plan for beta should exist")
        .clone();
    let smt_result = LocalProcessRunner::new().run(&beta_plan);
    common::execution::assert_smt(
        &smt_result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "plan binding SMT control",
    );
    assert!(matches!(
        smt_result.certificate_for(0, beta),
        Err(TrustError::Mismatch { .. })
    ));
    assert!(
        smt_result
            .certificate_for(1, beta)
            .expect("beta at position 1 should not error")
            .is_some()
    );
}

#[cfg(unix)]
#[test]
fn a_bound_plan_whose_kind_was_edited_is_refused() {
    let bundle = one_obligation_bundle("law");
    let root = temp_root("edited_kind");
    let batch = fixture_batch(&bundle, &root, "One", SMT_OK, LEAN_OK, KANI_OK);
    let smt_plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    let mut result = LocalProcessRunner::new().run(&smt_plan);
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "edited kind SMT control",
    );
    assert_eq!(
        result.status,
        ExecutionStatus::Unsat,
        "fixture SMT control must execute successfully: {}",
        result.stderr
    );
    assert_eq!(result.exit_code, Some(0));
    assert_eq!(result.stdout, "unsat\n");
    assert!(result.is_trusted_success());
    assert!(
        result
            .certificate_for(0, &bundle.obligations()[0])
            .expect("bound statement should not error")
            .is_some(),
        "intended checking control must certify before the kind edit"
    );
    result.plan.kind = CommandKind::Lean;
    assert_eq!(
        result.certificate_for(0, &bundle.obligations()[0]),
        Err(TrustError::ExecutionChanged),
        "a post-observation kind edit breaks the receipt before backend checks"
    );
}

#[cfg(unix)]
#[test]
fn an_extra_argument_naming_the_input_is_refused() {
    let _data = sh::acquire();
    let root = temp_root("extra_argument");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
    let tool = tool.to_str().expect("fixture path is UTF-8");
    // The admitted -smt2 production puts the checked input at index 1;
    // injecting the same path there keeps the checked input last and makes
    // index 1 the offending argument.
    let smt = SmtConfig::new(tool).with_arg("-smt2");
    let bundle = one_obligation_bundle("x");
    let layout = ArtifactLayout::new(&root);
    let batch = write_bundle_artifacts(&bundle, &layout, "One", &smt, &LeanConfig::default())
        .expect("artifacts should be written");
    let mut plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    assert_eq!(plan.args.len(), 2);
    plan.args
        .insert(plan.args.len() - 1, plan.input_files[0].clone());
    assert_eq!(plan.args.len(), 3);

    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(
        result.stderr,
        "ambiguous input: argument 1 also names the checked input"
    );
    assert!(!marker.exists(), "the fixture must never have been spawned");
    sh::cleanup();
}

#[cfg(unix)]
#[test]
fn a_different_script_passed_as_an_extra_argument_is_refused() {
    let _data = sh::acquire();
    let root = temp_root("different_extra_argument");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
    let tool = tool.to_str().expect("fixture path is UTF-8");
    let smt = SmtConfig::new(tool).with_arg("-smt2");
    let true_batch = write_bundle_artifacts(
        &truth_bundle("true_goal", true),
        &ArtifactLayout::new(root.join("true")),
        "TrueGoal",
        &smt,
        &LeanConfig::default(),
    )
    .expect("true artifacts should be written");
    let false_batch = write_bundle_artifacts(
        &truth_bundle("false_goal", false),
        &ArtifactLayout::new(root.join("false")),
        "FalseGoal",
        &smt,
        &LeanConfig::default(),
    )
    .expect("false artifacts should be written");
    let true_script = true_batch
        .plan(CommandKind::Smt, 0)
        .expect("true SMT plan should exist")
        .input_files[0]
        .clone();
    let mut plan = false_batch
        .plan(CommandKind::Smt, 0)
        .expect("false SMT plan should exist")
        .clone();
    assert_ne!(
        fs::read(&true_script).expect("true script should be readable"),
        fs::read(&plan.input_files[0]).expect("false script should be readable"),
        "the true and false scripts must have different bytes"
    );
    let copy = root.join("true_copy.smt2");
    fs::copy(&true_script, &copy).expect("true script copy should succeed");
    assert_eq!(plan.args.len(), 2);
    plan.args.insert(
        plan.args.len() - 1,
        copy.to_str().expect("copy path is UTF-8").into(),
    );
    assert_eq!(plan.args.len(), 3);

    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(
        result.stderr,
        format!("unexpected file argument 1: {}", copy.display())
    );
    assert!(!marker.exists(), "the fixture must never have been spawned");
    sh::cleanup();
}

#[cfg(unix)]
#[test]
fn a_displaced_input_is_refused() {
    let _data = sh::acquire();
    let root = temp_root("displaced_input");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
    let tool = tool.to_str().expect("fixture path is UTF-8");
    let smt = SmtConfig::new(tool).with_arg("-smt2");
    let bundle = one_obligation_bundle("x");
    let layout = ArtifactLayout::new(&root);
    let batch = write_bundle_artifacts(&bundle, &layout, "One", &smt, &LeanConfig::default())
        .expect("artifacts should be written");
    let mut plan = batch
        .plan(CommandKind::Smt, 0)
        .expect("SMT plan should exist")
        .clone();
    assert_eq!(plan.args.len(), 2);
    plan.args.rotate_left(1);

    let result = LocalProcessRunner::new().run(&plan);
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stderr, "the input is not the last argument");
    assert!(!marker.exists(), "the fixture must never have been spawned");
    sh::cleanup();
}

#[cfg(unix)]
#[test]
fn project_inputs_are_hashed_against_the_binding() {
    let _data = sh::acquire();
    let root = temp_root("project_inputs");
    let tool = legacy_tool(
        "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ncase \"$1\" in --version|-version) exit 0;; esac\ntouch \"$root/marker\" || exit $?\nexit 0\n",
    );
    let marker = tool.with_file_name("marker");
    let tool = tool.to_str().expect("fixture path is UTF-8");
    let bundle = one_obligation_bundle("x");
    let layout = ArtifactLayout::new(&root);
    let lean = LeanConfig::default()
        .with_driver(LeanDriver::LakeEnv)
        .with_lake_executable(tool);
    let batch = write_bundle_artifacts(
        &bundle,
        &layout,
        "LakeProject",
        &SmtConfig::default(),
        &lean,
    )
    .expect("artifacts should be written");
    let plan = batch
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan should exist")
        .clone();
    assert_eq!(plan.input_files.len(), 3);
    let lakefile_path = plan.input_files[1].clone();
    let original = fs::read(&lakefile_path).expect("lakefile should be readable");
    fs::write(&lakefile_path, b"// changed after export\n").expect("lakefile should be modified");

    let changed = LocalProcessRunner::new().run(&plan);
    assert_eq!(changed.status, ExecutionStatus::Failure);
    assert_eq!(changed.exit_code, None);
    assert_eq!(changed.stdout, "");
    assert_eq!(
        changed.stderr,
        format!("project input changed after export: {lakefile_path}")
    );
    assert!(
        !marker.exists(),
        "the fixture must not run when a project input changed"
    );

    fs::write(&lakefile_path, &original).expect("lakefile should be restored");
    let restored = LocalProcessRunner::new().run(&plan);
    common::execution::assert_lean_stdout(&restored, "", "restored project input control");
    common::execution::assert_trusted_success(&restored, "restored project input control");
    assert_eq!(restored.status, ExecutionStatus::Success);
    assert_eq!(restored.exit_code, Some(0));
    assert!(
        marker.exists(),
        "the restored plan should execute the fixture"
    );

    let unreadable_root = temp_root("project_input_unreadable");
    fs::create_dir_all(&unreadable_root).expect("unreadable root should be created");
    let unreadable_lakefile = unreadable_root.join("lakefile.lean");
    fs::create_dir(&unreadable_lakefile).expect("lakefile path should be a directory");
    let error = write_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&unreadable_root),
        "LakeProject",
        &SmtConfig::default(),
        &lean,
    )
    .expect_err("an unreadable project input must fail the export");
    match error {
        ArtifactError::Io(message) => assert!(
            message.contains(&unreadable_lakefile.display().to_string()),
            "Io message should name the unreadable project input: {message}"
        ),
        other => panic!("expected ArtifactError::Io, got {other:?}"),
    }
    sh::cleanup();
}

#[test]
fn lake_build_is_refused_at_construction() {
    let claimed = temp_root("lake_build");
    let root = claimed.join("uncreated");
    let module = root.join("lean").join("KarpalVerify.lean");
    let error = InvocationPlan::lean(
        &LeanConfig::default().with_driver(LeanDriver::LakeBuild),
        &module,
    )
    .expect_err("LakeBuild must be refused at construction");
    assert!(
        matches!(
            error,
            InvocationError::UnsupportedDriver {
                driver: "LakeBuild",
                ..
            }
        ),
        "unexpected error: {error:?}"
    );
    assert!(
        !root.exists(),
        "refused construction must create no file or directory"
    );
}

#[cfg(unix)]
#[test]
fn a_rewritten_artifact_is_not_executed() {
    let _data = sh::acquire();
    let bundle = one_obligation_bundle("x");
    let root = temp_root("rewritten");
    fs::create_dir_all(&root).expect("root should be created");
    let script = "root=${0%/*}; if [ \"$root\" = \"$0\" ]; then root=.; fi; [ -n \"$root\" ] && [ -d \"$root\" ] || exit 43\ntouch \"$root/marker\" || exit $?\nprintf 'unsat\\n'\nexit 0\n";
    let tool = legacy_tool(script);
    let marker = tool.with_file_name("marker");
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
    assert_eq!(result.exit_code, None);
    assert_eq!(result.stdout, "");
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
    assert!(result.is_observed());
    assert_eq!(
        result.certificate_for(0, obligation),
        Err(TrustError::NotChecking),
        "a pre-spawn artifact refusal is not a checking invocation"
    );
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
    let root = temp_root("certificate");
    let tool = legacy_tool("printf 'unsat\\n'\nexit 0\n");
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
    common::execution::assert_smt(
        &result,
        ExecutionStatus::Unsat,
        common::execution::SMT_UNSAT,
        "certificate bound SMT control",
    );
    assert!(result.is_trusted_success());

    let cert = result
        .certificate_for(0, &bound)
        .expect("bound statement should not error")
        .expect("trusted success should serve a certificate");
    assert_eq!(
        cert.obligation_digest.as_deref(),
        Some(digest(&bound).as_str())
    );

    let expected_found = Some(format!(
        "position Some(0), statement digests {:?}",
        vec![digest(&bound)]
    ));
    let error = result
        .certificate_for(0, &other)
        .expect_err("a different statement must be refused");
    assert_eq!(
        error,
        TrustError::Mismatch {
            expected: digest(&other),
            found: expected_found.clone(),
        }
    );

    let mut kani_plan = batch
        .plan(CommandKind::Kani, 0)
        .expect("Kani plan should exist")
        .clone();
    let kani_tool = write_tool(
        &root,
        "kani-tool.sh",
        "cat \"$3\" >/dev/null || exit $?\nprintf 'VERIFICATION:- SUCCESSFUL\\n'\nexit 0\n",
    );
    kani_plan.executable = kani_tool.to_str().expect("utf8").into();
    let kani_result = LocalProcessRunner::new().run(&kani_plan);
    common::execution::assert_kani(
        &kani_result,
        ExecutionStatus::Success,
        common::execution::KANI_SUCCESS,
        "certificate bound Kani control",
    );
    assert!(kani_result.is_trusted_success());
    assert!(
        kani_result
            .certificate_for(0, &bound)
            .expect("bound statement should not error")
            .is_some()
    );
    let kani_error = kani_result
        .certificate_for(0, &other)
        .expect_err("a Kani plan bound to another statement must be refused");
    assert_eq!(
        kani_error,
        TrustError::Mismatch {
            expected: digest(&other),
            found: expected_found,
        }
    );

    sh::cleanup();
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

    let report = execute_report(&bundle, &artifacts, &ForeignPlanRunner);
    let result = report.obligations[0]
        .result
        .as_ref()
        .expect("SMT result should be attached");
    assert_eq!(result.status, ExecutionStatus::Failure);
    assert_eq!(
        result.exit_code,
        Some(1),
        "original foreign fields preserved"
    );
    assert_eq!(result.stderr, "", "original foreign fields preserved");
    assert_ne!(result.plan, requested, "original foreign plan preserved");
    assert_eq!(result.rejection_reason(), Some("foreign plan"));
    assert_eq!(
        result.certificate_for(0, &bundle.obligations()[0]),
        Err(TrustError::Rejected {
            reason: "foreign plan".into()
        })
    );
    assert!(
        report
            .failed_backend_details()
            .iter()
            .any(|failure| { failure.backend == "smt" && failure.reason == "foreign plan" })
    );
}

#[test]
fn opaque_rows_keep_statement_bindings_without_kani() {
    let origin = || Origin::new("karpal-core", "Monoid for Sum<i32>");
    let bundle = ObligationBundle::new("opaque_monoid", origin())
        .with(Obligation::associativity(
            "associativity",
            origin(),
            Sort::Int,
            "combine",
        ))
        .with(Obligation::associativity(
            "left_identity",
            origin(),
            Sort::Int,
            "combine",
        ))
        .with(Obligation::associativity(
            "right_identity",
            origin(),
            Sort::Int,
            "combine",
        ));
    assert_eq!(bundle.validate(), Ok(()));
    let root = temp_root("opaque-positions");
    let layout = ArtifactLayout::new(&root);
    let written = write_bundle_artifacts(
        &bundle,
        &layout,
        "OpaqueMonoid",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque bundle writes SMT and Lean");
    assert!(
        written
            .plans
            .iter()
            .all(|plan| plan.kind != CommandKind::Kani)
    );
    assert!(
        written
            .records
            .iter()
            .all(|record| record.kind != ArtifactKind::Kani)
    );
    for index in 0..bundle.obligations().len() {
        let plan = written
            .plan(CommandKind::Smt, index)
            .expect("SMT plan preserves original index");
        let binding = plan.binding.as_ref().expect("SMT plan bound");
        assert_eq!(binding.position(), Some(index));
        assert_eq!(
            binding.statement_digests(),
            [digest(&bundle.obligations()[index])].as_slice()
        );
        let bytes = fs::read(&plan.input_files[0]).expect("SMT bytes readable");
        assert_eq!(binding.input_digests(), [sha256_hex(&bytes)].as_slice());
    }
    let lean_plan = written
        .plans
        .iter()
        .find(|plan| plan.kind == CommandKind::Lean)
        .expect("Lean plan remains");
    let expected = bundle.obligations().iter().map(digest).collect::<Vec<_>>();
    assert_eq!(
        lean_plan
            .binding
            .as_ref()
            .expect("Lean plan bound")
            .statement_digests(),
        expected.as_slice()
    );
    let dry = dry_run_bundle_artifacts(
        &bundle,
        &ArtifactLayout::new(&root),
        "OpaqueMonoid",
        &SmtConfig::default(),
        &LeanConfig::default(),
    )
    .expect("opaque dry-run plans remain aligned");
    assert_eq!(dry.plans, written.plans);
}
